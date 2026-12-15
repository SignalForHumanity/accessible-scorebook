---
slug: accessible-scorebook
title: Screen-reader-first baseball and softball scorebook web page where you type standard notation and hear the game back
verdict: build
---

## Problem

Keeping score is how many baseball fans follow a game, especially on the
radio. Blind fans cannot use a paper scorecard, and the scoring apps are built
around tapping a drawn diamond, field and runner icons. A blind fan on r/Blind
(https://www.reddit.com/r/Blind/comments/15ot9lg/) wrote that in the ten years
since losing his sight he has not found any accessible way to score a game at
the ballpark or on the radio: he tried an Excel spreadsheet and "many of the
different scoring apps that are on the iPhone" and none worked. The only
suggestion was a slate and stylus with embossed graph paper and tactile
stickers. A low-vision commenter who worked at a stadium also never managed it.
A disabled, extremely near-sighted fan on r/mlb
(https://www.reddit.com/r/mlb/comments/1kvv04s/) keeps scorecards by radio
"to pass the lonely days and nights" and struggles to keep up. Perkins School
for the Blind's guide to MLB with low vision
(https://www.perkins.org/resource/mlb-baseball-visually-impaired/) describes
swiping through box score columns one by one with VoiceOver.

## Who benefits

Blind and low-vision baseball and softball fans who score games from radio or
in person, plus anyone else who prefers typing to tapping (scorers at youth or
beep-ball games who use a screen reader). They find it through posts on
r/Blind, RBlind, AppleVis and the r/BaseballScorecards community, and run it
by opening a link on their phone or computer. There is nothing to install, no
account, and it works offline once loaded.

## Existing solutions

- **iPhone and Android scorekeeping apps** (iScore Baseball, GameChanger,
  PenScore, Baseball Scorebook+): visual, tap-on-a-diamond interfaces. The
  r/Blind poster tried "many" and found none usable.
- **Free browser scorekeepers** (Dugout Edge https://www.dugoutedge.com/scorekeeping-app,
  digitaltallycounter.com scorekeeper, KeepTheScore): button grids and
  diamonds; Dugout Edge's page has only a handful of ARIA attributes, and none
  reads back what happened or answers "who is on base".
- **Based: Live Score Cards** (iPhone, https://apps.apple.com/us/app/based-live-score-cards/id6761632096):
  draws an automatic scorecard from the MLB data feed, with improved
  VoiceOver support. It only covers MLB and WPBL, needs a connection, and the
  user does not score anything; minor-league, college, high-school and
  amateur games are not covered.
- **kellylford/Scores** (https://github.com/kellylford/Scores): an accessible
  app for *viewing* scores, not keeping them.
- **The Automated ScoreBook** (StatCrew): keyword notation entry, but paid
  Windows software for college stat crews.
- **Excel spreadsheet; slate and stylus with tactile stickers**: the
  workarounds named in the thread; the poster found the spreadsheet unworkable.
- GitHub (`baseball scorekeeping`, `accessible baseball scorekeeping`,
  `scorebook baseball keyboard`) and crates.io (`baseball`): visual React,
  Flask and PWA scorebooks, simulators and Retrosheet readers. None accessible-first.

## Why build anything

Every scorekeeper found is built around a visual diamond. A screen-reader user
needs the opposite: type a short, standard notation, which fans already know
(6-3, F8, K), and hear exactly what changed, with questions available at any
moment. None of the tools does this, and the one accessible app (Based) gives
an automatic card for MLB only instead of letting the fan score. The need comes
from a few people, but it is concrete and unmet. A narrow, free tool fits it.

## Smallest useful intervention

One static web page (Rust compiled to WebAssembly) with a labelled text box
and a live region. It accepts standard scorebook notation for batters,
pitches, runner events and runner moves. It applies the usual default runner
advances, and speaks one sentence per entry: the play, runner movements,
runs, outs, bases and the next batter. Questions (score, where, bases, count,
up, inning, line, box), undo, setup (team names, lineups, innings, subs),
end-of-inning and end-of-game rules (walk-off, extra innings, ghost runner),
and a scorecard (line score, batting lines with plays by inning, play by
play) as accessible tables and a downloadable text file. The game is stored
only in the browser.

## Success criterion

- Tests cover every notation and the scoring rules (force advances,
  fielder's choice, double play, sac fly, third-out run rule, walk-off, extra
  innings, steals, pickoffs, wild pitches, RBIs, at-bats). They all pass
  without a network.
- A full nine-inning game can be scored with the keyboard and a screen reader
  alone. Every entry produces one sentence that says where each runner went.
- Any mistake can be undone with one entry, and the game survives closing
  the page.

## Maintenance

Near zero: static files on GitHub Pages, no data feeds, no server, no API
keys. Baseball notation and rules change rarely; a new rule (like the
extra-inning runner) would mean a small code change. Browser and screen-reader
changes to live regions are the most likely thing to need attention.

## Decision

Build. This is a leads cycle. I took the leads one by one:

The strongest unmet one is the blind baseball fan's need (from /leads.md,
r/Blind 15ot9lg). Research confirmed that every scorekeeper is visual and that
the one accessible option covers MLB data only. The demand is thin, two or
three people in public posts, and this tool is honest about that, but the gap
is real, the tool is small, and it costs nothing to keep running. The research
budget ran out during the build. I decided not to search further.

## Also considered

- mapmate-records-export (read retired MapMate Access 97 databases for UK county recorders): MapMate still runs on current Windows (mapmate.info), the free MDB Viewer Plus, LibreOffice and mdbtools read the files, and I found no recorder stranded without a way out.
- google-fit-export (save Google Fit history before the 2026 shutdown): Wearable Converter, healthmd.app, TrackerSync and Takeout's own CSVs already cover it.
- sunshine-list-compare (compare Ontario public salaries across years): ontariosunshinelist.com, sunshinelister.ca and several other free sites already search and compare 1996–2025.
- agenda-posting-deadline (open-meeting posting deadline calculator for clerks): state guides and law-firm explainers cover the counting, the rules vary by state and are close to legal advice, and the only source is one Reddit question.
- gel-image-labeler (label SDS-PAGE gel images for lab researchers): Lab Potato, LabCanvas, Lab Laps, Tembrica and GelAnnotator already do it free.
- kmz-desktop-viewer (KMZ viewer after Google Earth Pro downloads end in 2027): ArcGIS Earth, QGIS and Google Earth web already open KMZ files.
