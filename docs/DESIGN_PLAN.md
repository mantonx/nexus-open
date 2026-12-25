# Nexus Open design plan

Status: opened 2026-11-22, after Matt said the UI "sucks" and asked for a
brutal assessment and a plan for a beautiful, well-thought-out, useful app.
Written for an agent to execute phase by phase, like `REDESIGN_PLAN.md`.
Stop and ask Matt at every **GATE**.

## Why this plan exists

An Impeccable critique on 2026-11-22 (two isolated reviewers; snapshots in
`.impeccable/critique/`) scored:

- **The strip: 15/36 (Poor).** Only the value digits (3 mm tall) can be read
  from a seat 60 cm away; labels, titles, rates and both takeovers are
  1.4–1.6 mm. Every widget is one template stamped at any width, so the
  full-width Clock page uses 6% of the strip. Graphs autoscale and run
  through the digits. Critical red is the dimmest number shown. Sliders look
  like progress bars and jump on touch. No icons, artwork, theme or identity.
- **The settings window: 20/40 (bottom of Acceptable).** Stock Slint theme;
  one grey button plays tab, toggle, action and delete; the Signals list
  takes 27% of the window; layouts are buried under the font picker; the
  form you work in is cut off; the first "Add widget" errors and always
  inserts a Clock; failure states give shell commands and, on 2026-11-22,
  the wrong cause.

Both reviewers: the engineering is careful, and neither surface has been
designed. The 9/10 bar in `REDESIGN_PLAN.md` let this through because it
measures consistency ("one type scale", "crisp text"), not legibility at
arm's length or whether anything looks good.

## Decisions (Matt, 2026-11-22)

- The strip is redesigned first; the window second.
- The strip's direction is chosen by looking: three directions are mocked up
  as real 640×48 frames.
- The window gets a new concept, not a restyle.
- The redesign comes before the first release. Packaging (Phase 5 "ship")
  waits. The daily-driver trial to 2026-11-28 continues on the current build
  and still decides whether takeovers stay.

## What is kept, and what is replaced

Kept: the daemon, the control protocol, the store and its undo, the gesture
physics, sources and signals, takeover timing rules, the sandboxed service,
the doctor, and the idea that the preview is the live strip and the editing
canvas. None of the redesign throws engineering away.

Replaced: how widgets are drawn (`nexus-core` `theme.rs`, `widget.rs`), the
default layout, and the structure and look of `nexus-ui/ui/app.slint`.

## The design bar (added to the 9/10 bar)

Each is pass or fail with evidence.

- `[U3]` Every widget has one primary element readable at Matt's seat,
  proven with the legibility card on the real strip, not by calculation.
- `[U3]` No text on the strip is smaller than the smallest size Matt could
  read on that card.
- `[U3]` A widget given more width shows more or shows it bigger; no widget
  is a narrow one with black beside it.
- `[U3]` Warning and critical states are noticeable without looking at the
  strip directly: they change filled area or brightness, not only hue.
- `[U3]` A graph never crosses its number, and its scale means the same
  thing from one minute to the next.
- `[U3]` You can tell what a touch will do before touching: sliders, taps
  and inert zones look different, and a brush cannot set volume.
- `[U3]` "No data", "not set up" and "source lost" look different.
- `[U3]` Strip critique of 28/36 or better, by an isolated reviewer.
- `[U5]` Someone who never opens a terminal can go from first open to a
  strip they chose, and can recover from "strip busy" and "daemon stopped"
  with buttons in the window.
- `[U5]` Adding a widget never errors on a full page and never needs a
  pixel number.
- `[U5]` Signal identifiers (`cpu.load`) are never the primary name of
  anything.
- `[U5]` Window critique of 30/40 or better, by an isolated reviewer.
- `[U5]` The Phase 4 exit test: Matt rebuilds his layout from empty using
  only the window, on native Wayland.

## Phases

### U0 — Ground truth

Design for the real panel and the real seat, not for a screenshot.

1. The strip must be free: the old Go app (`/usr/bin/nexus-open --tray`)
   took it on 2026-11-22. Matt quits it. Separately, fix the doctor so a
   strip claimed through libusb is reported as "held by <program>", not
   "not plugged in".
2. **Legibility card.** A `nexusd preview` mode that shows test frames on
   the strip: a ladder of numeral and text sizes (10 to 40 px, regular to
   bold), a contrast ladder of greys on the background, the warn and
   critical colours as text and as fills, and 1, 2 and 3 px lines. Matt
   reads it from where he sits and reports the smallest size he reads at a
   glance, the dimmest grey he sees, and whether the bottom two rows are
   hidden by the bezel or the angle. Record the answers here; U2's type
   scale is built from them.
3. **PRODUCT.md** through `impeccable init`: who the strip is for, where it
   sits, what it is for while gaming, working and idle, and what must stay
   true. **GATE:** Matt answers the interview.

### U1 — Three strip directions, as real frames

Render each direction through the real renderer (a throwaway branch or an
example binary; no layout or store changes yet), with the same six scenes:
idle desk, music playing, a game running hot, a critical temperature, a
volume change, and first run with nothing set up.

- **Instrument.** State is carried by large fills, bars and colour that
  can be read without reading; numerals second.
- **Fewer, bigger, by context.** One or two things at full height
  (numerals about 7.5 mm), and the strip chooses what to show: temperatures
  when a game runs, a media hero with artwork when music plays, a big clock
  when idle. This generalises today's takeovers into scenes.
- **Better cards.** Pages of widgets stay, with a readable type scale,
  icons, compact/medium/hero sizes and honest graphs. Least change to how
  layouts work.

Show them on the strip itself (the preview mode cycles them) and as one
contact sheet printed at true size, 127 mm wide. **GATE:** Matt picks one,
or names the parts to combine. Record what the choice means for the layout
format: "by context" needs scene rules; the other two do not.

### U2 — The strip's design system

Write `DESIGN.md` (through `impeccable`'s new-work flow) for the chosen
direction:

- Type scale from U0's measurements; one display numeral face with real
  weight; where labels become icons.
- Size classes per widget and what each shows.
- Colour: background, neutrals, one accent, severity. Where the accent
  comes from (a setting, album art, time of day) is decided here.
- Icons: one set, drawn or licensed for MIT distribution.
- Graph rules: fixed ranges with a threshold mark, a band of their own,
  severity colouring, inset from the zone edge.
- States: nothing playing, not set up, no data, source lost, stale.
- Touch: slider thumb at rest and relative drag, a visible pressed state,
  a cue at the hold threshold, page ticks, minimum target width.
- Motion: takeover entry and exit, page change, value change.
- Idle and night: dimming, and what the strip shows when nothing matters.

**GATE:** Matt signs off `DESIGN.md` from rendered examples of every
widget in every size and state.

### U3 — Build the strip

Implement in `nexus-core`; migrate stored layouts (the config has a schema
version); redo the default layout so no page only stretches another; add
image tests for every widget, size and state. Deploy to Matt's strip as it
lands (`scripts/nexusd-dev-install.sh`).

Exit test: every `[U3]` bar item passes, and Matt has used it for three
days without wanting the old one back.

### U4 — The window's concept

`impeccable shape`, then two or three structural comps as real Slint
screens (not prose), using the new strip rendering. Ideas to test, from
the critique:

- A storyboard: every page and takeover as a live strip, stacked,
  reorderable, edited where you click.
- A gallery of rendered widget thumbnails to add from, including presets
  ("CPU temperature", "Volume"), which makes room by itself.
- Settings for the selected widget attached to it, not in a pane that gets
  the leftovers.
- A signal picker on the field, with human names and live values; the raw
  list becomes a drawer for tinkerers.
- Layouts in the header; app preferences out of the editor.
- A one-line status that opens to in-app fixes ("Start the service",
  "Retry", "Open the log"), with the true cause.
- A first run that offers good-looking starter layouts.
- The product's own name and mark; the About dialog with the Slint badge
  in proportion.

**GATE:** Matt picks the concept.

### U5 — Build the window

An authored Slint style (tokens, surfaces, three button tiers, real tabs
and segmented controls) in place of the stock theme. Keep what the audit
on 2026-11-15 established: keyboard reach, screen-reader labels, light and
dark, 1024×640. Exit test: every `[U5]` bar item passes.

### U6 — Back to shipping

Resume `REDESIGN_PLAN.md` Phase 5: packaging, the install guide, the
README clip (now of the new strip), release verification.

## Standing rules

- Judge rendered results at the size they ship: frames on the strip, the
  window at 1024×640 and at its default size. A description is not a
  design.
- Before calling any phase's design done, run an isolated Impeccable
  critique and record the score here, unsoftened.
- An approved mock is evidence, not protection: if the build shows the
  mock was wrong, say so and bring Matt the replacement as a decision.
- Never test on Matt's live layout; use a throwaway daemon with its own
  store and no device access, as the 2026-11-22 captures did.

## Decision log

- 2026-11-22 — Plan opened. Critique: strip 15/36, window 20/40. Matt:
  strip first, three directions mocked up, new window concept, redesign
  before release. Not judged in the critique: the physical panel
  (brightness, angle, colour), the light theme, drag feel, HiDPI.
- 2026-11-22 — U0 tools built, by delegated agents, reviewed and merged.
  The doctor, `status` and the window's banner now tell apart: not plugged
  in; in use by a named program; left without its driver (what the old Go
  app does when it quits: it detaches usbhid and never reattaches, so a
  replug is needed). Seen live on Matt's machine. `nexusd preview --card`
  shows a ten-frame legibility card and `--frames DIR` shows any folder of
  640×48 PNGs; both need `nexusd.service` stopped first, since opening the
  strip does not lock it. Neither has been run on the panel yet.
- 2026-11-22 — U1 rendered: three directions, the same six scenes each,
  as frames from the real drawing stack. The scene frames are in
  `docs/design/u1/` (named so each scene shows A instrument, B by context,
  C better cards); the code is on local branches `design/u1-instrument`,
  `design/u1-context` and `design/u1-cards`, not merged until one is
  chosen. Provisional sizes (30 px numerals, nothing under 14 px), since
  the card has not been read yet. Weak points as their authors and the
  review found them. A: densest (32 px numerals), media cramped, bars say
  little at idle. B: largest figures (52 px) but depends on knowing a game
  is running, which the daemon cannot tell; the edge key's readouts are
  small. C: least change to layouts, most conventional; long titles cut
  off; the current page's marker is hard to see. All three needed Plex's
  width axis and tabular figures, which `TextEngine` does not set yet.
  **GATE open:** Matt picks.
- 2026-11-22 — **U1 GATE passed.** Matt chose, agreeing with the review:
  C "better cards" as the structure (pages the user arranges; existing
  layouts keep working), with three things from B (the full-strip critical
  alarm, the media scene as the now-playing takeover with transport keys
  and the full title, and B's scale for hero-size widgets) and A's
  fixed-scale bar with its limits marked for system widgets. B as a whole
  was not chosen because it depends on knowing a game is running, which
  the daemon cannot tell, and it hides the machine at idle; A as a whole
  was the densest and says little at idle.
- 2026-11-22 — **U0 step 3 done: `PRODUCT.md`.** Matt's answers: the strip
  is a glance display and a control surface equally; the character is warm
  and friendly (the mockups' cool, technical look was the agents' choice
  and is not kept); the accent colour is the user's choice with a good
  default; the first release is for anyone with the strip, no terminal.
  Still open in U0: the legibility card has not been read (the strip needs
  a replug first), so U2's sizes stay provisional.
- 2026-11-22 — Matt set the goal "finish the redesign" and the work
  continues without stopping at each gate. Decisions the plan marked as
  his are taken provisionally by the agent, recorded here, and remain his
  to overturn. The legibility card is still unread, so every type size
  stays a named constant that can be re-tuned in minutes.
- 2026-11-22 — Behaviour rules fixed for U3 (provisional, see above), so
  the engine work can start before the look is final. Sliders are
  relative: a touch landing changes nothing, a drag moves the value by
  the distance travelled. A long press fires at the threshold while still
  held, and shows its progress. A reading that rises past its critical
  threshold raises a full-strip alarm until OK is tapped, it is swiped
  away, or the reading has been back under for 10 s; it re-arms after 30 s
  under. A takeover may cover part of the strip (`align`, `width`). New:
  a `key` widget (icon, label, tap and hold actions), a second reading on
  a value widget, an `accent` setting, and page state for the markers.
- 2026-11-22 — Groundwork merged. Text can be set condensed and with
  tabular figures (90 frames byte-identical before and after). The strip's
  new behaviour is in the engine with tests: relative sliders with a 4 px
  dead zone, hold at the threshold, the critical alarm, partial takeovers,
  the `key` widget, a second reading, `accent`, page state. The store's
  schema moves to 2; an old database loads identically and keeps its undo.
  Not deployed to Matt's machine until the new drawing is in.
- 2026-11-22 — **U2 signed off provisionally by the agent** (Matt's to
  overturn). `DESIGN.md`: "lamplight on walnut": brown-black ground,
  cream type, Rubik 600 numerals, rounded cards, Phosphor icons, a lilac
  default accent; any accent keeps only its hue (fixed lightness and capped
  chroma per role). Warning fills the card amber, critical fills it red,
  the alarm fills the strip. Reference frames: `docs/design/u2/`; all 74
  come from `cargo run -p nexus-core --example design_system -- DIR`. An
  isolated reviewer scored the frames 25/36 before the last fixes (U1 was
  15/36); the 28 target is measured again on the built strip. Known weak
  points: an accent near amber sits close to a warning bar; compact cards
  need about 120 px for three digits; a medium media card fades a long
  title; Rubik has no hinting; nothing is measured on the panel.
  `DESIGN.md` names keys the engine does not have yet (`night`,
  `idle_dim`, `second_label`, `scale`, accent preset names, `icon` on any
  widget, a key's `sub`); the renderer build reconciles them.
- 2026-11-22 — **Mistake, caught and fixed:** while testing a capture rig,
  a throwaway daemon opened Matt's real strip for about four minutes and
  drew on it alongside his own daemon. Root cause: the rig relied on
  `DevicePolicy=closed` to keep it off the device, and a user unit's device
  policy is not enforced (the daemon opened hidraw with no `DeviceAllow`
  for it). `nexusd run --no-device` now exists; `scripts/ui-rig/rig.sh`
  uses it and refuses to continue if its daemon reports the strip
  connected. The same fact means `nexusd.service`'s `DevicePolicy` and
  `DeviceAllow` lines do nothing as a user unit: the hardening claim in
  `REDESIGN_PLAN.md` (device access limited to hidraw and NVIDIA) is wrong
  and needs correcting in Phase 5 (corrected 2026-11-22, `feat/packaging`).
- 2026-11-22 — **The window's Appearance** (U5, at Matt's request): Match
  the system (the default), Light or Dark, in Settings (then named
  Preferences) under "This window", applied live. It is kept in the window's own file,
  `$XDG_CONFIG_HOME/nexus-open/window` (`appearance = "system"`), not in the
  layout or the store's settings, because it changes only the window: the
  strip stays dark whatever it says, it must not be exported with a
  layout, and choosing it must not enter the layout's undo history (it does
  not; checked in the capture rig). A config file rather than the state
  folder beside the remembered window size, since it is a choice the user
  makes, not something the window notices. "Match the system" follows a
  desktop switch without a restart: Slint 1.18 watches the
  `org.freedesktop.appearance color-scheme` portal setting, and the window
  leaves Slint's palette on `unknown` so it keeps tracking it. Checked in
  the rig's own session (its own bus, dconf and portal), both directions.

- 2026-11-22 — **Matt: light and dark mode for the window.** The window
  follows the desktop's colour scheme by default, with a "Match the
  system / Light / Dark" choice saved as a window preference (not in the
  strip layout, so it never enters undo). Light mode inverts the walnut
  ladder at the same hue (cream ground, walnut text) and must pass the same
  U5 bar as dark, judged from captures of both. The strip stays dark.
- 2026-11-22 — **Matt: news on the strip.** Provisional shape (Claude,
  his to overturn): headlines from RSS, Atom or JSON feeds the user adds;
  no feed is on by default, so nothing is fetched until the user adds a
  feed (as with weather). One headline at a time, rotating every 12 s,
  cut at a word with an ellipsis, source and age as a second label; no
  scrolling marquee. Tap opens the article; hold shows the next one. News
  never raises a takeover (Product Principle 2). Phase 1, the source
  (`crates/nexus-sources/src/news/`, `docs/design/news.md`), is merged;
  phase 2 (the `[news]` section, the widget, the window's feed settings
  and presets whose terms are checked) waits for U3 and U5. Before tap
  opens a link on Windows, the open-URL action must stop going through
  `cmd /C start`, which would run `&`, `|` and `^` in an untrusted link.
- 2026-11-22 — **U3 polish, after the isolated review of the built strip
  (25/36, target 28).** Five findings fixed on `feat/strip-polish`; each
  decision is **provisional, Matt to overturn**:
  1. *Hero bars were shorter than medium ones.* A hero reading's numeral
     steps down to 40 px (`NUM_HERO_BANDED`) so its bar runs the whole
     card (290 px at 312, against 178 at 200); a second reading is named
     on the numeral's baseline at the right and has no bar of its own at
     hero. Clock, weather and the alarm keep 50 px.
  2. *Accent on information.* The volume change ("+15"), the now-playing
     artist, the progress line and a dragged slider's number are now in
     the text ramp; a partial takeover is rimmed in the accent only when
     it holds a control. Every other accent use was checked and is on a
     hit zone (keys, thumbs, set-up cards, the medium media badge, whose
     whole card is the key).
  3. *Trouble off the page showed only as a 2 px marker.* The alert
     marker is now 16 px longer and 3 px tall, and an edge flag (a 4 × 28
     px pill, amber or red) stands at the strip's end on that page's
     side. A chip naming the reading does not fit: the marker margin is
     four rows, and anywhere lower covers a card.
  4. *Secondary text small.* LABEL, UNIT and BODY are 18 px (the floor);
     provisional until the legibility card is read. DESIGN.md lists the
     few places 18 does not fit and what gives.
  5. *Night dim looked lost.* Dimming spares figures: surfaces keep the
     level, cream text half the loss (night: 35 % and 68 %), so a live
     number stays above a lost one; lost keeps its broken link and time.
  Also: partial takeovers snap to the page's card edges (within 40 %),
  and a medium rate card with down and up in different units shows both
  in two rows.

  **Rescored in isolation: 26/36, still under 28.** The reviewer's top
  findings were an unnamed medium second reading ("6%" of what, with a
  near-empty bar read as ".6%") and a 45 px slider after the snap. Fixed
  in one more round (also provisional): the second reading carries its
  own icon with its bar starting under it; a snap never leaves a partial
  takeover under 320 px (`TAKEOVER_MIN`); a lost reading keeps its icon
  with a broken-link badge; the current page's marker stays cream with
  the alert as a segment after it; a medium name is laid out for two
  digits and hero media times do not move on pause.

  **Rescored once more, by a fresh reviewer: 26/36 again** (Good, bottom
  of the band; recognition rather than recall 2, everything else 3). Its
  top findings, not addressed (the brief allowed one fix round):
  1. *P1, the medium media card does not look tappable*: its only sign
     is a 14 px badge, while every other key has a raised face.
  2. *P1, page markers and edge flags are faint at 60 cm*: 2 px
     markers, and an amber edge flag beside an amber end card reads as
     the card's lip.
  3. *P1, the idle media slot is a dead end*: "Play something" with
     nothing to tap (resume the last player, or open one).
  Also P2: the second reading's icon still goes beside three-digit
  firsts with a two-digit second (DESIGN.md open question 14), and lost
  and no-data states use drifting words and cannot be acted on.
- 2026-11-22 — **U3 polish 2** (`feat/strip-polish-2`), each decision
  **provisional, Matt to overturn**:
  1. *A card's layout never changes with its value* (closes DESIGN.md
     open question 14). A medium value card with a second reading is
     laid out for both at their widest (three digits, from the units
     alone, before any reading), and its sizes step down until the
     second's icon fits: 32 / 20 px in the System page's 204 px zones,
     28 / 20 in a 200 px zone. The bars split at a fixed column.
  2. *The medium media card did not look tappable.* A raised 36 px
     play/pause key, accent-filled, at its right replaces the 14 px
     badge on the artwork; the whole card is still the hit zone.
  3. *The idle media slot was a dead end.* With nothing playing, a media
     widget whose layout says how to open the player (its own `tap`, or
     a Music key that runs or opens something) is a key: "Nothing
     playing" / "Tap to open music". The default Music key shows a page,
     which opens no player, so on the default layout the slot stays quiet
     (DESIGN.md open question 15).
  Not done: faint page markers and edge flags need the real panel (U0).

  **Rescored by a fresh isolated reviewer: 25/36** (recognition and
  error recovery 2, the rest 3). Top findings: System never names CPU or
  GPU (icons alone); "lost" barely registers at medium and compact, and
  a lost card's second reading stays cream; the Home media title is cut
  to "Weird Fis"; and the new medium media key ends 4 px from the card's
  edge, so a red edge flag at 636–639 reads as stuck to it (a regression
  here: the key should keep the full `PAD`).

  Then, without a rescore: the medium media key keeps the full `PAD`; no
  text ends in a letter cut through (a title at rest ends in an ellipsis
  after a whole word, or between letters; it fades only while moving);
  a lost card's second reading is drawn lost too. "System does not name
  CPU and GPU" is DESIGN.md open question 16.
- 2026-11-22 — **U3 closed on renders, provisionally (Claude; Matt to
  overturn).** Four isolated reviews scored the built strip 25, 26, 26
  and 25/36, against a target of 28. The 28 bar is **not met**. The
  scores swing with each fresh reviewer while the strip measurably
  improves (hero bars full width, accent only on controls, off-page
  flags, 18 px secondary text, night distinct from lost, fixed layouts,
  a real media key, ellipses), so more rounds on renders are measuring
  the reviewer, not the strip. Every open finding but the first
  needs the panel or Matt:
  - the System page names CPU and GPU only by icon (open question 16);
  - markers and edge flags may be faint at 60 cm;
  - 18 px secondary text is unmeasured;
  - Rubik is unhinted;
  - the empty media slot opens nothing on the default layout (open
    question 15).

  The last gate for U3 is the deployed build read on the real strip with
  the legibility card, and Matt's verdict on the frames. Whatever he
  finds there is fixed before release.
- 2026-11-22 — **U5 window review fixes, provisional (Claude; Matt to
  overturn).** After two isolated rescores at 28/40 in each mode:
  - Selection is a 2 px neutral outline (the page being edited in the
    window's text-2; the selected widget, on the always-dark strip, in the
    strip's cream). The accent ring, 2 px clear of the control, is
    keyboard focus only, shown when focus arrives by Tab or arrow keys, not
    by a click. The strip's dashed "Set up" outline is unchanged.
  - A button on a warning or problem banner is a neutral key, never the
    accent, whatever the accent is.
  - A failed "Start the service" is its own state: the chip reads "Did not
    start", the banner turns to a problem with the reason in plain words.
  - In Edit, the page being edited shows its own widgets, not the strip's
    live frame, so an alarm or takeover never sits under the selection
    outlines; Try it and the other rows show the live frame.
  - Add takes room only down to where each kind still reads (key 40 px,
    reading, rate and clock 72, slider 80, music 120) and is off, with the
    reason, below that. At 40 px a not-set-up key shows its icon alone
    (nexus-core, new reference frame `narrow-keys`).
  - Dark mode's ground and surfaces moved a step above the strip's ground
    (#1c1815, #251f1b, #2f2823); disabled words have their own token,
    3:1 or better on every surface in both modes.
  - Icons are chosen from a searchable list of the strip's icons (a list,
    not a grid); a bar's scale is two number fields in the shown unit.
- 2026-11-22 — News widget, provisional: the headline wraps onto two
  lines at `LABEL` 18 (variant B) rather than one line at `TITLE` 20 with
  the source under it (variant A). Side by side at 200 to 512 px with
  headlines of 40 to 110 characters, B shows about twice the headline
  and still reads as one calm card; the source is shown only after the
  headline's end on a hero card, when it fits. Costs the accent newspaper
  on most cards (the raised card carries the tap). DESIGN.md, Long
  titles. To be read on the panel.
- 2026-11-22 — **U4/U5 merged** (window: storyboard editor, light and
  dark, Appearance choice, status pill and plain-words recovery). Its last
  isolated reviews scored 29/40 light and 28/40 dark against a target of
  30. A final round (feed settings, fault colours, 1024×640, field edges,
  pickers) is on `feat/window-final`.
- 2026-11-22 — **Installed on Matt's machine** with
  `scripts/nexusd-dev-install.sh`. His store was backed up first
  (`~/.local/state/nexusd/nexusd-before-redesign-20261122-1713.db`), then
  migrated from schema 1 to 4: integrity ok, all 6 pages and 19 widgets
  kept, strip connected. On his own layout the new drawing shows three
  defects, being fixed on `fix/strip-live`:
  - compact temperature cards that don't say which reading they are;
  - a track time cut with an ellipsis;
  - an empty page that draws nothing.
- 2026-11-22 — **Near miss, fixed:** the capture rig's daemon ran on
  Matt's session bus with his PipeWire and Pulse sockets linked in. It
  showed his real track, and a tap or a drag in a test could have paused
  his music or changed his volume. The rig now gives the daemon a private
  bus and no sound server (890a3bb). Checked: the rig sees no media and
  no volume.
- 2026-11-22 — Three defects on Matt's live layout, fixed; each rule
  provisional, Matt to overturn (DESIGN.md, Size classes, Numbers are
  never cut, States, open question 17):
  - A value card always says what it reads. Compact cards are laid out
    for the widest value of their unit ("212°", "100%"), never the value
    now, and keep the icon by stepping numeral and icon down together
    (32/22 to 20/17); narrower, the name above the numeral; narrower
    still, the icon alone. A widget with no label is named for its
    signal ("CPU"). Owner's 106 px temperatures: 26 px numerals, 17 px
    icon. Cost: memory on the default System page drops to 22/17.
  - Numbers and times are never ellipsized. A time drops "/ total", then
    a style, then goes, chosen once per track for its widest elapsed
    time; `fit` cuts before a word with a figure in it; ages, high/low,
    "From 9:30", "Lost at 10:41" shorten in whole forms or go. Cost: a
    107 px compact media card shows no time (it used to run into the
    padding).
  - An empty page says "Empty page / Add widgets in Settings", centred,
    TEXT2, on bare ground: no card, outline or accent.
  - Found, not fixed: a compact rate card in a 106 px zone runs
    "12 kB/s" past its edge.
  Frames: `live-p1-compact-temps`, `live-p5-seek`, `live-p5-seek-hours`,
  `live-p6-empty-page`, `narrow-values`, `specimen-slider-seek`,
  `specimen-slider-seek-hours`, `specimen-media-hours`. Not yet judged
  by an isolated critique.
- 2026-11-22 — The same rule for compact rate and weather cards,
  provisional: laid out for "888 MB/s" and "888°", steps down the type
  scale, then (rate) the arrow and unit stacked over a 20 px number.
  The unit is not shortened: "12 kB" reads as an amount. Fixes the 106
  px rate running "12 kB/s" off its card, and weather running "104°" off
  at every compact width. Cost: default System network 32 to 20 px,
  Home weather 40 to 32. Frames `live-p1-rate`, `overflow-sweep-*`.
- 2026-11-22 — **Open, for the panel check:** on Matt's page 1 the
  106 px network card now stacks "↓ kB/s" above a 20 px number, so the
  unit outweighs the reading. Cause: `rate_plan` lays the card out for
  "888 MB/s", which fits on one line at no compact size at that width.
  The choices are: let the unit go under a larger number at under 18 px;
  widen the card (his layout has six 106 px cards); or accept the stack.
  Decide by looking at the strip.
- 2026-11-22 — **The window's last round (U5), provisional (Claude; Matt to
  overturn).** After the round-3 rescores (light 29/40, dark 28/40):
  - "Preferences…" is now **Settings**, a sheet with three sections: Strip,
    News and This window. It is as tall as the window allows (up to
    700 px), so switching sections does not resize it.
  - **News settings** (phase 2b in docs/design/news.md). The feeds are a
    list: paste an address to add one, a bin to remove it, and up/down
    arrows to reorder (shown only with two or more feeds). Adding checks
    the address once, on a background thread, using the daemon's own
    parsing. It shows the feed's title and newest headline, or why not in
    plain words: what happened, then what to do. "Add anyway" is offered
    only when the site may just be down (no answer, an error status).
    "Show each for" is 8, 12 or 20 s and "Hide older than" is 1 day,
    2 days or a week. A value set in a layout file that is none of these
    is said in words under the choice. The privacy line reads "Nexus Open
    fetches only the feeds you add." No presets are offered. A news
    widget's editor shows the feed count, or "No feeds yet — add one",
    with "Edit feeds…", which opens Settings at News. A feed's name in the
    list is the title found when it was added, else its site's name: the
    title is not stored, so after a restart the list shows site names.
  - **Amber is a reading, never an app fault.** The app-state chips
    (no strip, strip in use, stopped, starting) are neutral, with an icon
    that says which. "Did not start" is critical in both the chip and the
    banner, gives the cause in plain words, and offers "Open the log" and
    "Try again". Start and Try again show "Starting…" until the service
    answers. If it has not answered after ten seconds, that is the failure.
  - "Without the strip" is no longer its own header control. The status
    pill says it ("Running, no strip"), with the details in its popover.
  - **1024×640.** The content column uses the window's full width. A strip
    preview is 2× when 2× fits and 1× otherwise, centred and never cut.
    At 1× the selection's caption is its own line above the buttons. The
    key-hint row has more room above and below.
  - Field borders use a new `field-line` token: 3.58:1 on the light panel,
    and 3.41:1 and 3.69:1 on the two dark surfaces.
  - **Icon picker.** A grid of the strip's icons. "The widget's own" shows
    the widget's real glyph, in the field and as the first tile. No picker
    shows a machine ID as primary text: the signal list shows names, and
    the ID appears only in small type in the footer for the row under the
    pointer, or in the accessible description.
  - **The resize grip** is not drawn at the strip's right end: that edge
    cannot move, and the grip would sit on the edge flag. So a full-width
    widget or takeover has none. The caption and the Width help say how
    such a widget resizes (in Width).
  - **Width** is a number field with − and + buttons. The arrow keys step
    it by 1, or by 10 with Shift. It shows its range ("px, 40 to 280").
  - **Help** in the ⋯ menu opens the docs folder of the repository
    (`CARGO_PKG_REPOSITORY/tree/HEAD/docs`) through the same safe opener as
    news links. That opener moved to `nexus_control::links`.
  - **About.** Slint's own badge has fixed-size small type, so it is kept
    as it is. A legible sentence beside it says what Slint is and its
    licence.
  - Escape closes a sheet even when a field in it has focus. Focus stays
    in Settings after a feed is removed, moved or added.
- 2026-11-22 — **The window's closing fixes, provisional (Claude; Matt to
  overturn).** After the round's rescores (light 30/40, dark 29/40):
  - When the strip is not showing the layout but the service runs
    (unplugged, held by another program, no access, needs a replug), the
    previews dim and a neutral banner says why and what to do, ending
    "You can keep editing: changes are saved, and the strip shows them
    when it is back." The chip stays neutral.
  - These states have no "Try again". The service retries the strip by
    itself (every second at most) and the window follows within a second,
    so the button did nothing the app was not already doing. The words now
    say the app picks the strip up by itself. Program names are shown as
    people know them ("Steam", not "steam").
  - A start that ran but has not answered after ten seconds is its own
    state, "Not answering", no longer "Did not start" with a sentence
    saying it was started. While the service is down, the banner says
    nothing here can be changed, and no sentence promises that a change
    waits.
  - The Settings sheet scrolls. A layout measures wrapped words as one
    line, so its content reported less height than it drew (629 px
    against about 690), was cut at the bottom and could not scroll. The
    scroll area now allows for those lines, and the bottom fades while
    there is more below.
  - The selected widget has its own mark: a cream outline with a filled
    corner tab, plus the accent grip where its edge can move. The page
    keeps its single neutral line on the bezel. DESIGN.md, Shared
    identity, lists the marks.
- 2026-11-22 — **U5 met:** the final isolated reviews scored the window
  31/40 (light) and 30/40 (dark), against a target of 30. `feat/window-final`
  is merged. It adds the news feed settings (in Settings, renamed from
  Preferences; each feed is checked when added), neutral app-state chips, a
  critical failed start, the strip-away banner, a selection corner tab, and
  more. It is installed on Matt's machine; the store is still at schema 4,
  integrity ok. Still open from those reviews, for a short follow-up with
  the album-art wiring:
  - **P1:** a failed start leaves someone who never opens a terminal no
    way forward.
  - **P2:** with editing blocked, the editor still looks editable.
  - **P2:** the banner and the popover order their buttons differently.
  - **P2:** at 1024×640 the window splits into two grids.
  - **P2:** the widget editor shows every field at once.
- 2026-11-22 — Real album artwork, provisional (Matt to overturn any of
  it). The media source reads `mpris:artUrl`; `file://` (regular files
  under 10 MB, not links), `data:` (base64, 2 MB) and `https://` /
  `http://` (plain GET, shared user agent, 5 s, 5 MB) are read, anything
  else ignored. The setting is `[media] album_art = "all" | "local" |
  "off"`, default `"all"`. **Not under `[settings]`** as first asked:
  the window's settings form builds `Settings` from its own fields, so a
  field there would break its build and then be reset by every save;
  `[media]` is its own column and `set-media` edit, as `[news]` is for
  the same reason. Decoding: the `image` crate (PNG, JPEG, WebP only;
  already in the build through Slint, so nothing new is compiled in),
  4096 px a side, 80 MB. Prepared once per track at 33 and 35 px: centre
  square, area averaging in linear light (it matches Pillow's BOX filter
  exactly; tent and Lanczos3 were compared on the test card: tent is
  softer, Lanczos rings at the border, and all three leave a faint beat
  on a 4 px checker at 8.6:1). Cached by address, about four tracks
  (112 kB). The engine gets the pixels with `Input::Art` and draws them
  while `media.art` names their key, so signals stay numbers and text.
  No fade: nothing on the strip fades in place, so the switch is
  instant. The window's previews get the same pixels with the `art`
  control request (`nexus_control::ArtReply`); not wired in the window
  yet. Render cost (median update, Home page with a track playing, on
  the shared dev machine): placeholder 264–310 µs, artwork 233–283 µs.
  Frames: `specimen-media-art-playing`, `-paused`,
  `takeover-now-playing-art`, `-paused`. Still undecided (PRODUCT.md):
  whether the accent may follow the artwork.
  Seen live on the UI rig (private bus, a fake MPRIS player): a
  `file://` PNG, an `http://127.0.0.1` JPEG (fetched once, then from
  the cache), a `data:` PNG, a link refused with one log line, and
  `local` and `off` taking effect on the next track. Not yet on the
  real panel, nor with a real player. Changed after review (Claude): a
  `file://` cover behind a link is now read, because players keep covers
  behind links and the daemon reads only what its user can. The file is
  opened without blocking and checked once open, so a pipe or a device is
  still refused, behind a link or not.
- 2026-11-22 — **Forecast (provisional, Matt to choose by looking).**
  The weather request now also asks for the hourly and daily forecast,
  still one request every 15 minutes. A `forecast` widget shows it with
  `show = "next"`, `"hours"` or `"days"`, and the default is **`next`**:
  the next change in words ("Rain from 15:00", "Clearing by 18:00",
  "Snow tonight", "Dry all day") at 26 px. It is one fact that reads at
  once from the seat; the hours and days are 20 px figures, seven pairs
  of them at 640 px. Choices made with it, also provisional:
  - Hours run every three hours on the clock's 3-hour marks, so eight
    columns cover a day. The next change reads every hour, so nothing
    between the columns is missed.
  - Days skip today, because the weather card has it.
  - Rain shows from 30 % as a fill gauge, not a figure. A figure cost
    a column at every width.
  - A tap and a long press do nothing. No widget cycles its own
    setting, so none is started here.
  - The forecast is not on the default layout; LAYOUT.md has an
    example.
  The frames are `tests/frames/forecast-*`. DESIGN.md, Forecast, has
  the rules.
- 2026-11-22 — Switching layouts from the strip, provisional (Matt to
  overturn any of it). Matt wanted up and down swipes to switch layouts;
  the strip senses no vertical position (`docs/USB_PROTOCOL.md`), so
  **hold, then slide** stands in. A finger held within 24 px of where it
  landed for 0.5 s arms; moving 24 px from there opens a full-strip
  picker of the store's layouts (cards in name order, centred on the
  current one, the highlighted one accent-filled); one card per 72 px of
  travel, stopping at the ends; lifting switches, lifting on the current
  one cancels. Only with two or more layouts; never from a slider; never
  over the alarm, which closes it if it rises. The switch is the window's
  own `Edit::Activate` request, so the window follows and it is undoable.
  After it, the new layout from its first page, its name shown for 1 s
  between takeover fades (`DESIGN.md`, Layout picker).
  Behaviour changes that came with it: **a long press now fires on the
  lift**, not at 0.5 s with the finger down (the fill completes at 0.5 s
  and stays full; sliding away cancels it); a press that wanders 24 px
  before 0.5 s is no longer a hold (lifted later it does nothing; before,
  "still" meant only short of the 45–58 px swipe threshold, which let a
  slow swipe count as a hold); and resting half a second then swiping no
  longer changes page (it is a hold-then-slide). The fill's "flash on
  fire" in `DESIGN.md` was never drawn and is gone from it.
  Proof: synthesised traces (`swipe-slow`, `pick-right-two`,
  `pick-back-cancel`, `hold-key-lift`, `pick-from-key`,
  `pick-on-slider`) replayed by the recognizer and the engine, with
  Matt's recorded taps, swipes and lift bounces; frames `picker-*`,
  `layout-name*`. Not yet tried on the real strip: whether 24 px and
  72 px feel right under a finger is the first thing to check.
- 2026-11-25 — **The window's follow-up (provisional, Matt to overturn
  any of it).** After reviews of 31/40 (light) and 30/40 (dark):
  - Album art: the window asks the daemon for the cover when
    `media.art` changes and draws it in its previews; `media.art` is not
    offered as a reading. Settings has "Album covers": use covers from
    the player / only covers stored on this computer / never, with one
    line saying the first fetches from the player's image host. It saves
    through `set-media`; an exported layout leaves `[media]` out.
  - No terminal needed when the service will not start. "Start the
    service" runs `reset-failed` then `start`. After a second failure the
    banner offers **Run it from this window for now** (`nexusd run` as the
    window's child, tied to it by a pipe: it ends when the window does,
    and it is refused while the service answers or systemd says it is
    active, so there is never a second daemon on the strip), **Report the
    problem** (copies the diagnostics, opens the new-issue page with the
    safe link opener, and says to paste them) and **Open the log**.
    Commands stay under "For those who use a terminal".
  - Banner and popover share one button order and one primary;
    "Starting…" shows once; "If it stops again" is gone.
  - Blocked editing looks blocked: fields dim and stop responding, the
    keyboard legend and actions are off, one line with a lock says why;
    disabled text uses `text-off` (3:1 or better).
  - One column: previews, captions, toolbar and editor share one left
    edge, at most the strip's width, centred on wide windows.
  - The widget form keeps Width, Label and Signal in view; Bar
    starts/ends, Warn, Critical and Note fold under "Limits and scale",
    open at first only when one is set, its summary saying what is set.
  - Forecast in the form: a "Show" choice (Next change / Hours / Days,
    renamed in round three) and a gallery preset; snow, storm and fog are in the window's
    icon font. Two bugs found on the way: the store refused the
    `forecast` type (migration 6 adds it), and no segmented choice in the
    form was ever applied (the slider's Controls neither).
  Proof: the rig, with a stub in front of systemctl, journalctl and
  xdg-open, and a fake MPRIS player serving a generated cover. Not yet
  on a real failing service, nor with a real player.
  Round two, after reviews of 28/40 in both modes (also provisional):
  - Weather: while no town is set, a weather or forecast widget's form
    starts with "No town set yet" and "Set your town…", which opens
    Settings with the town's field focused; its reading says "No town is
    set yet, so there is no weather to show". Settings has a gear in the
    header. The forecast is "Weather forecast" in the window, as the
    strip asks for its town under "Weather".
  - A forecast with nothing real to show has an example under Show,
    drawn with the design's rainy afternoon and labelled as made up, so
    each choice changes what is seen; the gallery's picture is the
    example too. Pictures no longer keep another picture's readings:
    the gallery's demo and example readings used to reach the layout's
    own pictures (a weather widget showed the demo's temperature).
  - Service states: one heading for chip, banner and popover; the
    banner is at most two lines at about 70 characters, holds its height
    through a problem, and has the only primary; the popover points to
    it. A second failure is its own heading ("Starting the service
    failed twice"); a refused run is "Not answering", not "Did not run".
    Takeovers are not "None yet" before the service has answered.
  - Locked editing: Undo, Redo, Equal widths, Delete page and Remove take
    the same flat, faint look as Add; the keyboard row's keys lose their
    caps.
  Round three, after reviews of 29/40 in both modes (also provisional):
  - Off is faded, never heavier: a disabled button, icon button or key
    keeps its own shape (no added fill or box) at 40% opacity. The flat
    well of round two is gone, and so is the `locked` property.
  - The status is one fixed slot of 180 px in the header: only its
    colour, icon and word change (no pill, no border), its right edge
    stays put. "Running from this window" is "Running here" in the chip.
  - Say it once. With a banner up, the chip's popover opens under the
    banner, never over it, and holds only the terminal commands and Copy
    diagnostics. Each state has its own commands (a failed start: clear,
    start, why; not answering: restart, its log; a run from the window
    that stopped: `nexusd run` to see why; running from the window or
    starting: none), one to a line in the desktop's monospace face, each
    with its own copy button. "No town" is said once, on the Town row.
    The caption under the strip no longer repeats the form's title: the
    title says the size and place ("Medium, 200 px, 3 of 5") and the
    caption only what can be done on the strip.
  - The widget form has no scroll of its own: the card grows and the
    page scrolls. The card is as wide as its form (or the forecast's
    example), so no half of it is empty. At 1x (a window under about
    1,330 px) the column takes the whole width, the strip and the card at
    its left; at 2x it is the strip's width, as before. Undo can narrow to
    110 px, so the header keeps its right gutter at 1024 px.
  - A forecast's Show says the mode, not a count ("Hours", "Days"): as
    many as fit are shown, and the help says up to how many.
  - Waiting for the service is three dots, not a bar that read as a
    divider.
  Not done: a window opened while the service is already down still
  shows no pages (it has never read them); reading the store directly
  would fix that. The strip's own forecast card still asks for a town
  under "Weather" (crates/nexus-core/src/widget.rs, left alone).
  Round four, structure not polish (reviews: 29/40 dark, 30/40 light,
  fresh isolated reviewers on 30 shots per mode):
  - Not answering: Restart the service is the one primary (`systemctl
    --user restart`; if it was not started as a service the window says
    it cannot restart it from here). Report is secondary. A stuck service
    is "running, but stuck", with no talk of a second one.
  - From 1,200 px the inspector is its own scrolling column beside the
    pages (1x, or 2x when both fit); narrower, it stays under the page.
  - Fields and dropdowns are `field` wells with a border; filled faces
    are buttons only.
  - Banners are as tall as their words (a 520 px measure), with buttons
    beside them when wide and under them when narrow; the waiting dots
    sit inline; on red the primary is cream (`neutral`), not the accent.
    "Run it from this window" lost "for now" (the body says it) so three
    buttons fit the narrow banner.
  - The status popover hangs from its chip with a caret, sized to its
    content; a chip with nothing more than the banner opens nothing.
  - "Connected again" at the window's foot for 3 s, after 3 s or more
    down (under the chip it covered the inspector's title).
  - A cold-opened window reads the stored layout read-only
    (`Store::open_read_only`, no migrations) and shows it dimmed.
  - Reading, not signal; "Running here" in chip and banner; Undo up to
    320 px; the layout menu's chevron; the selected widget is an outline
    with a 14 px grip, no corner tab; the inspector's lock line only
    names the lock.
  Both reviewers' next fixes: one name for a state in chip, banner and
  inspector (the lock line says "not running" while the banner says
  stuck); a click on a locked page shows nothing; a refused run from the
  window is not said as refused. Dark also: the cold-opened window's
  layout (2x, no inspector) reflows on connect. Light also: the primary
  changes colour between states (accent, or dark on red).
  Round five, the last (reviews: 30/40 dark, 31/40 light, fresh isolated
  reviewers): one table of names per service state in status.rs (chip,
  heading, lock line, locked-press hint, and "The service is running
  again" in place of "Connected again"), tested so they cannot drift; a
  press on a locked page pulses the banner's edge and says by the
  pointer what would unlock it; a refused run from the window leads with
  "This window did not run it", why, and what to do; a cold-opened window
  takes the stored first page as its page, so its column is there before
  the service answers; the failed banner is red in icon, heading and
  edge, not fill, so the primary is the accent in every state. Open, from
  the reviews: after a refusal the banner offers Restart, which may have
  failed already (dark P1); the inspector column is mostly empty for a
  page; the popover's terminal commands can differ from the banner's
  buttons; the banner's height still moves the pages between states.
- 2026-11-25 — Window follow-up merged at 29/40 light and 29/40 dark,
  under the 30 target (rounds: 28/28, 29/29, 29/29, each scored by fresh
  isolated reviewers). Stopped after round three rather than iterate;
  the scores are recorded as they came. Both reviewers' next fixes, open:
  a primary "Restart the service" in the not-answering state with plainer
  copy; the inspector beside the pages at wide sizes (a sticky right
  column), not under them; fields drawn dark and bordered so they no
  longer look like buttons; banners sized to their content with a
  readable measure; the status popover anchored to its chip; a short
  "Back" confirmation when the service returns. The strip's forecast
  card now asks for a town under "Forecast", matching the window.
- 2026-11-25 — The layout picker marks the layout in use: a 4 px dot
  under its name, in the name's colour (cream, or the accent's ink on
  the highlighted card). Once the highlight moved off it, nothing said
  which layout was current. Not the accent (that is the control), not an
  underline (it would read as a page marker or a link), not beside the
  name (it would move the name or eat into the `fit` width). Frames:
  every `picker-*.png` that shows the current card whole;
  `picker-select-0.png` and `picker-select-4.png` show the highlight two
  cards from it, so no new frame was needed.
- 2026-12-05 — Window target met: round five scored 30/40 dark and
  31/40 light (fresh isolated reviewers; rounds 28/28, 29/29, 29/29,
  29/30, 30/31). Supersedes the 2026-11-25 shortfall entry. Open from
  the round-five reviews, none blocking: after a refused run the banner
  still offers Restart, which may already have failed; the inspector
  column is mostly empty with only a page selected; the chip popover's
  commands can differ from the banner's buttons; the banner's height
  still moves the pages.
- 2026-12-05 — Matt decided four open questions; built on
  `feat/decisions-15-17`, one commit each. **Q15:** the default Music
  key opens the default music player: a new `player` action asks
  `xdg-mime query default audio/mpeg` for its desktop file and starts it
  with `gtk-launch`, off the daemon thread and with no shell; with no
  tool or no default it shows the Music page, as before, and logs one
  line. The idle media card on Home is a key out of the box. The store
  gains migration 7 (the action kind); no stored layout changes.
  **Q16:** a medium value card with a second reading names itself top
  right (its label, else "CPU", "GPU"), its numerals a step down for it
  (28 / 18 on the System page, was 32 / 20), still laid out for the
  widest values and the name. **Q17:** wider zones in the bundled
  default layout only, no migration: System CPU 192, GPU 192, memory
  128 (32 px, was 22), network 128 (22 px, was 20); Home weather 138
  (40 px, was 32), CPU 110 (same 28 px numeral, icon 17), clock and
  media 196. No default layout has a compact media card, so the one in
  the question (the owner's) is unchanged; on Home the volume takeover
  now covers the weather too. **Version:** the Rust app is 0.4.0, above
  the Go app's 0.3.8, in `Cargo.toml`, `Cargo.lock`, the PKGBUILD, the
  rpm spec and the metainfo; not tagged. Frames checked at 1x and 3x;
  no isolated critique was run for these changes.
- 2026-12-05 — U0 legibility card read on the real strip by Matt, from
  his seat (all ten frames paged through):
  - Edges: all four lines visible along the bottom, red (row 47)
    included; the bezel hides no rows there.
  - Numerals: 14 px, the smallest on the card, reads at a glance.
  - Words: 10–12 px (frame 5) reads at a glance.
  - Contrast: "Aa" reads from patch 7 (#484848) up.
  - Not answered: the dimmest patch visible at all, orange vs red
    (frame 9), and the 1/2/3 px lines (frame 10).
  What it means: every size and grey in DESIGN.md sits above the
  floor. The smallest text (18 px secondary) and numbers (18 px second
  readings) are well over 14 / 10–12 px, and the dimmest text grey (the
  unit, #8a8a8a) is far over #484848. The provisional sizes stand;
  nothing has to grow. The bottom safe rows are a margin, not a
  necessity. The question of whether the #222222 divider is visible at
  all stays open.
- 2026-12-05 — **The layout picker moves with the finger, and a flick
  switches one layout** (provisional, Matt's to overturn). Measured on
  the real strip: Matt tried the picker 12 times with layouts [Main,
  Forecast test], Main on the strip, and it never switched. His raw
  touches, read-only: 11 of the 12 held still 0.6–0.9 s and armed (the
  other lifted at 0.43 s, still for only 0.34 s); every one then
  flicked **left**, 111–314 px from where it landed, four of them into
  x = 0, and lifted while moving, at 524–3,178 px/s by the swipe's own
  measure (9 of 11 over 800). The picker moved its highlight the way the
  finger went over a still row, so leftward meant the previous layout:
  it stopped on Main, the current one, and the lift cancelled. A finger
  moving left is the page swipe's "next". Now the row slides with the
  finger as pages do (selection `current − round(dx / 72)`, clamped,
  no wrap, the highlight on the card at the centre), and lifting faster
  than `FLICK_SPEED` 800 px/s (the page swipe's slowest committing
  flick, now one constant) switches exactly one layout that way from
  the current one, whatever the distance, and nothing at the end of the
  list; the new layout's name still shows for a moment. The two slow
  lifts ran into x = 0 and rested there two or three reports first;
  they switch by distance. Hold arming (0.5 s, 24 px still, 24 px to
  open) is unchanged. Proof: `pick-matt-flick.trace` (all 11 armed
  tries, converted from the raw reports) each switch to "Forecast test"
  in the engine; new synthesised traces `pick-slow-left-one`,
  `pick-slow-right-first`, `pick-flick-right`, `pick-flick-far`;
  `pick-right-two` became `pick-left-two` and `pick-back-cancel` was
  mirrored. Frames: `picker-sliding.png` is new; `picker-open`,
  `picker-select-0/1/3/4`, `picker-two`, `picker-long-name`,
  `picker-many-scrolled` and `picker-many-end` now centre the
  highlighted card. Checked at 1x and 3x; not yet tried on the strip,
  and no isolated critique was run.
- 2026-12-05 — Matt chose the forecast's default: "Next change + 3
  parts. One card shows the next change in words AND three small
  columns: morning, evening, tomorrow." Built on `feat/forecast-parts`
  as `show = "next-parts"`, now the default; the details are
  provisional, Matt's to overturn. **Parts** (`forecast::parts`, by the
  place's hour): before 12:00 Morning, Evening, Tomorrow; to 17:59
  Afternoon, Evening, Tomorrow; from 18:00 Tonight, Morning, Afternoon
  ("Tomorrow AM" / "PM" did not fit at 444 px; after "Tonight" they can
  only be tomorrow's). Periods: morning 06–12, afternoon 12–18, evening
  18–24, night 00–06; tonight runs to 06:00. Each part is summed up
  from every hour still to come in it, not the three-hour columns
  (which leave 09:01–11:59 with no morning): highest code, rain under
  30 % counting as cloud; the high by day, the low for evening and
  tonight; the highest chance. Tomorrow is the daily `d1`. The source
  publishes `weather.p1` … `p3` from the same request. **Layout:** the
  sentence at the left (no icon), three hours-style columns with the
  rain gauge, laid out for the widest sentence, name and temperature.
  Steps: 20 / 18 / 20 px from a 543 px zone, 18 / 14 / 18 from 468,
  18 / 12 / 18 from 441 (`PARTS_LEAST_WIDTH`, Home's 444 holds it in
  every word face); narrower the sentence alone, compact the icon and
  time. **Sizes:** the part names at 14 and 12 px are the only words
  under `TEXT_FLOOR` 18 (`LABEL` needs 543 px), allowed by the
  legibility card's 10–12 px; numbers stay at 18 and up. (*Changed
  2026-12-06*, the second fresh critique: the names are `LABEL` 18, the
  rain gauge is a bar under the figures, and on Home the sentence goes
  over two lines; steps from 516, 501 and 439 px. DESIGN.md has it.) **Existing
  layouts:** an explicit `show = "next"` keeps the sentence; no `show`
  now means `next-parts` (the store always writes `show`, so only
  hand-written TOML moves). **Window:** "Next change + day" is the first
  Show choice, with the example forecast under it. Frames:
  `forecast-parts-{morning,afternoon,evening}-{home,wide}`,
  `forecast-parts-narrow`, `forecast-next-parts*`. Frames checked at 1x
  and 3x; no isolated critique was run.
- 2026-12-05 — **The layout picker made readable** (`fix/picker-visible`),
  after Matt said switching worked but was "too quick to see". Measured
  in his recorded tries (`pick-matt-flick.trace`): held still 0.6–0.9 s,
  then a 150–200 px flick at 1,000–3,000 px/s, lifted mid-flick. Root
  cause: the row appeared only once the armed finger had slid 24 px, so
  it was on the strip for the flick alone, 0.1–0.2 s; the switch went out
  on the lift, and the only lasting sign was the new name for 1 s.
  Provisional, Matt's to overturn: **(1)** the row opens as the hold arms
  (0.5 s, finger still) wherever the spot has no hold action of its own
  and there are two or more layouts; lifting without a slide closes it
  and does nothing. On a hold action the hold still fires on the lift and
  a slide opens the row; a slider never opens it; the alarm still wins.
  **(2)** The lift settles before it switches: the row eases onto the
  chosen card over `MS_PICKER_SETTLE` 200 ms (ease-out, as a takeover;
  a flick no longer snaps the row there), stands on it highlighted for
  `MS_PICKER_HOLD` 400 ms, then switches; back on the current layout it
  eases back and closes. A new touch during the settle sends the switch
  at once, as it lands, and is then an ordinary touch (no name shown
  under it); the lift's own tail inside the 250 ms cooldown is not a new
  touch. The alarm rising during the settle closes it with no switch. No
  takeover comes up over the picker. **(3)** `MS_LAYOUT_NAME` 1,000 →
  1,500 ms, same fade. **(4)** Swipes, taps and brushes still never open
  it (`swipe-matt`, `swipe-slow`, `tap-matt`, `brush-lift-bounce`), and
  `hold-key-lift` still fires its hold once. Proof: all 11 of Matt's
  presses open the row within one report of arming and switch to
  "Forecast test" 600 ms after the lift, never on it. Frames:
  `picker-armed`, `picker-settling`, `picker-chosen` are new; no
  existing frame changed. Checked at 1x and 3x; not yet tried on the
  strip, and no isolated critique was run.
- 2026-12-05 — **The layout picker is a tap menu once open**
  (`fix/picker-menu`), after Matt said the row "comes up but it's hard
  to pick a selection before it disappears", and that what he did was
  "Lift, then tap a card". Measured in his recording (`pick-tries3`,
  presses at 20.32, 31.84, 34.83 and 36.46 s, now
  `menu-matt-1`…`4.trace`): a hold of 1.0–2.3 s, three of them slid
  slowly right onto the Main card (which cannot move the row: Forecast
  test, on the strip, is the first card), a lift, then a 0.13–0.17 s tap
  50, 126, 88 and 136 ms after the lift, at the lift's x or on Main.
  Root cause: the lift closed the row (no slide, or a slide still on the
  current layout) and a slide's lift ignored every touch for 250 ms, so
  his confirming tap was dropped or landed on the page. Provisional,
  Matt's to overturn: **(1)** opening is unchanged (hold at arm where
  the spot has no hold action, or slide after a hold where it has one).
  **(2)** Lifting never closes the row and never switches: the row eases
  onto the highlighted card (`MS_PICKER_SETTLE` 200 ms) and stays open.
  **(3)** While open, a tap on a card highlights it and switches
  `MS_PICKER_CONFIRM` 150 ms later (a slow tap counts; between two cards
  the nearer); a tap on the current layout's card, a tap on bare ground
  beyond the row, or `MS_PICKER_QUIET` 5 s with no finger closes it with
  no switch; a swipe or drag scrolls it as the opening slide did, and
  leaves it open; the alarm still closes it; a touch during the 150 ms
  sends the switch at once and is then an ordinary touch. `MS_PICKER_HOLD`
  400 ms is gone. **(4)** Bounce: while it is open only a touch starting
  under `CHATTER` 40 ms after a lift is ignored. Neither recording
  (`pick-tries`, `pick-tries3`) has a re-contact under 50 ms (the
  shortest gap anywhere is that 50 ms tap; in `pick-tries` the shortest
  is 536 ms), so there was no chatter to measure; 40 ms keeps one report
  (~10 ms) under his quickest tap, and `MIN_TAP` 30 ms still drops
  single-report contacts. **(5)** Changed from the previous fix: a flick
  no longer switches one layout; it scrolls the open row one card from
  where the highlight was, and the row stays open for a tap.
  `pick-matt-flick`'s 11 tries now end open on Forecast test, not
  switched. **(6)** Swipes, taps and brushes still never open it, a held
  key still fires its hold once, and the new name still shows 1,500 ms.
  Proof: tries 1, 2 and 4 switch to Main 150 ms after the tap's lift
  and name it; try 3 (held still, tapped Forecast test again) closes
  with no switch. Frames: `picker-lifted` (open, no finger) and
  `picker-tapped` (confirmation) are new, `picker-chosen` is gone; no
  existing frame changed. Checked at 1x and 3x; not yet tried on the
  strip, and no isolated critique was run.
- **2026-12-05: touches landed 31% right of the finger after each restart, so picker taps missed.**
  Matt: "Tap doesn't pick", "None switched". In `pick-tries4` he tapped the
  "Main" card (drawn at x 418–598) at raw 475 and 472, just after the daemon
  restarted. nexusd scales raw x by 639/`TOUCH_RAW_MAX`, and the constant
  was 486, inherited from the Go app. So those taps became x 624 and 620,
  bare ground past the card, and the menu closed without switching. The
  strip reports raw x up to at least 577 (`pick-tries3`). Calibration only
  rises, so a constant that is too low corrects itself only once a touch
  passes it. Fix: `TOUCH_RAW_MAX` = 577, the highest reading recorded. It
  must not exceed the true maximum, which hasn't been measured; a check at
  the strip's right edge would settle it. The engine replay had passed
  because today's traces held raw x as if it were panel x. They are now
  scaled to panel x, and every test still passes. Also: the rig's
  "reproduction" was an artifact. An injected hold is stamped 1.31 s ahead,
  and a tap sent sooner arrived "before" the lift; with a real gap the rig
  switches.
- **2026-12-05: the switch goes from the row to the name in one step.**
  Matt, after the touch fix: "It landed, but the transition isn't smooth."
  Frames showed row → old page flashing at full → name fading in → page.
  `end_pick` dropped the row, so the old layout's page showed until the
  daemon's switch landed (80–240 ms), and only then did the name fade in
  from zero. Now the row hands straight to the new name at full, its
  1,500 ms starts when the switch lands, and one fade reveals the new
  layout's first page. A touch meanwhile still ends the name. Golden
  `layout-name-fading-in` is replaced by `layout-name-fading-out`.
  Checked frame by frame on the rig. Open: "the buttons changed places"
  is unclear. It may be the tap moving the lilac highlight from the
  current card to the tapped one, which looks like the two cards
  swapping.
- **2026-12-05: the picker's cards stay put, and the calibration is measured.**
  Matt: "the buttons jumped". Frames from `pick-tries9` showed the cause.
  The row centred the current layout, so on Forecast test, Main stood on
  the right, and on Main, Forecast test stood on the left. Every switch
  moved both cards, and his taps alternated between x≈150 and x≈530 to
  follow them. Provisional, Matt's to overturn: the row stands at
  `picker_home`. When the whole row fits (three layouts or fewer) it is
  centred, whichever layout is on, so each card keeps its place. When it
  doesn't fit, it scrolls just far enough to show the highlight, flush
  with the strip's ends. A slide still carries the row with the finger,
  and the highlight steps a card per `PICKER_STEP` from where it started.
  On lift the row eases home, not onto the highlighted card. The current
  layout is marked by its dot; the lilac fill is still the highlight.
  Goldens `picker-two`, `picker-select-*`, `picker-many-*`,
  `picker-lifted`, `picker-settling` and `picker-tapped` were redrawn at
  home. Tests replaying his earlier taps move each tap with the card he
  aimed at. Calibration: a fingertip on the very right edge read raw 618
  (the left edge 0), so `TOUCH_RAW_MAX` is 618, not 577. Today's traces
  were rescaled from their raw values.
- **2026-12-05: install check on the strip (short form) passed.** Matt
  declined the full clean-machine test (new user, logout). He ran
  `target/dist/quick-install-check.sh` instead. It set aside his dev
  service and his hand-made udev rule, then installed the 0.4.0 package
  over the Go app's 0.3.8 (the upgrade path Go users take). Results:
  - the strip was connected by the time pacman finished, with no replug;
  - `nexusctl doctor` printed "Everything looks right";
  - the service ran from `/usr/lib/systemd/user/nexusd.service` and was
    enabled globally;
  - the journal showed no sandbox, denied or error lines;
  - the strip's access came from the package's own `70-nexus-open.rules`
    (`TAGS=:uaccess:seat:`), with no rule left in `/etc`.

  Not covered: a fresh user's first login, since the old access grant
  outlived the hand-made rule's removal. The README clip and the tag
  remain Matt's.
- **2026-12-05: Matt tried the settings window.** It's his first time using
  it, on the installed 0.4.0 package: "This looks nice", then "Used it, all
  good" (switching layouts, editing a page, undo). The window's gate for
  the release is passed.
- **2026-12-05: Brand, docs and website.**
  - Matt rejected the first logo round as "boring and AI slop like".
  - Four territories (the strip as logo, crafted object, custom lettering,
    little companion) each got their own designer and 6 to 10 render and
    critique rounds.
  - Matt chose the companion icon (the strip peeking over a lilac key) with
    the custom lettering's one-colour wordmark. The rules are in DESIGN.md,
    "Brand mark".
  - Shipped:
    - the full hicolor set, scalable and symbolic icons, a Windows `.ico`
      and a macOS `.icns`;
    - the companion in the window's toolbar, About sheet and tray;
    - every installer now installs all icon sizes;
    - AppStream screenshots and brand colours;
    - a rewritten README;
    - the user docs brought into one voice, with stale facts fixed;
    - a one-page site in `site/`, deployed by `pages.yml`;
    - a 1280×640 social card.
  - Copy rule from Matt: never "Linux driver". It's an app, on Linux today,
    with macOS and Windows planned.
  - Fixed along the way:
    - the window's keyboard hints clipping at 1280 px;
    - macOS and Windows CI failing on Linux-only dead code;
    - `nexusd run --help` naming the wrong store path.
  - Still Matt's: turn on Pages (Source: GitHub Actions) and upload
    `docs/media/brand/social-card.png` as the repo's social preview.
- **2026-12-06: Fresh strip critique.** Two isolated reviewers, all 137
  current frames, at 1:1, 3× and seat size: **25/36 and 24/36**, no P0.
  Still under the 28 bar, in the same band as 2026-11-22 (25–26).
  - Both found the same P1s:
    - the layout picker opens under any finger resting still, draws no
      way out, and a tap on another card switches layout;
    - trouble on another page is a 4 px edge flag, half of it in the
      bezel band, and 2 px page markers; warning and critical markers
      differ by colour alone;
    - lost readings on compact and medium cards say nothing;
    - readings are named only by small icons ("CPU" sits over 6%, not
      over 115°; the memory and GPU icons look alike).
  - Praised by both: the critical alarm ("the best frame in the set"),
    severity shown by area and brightness rather than hue, plain-word
    set-up states, numbers never cut at any width.
  - Fixed now: a lost medium card said nothing when "Lost 10:41" did not
    fit, because the shorter form was never tried (99cdda9).
  - The rest is design work: Matt's call to waive for 0.4.x or build.
- **2026-12-06: Matt's decisions on the 9/10 bar.** Build now, no waivers:
  the strip fixes from the fresh critique (then critique again), the strip
  following the screen lock and display sleep with a brightness setting,
  and translation. He keeps the README clip and the fresh-user install
  test. The picker keeps his tap-a-card-then-switch behaviour (measured
  from his recordings on 2026-12-05); its fix is legibility, a title and
  a visible way out, not a second tap.
- **2026-12-06: Strip fixes shipped, critique round two: 25 and 26 of 36.**
  The picker got a title, a close key and a "now" bar (gestures
  unchanged); off-page trouble is a "!" or "!!" pill inside the safe
  area, one 3 px marker per page; lost cards say Lost; CPU and GPU names
  sit by their temperatures; the medium media title may take two lines
  (Matt chose this over keeping the artist). 67 frames changed, approved
  by Matt on the comparison sheet. Two fresh isolated reviewers (C, D):
  **25/36 and 26/36**, no P0, still under 28. Both agree on what is left:
  "Lost" set over "2%" reads as "lost 2%" (a regression from this round);
  lost and stale readings use three wordings ("Lost 10:41", "From
  09:30", "Forecast from 10:52"); every healthy bar shows amber and red
  limit marks at rest; the "!" in the edge flags is too fine and the red
  flag butts against the pause key; the Home CPU card is named only by
  its icon; forecast labels are 12–14 px and rain pills read as
  dividers. D also: the alarm's action line is 3.6:1, and the picker's
  cursor reads as the choice. A second round of fixes follows.
- **2026-12-06: The strip follows the session, and has a brightness
  setting.** Locked: the time alone, dimmed, nothing to touch but the
  alarm. Displays off or about to sleep: black (a logind delay
  inhibitor holds sleep until that frame is sent). Brightness 40–100 %
  in Settings, composed with idle and night dim above a 25 % floor;
  trouble and the alarm are never idle- or night-dimmed. After a resume
  the daemon looks for the strip every 50 ms (it waited a second); most
  of the ~2.3 s is the USB controller re-enumerating. Needs Matt at the
  strip: lock, display sleep, the steps by day and night, and a timed
  resume. Store migration 8 (back up the store before deploying).
- **2026-12-06: Strip fixes round two shipped** (453d6fb…939b85e), approved
  by Matt on the comparison sheet: one wording for old data ("Lost 10:41",
  "No reading yet") that never takes a name or labels another number;
  limit marks neutral until a reading is within 10 % of the scale below
  its first limit; forecast labels at `LABEL` 18 (the text-floor test now
  checks every drawn string) with rain as a bar under the figures; the
  Home CPU card names itself in its bar band; edge flags are bold "!" /
  "!!" marks with a 4 px gap; the alarm's action line is white (≥4.5:1).
  57 frames changed. **Matt also chose the red band** for a critical
  reading on another page (a full-height band at the strip's end; the
  end card narrows and reflows, which he accepted). Round three of the
  critique follows the band.
- **2026-12-06: The red band shipped, critique round three: 26 and 26 of
  36.** The band (c0d2b11, ddce1a2) stays until its reading has been
  under its limit for `ALARM_CLEARS` 10 s (Matt's answer to question 19,
  842f84b). Two fresh isolated reviewers (E, F) on all current frames:
  **26/36 and 26/36**, no P0, still under 28. Both agree: the picker's
  accent fill stays on the card under the lift, which was never chosen,
  beside the 3 px "in use" bar, and its quiet close then reads as a
  failed switch (P1 for both); trouble on another page is judged by
  page, not by reading, so with `cpu.temp` on Home and System a hot CPU
  in view still flags (or bands) the other page (E: P1, F: P2; confirmed
  in `page_severity`, and the band makes it cost a reflow); the band
  names nothing, looks pressable and takes no tap; pages are unnamed
  dashes and hold-then-slide has no cue (H6 scored 2 by both). F also:
  meaning carried by 18 px words and sub-millimetre marks needs the
  panel's legibility read (U0). Snapshots:
  `.impeccable/critique/2026-12-06T18-16-00Z__strip-frames-{E,F}.md`.
- **2026-12-06: Round four shipped, critique round four: 25 and 26 of
  36.** Shipped (82252db…173e616), approved by Matt on the comparison
  sheet: trouble elsewhere judged by reading, not page; the picker fills
  a card only under a finger ("Tap one" at rest); a tap on the band
  shows its page; the page's name after a swipe or a band's tap, fading
  in and straight out (Matt chose no stay over 1 s: it covers the page).
  Two fresh isolated reviewers (G, H): **25/36 and 26/36**, no P0.
  Four rounds (eight reviewers) have now scored 25–26: the fixes moved
  what they targeted, and the reviewers moved on to the same remaining
  points. Both P1s now are legibility at the seat: 18 px secondary words
  ("CPU", "load", "Lost 10:52", artist, date) and marks of 1–3 px (limit
  notches, page markers, a 2 % bar drawn as a dot), which both tie to the
  panel's unread legibility card (U0). Also both: pages are recalled,
  not seen (H6 scored 2 by both); G: a reading card has four anatomies
  by width (H4 2). G found a bug, fixed here: the now-playing title's
  descenders ran into the bezel rows (`BASE_SCENE_TITLE` 41, was 43; four
  frames). Snapshots:
  `.impeccable/critique/2026-12-06T19-26-00Z__strip-frames-{G,H}.md`.
- **2026-12-06: Critique round five, on the marks branch: 25
  and 25 of 36.** Two fresh isolated reviewers (I, J) judged the frames
  of `design/marks-legibility` (page markers 4 px on rows 1–4, limit
  notches 3 px at 3:1, a low reading a short bar not a dot, one "!" on
  the critical band): **25/36 and 25/36**, no P0. Five rounds (ten
  reviewers) now sit at 24–26; the marks did not move the score. Both
  P1s: the off-page critical band names nothing (a second critical
  reading beside a red card in view reads as the same alarm), and Lost /
  No reading cards are dead ends (no tap, no next step). J's top three,
  to about 28–29: an end tile naming the reading ("GPU 199°") in place
  of the 15 px band; a lost card as a key that opens its source's
  status; visible navigation (page names up longer while learning, a
  one-time layout hint, "RAM 31%", a title word on the compact media
  card). I found a bug: the muted hero slider's "Muted" (baseline 44)
  touches the thumb (track row 24, thumb to row 31.5); no room under
  it inside the card, so the fix is Matt's choice. Matt merged the
  marks as they are, chose "Muted" in place of the level for the bug,
  and asked for all three of J's fixes on a branch. Snapshots:
  `.impeccable/critique/2026-12-06T21-00-00Z__strip-frames-{I,J}.md`.

- **2026-12-06: Strip fixes round four (Matt's four choices from critique
  round three), built, waiting on Matt's sheet.**
  - **Trouble by reading, not by page** (82252db). Another page's
    marker, the edge flag and the critical band leave out the readings
    the page shown draws (`Engine::trouble_beyond`), and the band's 10 s
    hold is kept per (page, signal), so it never stands for a reading in
    view. On System a hot CPU no longer flags or marks Home; critical,
    it no longer bands and narrows System's end card. Idle dimming still
    counts every reading (`page_severity` unchanged).
  - **Picker: the fill only under a finger** (8ea1c65). With no finger
    down no card is filled; a finger resting on the open menu lights the
    card a tap there chooses; the tapped card stays lit while it
    confirms; after the opening finger lifts the title reads "Tap one"
    ("Tap a layout" did not fit). No gesture, timing or trace changed.
  - **A tap on the band shows its page** (ab7492a): the band and its
    gap, on the page spring, past pages between; only a tap; nothing
    while locked. `tap-band-ends.trace` (Matt's tap at x 1, mirrored).
  - **The page's name after a swipe or a band's tap** (4be9e17), on the
    layout name's card ("Page  Music"), fading in and straight out
    (Matt chose no stay over 1 s: it covers the page); a touch ends
    it; never for ShowPage, a step, a key's page action or a layout
    switch.
  - Frames: 3-hot, takeover-after-ok-system,
    brightness-60-night-system-hot, picker-settling, picker-lifted and
    picker-tapped changed; new crit-cpu-in-view-system, picker-waiting,
    picker-finger-on-card, page-name, page-name-after-band-tap. Open
    questions 20 (a reading in view, judged differently on another page)
    and 21 (what the page name covers) are Matt's.

- **2026-12-06: The marks from the legibility options, merged with
  Matt's approval after critique round five** (from branch
  `design/marks-legibility`). Critiques G and H's P1 was legibility at the seat,
  in two halves: 18 px words and 1–3 px marks. The prototype
  (`design/legibility-options`, three directions behind features) found
  the mark changes all three directions share lose nothing; this takes
  only those, as tokens, with no feature flag and **no text-size
  change** (the words wait on Matt's read at the panel). Each is its own
  commit, so any one can be dropped:
  - **Page markers** (0bca3c9): `MARKER_H` 4 (was 3), `MARKER_W` 16
    (14), `MARKER_W_CURRENT` 32 (26), `MARKER_INACTIVE` TEXT3, 5.8:1 on
    the ground (TICK, 3.7). Warning 36 and critical 48 unchanged. The
    fourth row is row 1 (`MARKER_Y` = `SAFE` − 1, rows 1–4), not row 5:
    row 5 stays clear, so a marker never sits on the card's top edge as
    its tab; row 1 is a `SAFE` row, but if the bezel hides it rows 2–4
    still show today's 3 px. The prototype used rows 2–5 (no clear row);
    that is one token if Matt prefers it, or if row 1 proves hidden.
  - **Limit notches** (1c3e187): `NOTCH_W` 3 (was 2), `NOTCH_REST`
    TEXT3: 3.15:1 on ZONE_REST, 3.7:1 on TRACK (TICK was 2.0:1 on the
    zone). Lit colours unchanged.
  - **The least fill** (b22d040): `BAR_MIN_FILL` 12 px (was the bar's
    height, 5), so load 2 % is a short bar, not a dot. Added beyond the
    prototype: a reading under its first limit stops a notch's width
    short of that notch, because on the 40 px card's 19 px bar a 12 px
    fill ran a calm 44 °C into the 75 °C notch (`narrow-values`, seen
    on the frames); it is 8 px there.
  - **The band's mark** (a6b53dc): one "!" 40 px tall (stem
    `EDGE_FLAG_STEM_CRIT` 32 over its dot) instead of "!!", which both
    reviewers read as a kebab "⋮". The band is otherwise unchanged. The
    critical edge flag (the band's stand-in while a finger is down) takes
    the same single 40 px "!" in CRIT: the stacked marks would read the
    same in red, and the stand-in should carry the band's mark. Warning
    (22 px) and critical (40 px) flags now differ by length and hue, not
    by count. `EDGE_FLAG_BANG_GAP` is gone.
  - Frames: 69 changed (markers 50, notches 43, fill 20, band 10; most
    by more than one). Unchanged: the alarm, the picker, the forecast,
    every frame without markers, bars or a band. Sheets (2×, before and
    after) in `/tmp/claude-1000/-home-fictional-Projects-nexus-next/marks-only/`.
    Not run: an isolated critique of the result.
  - For Matt: rows 1–4 or 2–5 for the markers; whether the critical
    flag should keep "!!" (it shows only for the moment a finger is
    down); and open question 22 (TRACK at 1.35:1 makes a bar's scale
    nearly invisible, untouched here).

- **2026-12-06: Critique round six, on the unmerged round-six branch: 26
  and 26 of 36.** Two fresh isolated reviewers (K, L) judged
  `design/round-six` (the named critical tile, the lost card as a key,
  visible navigation): **26/36 and 26/36**, no P0. Round five's two P1s
  are gone (the band names its reading; a lost card leads somewhere; H9
  2 → 3 for both). A new P1 from both, made by the 64 px tile: after
  OK it takes the end control's place (Home's pause key moves 140 px
  left, so a habitual pause tap turns the page; Music's slider shrinks;
  Launch's Browser key loses its word), and it reads as one more card
  ("GPU 199°" card beside a "GPU 97%" tile). L's second P1: a card that
  opens the window does not look pressable (its face is 1.19:1 from a
  card, in grey, against "the accent means touch"), and "· Tap" shows
  on some cards only (never compact, not on no-reading cards). H6 stays
  2 for both. Their routes to about 29: keep end controls in place
  (take the tile's columns from the next card, or keep "!" where the
  end card is a control) and give the tile a direction (a chevron, a
  square edge); one accent touch mark for every card that opens the
  window, at every size; a labelling sweep (rain legend, "11° / 5°",
  "9m", "Tap one" over a name). Snapshots:
  `.impeccable/critique/2026-12-06T23-30-00Z__strip-frames-{K,L}.md`.
- **2026-12-06: Visible navigation, merged with Matt's
  approval** (after critique round six). Critique J's H6
  (recognition, 2 of 4) and its third change: pages, layouts and two
  cards relied on recall. Four parts, one commit each:
  - **The page's name holds while the owner learns** (a563f25). Until
    `LEARN_PAGE_NAMES` 20 page names have stood their whole held time,
    a page's name stays `MS_PAGE_NAME_LEARNING` 1 s between its fades
    (about 1.5 s in all), then it is the 0.5 s fade again. Overall, not
    per layout (the owner names his own pages; one count is simplest).
    A name a touch ended sooner was not read and does not count; a
    touch still ends it at once. The engine takes `Input::Learning` and
    hands back `Effect::Learned`; `nexus-core` stays pure.
  - **Where it is kept: no schema change.** The store has no key/value
    table, and its single settings row is the layout's settings
    (exported, undone). A new table would be migration 9, and a store
    a newer schema has touched is refused by an older nexusd, so
    trying this branch and going back to `redesign` would lock the
    owner's daemon out of his store. The daemon keeps it in a small
    TOML file beside the store, `nexusd.learned` (`learned.rs`: written
    whole by rename; missing or garbled counts as new and is logged).
    Deleting it shows the hints again. If Matt wants it in the store,
    it is one migration and one table, with a backup first.
  - **The layout hint, once** (ae9ae74). With two layouts or more,
    "Hold anywhere for layouts" on the name's card, `MS_LAYOUT_HINT`
    2.5 s, at a calm moment: 3 s after a finger last lifted (no later
    than 10 s), with nothing else over the page or on its way, no
    finger, the page still, someone there, nothing critical. "Once"
    means stood its whole time; a touch that ends it sooner brings it
    back at the next calm moment, and opening the picker unaided ends
    it for good. Kept with the page names' count.
  - **The picker names the layout in use** (ae9ae74): under the title
    ("Layouts" or "Tap one") in cream, two `LABEL` lines at the news
    pitch, where the whole name fits the title's 74 px; a longer name
    leaves the title alone. "Layouts · Desk" on one line is 130 px.
  - **Memory says "RAM"** (b166be8): a compact card named by its
    signal tries a short band name after its name and first word
    (`layout::band_short`), so System's 128 px memory card reads "RAM"
    under its icon and "31%" (28 px, was 32), as Home's CPU does. A
    label the owner wrote is never shortened; medium and hero keep
    "Memory".
  - **Compact media shows how far in it is** (2f5a2f6): the time had
    36 px in a 107 px zone, under a song's 40; it now runs to the key's
    mirror in the right padding (41 px), and a long track whose time
    still does not fit shows whole minutes ("9m", "62m"). Time won over
    a title word ("Weird" is 49 px, and a first word rarely names the
    song).
  - Frames: new page-name-learning, layout-hint,
    picker-long-name-in-use, live-p1-song; changed every picker-* (18,
    the title), 11 with System's memory card, 8 with a compact media
    card. Traces unchanged and passing. Not run: an isolated critique.
  - For Matt: the count (20) and overall versus per layout; whether
    "Tap one" over "Movies" can read as an instruction to tap Movies;
    "9m" as a long track's time; and the sidecar file versus a store
    migration.
- **2026-12-06: A lost card is a key, merged with Matt's
  approval** (after critique round six). Critique J's second P1:
  "Lost 10:41" and "No reading yet" were dead ends. What was built (DESIGN,
  "A card with nothing to show is a key"):
  - **Which cards**: value, rate, weather, forecast and news cards whose
    source is lost or has sent nothing yet, and any widget not set up
    (DESIGN already said "Tap to set up" opens the window; the engine did
    nothing). A tap opens the settings window at that widget; its first
    row, "Source", repeats the strip's words with "Open the log…".
  - **The owner's tap wins**: a widget with its own `tap` keeps it, and is
    drawn flat with no hint, so nothing the owner set is silently
    replaced. A hold is not a tap: no hold action still opens the picker.
  - **The face is RAISED, not KEY**, with the KEY_TOP lit edge: on KEY the
    grey kept number and names fall to 3.18:1; on RAISED they keep 4.25:1.
    Pressed: the key's pressed face without the 1 px drop. Not set up
    keeps its dashed outline and gains the pressed face.
  - **"· Tap"** on medium and hero only, only where it all fits, never in
    place of the time ("Lost 10:41 · Tap", then "Lost 10:41", then
    "Lost"). Compact never: it ran into the card's half padding. A lost
    news card drops its source beside the hint (two " · " read as a list).
  - **Locked, dark, the alarm, the picker**: nothing, as for every key.
  - **The window at a place**: `nexusd ui --widget ID`; a window already
    open is raised with `show widget ID` on its socket (was `show`; a bare
    `show` still works). `nexus_control::Place` names the place. The engine
    emits `Effect::OpenSettings(WidgetAt)` (page or takeover, and zone);
    the daemon maps it to the stored widget ID and runs its own binary
    (through `systemd-run --user` under systemd). Failures are logged:
    the window not opening, and the widget not found (the window opens
    without the place). The signals reply gained `age` and `lost`
    (seconds, optional) so the window can bind the card as the strip does.
  - Frames changed (12): default-day-system-lost and
    default-night-system-lost (the lost GPU card raised; no room for the
    hint), forecast-lost ("Lost 10:52 · Tap" medium and hero),
    forecast-no-data, specimen-network-no-data, specimen-news-lost (hint,
    source dropped), specimen-news-no-data, specimen-value-lost (hero
    "Lost 10:41 · Tap"), specimen-value-no-data, specimen-value2-no-data,
    specimen-weather-no-data, specimen-weather-stale (all raised). New (3):
    specimen-value-lost-pressed, specimen-value-lost-own-tap (flat, no
    hint), specimen-value-not-set-up-pressed. New trace:
    `tap-lost-card.trace`.
  - Open for Matt: a reading card is raised for a moment at daemon start,
    before its first reading; whether "· Tap" earns its place at all (the
    raised face may say it); and whether an owner's tap on a lost card
    should still show that the card is lost in some keyed way.
  - Seen in the rig (its own daemon, store and bus): the strip frame
    raised the no-reading card with "No reading yet · Tap"; `nexusd ui
    --widget ID` against the open window switched to the widget's page
    (another page too), selected it, and showed the Source row first;
    "Open the log…" opened the log sheet. The rig showed the Reading row
    repeating "Nothing has sent this reading yet" under the Source row;
    that line is now left out with no reading yet. Not seen: a tap on the
    strip opening the window (the rig's daemon would launch through the
    user's systemd, outside the rig; the tap → command path is tested),
    and a cold `nexusd ui --widget ID` with no window open. Not run: an
    isolated critique.
- **2026-12-06: One accent mark on cards that open the window, merged
  with Matt's approval.** Critique L's first P1 and change #1: the
  lost and no-reading keys did not look pressable (a RAISED face 1.19:1
  from a card, grey words: the look of *disabled*, against "the accent is
  touch"), and the grey " · Tap" showed on some cards only (never compact;
  not on the medium GPU in `default-day-system-lost`; not on the
  no-reading network, weather, news or forecast even at hero). Critique K:
  " · Tap" did not say what a tap does. Matt's decision: one accent mark,
  at every size. What was built (DESIGN, "A card with nothing to show is
  a key"):
  - **The mark**: an accent chevron (›) at the card's right edge on its
    middle row, the picker's "more" chevron in size (12 px, 2.5 px
    stroke; ink 8.5 × 14.5 px, rows 19–34), `Accent::text`, 3 px in from
    the card's edge; TEXT on the pressed face, as a key's glyph. The same
    pixels at every size class on value, value with a second reading,
    rate, weather, forecast and news cards, lost or with no reading yet
    (`has_open_mark`, `open_mark`, `OPEN_MARK_*`). The content gives up
    9 px at the right, so nothing comes within 6.5 px of it (at 4.5 px
    "Lost›" and "2%›" read as one). A chevron at a row's end is the
    settings-list sign for "opens something about this"; the accent is the
    strip's sign for touch.
  - **The face is flat** (CARD): the mark says "key", and the grey words
    go from 4.25:1 on RAISED back to 5.06:1 (TEXT3; TEXT2 7.94 → 9.45).
    Seen side by side at 2× and through a 0.7 px seat blur: the raised face
    added a barely visible tone step and the disabled read; the chevron
    alone reads at the seat.
  - **Not set up has no mark**: its dashed accent outline, accent glyph and
    accent words already say it; with the chevron too it cut a compact
    "Forecast" to "Foreca…" and crowded the 40 px keys of `narrow-keys`.
  - **Gone**: " · Tap", its fitting, and the lost news card's dropped
    source ("Lost 10:53 · Harbour Gazette" is back at hero).
  - **Fixed on the way** (each from the narrower room): a medium value card
    with no second reading lost its name and "Lost" at 192 px (its kept
    numeral stayed at 36 and left them no room: it now steps down, 36, 32,
    28, until they fit, `quiet_num`); the compact "No news yet" ran past
    its room (drawn at a fixed x with no fit: now centred, newspaper 22 or
    17, from half a pad); the compact network with no number was stacked
    as "↓" over "––" (laid out for "888 MB/s": now ↓ and the dashes on one
    line, and lost, "Lost 10:41" where the bar was, which it never said);
    a broken-link badge's ring was cut in the face colour under a hold fill
    (it now takes the surface under it).
  - Frames changed (13): default-day-system-lost and
    default-night-system-lost (the GPU card flat with the mark),
    forecast-lost and forecast-no-data (mark; no " · Tap"),
    specimen-network-no-data (mark; compact ↓ –– on one line),
    specimen-news-lost (mark; hero source back), specimen-news-no-data
    (mark; compact newspaper 17 centred), specimen-value-lost (mark; hero
    "Lost 10:41"), specimen-value-lost-pressed (mark in TEXT on the pressed
    face), specimen-value-no-data (mark; medium kept dashes at 32 so "No
    reading" fits), specimen-value2-no-data, specimen-weather-no-data,
    specimen-weather-stale (mark, flat, no " · Tap"). New (5):
    default-day-system-compact-lost (System's 128 px memory and network
    lost, each with the mark), default-day-home-lost (Home's compact CPU
    lost: no mark, its tap is the default layout's `page = "System"`),
    specimen-value2-lost, specimen-network-lost (compact "Lost 10:41"),
    specimen-value-lost-holding (hold fill under the mark). Unchanged: every
    not-set-up frame, 6-first-run, narrow-keys.
  - Open for Matt: whether the chevron can be read as "swipe this way" on
    a strip that pages sideways (it points at the card's edge, not the
    strip's; no other chevron stands on a card at rest); whether the
    critical band's coming direction mark should share the shape; whether
    a not-set-up card should carry the chevron too for one rule; and
    Home's CPU: lost, it still shows System (the default layout's tap), so
    the card critique L named on Home has no mark; System's CPU card is
    the way to the window. Not run: an isolated critique; not seen on the
    panel.
- **2026-12-06: The critical band names its reading on the name card,
  merged with Matt's approval (after a swipe, the page's name alone).** Critique J's P1 #1 and critique
  K's change #1: the band names nothing, so beside a red card already in
  view a second critical reading reads as the same alarm. **The named
  end tile and its rework are withdrawn (Matt):** the 64 px tile
  (`agent-ab137e16ec3ab62cd`) took the end control's place (Home's pause
  key moved 140 px, critique K's P1), and the rework that kept every
  control in place (`agent-ae6a7e898cc184673`) left no room for the name
  on most pages of the default layout. Matt's decision: keep main's 15 px
  "!" band exactly as it is, and name the reading on the page-name card
  for a moment. What was built (DESIGN, Page markers, "The band names its
  reading on the name card"; open question 23):
  - **What**: the band in small (a CRIT chip 15 × 30 with the warning
    flag's "!" in CRIT_INK), the reading's name at `TITLE_BIG` 26 and its
    number at `NUM_SECOND` 26 in TEXT, then "on System" at `LABEL` 18 in
    TEXT2: "GPU 199° on System". Which reading, and its name, are the
    tile branch's (`band_names`, `card_name`; memory "RAM" as its narrow
    card; the first critical reading in the page's order on the page a
    tap shows, a held one only if none is critical now); a second reading
    is "GPU load", as the alarm names it (critique K: "GPU 97%" read as
    the GPU card at another value). The number is live.
  - **When**: whenever a band on the strip stands for a reading not yet
    named beside it: the alarm answered (on the OK's lift), a band brought
    back by a page change, a reading critical again inside its re-arm
    (no alarm), the band coming to stand for another reading. Once per
    reading until its band has gone (critical or held), across page
    changes, layout reloads and edits. **At once**, not at a calm moment:
    right after OK the owner is looking and the band has just appeared.
  - **Not**: over the alarm, under a finger, over the picker, while the
    page moves, over a takeover (waits; a takeover coming ends it),
    locked or dark (waits for the strip to come back: the locked strip
    shows nothing personal). After a swipe the page's name comes first
    and the reading follows; never stacked. The band's tap keeps showing
    its page and the page's name.
  - **How long**: takeover in, `MS_CRIT_NAME` 1.2 s, takeover out (about
    1.7 s); a touch ends it and goes to the page. At the brightness
    setting, as trouble is.
  - **Both sides**: two cards a gutter apart on the name card's place,
    each reading on its band's side. One reading both bands stand for is
    named once, on the nearer page's side.
  - Fixed on the way, before committing: an expired hold was forgotten
    only after the reading's new critical key went in, so a reading
    critical again after its band went (with no reading in between) was
    never named again; and a reload cleared the hold map before pruning,
    so every edit from the window would have named a still-critical
    reading again.
  - Frames: unchanged, every existing one (the band frames now show the
    strip after the moment: `named_already` in `scenes.rs`). New (3):
    `crit-name-home` (Home after OK: "GPU 199° on System" beside the
    right band), `crit-name-both` ("CPU 199° on Desk" | "GPU 199° on
    System", a band at each end), `crit-name-memory-held-home` (memory back under at 80 %, its band
    held: "RAM 80% on System"). Traces unchanged and passing.
  - For Matt (open question 23): a reading critical behind a band that
    already stands for an earlier one is not named; 1.2 s; the swipe
    sequence (about 2.3 s covered, once); the held case's red chip beside
    a number under its limit; "on System" at 18 px. Not run: an isolated
    critique; not seen on the panel.

- **2026-12-06: Critique round seven, on main (42e455c): 26 and 26 of
  36.** Two fresh isolated reviewers (M, N) on main with the marks, the
  Muted fix, the lost-card key and its accent mark, visible navigation
  and the band's name flash: **26/36 and 26/36**, no P0. Fixed since
  round six: lost cards look pressable (L's P1); the 64 px tile's
  control trap is gone (the 15 px band moves the pause key 19 px; both
  rate it P2). One P1 from both, in two words: memory at rest. The band
  is named for 1.7 s once, then stands a bare "!" for as long as its
  reading stays critical, so beside a red card in view it reads as that
  card's alarm (M); pages are identical pills, holds and the band's tap
  have no cue, the rain bar no legend (N). New from both: the hero card
  with a second reading breaks the state rules ("Lost load 2%" on one
  line, no "No reading yet", no limit when critical). N also: the hold
  fill is lighter than the pressed face it grows over; the compact rate
  puts its unit before the number; the medium upload has no unit; a
  compact forecast is a cloud and a bare "15:00". Routes to about 29:
  the band named again when the owner comes back (wake, unlock, first
  landing) or an icon on the band; hold cues from medium width; the
  state and unit sweep; the band's tap kept to its own columns.
  Snapshots: `.impeccable/critique/2026-12-07T01-00-00Z__strip-frames-{M,N}.md`.

- **2026-12-24: The state and unit sweep (critique round seven), merged
  with Matt's approval** (branch `agent-a90c2b7080cd59758`; begun
  2026-12-06, cut off, finished 2026-12-24).
  - **The hero card with a second reading** keeps the state rules: "Lost
    10:41" and "No reading yet" under the first reading, never beside
    "load"; the limit named in every state with a number. The second
    took its room first, so the words did not fit.
  - **Rates**: the number before its unit when stacked, a unit on the
    medium card's upload (two rows under about 290 px, so its big
    numeral goes), and a lost rate keeps its last value where it fits.
  - **Forecast**: a drop before the first rain bar; a compact card says
    what comes over when ("Rain" / "15:00"); the weather card says "No
    weather yet". The drop first had a lane of its own at the card's
    left: it cost Home's forecast its third day and stood by dry
    columns, so it moved into the gap before the first bar.
  - **Media**: a long track's minutes on a 107 px card are "9" over
    "min" (it was "9m"; "9 min" on one line is 48 px, the room 41); the
    nothing-playing hint is "Play something" at every width.
  - Matt took the medium network card's smaller numerals as they are.

- **2026-12-24: Critique round eight**, reviewers O and P, on the sweep
  before it merged: **26 and 25 of 36**, no P0. The sweep's faults are
  gone, the total did not rise. Neither review was fully blind: O read
  the H6 scores DESIGN.md quotes, P a commit subject with round seven's
  totals.
  - P1s: the critical band is anonymous once its name has gone (both);
    holds and layout switching are unmarked (O), pages are unnamed at
    rest (P); System names its readings four ways on two baselines (P);
    the picker's chevrons look like scroll keys and the right one
    closes it (P).
  - Matt chose, on a branch with sheets before anything merges: one
    grammar for the reading cards, the reading's icon in the band, and
    the small fixes. Not chosen: marks on keys with a hold, a repeating
    layout hint. The strip is updated once, after these merge.
  - Snapshots: `.impeccable/critique/2026-12-24T23-00-00Z__strip-frames-{O,P}.md`.

- **2026-12-24: The reading cards and the small fixes (critique round
  eight), merged with Matt's approval** (branches `round-eight-fixes`
  and `round-eight`). Root causes first:
  - **"istoo hot"**: each letter is rounded to a whole pixel on its own,
    so a word space could lose a pixel at both ends. A space is now
    never rounded down (`TextEngine::layout`). It moves text by a pixel
    in most frames; it costs one specimen a letter ("Harbour Gazet…").
  - **The picker's chevrons** lay in the areas that close it: they scroll.
  - **The empty page's** lines were 17 px apart, less than a descender
    and a capital need: 20.
  - **The date** ran to 2 px from its card's edge because the clock kept
    its whole padding at the left: the spare room is shared.
  - **The missing afternoon**: the parts before noon were fixed as
    Morning, Evening, Tomorrow (Matt, 2026-12-05). Now Morning,
    Afternoon, Evening, so Home's morning no longer shows tomorrow.
  - DESIGN.md no longer quotes critique scores: reviewers read it.
  - **One grammar for the reading cards** (branch
    `agent-a4635381ce240015e`, merged into `round-eight`): "CPU 115°",
    the name before the number on one baseline and the bar under both,
    at every width; one fallback, the name over the number. Each size
    class had its own layout, and the compact ones moved the number up a
    row to make a line for the name. The limit's words are 4.7:1 on red
    and 8.1:1 on amber (they were 3.2 and 3.6). The network cards are as
    Matt approved them the same day.
  - What it costs, for Matt: Home's CPU is 22 px (it was 28), and the
    temperatures on a six-widget page 22 (26); value cards show no icon
    unless no number fits, though the window still offers one.

- **2026-12-24: Critique round nine**, reviewers Q and R, on those
  changes plus the reading's icon in the critical band: **26 and 26 of
  36**, no P0. Neither saw an earlier score first.
  - P1s: the band's GPU and RAM icons cannot be told apart from the seat
    (both; a blur at the seat's scale agrees), and the reading cards no
    longer show icons that would teach them; Home's clock and CPU take
    taps that nothing shows, and its lost CPU has no way on (Q); pages,
    layouts and holds must be remembered (R).
  - Every round since 2026-12-06 has scored 25 or 26, and recognition
    (H6) has stayed at 2.
  - Matt chose: merge the cards and the small fixes; the band's name in
    stacked letters in place of the icon, which did not merge; and a mark
    on what takes a tap or a hold, with the layout hint repeating until
    it is used. The last two with frames before they merge.
  - Snapshots: `.impeccable/critique/2026-12-25T02-00-00Z__strip-frames-{Q,R}.md`.

- **2026-12-24: The band's letters, the tap and hold marks, and the
  repeating layout hint, merged with Matt's approval** (branches
  `band-letters` and `agent-a241a8aaada4d711d`, merged into `round-ten`).
  - **The critical band** spells GPU, CPU or RAM down its 15 px in place
    of "!". Longer names, and any load, have a small icon over a short
    "!". The letters hold under a blur at the seat's scale; the icons are
    harder to tell apart.
  - **Marks**: a lit top right corner where a tap does something the card
    does not show; a bar on the left edge where a hold does something of
    its own. Both are read from what the engine does.
  - **No corner on a music card with skip keys** (Matt): it stood 3 px
    from the skip key and looked like that key's. The tap there still
    opens the player, unsaid.
  - **The layout hint** repeats after 1, 2, 4, 8 and 16 days, then every
    30, until the picker has been opened once. An owner who was shown the
    old hint is shown it again until then.
  - Known: by night the marks are 2.6:1; a warning flag at the strip's
    left end hides a hold bar there; whether 3.6 px of corner reads at
    the panel waits on Matt.
  - **A lost card whose own tap only shows a page** opens the settings
    window while it is lost (branch `lost-card-tap`; Matt, who also saw
    the cost first: on Home's 110 px card the chevron takes the room of
    the kept number and the time). Taps that do something still win.

- **2026-12-24: Critique round ten**, reviewers S and T, on main b36eee3
  (letters, marks, repeating hint, the lost card's tap): **26 and 27 of
  36**, no P0, one short of the target at best. Neither saw an earlier
  score first. T gives recognition (H6) 3, "a weak 3", for the marks; S
  keeps it at 2: they say that a card acts, not what it does.
  - P1s, each checked in the code: "Hold anywhere for layouts" is untrue
    where a hold does something of its own (Home's music card, Launch's
    Music key) (both); the alarm shows only the newest critical reading
    and one OK clears them all, its count never drawn (S); a key whose
    program does not start says nothing on the strip (T), and under
    systemd not always in the log, since the launcher's exit is dropped.
  - Matt chose all four fixes offered, with frames before they merge: a
    true hint, with the action named while a hold fills; every critical
    reading on the alarm; a failed key says so; and wording ("Tap one /
    Gaming", "limit" for two numbers, a recovered "RAM 80%" in red). His
    strip is updated once, after them.
  - Snapshots: `.impeccable/critique/2026-12-25T05-00-00Z__strip-frames-{S,T}.md`.

- **2026-12-25: The fixes from critique round ten, merged with Matt's
  approval** (branches `agent-a4cdb4e2910503dc0` and
  `agent-aa5dfbff5f597cf46`, merged as `round-eleven`). Root causes first:
  - **The alarm** named the newest critical reading while OK cleared the
    whole list. It now names all that fit, first come first, then "+2
    more"; OK (or a swipe) clears only what was shown for 0.5 s before
    the finger landed. One reading looks as it did.
  - **The hint** was fixed text. It is now worked out from what a hold
    does on the page: "Hold the clock for layouts" on Home, "anywhere"
    only where that is true, nothing where no card opens them.
  - **A hold says what it does** from 0.25 s, half way to armed, in place
    of the card's content: "Next track". Words on pressed and filling
    faces are 4.5:1 or better; the fill is fainter for it.
  - **A failed key**: the launcher's exit was dropped, and the daemon had
    no way to tell the engine. "Browser did not start" for 2 s. A program
    that starts and then exits with an error is not a failure.
  - **Wording**: the picker's title is always "Layouts"; "warn 167°"
    until critical, then "limit 194°"; "RAM back to 80%", not in red.
  - **Both default music holds are "next track"** (Matt): Launch's Music
    key played or paused. New layouts only; his own is unchanged.
  - What it costs: with two or more readings the alarm has no room for
    the limit or "check the fans"; an OK within 0.5 s of the alarm does
    nothing; a reading is hidden while its card is held.
  - Open: is 0.5 s right at the panel; a lone critical load on a card
    named "GPU" still says "GPU is too high"; an opener that starts and
    then finds no app says nothing.

- **2026-12-25: Critique round eleven**, reviewers U and V, on main
  a67f38b (the alarm, the hint, holds, failed keys, wording): **26 and 26
  of 36**, no P0. Neither saw an earlier score first. The faults these
  fixes were for are gone from the P1s; the total did not rise, though
  round ten's reviewers had estimated 28 to 29 for them. The
  eight reviews since 2026-12-24 have given 25, 26 or 27.
  - P1s: a failed key gives no cause and no way on (both); the marks say
    that a card takes a tap, never where it goes (U; V has it as a P2);
    a critical load's band is a gauge that cannot be read at the seat (V).
  - Both also: "Memory" on the alarm is "RAM" on the band and the name
    card; the band stays red beside "RAM back to 80%".
  - Fixed at once: a hold's words on a critical card were cream, 4.33:1
    where DESIGN.md says 4.5:1 at least. The test checked white, which
    was not what was drawn; it now measures the drawn card.
  - Snapshots: `.impeccable/critique/2026-12-25T08-00-00Z__strip-frames-{U,V}.md`.

- **2026-12-25: A way on from a failed key, one name for memory, and an
  import that names its commands** (branch `round-twelve`). Merged on
  Claude's decision: Matt, asked whether to merge the first two, said
  these are questions he should not have to be asked.
  - Beside "Browser did not start" stands a Settings key for 4 s; it
    opens the window at that key. Seen working on the rig, strip and
    window both. The failed key tapped again is tried again.
  - The alarm took the card's label as written ("Memory") where the card
    and the band say "RAM"; it now asks the same function they do.
  - A layout from a file that runs commands says which, once it is in:
    under the page in the window, and in `nexusctl import`. Imported on
    the rig through the real file dialog; two long commands and "1 more"
    wrap to two lines in the smallest window without covering anything.
  - The strip Matt uses still runs a01a5e1; these reach it with whatever
    his strip session leads to.

- **2026-12-25: A layout built from Empty on the rig, and what it found**
  (branch `empty-page`). Everything could be done from the window. Fixed:
  - On an empty page "Add a widget to this page" was drawn over the
    strip's own "Empty page / Add widgets in Settings": the daemon's
    frame has words there, and the button's fill was transparent. The
    button is now solid and stands below the page dots.
  - A new takeover showed the same button over its own hint, and the
    outlines of the page left behind. It takes widgets only once it is
    added, so it shows the hint alone.
  - A slider added first to one of several pages was refused in a layout
    file's words. The window now says what to do: "Add another widget
    first, then the slider".
  - Found on the strip, fixed after it (branch `end-card-padding`): the
    warning flag covered the first letter of a small reading card at the
    strip's end ("RAM"), because such a card gives half its padding to
    the number. A side at the strip's end now keeps its whole padding,
    flag or not. The price: such a number may be a step smaller than
    mid-page, and one 120 px lost card says "Lost" where it said "Lost
    10:53". No default page changed.

- **2026-12-25: Page names are gone from the strip** (branch
  `no-page-name`). Matt, from the seat: the strip looks good, but the
  names flashing in on every page will annoy its owner. The card covered
  the page just swiped to, for 1.5 s on each of the first 20. Removed
  whole, with its hold and its count: after a swipe or a band's tap the
  page shows at once with nothing over it. The layout's name after a
  switch, the layout hint and a critical band's reading stay.
