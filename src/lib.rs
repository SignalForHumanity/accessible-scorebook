//! Accessible scorebook: a screen-reader-first baseball and softball
//! scorebook. Type standard scoring notation (6-3, F8, 1b, K, bb ...) and
//! get the result back as one plain sentence; the full scorecard is built
//! from the same typed history.

pub mod game;
pub mod notation;
pub mod report;

use game::{Game, Outcome};
use wasm_bindgen::prelude::wasm_bindgen;

pub const HELP_SHORT: &str = "Hits: 1b, 2b, 3b, hr. Walks: bb, ibb, hbp. Outs: k, kc, 6-3, u3, f8, l6, p4, sf9, sh, dp, fc6. Error: e6. Pitches: b ball, s strike, c called strike, f foul. Runners: sb2, cs3, po1, wp, pb, bk, or r 1-3. After a play, add a period and runner moves, like 1b. 2-h 1-3, or 1x3 for out. Questions: score, where, bases, count, up, inning, line, box. Setup: away name, home name, lineup away name, name, innings 7, sub home 4 name. Undo removes the last entry.";

/// What one evaluation produced.
#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    /// The new line changed the game; keep it in the history.
    Change,
    /// A question; do not keep it.
    Query,
    /// Not understood or not possible; do not keep it.
    Error,
    /// No new line was given.
    State,
}

pub struct Evaluation {
    pub kind: Kind,
    pub say: String,
    pub game: Game,
}

/// Replay the stored history (one command per line), then apply `line`.
/// History lines that fail are skipped, so a damaged history never blocks
/// the page.
pub fn evaluate(history: &str, line: &str) -> Evaluation {
    let mut game = Game::new();
    for l in history.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(cmd) = notation::parse(l) {
            let _ = game.apply(cmd);
        }
    }
    if line.trim().is_empty() {
        let say = format!("{} {}.", game.situation_text(), game.score_text());
        return Evaluation {
            kind: Kind::State,
            say,
            game,
        };
    }
    let result = notation::parse(line).and_then(|cmd| game.apply(cmd));
    let (kind, say) = match result {
        Ok(Outcome::Changed(s)) => (Kind::Change, s),
        Ok(Outcome::Answer(s)) => (Kind::Query, s),
        Err(e) => (Kind::Error, e),
    };
    Evaluation { kind, say, game }
}

fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// JSON for the page: kind, sentence to speak, status line, scorecard
/// HTML and scorecard text.
pub fn evaluate_json(history: &str, line: &str) -> String {
    let e = evaluate(history, line);
    let kind = match e.kind {
        Kind::Change => "change",
        Kind::Query => "query",
        Kind::Error => "error",
        Kind::State => "state",
    };
    let status = format!("{} {}.", e.game.situation_text(), e.game.score_text());
    format!(
        "{{\"kind\":{},\"say\":{},\"status\":{},\"html\":{},\"text\":{}}}",
        json_str(kind),
        json_str(&e.say),
        json_str(&status),
        json_str(&report::html(&e.game)),
        json_str(&report::text(&e.game))
    )
}

/// Browser entry point.
#[wasm_bindgen]
pub fn evaluate_command(history: &str, line: &str) -> String {
    evaluate_json(history, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_and_errors_are_not_changes() {
        assert_eq!(evaluate("", "score").kind, Kind::Query);
        assert_eq!(evaluate("", "zzz").kind, Kind::Error);
        assert_eq!(evaluate("", "1b").kind, Kind::Change);
        assert_eq!(evaluate("1b", "").kind, Kind::State);
    }

    #[test]
    fn bad_history_lines_are_skipped() {
        let e = evaluate("1b\nnonsense\n1b", "bases");
        assert_eq!(e.say, "Batter 1 on second, Batter 2 on first.");
    }

    #[test]
    fn json_is_escaped() {
        let j = evaluate_json("away \"Q\" \\ team", "");
        assert!(j.starts_with("{\"kind\":\"state\""));
        assert!(j.contains("\\\"Q\\\" \\\\ team"));
        assert!(!j.contains('\n'));
    }
}
