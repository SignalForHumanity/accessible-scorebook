//! Parsing of typed commands: standard scorebook notation plus a few
//! setup and question words. Everything is case-insensitive.

/// Which team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Away,
    Home,
}

impl Side {
    pub fn index(self) -> usize {
        match self {
            Side::Away => 0,
            Side::Home => 1,
        }
    }
    pub fn other(self) -> Side {
        match self {
            Side::Away => Side::Home,
            Side::Home => Side::Away,
        }
    }
}

/// A base a runner starts from or goes to. `Batter` is only a start,
/// `Home` only a destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Base {
    Batter,
    First,
    Second,
    Third,
    Home,
}

impl Base {
    pub fn number(self) -> usize {
        match self {
            Base::Batter => 0,
            Base::First => 1,
            Base::Second => 2,
            Base::Third => 3,
            Base::Home => 4,
        }
    }
    pub fn from_number(n: usize) -> Base {
        match n {
            0 => Base::Batter,
            1 => Base::First,
            2 => Base::Second,
            3 => Base::Third,
            _ => Base::Home,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Base::Batter => "the plate",
            Base::First => "first",
            Base::Second => "second",
            Base::Third => "third",
            Base::Home => "home",
        }
    }
    fn parse(c: char, start: bool) -> Option<Base> {
        match c {
            'b' if start => Some(Base::Batter),
            '1' => Some(Base::First),
            '2' => Some(Base::Second),
            '3' => Some(Base::Third),
            'h' | '4' if !start => Some(Base::Home),
            _ => None,
        }
    }
}

/// One runner instruction: `1-3` (first to third) or `1x2` (out at second).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Base,
    pub to: Base,
    pub out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyKind {
    Fly,
    Line,
    Pop,
}

/// What the batter did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Play {
    Single,
    Double,
    Triple,
    HomeRun,
    Walk,
    IntentionalWalk,
    HitByPitch,
    Strikeout { called: bool },
    GroundOut(Vec<u8>),
    AirOut(FlyKind, u8),
    Error(u8),
    FieldersChoice(Option<u8>),
    DoublePlay(Vec<u8>),
    SacFly(Option<u8>),
    SacBunt(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pitch {
    Ball,
    Strike,
    /// A called strike (`c`): strike three is a strikeout looking.
    Called,
    Foul,
}

/// Runner events between plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunnerEvent {
    Steal(Base),
    CaughtStealing(Base),
    Pickoff(Base),
    WildPitch,
    PassedBall,
    Balk,
    Moves(Vec<Move>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Query {
    Score,
    Count,
    Bases,
    Outs,
    Situation,
    Due,
    Inning,
    LineScore,
    Box(Option<Side>),
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    TeamName(Side, String),
    Lineup(Side, Vec<String>),
    Innings(u32),
    Sub(Side, usize, String),
    Pitches(Vec<Pitch>),
    Play(Play, Vec<Move>),
    Runner(RunnerEvent),
    Ghost,
    Query(Query),
}

/// Parse one typed line.
pub fn parse(line: &str) -> Result<Command, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err("Nothing typed.".into());
    }
    let lower = trimmed.to_lowercase();
    let (first, rest_lower) = match lower.split_once(char::is_whitespace) {
        Some((a, b)) => (a, b.trim()),
        None => (lower.as_str(), ""),
    };
    // Rest with original capitalisation, for names.
    let rest_orig = trimmed[first.len()..].trim();

    match first {
        // "home run" is a play, not a team called "run".
        "away" | "visitor" | "visitors" | "home"
            if !rest_orig.is_empty() && !(first == "home" && rest_lower == "run") =>
        {
            let side = side_word(first).unwrap_or(Side::Away);
            return Ok(Command::TeamName(side, rest_orig.to_string()));
        }
        "lineup" => {
            let (side_w, names) = rest_orig
                .split_once(char::is_whitespace)
                .ok_or("Type lineup, then away or home, then names separated by commas.")?;
            let side =
                side_word(&side_w.to_lowercase()).ok_or("After lineup, say away or home.")?;
            let names: Vec<String> = names
                .split(',')
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .collect();
            if names.is_empty() || names.len() > 20 {
                return Err("A lineup needs 1 to 20 names separated by commas.".into());
            }
            return Ok(Command::Lineup(side, names));
        }
        "innings" => {
            let n: u32 = rest_lower
                .parse()
                .map_err(|_| "Type innings and a number, for example innings 7.")?;
            if !(1..=30).contains(&n) {
                return Err("Innings must be between 1 and 30.".into());
            }
            return Ok(Command::Innings(n));
        }
        "sub" => {
            let mut parts = rest_orig.splitn(3, char::is_whitespace);
            let side = parts
                .next()
                .and_then(|w| side_word(&w.to_lowercase()))
                .ok_or("Type sub, away or home, the batting order spot, then the name.")?;
            let slot: usize = parts
                .next()
                .and_then(|w| w.parse().ok())
                .ok_or("After sub and the team, give the batting order spot number.")?;
            let name = parts.next().unwrap_or("").trim();
            if name.is_empty() || slot == 0 {
                return Err(
                    "Type sub, away or home, the batting order spot, then the name.".into(),
                );
            }
            return Ok(Command::Sub(side, slot, name.to_string()));
        }
        "box" => {
            let side = if rest_lower.is_empty() {
                None
            } else {
                Some(side_word(rest_lower).ok_or("Type box, box away or box home.")?)
            };
            return Ok(Command::Query(Query::Box(side)));
        }
        "p" | "pitches" => {
            let seq: String = rest_lower.chars().filter(|c| !c.is_whitespace()).collect();
            return parse_pitches(&seq)
                .ok_or_else(|| "Pitches are b for ball, s for strike, f for foul.".into());
        }
        "r" | "runner" | "runners" if !rest_lower.is_empty() => {
            let moves = parse_moves(rest_lower)?;
            return Ok(Command::Runner(RunnerEvent::Moves(moves)));
        }
        _ => {}
    }

    if let Some(q) = query_word(&lower) {
        return Ok(Command::Query(q));
    }
    if let Some(c) = parse_pitches(&lower).filter(|_| lower.chars().count() == 1) {
        return Ok(c);
    }
    if let Some(ev) = runner_word(&lower) {
        return Ok(Command::Runner(ev));
    }
    if lower == "ghost" || lower == "ghost runner" {
        return Ok(Command::Ghost);
    }

    // A play, optionally followed by a period and runner moves.
    let (play_part, moves_part) = match lower.split_once(['.', ';']) {
        Some((a, b)) => (a, Some(b)),
        None => (lower.as_str(), None),
    };
    let play_part: String = play_part.chars().filter(|c| !c.is_whitespace()).collect();
    let play = parse_play(&play_part).ok_or_else(|| {
        format!("I did not understand \"{trimmed}\". Type help for the list of notations.")
    })?;
    let moves = match moves_part {
        Some(m) if !m.trim().is_empty() => parse_moves(m)?,
        _ => Vec::new(),
    };
    Ok(Command::Play(play, moves))
}

fn side_word(w: &str) -> Option<Side> {
    match w {
        "away" | "visitor" | "visitors" | "visiting" | "road" => Some(Side::Away),
        "home" => Some(Side::Home),
        _ => None,
    }
}

fn query_word(w: &str) -> Option<Query> {
    Some(match w {
        "score" => Query::Score,
        "count" => Query::Count,
        "bases" | "runners" | "on" | "on base" => Query::Bases,
        "outs" => Query::Outs,
        "where" | "sit" | "situation" | "status" => Query::Situation,
        "up" | "due" | "batter" | "who" => Query::Due,
        "inning" | "this inning" | "plays" => Query::Inning,
        "line" | "linescore" | "line score" => Query::LineScore,
        "help" | "?" => Query::Help,
        _ => return None,
    })
}

fn runner_word(w: &str) -> Option<RunnerEvent> {
    let w: String = w.chars().filter(|c| !c.is_whitespace()).collect();
    Some(match w.as_str() {
        "wp" | "wildpitch" => RunnerEvent::WildPitch,
        "pb" | "passedball" => RunnerEvent::PassedBall,
        "bk" | "balk" => RunnerEvent::Balk,
        _ => {
            let (kind, base) = if let Some(b) = w.strip_prefix("sb") {
                ("sb", b)
            } else if let Some(b) = w.strip_prefix("cs") {
                ("cs", b)
            } else {
                ("po", w.strip_prefix("po")?)
            };
            let mut chars = base.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            match kind {
                "po" => RunnerEvent::Pickoff(Base::parse(c, false).filter(|b| *b != Base::Home)?),
                "sb" => RunnerEvent::Steal(Base::parse(c, false).filter(|b| *b != Base::First)?),
                _ => RunnerEvent::CaughtStealing(
                    Base::parse(c, false).filter(|b| *b != Base::First)?,
                ),
            }
        }
    })
}

fn parse_pitches(seq: &str) -> Option<Command> {
    if seq.is_empty() {
        return None;
    }
    let pitches: Option<Vec<Pitch>> = seq
        .chars()
        .map(|c| match c {
            'b' => Some(Pitch::Ball),
            's' => Some(Pitch::Strike),
            'c' => Some(Pitch::Called),
            'f' => Some(Pitch::Foul),
            _ => None,
        })
        .collect();
    pitches.map(Command::Pitches)
}

fn fielders(s: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = s
        .chars()
        .filter(|c| *c != '-')
        .map(|c| {
            c.to_digit(10)
                .filter(|d| (1..=9).contains(d))
                .map(|d| d as u8)
        })
        .collect::<Option<Vec<u8>>>()?;
    Some(digits)
}

fn one_fielder(s: &str) -> Option<Option<u8>> {
    if s.is_empty() {
        return Some(None);
    }
    let f = fielders(s)?;
    (f.len() == 1).then(|| Some(f[0]))
}

fn parse_play(p: &str) -> Option<Play> {
    let simple = match p {
        "single" => Some(Play::Single),
        "double" => Some(Play::Double),
        "triple" => Some(Play::Triple),
        "hr" | "homer" | "homerun" => Some(Play::HomeRun),
        "bb" | "walk" | "w" => Some(Play::Walk),
        "ibb" | "iw" => Some(Play::IntentionalWalk),
        "hbp" | "hp" => Some(Play::HitByPitch),
        "k" => Some(Play::Strikeout { called: false }),
        "kc" | "kl" | "ꓘ" => Some(Play::Strikeout { called: true }),
        "dp" | "gdp" => Some(Play::DoublePlay(Vec::new())),
        _ => None,
    };
    if simple.is_some() {
        return simple;
    }
    // Hits may carry the fielder: 1b7, 2b9.
    for (prefix, play) in [
        ("1b", Play::Single),
        ("2b", Play::Double),
        ("3b", Play::Triple),
    ] {
        if let Some(rest) = p.strip_prefix(prefix) {
            return one_fielder(rest).map(|_| play);
        }
    }
    if let Some(rest) = p.strip_prefix("hr") {
        return one_fielder(rest).map(|_| Play::HomeRun);
    }
    if let Some(rest) = p.strip_prefix("fc") {
        return one_fielder(rest).map(Play::FieldersChoice);
    }
    if let Some(rest) = p.strip_prefix("sf") {
        return one_fielder(rest).map(Play::SacFly);
    }
    for prefix in ["sh", "sac"] {
        if let Some(rest) = p.strip_prefix(prefix) {
            return fielders(rest).map(Play::SacBunt);
        }
    }
    if let Some(rest) = p.strip_prefix('e') {
        return one_fielder(rest).flatten().map(Play::Error);
    }
    for (prefix, kind) in [
        ('f', FlyKind::Fly),
        ('l', FlyKind::Line),
        ('p', FlyKind::Pop),
    ] {
        if let Some(rest) = p.strip_prefix(prefix) {
            return one_fielder(rest).flatten().map(|f| Play::AirOut(kind, f));
        }
    }
    // Unassisted: u3 or 3u.
    if let Some(rest) = p.strip_prefix('u').or_else(|| p.strip_suffix('u')) {
        return one_fielder(rest)
            .flatten()
            .map(|f| Play::GroundOut(vec![f]));
    }
    if let Some(rest) = p.strip_suffix("dp").or_else(|| p.strip_suffix("gdp")) {
        let f = fielders(rest)?;
        return (f.len() >= 2).then_some(Play::DoublePlay(f));
    }
    // Ground out: 6-3, 63, 4-3.
    if p.contains('-') || (p.len() == 2 && p.chars().all(|c| c.is_ascii_digit())) {
        let f = fielders(p)?;
        if f.len() >= 2 {
            return Some(Play::GroundOut(f));
        }
    }
    None
}

/// Runner moves such as `2-h 1-3 bx2`, separated by spaces, commas or
/// semicolons.
pub fn parse_moves(s: &str) -> Result<Vec<Move>, String> {
    let mut out = Vec::new();
    for tok in s.split([' ', ',', ';', '.']).filter(|t| !t.is_empty()) {
        let chars: Vec<char> = tok.chars().collect();
        let bad = || {
            format!(
                "I did not understand the runner move \"{tok}\". Use from-to like 1-3 or 2-h, or x for out like 1x2."
            )
        };
        if chars.len() != 3 || !(chars[1] == '-' || chars[1] == 'x') {
            return Err(bad());
        }
        let from = Base::parse(chars[0], true).ok_or_else(bad)?;
        let to = Base::parse(chars[2], false).ok_or_else(bad)?;
        // `1x1`: out at the base the runner was on (doubled off).
        if to < from || (to == from && chars[1] != 'x') {
            return Err(format!(
                "In \"{tok}\" the runner would go backwards. Give the base they started from first."
            ));
        }
        if out.iter().any(|m: &Move| m.from == from) {
            return Err(format!("The runner from {} is moved twice.", from.name()));
        }
        out.push(Move {
            from,
            to,
            out: chars[1] == 'x',
        });
    }
    if out.is_empty() {
        return Err("No runner moves given.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(s: &str) -> Play {
        match parse(s).unwrap() {
            Command::Play(p, _) => p,
            other => panic!("{s} parsed as {other:?}"),
        }
    }

    #[test]
    fn standard_notations() {
        assert_eq!(play("6-3"), Play::GroundOut(vec![6, 3]));
        assert_eq!(play("63"), Play::GroundOut(vec![6, 3]));
        assert_eq!(play("1-3"), Play::GroundOut(vec![1, 3]));
        assert_eq!(play("U3"), Play::GroundOut(vec![3]));
        assert_eq!(play("3u"), Play::GroundOut(vec![3]));
        assert_eq!(play("F8"), Play::AirOut(FlyKind::Fly, 8));
        assert_eq!(play("l6"), Play::AirOut(FlyKind::Line, 6));
        assert_eq!(play("P4"), Play::AirOut(FlyKind::Pop, 4));
        assert_eq!(play("K"), Play::Strikeout { called: false });
        assert_eq!(play("kc"), Play::Strikeout { called: true });
        assert_eq!(play("1B"), Play::Single);
        assert_eq!(play("1b7"), Play::Single);
        assert_eq!(play("2b"), Play::Double);
        assert_eq!(play("HR"), Play::HomeRun);
        assert_eq!(play("bb"), Play::Walk);
        assert_eq!(play("IBB"), Play::IntentionalWalk);
        assert_eq!(play("hbp"), Play::HitByPitch);
        assert_eq!(play("e6"), Play::Error(6));
        assert_eq!(play("fc6"), Play::FieldersChoice(Some(6)));
        assert_eq!(play("fc"), Play::FieldersChoice(None));
        assert_eq!(play("6-4-3 dp"), Play::DoublePlay(vec![6, 4, 3]));
        assert_eq!(play("dp"), Play::DoublePlay(vec![]));
        assert_eq!(play("sf9"), Play::SacFly(Some(9)));
        assert_eq!(play("sh 1-3"), Play::SacBunt(vec![1, 3]));
    }

    #[test]
    fn plays_with_moves() {
        let c = parse("1b. 2-h 1x3").unwrap();
        assert_eq!(
            c,
            Command::Play(
                Play::Single,
                vec![
                    Move {
                        from: Base::Second,
                        to: Base::Home,
                        out: false
                    },
                    Move {
                        from: Base::First,
                        to: Base::Third,
                        out: true
                    }
                ]
            )
        );
        assert!(parse("1b. 3-1").is_err());
        assert!(parse("1b. 2-h 2-3").is_err());
        assert!(parse("1b. zz").is_err());
    }

    #[test]
    fn pitches_runner_events_and_queries() {
        assert_eq!(parse("b").unwrap(), Command::Pitches(vec![Pitch::Ball]));
        assert_eq!(parse("s").unwrap(), Command::Pitches(vec![Pitch::Strike]));
        assert_eq!(
            parse("p bsf").unwrap(),
            Command::Pitches(vec![Pitch::Ball, Pitch::Strike, Pitch::Foul])
        );
        // "bb" is a walk, not two balls.
        assert_eq!(parse("bb").unwrap(), Command::Play(Play::Walk, vec![]));
        assert_eq!(
            parse("sb2").unwrap(),
            Command::Runner(RunnerEvent::Steal(Base::Second))
        );
        assert_eq!(
            parse("SB H").unwrap(),
            Command::Runner(RunnerEvent::Steal(Base::Home))
        );
        assert_eq!(
            parse("cs3").unwrap(),
            Command::Runner(RunnerEvent::CaughtStealing(Base::Third))
        );
        assert_eq!(
            parse("po1").unwrap(),
            Command::Runner(RunnerEvent::Pickoff(Base::First))
        );
        assert!(parse("sb1").is_err());
        assert_eq!(
            parse("wp").unwrap(),
            Command::Runner(RunnerEvent::WildPitch)
        );
        assert_eq!(
            parse("r 1-2").unwrap(),
            Command::Runner(RunnerEvent::Moves(vec![Move {
                from: Base::First,
                to: Base::Second,
                out: false
            }]))
        );
        assert_eq!(parse("Score").unwrap(), Command::Query(Query::Score));
        assert_eq!(
            parse("box home").unwrap(),
            Command::Query(Query::Box(Some(Side::Home)))
        );
    }

    #[test]
    fn setup_commands_keep_name_case() {
        assert_eq!(
            parse("away Chicago Cubs").unwrap(),
            Command::TeamName(Side::Away, "Chicago Cubs".into())
        );
        assert_eq!(
            parse("lineup home Ann Lee, Bo Diaz ,Cy").unwrap(),
            Command::Lineup(
                Side::Home,
                vec!["Ann Lee".into(), "Bo Diaz".into(), "Cy".into()]
            )
        );
        assert_eq!(parse("innings 7").unwrap(), Command::Innings(7));
        assert_eq!(
            parse("sub away 3 Jo Smith").unwrap(),
            Command::Sub(Side::Away, 3, "Jo Smith".into())
        );
        assert!(parse("innings 0").is_err());
        assert!(parse("lineup").is_err());
        assert!(parse("home").is_err());
        assert!(parse("xyzzy").is_err());
        assert!(parse("").is_err());
    }
}
