# Accessible Scorebook

**Use it:** https://signalforhumanity.github.io/accessible-scorebook/

A baseball and softball scorebook built for people who use a screen reader or
cannot see a paper scorecard. You type standard scorebook notation (`6-3`,
`f8`, `1b`, `k`, `bb`, `sb2` …) into a single text box and hear the result back
as one plain sentence:

> Bo doubles. Ann scores. Cubs 1, Mets 0. Top 3, 1 out, runner on second. Now batting: Cy.

You can ask questions at any time (`score`, `where`, `bases`, `count`, `up`,
`inning`, `line`, `box`), undo mistakes, and save the full scorecard (line
score, each batter's line and plays by inning, play by play) as a text file.

## Who it is for

Blind and low-vision fans who keep score while listening to a game on the radio
or at the ballpark. A blind fan wrote on r/Blind that in ten years since losing
his sight he had not found any way to score a game: Excel and "many of the
different scoring apps that are on the iPhone" did not work
([source](https://www.reddit.com/r/Blind/comments/15ot9lg/)). Scoring apps are
built around tapping a drawn diamond and field; this page is built around
typing and listening. See [PROBLEM.md](PROBLEM.md) for the full reasoning.

## How to use

Open the page on a phone or computer and type into the box. The page has
headings, a labelled text box, a live region for spoken results, and tables
with captions for the scorecard. Once the page has loaded it needs no
connection while it stays open (there is no offline install). It is built for
VoiceOver, TalkBack, NVDA and JAWS, but has not been tested with every
screen reader and browser. The full notation list is on the page under
"How to type plays"; in short:

| You type | Meaning |
|---|---|
| `1b`, `2b`, `3b`, `hr` | hits |
| `bb`, `ibb`, `hbp` | walk, intentional walk, hit by pitch |
| `k`, `kc` | strikeout swinging, looking |
| `6-3`, `u3` | ground out (fielder numbers), unassisted |
| `f8`, `l6`, `p4` | fly, line, pop out |
| `sf9`, `sh` | sacrifice fly, bunt |
| `dp`, `6-4-3 dp`, `fc6`, `e6` | double play, fielder's choice, error |
| `1b. 2-h 1-3` | play, then runner moves after a period (`x` = out, `b` = batter, `1x1` = doubled off first) |
| `sb2`, `cs3`, `po1`, `wp`, `pb`, `bk`, `r 1-2`, `ghost` | runner events |
| `b`, `s`, `c`, `f`, `p bsf` | pitches (optional): ball, swinging strike, called strike, foul |
| `away Cubs`, `home Mets`, `lineup away A, B, C`, `innings 7`, `sub home 4 Name` | setup |
| `undo` | remove the last entry |

Runners move the usual way unless you say otherwise (single: everyone up one;
double: up two; walk: forced runners only; fielder's choice: lead forced runner
out; double play: runner from first out), and the spoken sentence says where
each runner went, so you can correct it with `undo`.

## Privacy

There is no server. The page is static files; the game is stored only in your
browser's local storage, as the list of lines you typed. Nothing is uploaded.

## Building

All game logic is plain Rust in `src/` with native tests (`cargo test`). The
page in `web/` calls it through WebAssembly (`wasm-bindgen`). `/forge/web-build.sh`
(or `wasm-bindgen --target web` on the release `wasm32-unknown-unknown` build)
puts the page into `docs/` for GitHub Pages.

## Limitations

- On a walk-off hit other than a home run, only the winning run counts (the
  sentence still names every runner who crossed the plate).
- Scoring rules are simplified: RBIs are not credited on errors or double
  plays, a run never counts when the third out is the batter or a force out,
  and time plays on tag-ups must be entered by hand.
- No pitcher statistics, no defensive substitutions or positions, and one
  game at a time.
- Earned runs, official scoring judgements and data feeds (MLB) are out of
  scope: you score what you hear.

## License

MIT OR Apache-2.0. Source: https://github.com/SignalForHumanity/accessible-scorebook
