use accessible_scorebook::game::{Game, Outcome};
use accessible_scorebook::notation::parse;
use accessible_scorebook::{evaluate, Kind};

fn run(lines: &[&str]) -> (Game, String) {
    let mut g = Game::new();
    let mut last = String::new();
    for l in lines {
        match g.apply(parse(l).unwrap_or_else(|e| panic!("{l}: {e}"))) {
            Ok(Outcome::Changed(s)) | Ok(Outcome::Answer(s)) => last = s,
            Err(e) => panic!("{l}: {e}"),
        }
    }
    (g, last)
}

fn err(lines: &[&str], bad: &str) -> String {
    let (mut g, _) = run(lines);
    match g.apply(parse(bad).unwrap()) {
        Err(e) => e,
        Ok(_) => panic!("{bad} should fail"),
    }
}

#[test]
fn three_outs_switch_sides() {
    let (g, said) = run(&["away Cubs", "home Mets", "6-3", "f8", "k"]);
    assert_eq!(g.batting.index(), 1);
    assert_eq!(g.inning, 1);
    assert_eq!(g.outs, 0);
    assert!(said.contains("Three outs. End of top 1. Cubs 0, Mets 0."));
    assert!(said.contains("Bottom 1, Mets batting. Leading off: Batter 1."));
    assert_eq!(g.teams[0].runs, vec![0]);
    assert_eq!(g.teams[0].next, 3);
}

#[test]
fn single_then_double_scores_runner_from_first_with_rbi() {
    let (g, said) = run(&["lineup away Ann, Bo, Cy", "1b", "2b"]);
    // Default on a double: everyone moves two bases, so Ann goes first to third.
    assert!(said.starts_with("Bo doubles. Ann to third."), "{said}");
    assert_eq!(g.bases, [None, Some(1), Some(0)]);
    let (g, said) = run(&["lineup away Ann, Bo, Cy", "1b", "2b. 1-h"]);
    assert!(
        said.starts_with("Bo doubles. Ann scores. Away 1, Home 0."),
        "{said}"
    );
    assert_eq!(g.teams[0].lineup[1].rbi, 1);
    assert_eq!(g.teams[0].lineup[0].r, 1);
    assert_eq!(g.teams[0].hits, 2);
    assert_eq!(g.teams[0].runs, vec![1]);
}

#[test]
fn walk_forces_only_forced_runners() {
    let (g, _) = run(&["2b", "bb"]);
    // Runner on second is not forced by a walk with first empty.
    assert_eq!(g.bases, [Some(1), Some(0), None]);
    let (g, said) = run(&["bb", "bb", "bb", "bb"]);
    assert!(said.contains("Batter 1 scores."), "{said}");
    assert_eq!(g.teams[0].total(), 1);
    assert_eq!(g.teams[0].lineup[3].rbi, 1);
    assert_eq!(g.teams[0].lineup[3].ab, 0);
    assert_eq!(g.teams[0].lineup[3].bb, 1);
}

#[test]
fn pitches_count_and_auto_results() {
    let (g, said) = run(&["b", "s", "f", "f"]);
    assert_eq!((g.balls, g.strikes), (1, 2));
    assert_eq!(said, "Foul. Count 1 and 2.");
    let (g, said) = run(&["p bbsf", "s"]);
    assert!(said.starts_with("Strike. Batter 1 strikes out."), "{said}");
    assert_eq!(g.outs, 1);
    assert_eq!(g.teams[0].lineup[0].k, 1);
    assert_eq!((g.balls, g.strikes), (0, 0));
    let (g, _) = run(&["p bbb", "b"]);
    assert_eq!(g.bases[0], Some(0));
    assert!(err(&["p bbb"], "p bb").contains("more pitches"));
}

#[test]
fn home_run_clears_bases() {
    let (g, said) = run(&["1b", "1b", "1b", "hr"]);
    assert_eq!(g.teams[0].total(), 4);
    assert_eq!(g.teams[0].lineup[3].rbi, 4);
    assert_eq!(g.bases, [None, None, None]);
    assert!(
        said.contains("Batter 4 homers. Batter 1 scores. Batter 2 scores. Batter 3 scores."),
        "{said}"
    );
}

#[test]
fn sac_fly_and_bunt() {
    let (g, _) = run(&["3b", "sf8"]);
    assert_eq!(g.teams[0].total(), 1);
    let l = &g.teams[0].lineup[1];
    assert_eq!((l.pa, l.ab, l.rbi), (1, 0, 1));
    let (g, _) = run(&["1b", "sh 1-3"]);
    assert_eq!(g.bases, [None, Some(0), None]);
    assert_eq!(g.outs, 1);
    assert!(err(&["3b", "k", "k"], "sf8").contains("fewer than two outs"));
}

#[test]
fn double_play_and_fielders_choice() {
    let (g, said) = run(&["1b", "6-4-3 dp"]);
    assert_eq!(g.outs, 2);
    assert_eq!(g.bases, [None, None, None]);
    assert!(said.contains("Batter 1 is out."), "{said}");
    let (g, _) = run(&["1b", "1b", "fc6"]);
    // Lead forced runner (from second) out at third; others advance.
    assert_eq!(g.outs, 1);
    assert_eq!(g.bases, [Some(2), Some(1), None]);
    assert!(err(&[], "fc6").contains("add the runner moves"));
    assert!(err(&[], "dp").contains("add the runner out"));
}

#[test]
fn no_run_when_third_out_is_a_force() {
    let (g, said) = run(&["k", "k", "1b", "1b", "1b", "fc6. 1x2"]);
    // With bases loaded and two outs, a force at second ends the inning:
    // the runner from third does not score.
    assert_eq!(g.teams[0].total(), 0, "{said}");
    assert!(said.contains("does not count"), "{said}");
    assert_eq!(g.teams[0].lob, 2);
}

#[test]
fn runner_collision_is_reported() {
    let e = err(&["2b"], "bb. b-2");
    assert!(e.contains("Two runners would be on second"), "{e}");
    let e = err(&[], "1b. 2-h");
    assert!(e.contains("no runner on second"), "{e}");
}

#[test]
fn steals_pickoffs_and_wild_pitches() {
    let (g, said) = run(&["lineup away Ann, Bo", "1b", "sb2"]);
    assert!(said.starts_with("Ann steals second."), "{said}");
    assert_eq!(g.bases, [None, Some(0), None]);
    let (g, said) = run(&["3b", "wp"]);
    assert!(
        said.starts_with("Wild pitch. Batter 1 scores. Away 1, Home 0."),
        "{said}"
    );
    assert_eq!(g.teams[0].lineup[0].r, 1);
    assert_eq!(g.teams[0].lineup[0].rbi, 0);
    let (g, _) = run(&["1b", "cs2"]);
    assert_eq!(g.outs, 1);
    assert_eq!(g.bases, [None, None, None]);
    let (g, _) = run(&["1b", "po1"]);
    assert_eq!(g.outs, 1);
    assert!(err(&[], "sb2").contains("no runner on first"));
    assert!(err(&[], "wp").contains("Nobody is on base"));
}

#[test]
fn caught_stealing_for_third_out_keeps_batter_up_next_inning() {
    let (g, _) = run(&["k", "k", "1b", "cs2"]);
    assert_eq!(g.batting.index(), 1);
    // The away team's next batter is the 4th, who was at the plate.
    assert_eq!(g.teams[0].next, 3);
}

#[test]
fn errors_count_against_the_fielding_team() {
    let (g, _) = run(&["e6"]);
    assert_eq!(g.teams[1].errors, 1);
    assert_eq!(g.teams[0].hits, 0);
    assert_eq!(g.teams[0].lineup[0].ab, 1);
    assert_eq!(g.bases[0], Some(0));
}

fn half(outs: &mut Vec<&'static str>) {
    outs.extend(["k", "k", "k"]);
}

#[test]
fn game_ends_after_top_of_last_when_home_leads() {
    let mut lines = vec![
        "innings 2",
        "k",
        "k",
        "k",
        "hr",
        "k",
        "k",
        "k",
        "k",
        "k",
        "k",
    ];
    let (g, said) = run(&lines);
    assert!(said.contains("Game over. Home win, 1 to 0."), "{said}");
    assert!(g.over);
    lines.push("k");
    assert!(err(&lines[..lines.len() - 1], "k").contains("The game is over"));
    // Questions still work.
    let (_, s) = run(&[&lines[..lines.len() - 1], &["score"]].concat());
    assert_eq!(s, "Final. Home win, 1 to 0.");
}

#[test]
fn walk_off_ends_game_immediately() {
    let mut lines = vec!["innings 1"];
    half(&mut lines);
    lines.extend(["k", "hr"]);
    let (g, said) = run(&lines);
    assert!(g.over);
    assert!(said.contains("Game over. Home win, 1 to 0."), "{said}");
    assert_eq!(g.outs, 1);
}

#[test]
fn tie_goes_to_extra_innings_with_ghost_runner() {
    let mut lines = vec!["innings 1"];
    half(&mut lines);
    half(&mut lines);
    let (g, said) = run(&lines);
    assert!(!g.over);
    assert_eq!(g.inning, 2);
    assert!(said.contains("Top 2"), "{said}");
    lines.push("ghost");
    let (g, said) = run(&lines);
    // The batter before this inning's leadoff man (3rd) goes to second.
    assert_eq!(said.split('.').next().unwrap(), "Batter 3 placed on second");
    assert_eq!(g.bases[1], Some(2));
}

#[test]
fn questions_do_not_change_anything() {
    let (g, s) = run(&["lineup away Ann, Bo, Cy", "1b", "b", "up"]);
    assert_eq!(s, "Batting: Bo. On deck: Cy. In the hole: Ann.");
    let (_, s) = run(&["lineup away Ann, Bo, Cy", "1b", "b", "count"]);
    assert_eq!(s, "Count 1 and 0.");
    let (_, s) = run(&["1b", "where"]);
    assert_eq!(s, "Top 1, no outs, runner on first. Away 0, Home 0.");
    let (_, s) = run(&["lineup away Ann, Bo", "1b", "6-3", "box away"]);
    assert!(
        s.starts_with("Away. Ann: 1 for 1. 1B. Bo: 0 for 1. 6-3."),
        "{s}"
    );
    let (_, s) = run(&["1b", "line"]);
    assert!(s.starts_with("Away: 0 runs, 1 hits"), "{s}");
    assert_eq!(g.balls, 1);
}

#[test]
fn lineup_locked_after_batting_and_subs_keep_history() {
    let e = err(&["1b"], "lineup away A, B");
    assert!(e.contains("already batted"));
    let (g, s) = run(&["lineup home A, B", "sub home 2 Zed"]);
    assert_eq!(s, "Zed replaces B, batting 2nd.");
    assert_eq!(g.teams[1].lineup[1].names, vec!["B", "Zed"]);
    assert!(err(&["lineup home A, B"], "sub home 3 Q").contains("only 2 spots"));
}

#[test]
fn explicit_batter_moves_are_spoken() {
    let (g, s) = run(&["1b. b-2"]);
    assert!(
        s.starts_with("Batter 1 singles. Batter 1 to second."),
        "{s}"
    );
    assert_eq!(g.bases[1], Some(0));
    let (g, s) = run(&["1b. bx2"]);
    assert!(s.starts_with("Batter 1 singles. Batter 1 is out."), "{s}");
    assert_eq!(g.outs, 1);
    assert_eq!(g.teams[0].lineup[0].h, 1);
}

#[test]
fn evaluate_replays_history_like_direct_play() {
    let e = evaluate("1b\n1b\n6-4-3 dp", "where");
    assert_eq!(e.kind, Kind::Query);
    assert_eq!(e.say, "Top 1, 2 outs, runner on second. Away 0, Home 0.");
}

#[test]
fn named_out_replaces_default_force_out() {
    let (g, _) = run(&["1b", "1b", "fc6. 1x2"]);
    // Runner from first forced at second; runner from second takes third.
    assert_eq!(g.outs, 1);
    assert_eq!(g.bases, [Some(2), None, Some(0)]);
    let (g, _) = run(&["1b", "1b", "dp. 2x3"]);
    assert_eq!(g.outs, 2);
    assert_eq!(g.bases, [Some(1), None, None]);
}

#[test]
fn home_run_typed_as_two_words_is_a_home_run() {
    let (g, said) = run(&["home run"]);
    assert_eq!(g.teams[1].name, "Home", "{said}");
    assert_eq!(g.teams[0].total(), 1, "{said}");
    // Naming a team still works.
    let (g, _) = run(&["home Mets"]);
    assert_eq!(g.teams[1].name, "Mets");
}

#[test]
fn walk_off_hit_counts_only_the_winning_run() {
    // Tied 0-0 in the bottom of the last inning, bases loaded, a double
    // that would clear the bases: the game ends when the winning run scores.
    let mut lines = vec!["innings 1"];
    half(&mut lines);
    lines.extend(["1b", "1b", "1b", "2b"]);
    let (g, said) = run(&lines);
    assert!(g.over, "{said}");
    assert_eq!(g.teams[1].total(), 1, "{said}");
    assert!(said.contains("Home win, 1 to 0"), "{said}");
    assert_eq!(g.teams[1].lineup[3].rbi, 1);
    let runs: u32 = g.teams[1].lineup.iter().map(|l| l.r).sum();
    assert_eq!(runs, 1);
    // A home run still counts every run.
    let mut lines = vec!["innings 1"];
    half(&mut lines);
    lines.extend(["1b", "1b", "1b", "hr"]);
    let (g, _) = run(&lines);
    assert_eq!(g.teams[1].total(), 4);
}

#[test]
fn walk_off_counts_runners_left_on_base() {
    let mut lines = vec!["innings 1"];
    half(&mut lines);
    lines.extend(["1b", "1b", "1b", "bb"]);
    let (g, said) = run(&lines);
    assert!(g.over, "{said}");
    assert_eq!(g.teams[1].lob, 3);
}

#[test]
fn runner_doubled_off_the_base_he_was_on() {
    // Line drive, runner on first doubled off first.
    let (g, said) = run(&["1b", "l4. 1x1"]);
    assert_eq!(g.outs, 2, "{said}");
    assert_eq!(g.bases, [None, None, None]);
    let (g, _) = run(&["1b", "f8. 1x1"]);
    assert_eq!(g.outs, 2);
    // Staying on the same base without an out is still not a move.
    assert!(parse("1b. 1-1").is_err());
}

#[test]
fn called_third_strike_by_pitch_is_a_strikeout_looking() {
    let (g, said) = run(&["s", "s", "c"]);
    assert!(said.contains("strikes out looking"), "{said}");
    assert_eq!(g.teams[0].lineup[0].cells[0].1, "Kc");
    let (g, said) = run(&["s", "s", "s"]);
    assert!(!said.contains("looking"), "{said}");
    assert_eq!(g.teams[0].lineup[0].cells[0].1, "K");
}
