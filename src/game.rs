//! Game state and the rules that move it forward.
#![allow(clippy::needless_range_loop)]

use crate::notation::{Base, Command, FlyKind, Move, Pitch, Play, Query, RunnerEvent, Side};

const POSITIONS: [&str; 9] = [
    "pitcher",
    "catcher",
    "first baseman",
    "second baseman",
    "third baseman",
    "shortstop",
    "left fielder",
    "center fielder",
    "right fielder",
];
const SHORT: [&str; 9] = [
    "pitcher", "catcher", "first", "second", "third", "short", "left", "center", "right",
];

/// One batting-order spot's line.
#[derive(Clone, Debug, Default)]
pub struct BatterLine {
    pub names: Vec<String>,
    pub pa: u32,
    pub ab: u32,
    pub r: u32,
    pub h: u32,
    pub rbi: u32,
    pub bb: u32,
    pub k: u32,
    /// (inning, notation) for each plate appearance.
    pub cells: Vec<(u32, String)>,
}

impl BatterLine {
    pub fn name(&self) -> &str {
        self.names.last().map(String::as_str).unwrap_or("")
    }
}

#[derive(Clone, Debug)]
pub struct Team {
    pub name: String,
    pub lineup: Vec<BatterLine>,
    pub next: usize,
    pub runs: Vec<u32>,
    pub hits: u32,
    /// Errors made by this team's fielders.
    pub errors: u32,
    pub lob: u32,
    pub batted: bool,
}

impl Team {
    fn new(name: &str) -> Team {
        Team {
            name: name.to_string(),
            lineup: (1..=9)
                .map(|i| BatterLine {
                    names: vec![format!("Batter {i}")],
                    ..Default::default()
                })
                .collect(),
            next: 0,
            runs: Vec::new(),
            hits: 0,
            errors: 0,
            lob: 0,
            batted: false,
        }
    }
    pub fn total(&self) -> u32 {
        self.runs.iter().sum()
    }
}

/// A half-inning's spoken plays, for the play-by-play.
#[derive(Clone, Debug)]
pub struct HalfInning {
    pub inning: u32,
    pub side: Side,
    pub plays: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub teams: [Team; 2],
    pub innings: u32,
    pub inning: u32,
    pub batting: Side,
    pub outs: u8,
    /// Lineup spot of the runner on first, second and third.
    pub bases: [Option<usize>; 3],
    pub balls: u8,
    pub strikes: u8,
    pub over: bool,
    pub log: Vec<HalfInning>,
}

/// What a command produced.
pub enum Outcome {
    /// The game changed; the text says what happened.
    Changed(String),
    /// A question; nothing changed.
    Answer(String),
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

impl Game {
    pub fn new() -> Game {
        Game {
            teams: [Team::new("Away"), Team::new("Home")],
            innings: 9,
            inning: 1,
            batting: Side::Away,
            outs: 0,
            bases: [None; 3],
            balls: 0,
            strikes: 0,
            over: false,
            log: vec![HalfInning {
                inning: 1,
                side: Side::Away,
                plays: Vec::new(),
            }],
        }
    }

    fn bat(&self) -> &Team {
        &self.teams[self.batting.index()]
    }
    fn bat_mut(&mut self) -> &mut Team {
        &mut self.teams[self.batting.index()]
    }
    fn runner_name(&self, slot: usize) -> String {
        self.bat().lineup[slot].name().to_string()
    }
    fn half_name(&self) -> String {
        let half = match self.batting {
            Side::Away => "Top",
            Side::Home => "Bottom",
        };
        format!("{half} {}", self.inning)
    }

    pub fn apply(&mut self, cmd: Command) -> Result<Outcome, String> {
        let changes = !matches!(cmd, Command::Query(_));
        let setup = matches!(
            cmd,
            Command::TeamName(..) | Command::Lineup(..) | Command::Innings(_) | Command::Sub(..)
        );
        if self.over && changes {
            return Err(format!("The game is over. {}", self.score_text()));
        }
        let is_pitch = matches!(cmd, Command::Pitches(_));
        let text = match cmd {
            Command::Query(q) => return Ok(Outcome::Answer(self.answer(q))),
            Command::TeamName(side, name) => {
                self.teams[side.index()].name = name.clone();
                let which = if side == Side::Away { "Away" } else { "Home" };
                format!("{which} team is {name}.")
            }
            Command::Lineup(side, names) => {
                let team = &mut self.teams[side.index()];
                if team.batted {
                    return Err(
                        "This team has already batted. Use sub to change a name in the order."
                            .into(),
                    );
                }
                let n = names.len();
                team.lineup = names
                    .into_iter()
                    .map(|name| BatterLine {
                        names: vec![name],
                        ..Default::default()
                    })
                    .collect();
                format!(
                    "{} lineup set, {n} batters, leading off {}.",
                    team.name,
                    team.lineup[0].name()
                )
            }
            Command::Innings(n) => {
                if self.inning > n {
                    return Err(format!("The game is already in inning {}.", self.inning));
                }
                self.innings = n;
                format!("Game set to {n} innings.")
            }
            Command::Sub(side, slot, name) => {
                let team = &mut self.teams[side.index()];
                let len = team.lineup.len();
                let line = team
                    .lineup
                    .get_mut(slot - 1)
                    .ok_or_else(|| format!("The batting order has only {len} spots."))?;
                let old = line.name().to_string();
                line.names.push(name.clone());
                format!("{name} replaces {old}, batting {}.", ordinal(slot))
            }
            Command::Pitches(p) => self.pitches(&p)?,
            Command::Play(play, moves) => self.play(play, &moves)?,
            Command::Runner(ev) => self.runner_event(ev)?,
            Command::Ghost => {
                if self.bases.iter().any(Option::is_some) || self.outs > 0 {
                    return Err("The extra-inning runner goes on second before the first play, with the bases empty.".into());
                }
                let n = self.bat().lineup.len();
                let slot = (self.bat().next + n - 1) % n;
                self.bases[1] = Some(slot);
                format!("{} placed on second.", self.runner_name(slot))
            }
        };
        self.log_play(&text);
        let mid_at_bat = is_pitch && self.balls + self.strikes > 0;
        let end = if setup || mid_at_bat {
            String::new()
        } else {
            self.check_end()
        };
        let mut out = text;
        if !end.is_empty() {
            out.push(' ');
            out.push_str(&end);
        }
        Ok(Outcome::Changed(out))
    }

    fn log_play(&mut self, text: &str) {
        if let Some(h) = self.log.last_mut() {
            h.plays.push(text.to_string());
        }
    }

    fn pitches(&mut self, pitches: &[Pitch]) -> Result<String, String> {
        let mut said = Vec::new();
        for (i, p) in pitches.iter().enumerate() {
            match p {
                Pitch::Ball => self.balls += 1,
                Pitch::Strike | Pitch::Called => self.strikes += 1,
                Pitch::Foul => self.strikes = (self.strikes + 1).min(2),
            }
            let word = match p {
                Pitch::Ball => "Ball",
                Pitch::Strike => "Strike",
                Pitch::Called => "Called strike",
                Pitch::Foul => "Foul",
            };
            if self.balls == 4 || self.strikes == 3 {
                if i + 1 != pitches.len() {
                    return Err("That is more pitches than the at-bat can have.".into());
                }
                let play = if self.balls == 4 {
                    Play::Walk
                } else {
                    Play::Strikeout {
                        called: *p == Pitch::Called,
                    }
                };
                let text = self.play(play, &[])?;
                said.push(format!("{word}. {text}"));
                return Ok(said.join(" "));
            }
            said.push(word.to_string());
        }
        Ok(format!(
            "{}. Count {} and {}.",
            said.join(", "),
            self.balls,
            self.strikes
        ))
    }

    fn play(&mut self, play: Play, moves: &[Move]) -> Result<String, String> {
        let batter = self.bat().next;
        let occupied = |b: usize| self.bases[b - 1].is_some();
        // dest[n] for start n (0 batter, 1..3 bases): Some(Base) or None=out.
        let mut dest: [Option<Option<Base>>; 4] = [None; 4];
        for b in 1..=3 {
            if occupied(b) {
                dest[b] = Some(Some(Base::from_number(b)));
            }
        }
        let advance_all = |dest: &mut [Option<Option<Base>>; 4], n: usize| {
            for b in 1..=3 {
                if dest[b].is_some() {
                    dest[b] = Some(Some(Base::from_number((b + n).min(4))));
                }
            }
        };
        // Runners forced by the batter reaching first, from first upward.
        let mut forced = Vec::new();
        for b in 1..=3 {
            if occupied(b) {
                forced.push(b);
            } else {
                break;
            }
        }
        let force_all = |dest: &mut [Option<Option<Base>>; 4]| {
            for &b in &forced {
                dest[b] = Some(Some(Base::from_number(b + 1)));
            }
        };
        let explicit = |from: usize| moves.iter().any(|m| m.from.number() == from);
        // When the scorer names an out, the default out is not added.
        let named_out = moves.iter().any(|m| m.out);
        let (verb, cell) = match &play {
            Play::Single => {
                dest[0] = Some(Some(Base::First));
                advance_all(&mut dest, 1);
                ("singles".to_string(), "1B".to_string())
            }
            Play::Double => {
                dest[0] = Some(Some(Base::Second));
                advance_all(&mut dest, 2);
                ("doubles".into(), "2B".into())
            }
            Play::Triple => {
                dest[0] = Some(Some(Base::Third));
                advance_all(&mut dest, 3);
                ("triples".into(), "3B".into())
            }
            Play::HomeRun => {
                dest[0] = Some(Some(Base::Home));
                advance_all(&mut dest, 3);
                ("homers".into(), "HR".into())
            }
            Play::Walk | Play::IntentionalWalk | Play::HitByPitch | Play::Error(_) => {
                dest[0] = Some(Some(Base::First));
                force_all(&mut dest);
                match &play {
                    Play::Walk => ("walks".into(), "BB".into()),
                    Play::IntentionalWalk => ("is intentionally walked".into(), "IBB".into()),
                    Play::HitByPitch => ("is hit by a pitch".into(), "HBP".into()),
                    Play::Error(f) => (
                        format!("reaches on an error by the {}", pos(*f)),
                        format!("E{f}"),
                    ),
                    _ => unreachable!(),
                }
            }
            Play::Strikeout { called } => {
                dest[0] = Some(None);
                if *called {
                    ("strikes out looking".into(), "Kc".into())
                } else {
                    ("strikes out".into(), "K".into())
                }
            }
            Play::GroundOut(f) => {
                dest[0] = Some(None);
                if f.len() == 1 {
                    (
                        format!("grounds out, unassisted by the {}", pos(f[0])),
                        format!("U{}", f[0]),
                    )
                } else {
                    (
                        format!("grounds out, {}", chain(f)),
                        f.iter().map(u8::to_string).collect::<Vec<_>>().join("-"),
                    )
                }
            }
            Play::AirOut(kind, f) => {
                dest[0] = Some(None);
                let (w, c) = match kind {
                    FlyKind::Fly => ("flies", "F"),
                    FlyKind::Line => ("lines", "L"),
                    FlyKind::Pop => ("pops", "P"),
                };
                (
                    format!("{w} out to {}", SHORT[*f as usize - 1]),
                    format!("{c}{f}"),
                )
            }
            Play::FieldersChoice(f) => {
                dest[0] = Some(Some(Base::First));
                if forced.is_empty() && moves.is_empty() {
                    return Err("For a fielder's choice with nobody on first, add the runner moves, for example fc5. 2x3.".into());
                }
                if let Some(&lead) = forced.last() {
                    for &b in &forced {
                        dest[b] = Some(Some(Base::from_number(b + 1)));
                    }
                    if !explicit(lead) && !named_out {
                        dest[lead] = Some(None);
                    }
                }
                (
                    "reaches on a fielder's choice".into(),
                    match f {
                        Some(f) => format!("FC{f}"),
                        None => "FC".into(),
                    },
                )
            }
            Play::DoublePlay(f) => {
                dest[0] = Some(None);
                if !occupied(1) && moves.is_empty() {
                    return Err("For a double play with nobody on first, add the runner out, for example dp. 2x3.".into());
                }
                if occupied(1) && !explicit(1) && !named_out {
                    dest[1] = Some(None);
                }
                let c = if f.is_empty() {
                    "DP".to_string()
                } else {
                    format!(
                        "{} DP",
                        f.iter().map(u8::to_string).collect::<Vec<_>>().join("-")
                    )
                };
                let v = if f.is_empty() {
                    "grounds into a double play".to_string()
                } else {
                    format!("grounds into a double play, {}", chain(f))
                };
                (v, c)
            }
            Play::SacFly(f) => {
                dest[0] = Some(None);
                if self.outs >= 2 {
                    return Err("A sacrifice fly needs fewer than two outs.".into());
                }
                if occupied(3) {
                    dest[3] = Some(Some(Base::Home));
                }
                match f {
                    Some(f) => (
                        format!("hits a sacrifice fly to {}", SHORT[*f as usize - 1]),
                        format!("SF{f}"),
                    ),
                    None => ("hits a sacrifice fly".into(), "SF".into()),
                }
            }
            Play::SacBunt(f) => {
                dest[0] = Some(None);
                advance_all(&mut dest, 1);
                let c = if f.is_empty() {
                    "SH".to_string()
                } else {
                    format!(
                        "SH {}",
                        f.iter().map(u8::to_string).collect::<Vec<_>>().join("-")
                    )
                };
                ("lays down a sacrifice bunt".into(), c)
            }
        };
        let default_batter = dest[0];
        for m in moves {
            let from = m.from.number();
            if dest[from].is_none() {
                return Err(format!("There is no runner on {}.", m.from.name()));
            }
            dest[from] = Some(if m.out { None } else { Some(m.to) });
        }
        let name = self.runner_name(batter);
        let (said, runs, mut scorers) = self.resolve(&dest, batter, default_batter)?;
        // Runs do not count when the third out is the batter before reaching
        // first, or a force out.
        let force_play = matches!(play, Play::FieldersChoice(_) | Play::DoublePlay(_));
        let third_out = self.outs >= 3;
        let batter_out = dest[0] == Some(None);
        let runs_count = !(third_out && (batter_out || force_play));
        let mut counted = if runs_count { runs } else { 0 };
        // Walk-off: unless it is a home run, the game ends the moment the
        // winning run scores, so later runs do not count.
        let (away_runs, home_runs) = (self.teams[0].total(), self.teams[1].total());
        let mut walk_off_capped = false;
        if self.batting == Side::Home
            && self.inning >= self.innings
            && !matches!(play, Play::HomeRun)
            && home_runs <= away_runs
            && home_runs + counted > away_runs + 1
        {
            counted = away_runs - home_runs + 1;
            scorers.truncate(counted as usize);
            walk_off_capped = true;
        }
        let rbi = match play {
            Play::Error(_) | Play::DoublePlay(_) => 0,
            _ => counted,
        };
        let inning = self.inning;
        let fielding = self.batting.other().index();
        if matches!(play, Play::Error(_)) {
            self.teams[fielding].errors += 1;
        }
        let is_hit = matches!(
            play,
            Play::Single | Play::Double | Play::Triple | Play::HomeRun
        );
        let team = self.bat_mut();
        team.batted = true;
        if is_hit {
            team.hits += 1;
        }
        if runs_count {
            for s in &scorers {
                team.lineup[*s].r += 1;
            }
        }
        let line = &mut team.lineup[batter];
        line.pa += 1;
        if !matches!(
            play,
            Play::Walk
                | Play::IntentionalWalk
                | Play::HitByPitch
                | Play::SacFly(_)
                | Play::SacBunt(_)
        ) {
            line.ab += 1;
        }
        if is_hit {
            line.h += 1;
        }
        if matches!(play, Play::Walk | Play::IntentionalWalk) {
            line.bb += 1;
        }
        if matches!(play, Play::Strikeout { .. }) {
            line.k += 1;
        }
        line.rbi += rbi;
        line.cells.push((inning, cell));
        let n = team.lineup.len();
        team.next = (batter + 1) % n;
        self.add_runs(counted);
        self.balls = 0;
        self.strikes = 0;

        let mut text = format!("{name} {verb}.");
        if !said.is_empty() {
            text.push(' ');
            text.push_str(&said);
        }
        if runs > 0 && !runs_count {
            text.push_str(" The run does not count, the third out came first.");
        } else if counted > 0 {
            if walk_off_capped {
                text.push_str(" Only the winning run counts.");
            }
            text.push_str(&format!(" {}.", self.score_text()));
        }
        Ok(text)
    }

    /// Move runners to their destinations. Returns the spoken runner
    /// description, the number of runs, and who scored.
    fn resolve(
        &mut self,
        dest: &[Option<Option<Base>>; 4],
        batter: usize,
        default_batter: Option<Option<Base>>,
    ) -> Result<(String, u32, Vec<usize>), String> {
        let mut new_bases: [Option<usize>; 3] = [None; 3];
        let mut outs = 0;
        let mut runs = 0;
        let mut scorers = Vec::new();
        let mut said = Vec::new();
        // Lead runner first, so the description reads in order.
        for from in (0..=3).rev() {
            let Some(d) = dest[from] else { continue };
            let slot = if from == 0 {
                batter
            } else {
                self.bases[from - 1].ok_or("Internal error: missing runner.")?
            };
            let name = self.runner_name(slot);
            let mention = from > 0 || Some(d) != default_batter;
            match d {
                None => {
                    outs += 1;
                    if mention {
                        said.push(format!("{name} is out."));
                    }
                }
                Some(Base::Home) => {
                    runs += 1;
                    scorers.push(slot);
                    if mention {
                        said.push(format!("{name} scores."));
                    }
                }
                Some(b) => {
                    let i = b.number() - 1;
                    if new_bases[i].is_some() {
                        return Err(format!(
                            "Two runners would be on {}. Add runner moves after a period, for example 1b. 1-3.",
                            b.name()
                        ));
                    }
                    if from > 0 && b.number() < from {
                        return Err("A runner cannot go backwards.".into());
                    }
                    new_bases[i] = Some(slot);
                    if mention && b.number() != from {
                        said.push(format!("{name} to {}.", b.name()));
                    }
                }
            }
        }
        if self.outs + outs > 3 {
            return Err(format!(
                "That would make {} outs. Check the runner moves.",
                self.outs + outs
            ));
        }
        self.outs += outs;
        self.bases = new_bases;
        Ok((said.join(" "), runs, scorers))
    }

    fn add_runs(&mut self, runs: u32) {
        let inning = self.inning as usize;
        let team = self.bat_mut();
        if team.runs.len() < inning {
            team.runs.resize(inning, 0);
        }
        team.runs[inning - 1] += runs;
    }

    fn runner_event(&mut self, ev: RunnerEvent) -> Result<String, String> {
        let mut dest: [Option<Option<Base>>; 4] = [None; 4];
        for b in 1..=3 {
            if self.bases[b - 1].is_some() {
                dest[b] = Some(Some(Base::from_number(b)));
            }
        }
        let need = |dest: &[Option<Option<Base>>; 4], b: usize| -> Result<(), String> {
            if dest[b].is_none() {
                Err(format!(
                    "There is no runner on {}.",
                    Base::from_number(b).name()
                ))
            } else {
                Ok(())
            }
        };
        let label = match &ev {
            RunnerEvent::Steal(to) | RunnerEvent::CaughtStealing(to) => {
                let from = to.number() - 1;
                need(&dest, from)?;
                let name = self.runner_name(self.bases[from - 1].unwrap_or(0));
                if matches!(ev, RunnerEvent::Steal(_)) {
                    dest[from] = Some(Some(*to));
                    format!("{name} steals {}.", to.name())
                } else {
                    dest[from] = Some(None);
                    format!("{name} is caught stealing {}.", to.name())
                }
            }
            RunnerEvent::Pickoff(at) => {
                let b = at.number();
                need(&dest, b)?;
                let name = self.runner_name(self.bases[b - 1].unwrap_or(0));
                dest[b] = Some(None);
                format!("{name} is picked off {}.", at.name())
            }
            RunnerEvent::WildPitch | RunnerEvent::PassedBall | RunnerEvent::Balk => {
                if dest.iter().all(Option::is_none) {
                    return Err("Nobody is on base.".into());
                }
                for b in 1..=3 {
                    if dest[b].is_some() {
                        dest[b] = Some(Some(Base::from_number(b + 1)));
                    }
                }
                match ev {
                    RunnerEvent::WildPitch => "Wild pitch.".to_string(),
                    RunnerEvent::PassedBall => "Passed ball.".to_string(),
                    _ => "Balk.".to_string(),
                }
            }
            RunnerEvent::Moves(moves) => {
                for m in moves {
                    let from = m.from.number();
                    if from == 0 {
                        return Err(
                            "Use a play to move the batter. Runner moves start from 1, 2 or 3."
                                .into(),
                        );
                    }
                    need(&dest, from)?;
                    dest[from] = Some(if m.out { None } else { Some(m.to) });
                }
                "Runners:".to_string()
            }
        };
        let (said, runs, scorers) = self.resolve(&dest, 0, None)?;
        let team = self.bat_mut();
        for s in &scorers {
            team.lineup[*s].r += 1;
        }
        self.add_runs(runs);
        let mut text = match ev {
            RunnerEvent::Steal(_) | RunnerEvent::CaughtStealing(_) | RunnerEvent::Pickoff(_) => {
                label
            }
            _ => format!("{label} {said}"),
        };
        if runs > 0 {
            text.push_str(&format!(" {}.", self.score_text()));
        }
        Ok(text.trim().to_string())
    }

    /// After a change: end the half inning or the game if needed.
    fn check_end(&mut self) -> String {
        let away = self.teams[0].total();
        let home = self.teams[1].total();
        // Walk-off.
        if self.batting == Side::Home && self.inning >= self.innings && home > away {
            self.over = true;
            let lob = self.bases.iter().filter(|b| b.is_some()).count() as u32;
            self.bat_mut().lob += lob;
            return format!("Game over. {}", self.final_text());
        }
        if self.outs < 3 {
            let mut s = self.situation_text();
            s.push_str(&format!(" Now batting: {}.", self.due_name()));
            return s;
        }
        let lob = self.bases.iter().filter(|b| b.is_some()).count() as u32;
        let half = self.half_name();
        let inning = self.inning as usize;
        let team = self.bat_mut();
        team.lob += lob;
        if team.runs.len() < inning {
            team.runs.resize(inning, 0);
        }
        self.outs = 0;
        self.bases = [None; 3];
        self.balls = 0;
        self.strikes = 0;
        let mut text = format!(
            "Three outs. End of {}. {}.",
            half.to_lowercase(),
            self.score_text()
        );
        let last = self.inning >= self.innings;
        match self.batting {
            Side::Away if last && home > away => {
                self.over = true;
                return format!("{text} Game over. {}", self.final_text());
            }
            Side::Home if last && home != away => {
                self.over = true;
                return format!("{text} Game over. {}", self.final_text());
            }
            Side::Away => self.batting = Side::Home,
            Side::Home => {
                self.batting = Side::Away;
                self.inning += 1;
            }
        }
        self.log.push(HalfInning {
            inning: self.inning,
            side: self.batting,
            plays: Vec::new(),
        });
        text.push_str(&format!(
            " {}, {} batting. Leading off: {}.",
            self.half_name(),
            self.bat().name,
            self.due_name()
        ));
        text
    }

    fn due_name(&self) -> String {
        let t = self.bat();
        t.lineup[t.next].name().to_string()
    }

    pub fn score_text(&self) -> String {
        format!(
            "{} {}, {} {}",
            self.teams[0].name,
            self.teams[0].total(),
            self.teams[1].name,
            self.teams[1].total()
        )
    }

    fn final_text(&self) -> String {
        let (a, h) = (&self.teams[0], &self.teams[1]);
        let (w, l) = if a.total() > h.total() {
            (a, h)
        } else {
            (h, a)
        };
        format!("{} win, {} to {}.", w.name, w.total(), l.total())
    }

    pub fn bases_text(&self) -> String {
        let on: Vec<&str> = (1..=3)
            .filter(|b| self.bases[b - 1].is_some())
            .map(|b| Base::from_number(b).name())
            .collect();
        match on.len() {
            0 => "Bases empty".to_string(),
            1 => format!("Runner on {}", on[0]),
            3 => "Bases loaded".to_string(),
            _ => format!("Runners on {} and {}", on[0], on[1]),
        }
    }

    fn outs_text(&self) -> String {
        match self.outs {
            0 => "no outs".into(),
            1 => "1 out".into(),
            n => format!("{n} outs"),
        }
    }

    pub fn situation_text(&self) -> String {
        if self.over {
            return format!("Final. {}", self.final_text());
        }
        let mut s = format!(
            "{}, {}, {}.",
            self.half_name(),
            self.outs_text(),
            self.bases_text().to_lowercase()
        );
        if self.balls + self.strikes > 0 {
            s.push_str(&format!(" Count {} and {}.", self.balls, self.strikes));
        }
        s
    }

    fn answer(&self, q: Query) -> String {
        match q {
            Query::Score => {
                if self.over {
                    format!("Final. {}", self.final_text())
                } else {
                    format!("{}. {}.", self.score_text(), self.half_name())
                }
            }
            Query::Count => format!("Count {} and {}.", self.balls, self.strikes),
            Query::Bases => {
                let mut parts = Vec::new();
                for b in (1..=3).rev() {
                    if let Some(slot) = self.bases[b - 1] {
                        parts.push(format!(
                            "{} on {}",
                            self.runner_name(slot),
                            Base::from_number(b).name()
                        ));
                    }
                }
                if parts.is_empty() {
                    "Bases empty.".into()
                } else {
                    format!("{}.", parts.join(", "))
                }
            }
            Query::Outs => {
                let o = self.outs_text();
                let mut c = o.chars();
                match c.next() {
                    Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
                    None => o,
                }
            }
            Query::Situation => format!("{} {}.", self.situation_text(), self.score_text()),
            Query::Due => {
                let t = self.bat();
                let n = t.lineup.len();
                let at = |i: usize| t.lineup[(t.next + i) % n].name().to_string();
                format!(
                    "Batting: {}. On deck: {}. In the hole: {}.",
                    at(0),
                    at(1),
                    at(2)
                )
            }
            Query::Inning => match self.log.last() {
                Some(h) if !h.plays.is_empty() => {
                    let plays: Vec<String> = h
                        .plays
                        .iter()
                        .map(|p| p.split(" Now batting").next().unwrap_or(p).to_string())
                        .collect();
                    format!("{}: {}", self.half_name(), plays.join(" "))
                }
                _ => format!("{}: no plays yet.", self.half_name()),
            },
            Query::LineScore => {
                let mut parts = Vec::new();
                for t in &self.teams {
                    let by: Vec<String> = t.runs.iter().map(u32::to_string).collect();
                    parts.push(format!(
                        "{}: {} runs, {} hits, {} errors. By inning: {}.",
                        t.name,
                        t.total(),
                        t.hits,
                        t.errors,
                        if by.is_empty() {
                            "none yet".to_string()
                        } else {
                            by.join(", ")
                        }
                    ));
                }
                parts.join(" ")
            }
            Query::Box(side) => {
                let side = side.unwrap_or(self.batting);
                let t = &self.teams[side.index()];
                let lines: Vec<String> = t
                    .lineup
                    .iter()
                    .map(|l| {
                        let cells: Vec<&str> = l.cells.iter().map(|(_, c)| c.as_str()).collect();
                        format!(
                            "{}: {} for {}{}{}{}. {}",
                            l.name(),
                            l.h,
                            l.ab,
                            count_word(l.r, "run"),
                            count_word(l.rbi, "RBI"),
                            count_word(l.bb, "walk"),
                            if cells.is_empty() {
                                "No plate appearances.".to_string()
                            } else {
                                format!("{}.", cells.join(", "))
                            }
                        )
                    })
                    .collect();
                format!("{}. {}", t.name, lines.join(" "))
            }
            Query::Help => crate::HELP_SHORT.to_string(),
        }
    }
}

fn count_word(n: u32, w: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!(", 1 {w}"),
        n if w == "RBI" => format!(", {n} {w}"),
        n => format!(", {n} {w}s"),
    }
}

fn pos(f: u8) -> &'static str {
    POSITIONS[f as usize - 1]
}

fn chain(f: &[u8]) -> String {
    f.iter()
        .map(|x| SHORT[*x as usize - 1])
        .collect::<Vec<_>>()
        .join(" to ")
}

pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}
