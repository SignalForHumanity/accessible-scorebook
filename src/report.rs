//! The scorecard: an HTML version built from headings and tables (easy to
//! move through with a screen reader) and a plain-text version to save.

use crate::game::{Game, Team};
use crate::notation::Side;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn innings_shown(g: &Game) -> usize {
    g.teams
        .iter()
        .map(|t| t.runs.len())
        .max()
        .unwrap_or(0)
        .max(g.innings as usize)
}

fn cells_text(l: &crate::game::BatterLine) -> String {
    l.cells
        .iter()
        .map(|(i, c)| format!("{i}: {c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// HTML scorecard.
pub fn html(g: &Game) -> String {
    let n = innings_shown(g);
    let mut h = String::new();
    h.push_str("<h3>Line score</h3>\n<table><caption>Runs by inning</caption><thead><tr><th scope=\"col\">Team</th>");
    for i in 1..=n {
        h.push_str(&format!("<th scope=\"col\">{i}</th>"));
    }
    h.push_str("<th scope=\"col\">R</th><th scope=\"col\">H</th><th scope=\"col\">E</th></tr></thead><tbody>");
    for t in &g.teams {
        h.push_str(&format!("<tr><th scope=\"row\">{}</th>", esc(&t.name)));
        for i in 0..n {
            let v = t.runs.get(i).map(u32::to_string).unwrap_or_default();
            h.push_str(&format!("<td>{v}</td>"));
        }
        h.push_str(&format!(
            "<td>{}</td><td>{}</td><td>{}</td></tr>",
            t.total(),
            t.hits,
            t.errors
        ));
    }
    h.push_str("</tbody></table>\n");
    for t in &g.teams {
        h.push_str(&box_html(t));
    }
    h.push_str("<h3>Play by play</h3>\n");
    for half in g.log.iter().filter(|h| !h.plays.is_empty()) {
        let which = if half.side == Side::Away {
            "Top"
        } else {
            "Bottom"
        };
        h.push_str(&format!("<h4>{which} {}</h4>\n<ol>", half.inning));
        for p in &half.plays {
            h.push_str(&format!("<li>{}</li>", esc(p)));
        }
        h.push_str("</ol>\n");
    }
    h
}

fn box_html(t: &Team) -> String {
    let mut h = format!(
        "<h3>{} batting</h3>\n<table><caption>{} batting lines</caption><thead><tr><th scope=\"col\">#</th><th scope=\"col\">Batter</th><th scope=\"col\">AB</th><th scope=\"col\">R</th><th scope=\"col\">H</th><th scope=\"col\">RBI</th><th scope=\"col\">BB</th><th scope=\"col\">K</th><th scope=\"col\">Plays by inning</th></tr></thead><tbody>",
        esc(&t.name),
        esc(&t.name)
    );
    let (mut ab, mut r, mut hh, mut rbi, mut bb, mut k) = (0, 0, 0, 0, 0, 0);
    for (i, l) in t.lineup.iter().enumerate() {
        ab += l.ab;
        r += l.r;
        hh += l.h;
        rbi += l.rbi;
        bb += l.bb;
        k += l.k;
        h.push_str(&format!(
            "<tr><td>{}</td><th scope=\"row\">{}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            i + 1,
            esc(&l.names.join(", then ")),
            l.ab,
            l.r,
            l.h,
            l.rbi,
            l.bb,
            l.k,
            esc(&cells_text(l))
        ));
    }
    h.push_str(&format!(
        "<tr><td></td><th scope=\"row\">Totals</th><td>{ab}</td><td>{r}</td><td>{hh}</td><td>{rbi}</td><td>{bb}</td><td>{k}</td><td>Left on base: {}</td></tr></tbody></table>\n",
        t.lob
    ));
    h
}

/// Plain-text scorecard for saving or printing.
pub fn text(g: &Game) -> String {
    let n = innings_shown(g);
    let mut s = String::from("SCORECARD\n\n");
    s.push_str(&format!("{}\n\n", g.situation_text()));
    let w = g
        .teams
        .iter()
        .map(|t| t.name.chars().count())
        .max()
        .unwrap_or(4)
        .max(4);
    s.push_str(&format!("{:w$} ", "Team"));
    for i in 1..=n {
        s.push_str(&format!("{i:>3}"));
    }
    s.push_str("    R  H  E\n");
    for t in &g.teams {
        s.push_str(&format!("{:w$} ", t.name));
        for i in 0..n {
            match t.runs.get(i) {
                Some(v) => s.push_str(&format!("{v:>3}")),
                None => s.push_str("  -"),
            }
        }
        s.push_str(&format!(" {:>4}{:>3}{:>3}\n", t.total(), t.hits, t.errors));
    }
    for t in &g.teams {
        s.push_str(&format!("\n{} batting (AB R H RBI BB K)\n", t.name));
        for (i, l) in t.lineup.iter().enumerate() {
            s.push_str(&format!(
                "{:>2}. {}: {} {} {} {} {} {}",
                i + 1,
                l.names.join(", then "),
                l.ab,
                l.r,
                l.h,
                l.rbi,
                l.bb,
                l.k
            ));
            if !l.cells.is_empty() {
                s.push_str(&format!("  [{}]", cells_text(l)));
            }
            s.push('\n');
        }
        s.push_str(&format!("Left on base: {}\n", t.lob));
    }
    s.push_str("\nPLAY BY PLAY\n");
    for half in g.log.iter().filter(|h| !h.plays.is_empty()) {
        let which = if half.side == Side::Away {
            "Top"
        } else {
            "Bottom"
        };
        s.push_str(&format!("\n{which} {}\n", half.inning));
        for p in &half.plays {
            s.push_str(&format!("- {p}\n"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::parse;

    #[test]
    fn names_are_escaped_and_tables_present() {
        let mut g = Game::new();
        g.apply(parse("away <Cubs> & Co").unwrap()).unwrap();
        g.apply(parse("1b").unwrap()).unwrap();
        let h = html(&g);
        assert!(h.contains("&lt;Cubs&gt; &amp; Co"));
        assert!(!h.contains("<Cubs>"));
        assert!(h.contains("<caption>Runs by inning</caption>"));
        assert!(h.contains("<h4>Top 1</h4>"));
        let t = text(&g);
        assert!(t.contains("<Cubs> & Co batting"));
        assert!(t.contains("[1: 1B]"));
    }
}
