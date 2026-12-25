---
name: Nexus Open strip
description: The design system of the 640×48 touch strip, warm and friendly, built in crates/nexus-core
colors:
  ground: "#14110f"
  card: "#241e1a"
  key: "#4a3e35"
  key-top: "#65564a"
  track: "#3d342d"
  tick: "#7a6b5e"
  text: "#fbf1e3"
  text-2: "#d2c2ad"
  text-3: "#9c8c7c"
  fill: "#e6d6c0"
  warn: "#ffb23e"
  warn-surface: "#4f3612"
  warn-zone: "#6b4a1d"
  crit: "#d93425"
  crit-ink: "#ffffff"
  crit-deep: "#8a1d14"
  crit-zone: "#6e2a22"
  accent-default: "#b6a2ff"
typography:
  num-hero: { fontFamily: "Rubik", fontSize: "50px", fontWeight: 600, letterSpacing: "-0.5px", fontFeature: "tnum" }
  num-medium: { fontFamily: "Rubik", fontSize: "40px", fontWeight: 600, letterSpacing: "-0.4px", fontFeature: "tnum" }
  num-hero-banded: { fontFamily: "Rubik", fontSize: "40px", fontWeight: 600, letterSpacing: "-0.4px", fontFeature: "tnum" }
  num-banded: { fontFamily: "Rubik", fontSize: "36px", fontWeight: 600, letterSpacing: "-0.4px", fontFeature: "tnum" }
  num-compact: { fontFamily: "Rubik", fontSize: "32px", fontWeight: 600, letterSpacing: "-0.3px", fontFeature: "tnum" }
  num-second: { fontFamily: "Rubik", fontSize: "26px", fontWeight: 600, letterSpacing: "-0.2px", fontFeature: "tnum" }
  title-big: { fontFamily: "Rubik", fontSize: "26px", fontWeight: 560, letterSpacing: "-0.2px" }
  unit-hero: { fontFamily: "Rubik", fontSize: "22px", fontWeight: 560 }
  title: { fontFamily: "Rubik", fontSize: "20px", fontWeight: 560 }
  key-label: { fontFamily: "Rubik", fontSize: "18px", fontWeight: 560 }
  unit: { fontFamily: "Rubik", fontSize: "18px", fontWeight: 560 }
  body: { fontFamily: "Rubik", fontSize: "18px", fontWeight: 480, letterSpacing: "0.1px" }
  label: { fontFamily: "Rubik", fontSize: "18px", fontWeight: 560, letterSpacing: "0.2px" }
rounded:
  card: "10px"
  key: "9px"
  bar: "999px"
spacing:
  edge: "2px"
  gutter: "4px"
  pad: "9px"
  icon-gap: "6px"
components:
  card: { backgroundColor: "{colors.card}", rounded: "{rounded.card}", height: "41px" }
  crit-band: { backgroundColor: "{colors.crit}", textColor: "{colors.crit-ink}", rounded: "{rounded.card}", width: "15px", height: "48px" }
  crit-name-chip: { backgroundColor: "{colors.crit}", textColor: "{colors.crit-ink}", rounded: "4px", width: "15px", height: "30px" }
  card-warn: { backgroundColor: "{colors.warn-surface}", textColor: "{colors.warn}", rounded: "{rounded.card}" }
  card-crit: { backgroundColor: "{colors.crit}", textColor: "{colors.crit-ink}", rounded: "{rounded.card}" }
  key: { backgroundColor: "{colors.key}", rounded: "{rounded.key}", height: "33px", width: "44px" }
  bar: { backgroundColor: "{colors.track}", rounded: "{rounded.bar}", height: "5px" }
  open-mark: { textColor: "{colors.accent-default}", width: "8.5px", height: "14.5px" }
  tap-mark: { backgroundColor: "{colors.accent-default}", width: "11px", height: "11px" }
  hold-mark: { backgroundColor: "{colors.accent-default}", rounded: "{rounded.bar}", width: "3px", height: "21px" }
---

# Design System: Nexus Open strip

This is the strip's visual system, as `crates/nexus-core` draws it since
phase U3. Its frames are rendered by the shipped renderer from real
layouts and readings (`nexus_core::scenes`):
`cargo run -p nexus-core --example design_system -- <dir>`, and
`tests/frames.rs` holds them to it. Every number below is a named constant
in **one module**, `crates/nexus-core/src/theme.rs` (the media and alarm
geometry in `widget.rs`), and the names here are those names. **All sizes
are provisional**: the panel has not been measured (U0's legibility card
has not been read). When it has, change `theme.rs` and this file
together.

The structure is the one Matt chose at the U1 gate: pages of widgets the
user arranges and swipes between ("better cards"), with the by-context
direction's critical alarm, media scene and hero scale, and the instrument
direction's fixed-scale bar. The character is new.

## Overview

**Creative North Star: "Lamplight on walnut."**

A small companion that lives at the foot of the screen, like a clock on a
desk under a warm lamp: dark walnut ground, cream lettering the colour of
paper in lamplight, rounded pebble-soft cards, and one small enamel colour
(the accent, the user's choice) on the things a finger can move. It is
calm at rest and plain-spoken; when something is wrong it does not
whisper, it lights a whole card amber or the whole strip red.

It is not an instrument panel (no tapes of tiny segments, no monospace, no
uppercase labels), not gaming hardware (no neon, no glow-on-black, no
angular shapes), and not a toy (one sturdy face at real weights, no
mascots, no bouncy motion, no pastel rainbow). The three U1 mockups were
cool blue-black with an aqua accent; that look is gone. From C we keep the
structure and its good ideas: accent means touchable, page markers, zoned
bars, dashed "set up" cards, a distinct "no data".

**Key characteristics**

- Warm neutrals only: every grey leans brown (OKLCH hue about 60). Nothing
  blue-black.
- One face, Rubik, whose slightly softened corners carry the friendliness;
  numerals at weight 600, words at 480–560, sentence case everywhere.
- Rounded everything: cards 10 px, keys 9 px, bars and slider tracks are
  pills, thumbs are discs. No sharp corner on the strip.
- Icons from Phosphor: filled for things (CPU, cloud, speaker), bold
  outline for actions on keys (globe, folder, terminal) and for empty
  states.
- Cream is data, the accent is touch, amber and red are trouble. Nothing
  else has colour, except artwork.
- Plain words: "Nothing playing", "Add your town", "GPU is too hot".

## Colors

Warm, low-chroma browns and creams, with one user accent and two severity
colours that never come from the accent. Contrast ratios are WCAG, printed
by the example (`tokens.txt` beside the frames).

### Neutrals (fixed)

| Token | Hex | On CARD | On GROUND | Use |
|---|---|---|---|---|
| `GROUND` | #14110f | 1.1 | – | The strip between and around cards. Walnut, almost black. |
| `CARD` | #241e1a | – | 1.1 | Every widget's surface. |
| `KEY` | #4a3e35 | 1.6 | 1.8 | Raised key faces: two steps lighter than the card, so a key never looks like a reading. |
| `KEY_TOP` | #65564a | 2.3 | 2.7 | The 1 px lit top edge of a key. |
| `TRACK` | #3d342d | 1.4 | 1.5 | Empty part of bars, sliders and progress lines. |
| `TICK` | #7a6b5e | 3.2 | 3.7 | Scale ticks under a hero slider. (Inactive page markers and notches at rest until 2026-12-06: under 3:1 on the bar's rest zone, specks from the seat.) |
| `ZONE_REST` | #493f37 | 1.6 | 1.8 | A bar's warning and critical zones at rest: a step above TRACK. |
| `TEXT` | #fbf1e3 | 14.7 | 16.8 | Numerals, titles. Paper cream. |
| `TEXT2` | #d2c2ad | 9.5 | 10.8 | Second lines, labels, data icons. |
| `TEXT3` | #9c8c7c | 5.1 | 5.8 | Quiet words, "no data" dashes, lost readings; inactive page markers (`MARKER_INACTIVE`); a bar's limit notches at rest (`NOTCH_REST`, 3.15:1 on ZONE_REST, 3.7:1 on TRACK). |
| `FILL` | #e6d6c0 | 11.6 | 13.2 | A bar's fill when nothing is wrong. |

KEY and TRACK sit only 1.4–1.6:1 from CARD on purpose: they are surfaces,
told apart by shape (raised edge, pill) more than by tone. On the real
panel they may need to be lighter; that is a U0 measurement.

### Severity (fixed, never from the accent)

| Token | Hex | Contrast | Use |
|---|---|---|---|
| `WARN` | #ffb23e | 6.3 on WARN_SURFACE, 9.2 on CARD | Numeral, icon and bar fill of a warning card; warning page marker. OKLCH L 0.82, h 73. |
| `WARN_SURFACE` | #4f3612 | – | The whole card's surface at warning: brighter than CARD (L 0.35 vs 0.24). |
| `WARN_ZONE` | #6b4a1d | – | The warning zone on a bar's track, once its reading is near or past its first limit (The bar). |
| `CRIT` | #d93425 | 4.7 with CRIT_INK | The whole card's surface at critical; the whole strip in the alarm. L 0.58, h 30. |
| `CRIT_INK` | #ffffff | 4.7 on CRIT | Everything drawn on CRIT: numerals, icons, the bar fill, the OK key face. |
| `CRIT_DEEP` | #8a1d14 | – | The empty track on a critical card. |
| `CRIT_ZONE` | #6e2a22 | – | The critical zone on a bar's track, likewise. |

### The accent (the user's colour)

The accent marks what a finger can act on: the primary key's face (play
and pause, OK is the exception), slider thumbs and fills, glyphs on keys,
the dashed "set up" outline and its words, the chevron on a card with
nothing to show that opens the settings window (A card with nothing to
show is a key), the corner and the edge that mark a tap and a hold
(Marks for taps and holds), the medium media card's
play/pause key (the whole card is the key it labels), the rim
of a partial takeover that holds a control, and the rim of anything
pressed. **It never fills a card, never colours a reading, never colours
a page marker, and never colours information**: the volume change
("+15"), the artist, the times, the progress line and a slider's number
(even while dragged; the held thumb shows the finger) are all in the
text ramp. A partial takeover that holds no control is rimmed in
`KEY_TOP`, not the accent.

The user picks any colour (a setting, `accent`). Only its **hue** is used,
and its chroma is capped; every role's lightness is fixed, in OKLCH:

| Role | Field | OKLCH L | Chroma | Use |
|---|---|---|---|---|
| base | `Accent::base` | `ACCENT_L` 0.80 | min(user, `ACCENT_C_MAX` 0.15) | Key faces, thumbs, dashed outline |
| ink | `Accent::ink` | = GROUND | – | Glyphs on `base` (always dark: 9.7–10.2:1 on the four accents) |
| text | `Accent::text` | `ACCENT_TEXT_L` 0.84 | min(user, 0.12) | Accent words and icons on a card (9.8–10.2:1 on CARD) |
| fill | `Accent::fill` | `ACCENT_FILL_L` 0.66 | min(user, 0.12) | Slider fill: a step darker so a long fill stays calm; the marks for a tap and a hold at rest, for the same reason |
| soft | `Accent::soft` | `ACCENT_SOFT_L` 0.38 | min(user, 0.07) | Pressed key faces, the halo of a held thumb |

Below `ACCENT_GREY_C` (0.02 chroma) the user's colour counts as grey and
every role is a warm grey at the same lightness. Out-of-gamut results lose
chroma (hue and lightness kept) until they fit sRGB. Code:
`Accent::from` and `from_oklch` in `theme.rs`.

**No accent in amber or red's hues.** A hue from `ACCENT_AVOID` 15° to
105° (OKLCH) is moved to the nearer end of that band before the roles are
made: from a little under CRIT (h 30) to 32° past WARN (h 73). So an
apricot pick is drawn as a pink and a marigold pick as an olive yellow,
and nothing the accent touches can be read as a warning. (The U2 frames
drew apricot and marigold as asked; the review read a marigold slider
beside a warning card as a second warning, open question 9.) The band
first ended at 98°, but a marigold snapped there still read as amber's
mustard cousin beside a warning card.

Presets, which the `accent` setting also takes by name, all outside the
band: `lilac` (the default), `sky`, `teal`, `mint`, `rose`, `lemon`.

| Accent | User picks | base | text | fill | soft |
|---|---|---|---|---|---|
| **lilac (default)** | #b6a2ff | #c0b0fe | #ccc1fe | #9583d5 | #443b64 |
| sky | #5fb4ff | #86c4fe | #a0d0fe | #5098d8 | #204566 |
| teal | #4fd1c5 | #54d5c9 | #63e3d6 | #09a89d | #014d48 |
| mint | #7ad9b0 | #75d4ab | #82e1b8 | #46a780 | #144e38 |
| rose | #ff8fb1 | #fe9cb8 | #ffb1c6 | #cd718d | #603140 |
| lemon | #d8e04a | #c0c745 | #ccd373 | #949938 | #434614 |
| apricot pick, moved | #ff9a62 | #ff9fa6 | #ffb3b8 | #d1717a | #623236 |
| marigold pick, moved | #ffc53a | #ccc23b | #d6cf6e | #9d9631 | #484411 |

**Why lilac by default.** The world is warm brown and cream; a warm accent
(peach, coral, gold) would sit between the two severity hues and blur them,
and green reads as "healthy". Lilac is the complement of the walnut: it
stands out on every card without meaning anything about the machine, it is
gentle rather than gamer-neon, and no part of the system uses its hue.

### The severity rule (holds for any accent)

Severity never relies on hue alone, so an accent near amber or red cannot
be mistaken for it:

1. **Area.** Warning turns the reading's **whole card** WARN_SURFACE and
   critical turns it **solid** CRIT. The alarm turns the **whole strip**
   CRIT. The accent is never allowed on more than a key or a thumb, so no
   accent shape is ever card-sized.
2. **Brightness.** A critical card is the largest bright area on the strip
   with white figures; a warning card's surface is lighter than every
   normal card. The accent's lightness is pinned (L 0.80), so it can never
   outshine CRIT's area or reach CRIT_INK white.
3. **What changes colour.** Readings (numerals, bars, their icons) change
   colour only for severity. The accent is never applied to a reading, so
   an amber numeral can only mean "warning".
4. **Page markers** for another page in trouble change their own
   marker: coloured and longer, a critical one longest (`MARKER_W_WARN`,
   `MARKER_W_CRIT`). At the strip's end on that page's side a warning
   stands a flag, one short "!", and a critical reading a **band** of
   CRIT the strip's whole height with the reading's name down it, the end card
   narrowed beside it: a warning and a critical reading differ by area
   and shape as well as hue (Page markers). The current page's marker
   stays cream: its trouble is on its own cards, in view.

Proof: `accent-marigold-severity.png` puts a marigold pick's play key and
slider beside a warning card and a critical card. The key is a 44 px key
with a glyph; the warning is a whole amber card with amber figures. With
the hue moved, the slider fill is olive, not amber: they now differ by
colour as well as by place.

## Typography

One face: **Rubik** (variable, wght 300–900, OFL; google/fonts
`ofl/rubik` v2.300, `assets/fonts/Rubik.ttf`). Its softened corners and
round bowls are the friendliness; its figures are sturdy and open (the
3, 5, 6, 9 do not close up at 32 px). Tabular figures (`tnum`) on for
every numeral, so a ticking value does not shift. Sentence case only; no
uppercase labels, no letter-spaced caps.

Every size is a constant in `theme.rs`. Cap height is 0.70 em; at about
128 px per inch one pixel is 0.198 mm.

| Constant | Size | Weight | Tracking | Cap height | Role |
|---|---|---|---|---|---|
| `NUM_HERO` | 50 | 600 | −0.5 | 35 px, 6.9 mm | Hero numerals with no bar below (clock, weather, slider), the alarm's reading. B's scale. |
| `NUM_MEDIUM` | 40 | 600 | −0.4 | 28 px, 5.5 mm | Medium numerals with no bar below (clock, weather), weather at compact. |
| `NUM_HERO_BANDED` | 40 | 600 | −0.4 | 28 px, 5.5 mm | Hero numerals with a bar band below (value, load, memory): a step under `NUM_HERO` so the bar can run the whole card. |
| `NUM_BANDED` | 36 | 600 | −0.4 | 25 px, 5.0 mm | Medium numerals with a bar band below (values, network at hero). |
| `NUM_COMPACT` | 32 | 600 | −0.3 | 22 px, 4.4 mm | Compact numerals; the medium slider's number. |
| `NUM_SECOND` | 26 | 600 | −0.2 | 18 px | A second reading on the first's line; the upload rate at hero. |
| `NUM_SECOND_TIGHT` | 22 | 600 | −0.2 | 15.5 px | A compact reading after its name from a 106 px zone (six widgets on a page; Home's CPU, 110); System's network rate. |
| `NUM_SECOND_SMALL` | 20 | 600 | −0.2 | 14 px | The least a reading is after its name (a 102 px zone), and the most it is under it. |
| `NUM_SECOND_NAMED` | 18 | 600 | −0.2 | 12.6 px | A second reading under its own name ("load" over "6%"; open question 16): a step under `NUM_SECOND_SMALL`, so its figures clear the name. |
| `TITLE_BIG` | 26 | 560 | −0.2 | 18 px | The track title in the now-playing takeover. |
| `UNIT_HERO` | 22 | 560 | 0 | | "%" after a hero numeral. |
| `TITLE` | 20 | 560 | 0 | | Track title, weekday, weather condition, alarm headline, compact slider number. |
| `KEY_LABEL` | 18 | 560 | 0 | | Key labels; the short words on compact "set up" cards. |
| `UNIT` | 18 | 560 | 0 | 12.6 px, 2.5 mm | "%", "kB/s" after a numeral, on its baseline. |
| `BODY` | 18 | 480 | +0.1 | 12.6 px, 2.5 mm | Artist, date, second lines, hints, weather's range. |
| `LABEL` | 18 | 560 | +0.2 | 12.6 px, 2.5 mm | Reading names, times ("1:37 / 5:18"), "warn 167°", the change "+15". |
| `TEXT_FLOOR` | 18 | | | | Nothing is smaller, with no exception: every style (`theme.rs`'s `no_text_is_below_the_floor`) and every piece of text every frame draws (`widget.rs`'s `no_drawn_text_is_below_the_floor`). |

**No exception to the floor** (*changed 2026-12-06*, the second fresh
critique). The `next-parts` forecast's part names had been the one
text under `TEXT_FLOOR`, at 14 px (`PART_LABEL`) and 12 px on Home
(`PART_LABEL_SMALL`), on the strength of U0's legibility card, which
Matt read at 10–12 px words from his seat. Both reviews found them the
hardest words on the strip. They are `LABEL` 18 now: dropping the rain
gauge's lane from each column (rain is a bar under the figures now,
see Forecast) and putting the sentence over two lines leaves three 18 px
columns room in Home's 444 px zone. The floor test had not caught them
because they were kept out of `TEXT_STYLES` as a documented exception
and asserted only against `WORDS_READ` 12; that list and that bar are
gone, and a second test reads the size of every piece of text every
golden frame and forecast sheet draws, so a style left out of the list
cannot slip under the floor again.

**Secondary text is 18 px, provisionally.** The U3 review found 15–17 px
(2.1 mm caps) small for 60 cm, so every secondary style went to 18
(2.5 mm caps). That is the reviewer's ask, not a measurement: U0's
legibility card has not been read on the panel, and 18 may move. Where
18 does not fit at its old place, and what gives:

- A reading card shows its name's first word ("CPU" of "CPU load", the
  "%" says load) when the whole name does not fit before the widest
  value, whatever the value, so the name does not change as the reading
  climbs (Reading cards).
- Medium weather closes its range up ("61°/49°"), and leaves it out
  before it would be cut.
- A hero media card shows only the elapsed time ("1:37") when the
  artist would be cut by "1:37 / 5:18", measured against the artist
  even while paused, so pausing does not change the times, and for the
  times' widest ("8:88 / 5:18"), so the seconds do not. The elapsed
  time goes too when it would leave the artist less than
  `MEDIA_ARTIST_MIN` 40 px.
- A seek slider's "9:26 / 43:12" drops "/ 43:12" where it does not fit
  (a medium card shows "9:26"), takes the next style down (`TITLE` to
  `BODY` at hero), then goes; the compact media card's elapsed time does
  the same from `TITLE`. Chosen for the track's widest elapsed time, so
  the form is fixed for the track, not changed at ten minutes. See
  Numbers are never cut.
- The empty music sleeve is 27 px at compact and medium (31 at hero),
  and the hint is "Play something" at every width that shows one.
- A medium rate card uses two rows, each rate with its unit, under
  about a 290 px zone, where both rates side by side at their widest
  do not fit (see Size classes). Up had no unit when it shared down's
  ("↑3"); since critique round seven every rate says its unit.

The numeral is always the primary element; everything else backs it up.
"°" is part of the numeral; the unit letter (F or C) is not shown: it is
the owner's setting, and the hero card's "warn 167°" uses the same unit.
"%" and rates' units are a size smaller, on the same baseline.

Rubik has no TrueType hinting program (`fpgm`), unlike the shipped text
choices; it is used at 14 px and up only, where the unhinted outline is
clean in the frames. Whether it holds on the panel is a U0 check.

## Layout

### The strip

| Constant | Value | Meaning |
|---|---|---|
| `STRIP_W`, `STRIP_H` | 640, 48 | The panel. |
| `SAFE` | 2 | Rows and columns the bezel or angle may hide. Nothing essential in rows 0–1 and 46–47; card fills may run into them. |
| `EDGE` | 2 | Space at the strip's ends. |
| `GUTTER` | 4 | Space between cards (ground shows through). |
| `CARD_Y`, `CARD_H` | 6, 41 | Cards span rows 6–46. Rows 1–4 hold the page markers (their top row is a `SAFE` row: see Page markers); row 5 is clear. |
| `PAD` | 9 | Inner padding at a card's sides. |
| `ICON_GAP` | 6 | Between an icon and its numeral. |

Baselines (strip rows): `BASE_HERO` 44 (50 px numeral, ink rows 9–44),
`BASE_MEDIUM` 41 (40 px, ink 13–41), `BASE_COMPACT` 36 (32 and 36 px
numerals above a bar band, clear of the limit notches: every reading's
numeral at every width, Reading cards), `BASE_NAME_ABOVE` 20 (a name over
its number), `BASE_LINE1` 24 and `BASE_LINE2` 42 for two
lines of text (descenders end at row 45).

A layout's widths are **zone** widths, and add up to 640 or less: each
zone holds its card inset `CARD_INSET` 2 px on both sides, which makes
the `GUTTER` between cards and the `EDGE` at the ends. A 128 px zone
draws a 124 px card. The widths below are cards unless they say zones.

### Size classes

By the widget's width: **compact** up to `COMPACT_MAX` 149 px, **medium**
150 to `MEDIUM_MAX` 299, **hero** 300 and up. Two widgets add detail inside
a class: a key shows its label from `KEY_LABEL_MIN` 96 px, and media shows
prev and next beside play/pause from `MEDIA_KEYS_MIN` 400 px. More width
always shows more or shows it bigger, and a bar is never shorter in a
wider card (a hero reading trades `NUM_HERO` for `NUM_HERO_BANDED` so
its bar can run the card: 290 px at 312, against 178 at 200; a second
reading joining from 150 px takes its share of the
first's size and bar); nothing is drawn narrow with empty
card beside it (content centres in its room when it has spare width).

| Widget | Compact (≤149) | Medium (150–299) | Hero (≥300) |
|---|---|---|---|
| Clock | 10:53 at 32, centred | 10:53 at 40 + "Sun" / "Nov 22", the pair centred, `CLOCK_EDGE_MIN` 3 from either end at least | 10:53 at 50 + "Sunday" / "November 22" |
| Value (temperature), load, memory | "CPU 115°" over its bar, as every reading card (Reading cards): 20 px from a 102 px zone, 22 from 106 (Home's 110), 26 from 116, 28 from 120, 32 from 130, 36 from 139; a percentage is a little wider ("RAM 100%": 20 from 112, 28 from 127). Narrower, the name over the number at 20 | "CPU 115°" at 36; the bar the whole card | "CPU 115°" at 40 and, at the right end of its bar, the limit the reading is nearest ("warn 167°"; "limit 194°" once critical); the bar the whole card |
| Value + second reading | as compact (second hidden) | "CPU 115°", and at the right "load" over "6%" at 18, each over its own bar: the first at 28 from a 188 px zone (System's 192), 32 from 198, 36 from 207; "load 6%" on the first's line from 259. Under 170 both names go over their numbers | the same with the limit before the second: "load" over "6%" (the first at 36 in a 312 px zone), "load 6%" on the line from 366 |
| Network rate | ↓ + 12 kB/s, sized for the widest rate on its scale ("888 MB/s"), at the largest step that fits on one line (20 / 17 at 124 px); narrower, ↓ and the number at 20 over its unit ("↓ 8" over "kB/s", number first as everywhere: the 106 px zone); log bar. With no reading yet, ↓ and the dashes on one line at 20 / 17. Lost, the last rate kept with its unit in TEXT3 a row up (at 20 with its arrow, at 18, then at 18 without the arrow: laid out for the kept rate, which no longer changes), "Lost 10:41" (or "Lost") where the bar was, as a value card says it; where not even that fits beside the mark (a 106 px zone and narrower, "512 kB/s"), the arrow and the word alone, since a number is never shown without its unit | ↓12 kB/s and ↑3 kB/s, each with its unit, side by side where both fit at their widest ("888 MB/s": down at 32, up at 26, 22 or 20; from about a 290 px zone), else two rows at 20, each with its log bar beside it. Laid out for the widest, so the card never flips between the two, nor a bar moves, as the rates change. No number now: the rows kept (lost) or dashes, in TEXT3, and why where the bars were ("Lost", "No reading") | ↓12 kB/s at 36 + ↑3 kB/s at 26, laid out for the widest; two log bars. No number now: both a row up at `BASE_KEPT` (28 and 22), kept or dashes, and why under the down rate where its bar was ("Lost 10:41", "No reading yet") |
| Weather | icon + 58°, sized for "888°": 40 / 26 on `BASE_MEDIUM`, the medium clock's; then `COMPACT_STEPS` (32 / 22 at 124 px, 28 / 22 at 107) on `BASE_COMPACT`, the readings' (*changed 2026-12-24*: all stood on 41), half a pad at the sides; narrower, the icon above a 20 px number | icon + 58° at 40 + "Cloudy" / "61° / 49°" | icon 30 + 58° at 50 + condition / high and low |
| Media | play/pause key + elapsed + progress line. The time and line run from `ICON_GAP` past the key to as far into the right padding as the key stands in the left (6 px), so "1:37" fits a 107 px zone; a long track whose time does not fit there (laid out for "43:12" or "2:10:00") shows its whole minutes over "min" at `LABEL`, "9" / "min", the line under both (`MINUTES_LINE` 40); no time is ever cut | artwork + title / artist + a raised `MEDIA_KEY_W` 36 × 33 play/pause key at the right, `PAD` in from the card's edge, accent-filled (the whole card is the hit zone; the key says so). A title too long for its line at `TITLE` takes the artist's line too: at `LABEL` over two lines as a headline is set (whole words on the first, the second cut by `fit`; no marquee), and the artist goes: the title says which song ("Weird Fishes / Arpeggi" was "Weird…" over "Radiohead") | artwork + title / artist + times + play/pause key; from 400 px prev and next too |
| Slider (volume) | icon + "40%" at 20; full-width track and thumb | icon + 40% at 32 + track and thumb | icon + 40% at 50 + track with 0–100 ticks |
| Key | icon (label from 96 px) | icon + label | icon + label + second line ("Hold for a new window") |
| News | the whole card a key: newspaper `ICON_KEY` 22 in the accent + the headline's age ("12 min") at `TITLE` 20, centred; no headline, which would be two words at this width | the whole card a key: the headline alone, over two lines at `LABEL` 18 in TEXT (baselines `NEWS_BASE1` 23.5 and `NEWS_BASE2` 41.5), as many whole words as fit on the first, the second cut by `fit`; one line with nothing under it is centred (`NEWS_BASE_ONE` 33). About 30 characters at 200 px | the same two lines; after the headline's end on line two, `NEWS_FROM_GAP` 12 px on, the newspaper at `ICON_SMALL` 17 in the accent + "Harbour Gazette · 12 min" in TEXT2, when it fits there; else left out. About 60 characters at 320 px, 80 at 440, 100 at 512 |
| Forecast | two lines: the weather to come (`BODY`, TEXT, "Rain", "Dry") over the icon (17) and when ("15:00", "6 PM") or for how long ("all day", "tonight"), the time at the largest of 22, 20, 18 that holds the widest time beside the icon; narrower, the two lines without the icon; where the word does not fit, the icon over a 20 px time; else the icon alone. The same for every `show` (*changed 2026-12-06*, critique round seven: the icon and a bare "15:00" said neither what nor whether it starts or stops) | `hours` / `days`: as many fixed columns as fit (two hours or one day at 200 px); `next`: icon 26 + the sentence at `TITLE` 20 on one line when it fits, else "Rain from" (`BODY`) over "15:00" (`LABEL`) | `hours` / `days`: three to eight columns; `next`: icon 30 + the sentence at `TITLE_BIG` 26, centred; `next-parts` (the default): the sentence and three part columns from a 439 px zone, else as `next`. See Forecast below |

Frames: `specimen-*.png` draws every widget in zones of 128, 200 and
312 px (cards of 124, 196 and 308) in each state.

#### Reading cards

*Changed 2026-12-24.* Every card that shows a reading over a bar (a
value: a temperature, load, memory) has **one grammar, at every width**:
its **name, then its number, on one baseline (`BASE_COMPACT` 36), and
its bar under both**. "CPU 115°", "RAM 31%". `Pen::readings` draws them
all. System had named its readings four ways on two baselines (before
the number, over it, under it beside the bar, and by an icon), so the
eye had to find the name again on each card.

- **The name replaces the icon.** An icon stands only for a second
  reading with no `second_label`, and alone on a card too narrow for any
  number (under about a 55 px zone; 64 for a percentage). So a value
  card's `icon` shows only there. The name is the widget's label, else
  the signal's short name (`layout::card_name`).
- **A number is never shown without its name**, at any width.
- **One word per reading.** Memory is "RAM" at every width: "Memory" is
  71 px and leaves a 128 px zone no room for "100%". The label "Memory"
  that the bundled layouts give it counts as the signal's own name; any
  other label the owner wrote is kept. A longer name that does not fit
  gives its first word.
- **A rate card is not one of them.** An arrow is not a name, and
  "888 MB/s" is far wider than "212°", so it keeps the layouts Matt approved:
  one line on the same baseline where it fits (System's), else the number
  over its unit, or two rows (Size classes, and below).
- **The numeral gives way first**: 40 (hero), 36, 32, 28, 26, 22, 20
  (`NUM_STEPS`), the largest that holds the widest reading ("212°",
  "100%") after the name, never the value now, so nothing
  moves or goes as it changes. On a compact card the padding goes from 9
  to 4.5 px, as the compact weather's does, before the numeral takes a
  step; but never on a side at the strip's end, where the edge flag stands
  (`half_pads`, *2026-12-25*: the flag covered the "R" of "RAM"). Such a
  card may be a step smaller than the same card mid-page.
- **One fallback: the name over the number**, both from the bar's left
  edge, the number at 20 (18 at the narrowest) on the same baseline. It is
  used where 20 px does not fit after the name: under a 102 px zone for a
  temperature, 112 for "RAM". Over and not under: a name
  under the number needs the number a row up, off the baseline, which is
  what this replaced.
- **A second reading follows the same order where it fits**: "load 6%" on
  the first's line from a 259 px zone (366 with a limit). "CPU 212°" and
  "load 100%" after each other need 200 px with both numbers at 20, and
  System's cards have 170, so there it takes the fallback: "load" over
  "6%", from its own bar's left edge. The first steps down for it.
- **The limit** ("warn 167°", hero cards) stands on the same baseline at
  the right end of the first reading's bar. Its words say which of the
  two it is: **"warn 167°"**, the lower, where the card turns amber,
  until the reading is critical; then **"limit 194°"**, the number the
  alarm calls "its 194° limit" (a card with a `crit` alone says it
  throughout). *Changed 2026-12-25:* both were "limit", so the limit
  seemed to move as the reading rose. "warns at 167°" is 127 px against
  the 88 of "limit 167°", and on a 312 px card with a second reading it
  took the number from 36 px to 22; "warn 167°" is 93 and leaves it as it
  was (at 300 px, the narrowest hero, a three-figure one goes from 32 to
  28). Its words are TEXT3 on a calm
  card (5.1:1), the label's colour on a warning one (8.1:1) and CRIT_INK
  on a critical one (4.7:1); they were 3.6:1 and 3.2:1, hardest to read
  when they mattered.
- **No number now** (lost, or none yet): the same order a row up
  (`BASE_KEPT` 28), and under it, where the bar was, why (`BASE_STATUS`
  43), the same at every size; see States. It is the one case off the
  baseline: the word needs the line.
- **The baseline is the readings'**, and a compact weather's at 32 px and
  under. Numbers with no bar under them are centred on their card instead:
  the medium clock and Home's 40 px weather share 41, five rows under
  Home's CPU (13 before). The bar takes those five rows.

- **A name's tail stands clear of the bar.** The baseline is set for
  figures, which have no tails, four rows over the bar; the "g" of
  "Living" at `LABEL` is four rows long and stood on it. A word on that
  line is raised by what its own ink needs (`Pen::word_base`, measured
  from the glyphs, so for any face and script): to end above
  `FLOOR_COMPACT` 38, two clear rows over the bar and level with the top
  of its notches, and on a lost card above `FLOOR_KEPT` 29, one over the
  word under it. "Living" is two rows up (three when lost); a name with
  no tail, as all in the bundled layouts, does not move. One clear row
  over the bar still read as joined. A name over its number cannot rise
  (its capitals are a row under the card's edge), so there a tail still
  meets the figures: "Living" over "120°" in an 84 px zone.

What it costs, measured: Home's CPU is 22 px, where it was 28 with its
name under it; after the name, 28 needs a 120 px zone. The 10 px cannot
come from the media card beside it: under 194 px (2 less than it has)
its "Nothing playing" is cut, and that is Home whenever no music plays.
The owner's 106 and 107 px temperatures are both 22 (26 before): 4 px
between a name and its number, not 5, keeps the two the same size.
System's memory keeps 28, beside the CPU's and GPU's.

Not taken: the name in the bar band under every number (26 or 28 px
numerals down to a 104 px zone, but on row 28, 13 rows over Home's clock,
with the bar cut to 36 px); the name over every number (one form at every
width, but 20 px at most on every card).

Frames: `default-p3-system`, `default-p1-home`, `live-p1-*` (six widgets
on a page), `narrow-values` (one temperature at 125 to 41 px),
`name-tails` and `name-tails-lost` (names with a tail),
`overflow-sweep-load` and `-memory` (each at its worst value at 124 to
96 px), `specimen-value-*`, `-value2-*`, `-load-*`, `-memory-*`.
Tested: `every_reading_card_has_one_grammar_at_every_width`,
`a_names_tail_stands_clear_of_the_bar`,
`numerals_on_one_page_share_a_baseline`,
`the_limit_reads_on_every_card`.

**Compact rate and weather cards** are laid out for their widest too
(provisional, 2026-11-22). A rate is laid out for "888" in its longest
unit ("MB/s", up to the scale's 1 GB/s); where that does not fit on one
line even at 20 / 17, the arrow and the number go above the unit ("↓ 8"
at `RATE_STACK_BASE` 21 over "kB/s" on `BASE_COMPACT`; *changed
2026-12-06*, critique round seven: the unit over the number read as a
heading over a count). The unit is never shortened: "12 kB" (no "/s")
would read as an amount, not a rate, so no shorter form is unambiguous.
Weather is laid out for "888°" (a hot day in °F; "-88°" is narrower).
Frames: `live-p1-rate` ("512 kB/s" in the owner's 106 px zone),
`overflow-sweep-rate`, `-load`, `-memory` and `-weather` (each at its
worst value in zones of 124, 112, 106, 102, 100 and 96 px),
`overflow-sweep-rate-lost` (512 kB/s lost in the same zones: kept at 124
and 112, the arrow and "Lost" from 106 down).

### Forecast (provisional, 2026-11-22; the default chosen by Matt, 2026-12-05)

The `forecast` widget shows the weather to come from the one Open-Meteo
request the weather card uses (`nexus_core::forecast`). `show` picks one
of four designs; all four share the weather card's states (no data:
the cloud with a slash and "No forecast yet" (the weather card beside
it says "No weather yet"); lost or 45 minutes old:
the cloud with a slash, its name "Forecast" in TEXT3 over "Lost 9:30"
(or "Lost") in TEXT2, the words every card uses, the old hours left
out because they are past; compact, the icon and "Lost" alone; not set
up: "Weather / Add your town"). It is information: flat card, no accent, a tap does nothing
unless the layout gives it a `tap`, and there is no long press, since
no widget changes its own settings by touch.

- **`next-parts` (the default).** The next change in words and three
  small columns for the parts of the day to come. See Next change and
  parts below.
- **`next`.** The next notable change in the next 12
  hours, in words: "Rain from 15:00", "Clearing by 18:00", "Snow
  tonight", "Dry all day". Icon 30 and the sentence at `TITLE_BIG` 26,
  centred, at hero; at medium the icon 26 and the sentence at `TITLE`
  on one line when it fits, else two 18 px lines. The time follows the
  clock setting and is never cut.
- **`hours`.** One column every three hours, at the clock's 3-hour marks
  (12:00, 15:00 …), eight published: the hour (`LABEL`, TEXT2) over the
  condition icon (17) and the temperature (`NUM_SECOND_SMALL` 20, TEXT).
  Every column is the same width, laid out for the widest hour ("88:00"
  or "88 PM") and temperature ("888°" in °F, "-88°" in °C), each line
  centred in it, and as many as fit are spread over the card: 2 at 200
  px, 4 at 312 and on Home's 444, 8 at 640 (as the frames show them).
- **`days`.** The five days after today, one column each: the short day
  name and the icon, over the high (TEXT) and the low (TEXT2), both at
  20. Today is skipped: the weather card beside it already has today's
  high and low. 1 at 200 px, 2 at 320, 3 at 440, 5 at 640.

**Rain chance is a bar, not a figure.** From 30 % (`RAIN_SHOWN`,
where the column's icon shows rain too) a column carries a bar under
its icon and temperature, `FORECAST_RAIN_H` 3 px tall from row
`FORECAST_RAIN_Y` 43 (a row clear of the icon, a row inside the card's
edge), as wide as the column's figures at their widest, filled from the
left on a fixed 0–100 % scale, in FILL on TRACK. Every column's bar is
the same length, so read across the columns they draw where the rain
is and how likely, at a glance. A figure ("60%") did not fit: an hour
and "100%" side by side need about 108 px a column, and a third line
of text does not fit in 41 px. *Changed 2026-12-06* (the second fresh
critique): it was an upright pill 4 px wide at each column's left, and
between columns it read as a divider, not a gauge. Lying flat under the
figures it cannot, and the lane it kept in every column (9 px) is given
back: more columns fit (hours: 4 on Home's 444 and in 312 px, 8 across
the strip).

**The bars have a key: a drop** (`icons::DROP`, `FORECAST_DROP` 10 px,
TEXT2), once per card, at the bars' row just before the first bar drawn,
so it never stands by a dry column. It stands in the gap before that
column (the one before it is dry, so has no bar there) and takes no room
from the columns; where the gap is too narrow, that bar starts after it.
*Changed 2026-12-06*
(critique round seven): the bars had no key, and from the seat a bar
under 12° could be read as the temperature's own gauge. The drop is
the one glyph every weather app draws for "chance of rain"; a word
("Rain") would not fit at the bars' 3 px row.

**Why `next` was the default** (2026-11-22, until Matt chose
`next-parts`). From the seat it is the one that reads
at once: one fact, at 26 px (the hours and days are 18–20 px figures,
seven pairs of them at 640), and it answers the question a glance at the
weather asks ("do I need a coat later?") without adding anything up.
It is also the calmest: it changes a few times a day, not every 15
minutes. It works at every width, down to "Rain" over the icon and "15:00" in
a 106 px zone. Hours and days stay one `show` away for those who plan.
Provisional: Matt to choose by looking at the frames below, or at the
whole sheet (`cargo run -p nexus-core --example forecast_sheet -- DIR`
writes every variant at 200, 320, 440 and 640 px, and on Home, at 3×).

**The rule for the next change** (`forecast::next_change`), hour by
hour over the next 12 hours. An hour is wet when its WMO code says
something falls (drizzle, rain, snow, storms) at a chance of 30 % or
more. Dry now: the first wet hour is the change, "{Rain} from 15:00",
or "{Snow} tonight" when it is day now (06:00 to 17:59, by the clock,
not sunset) and that hour is night; no wet hour, "Dry all day" (by day) or "Dry tonight". Wet now:
the first dry hour followed by another dry hour (or ending the window)
is "Clearing by 18:00", so one dry hour between showers is not
clearing; none, "{Rain} all day" or "all night". The source publishes
it as a key ("rain-from") and the hour; the words are made on the
strip, in `forecast::Change::words`, the one place to translate them,
with the time as the clock setting writes it. A compact card says it
in two parts (`forecast::Change::compact`): the kind of weather over
the hour it starts ("Rain" over "15:00"), "Dry" over the hour it
clears, else the sentence's own two parts ("Snow" over "tonight",
"Dry" over "all day").

An hour column's icon is the worst weather that falls in its three hours
(so rain at 13:00 shows on the 12:00 column), else the weather at its
hour; its rain chance is the highest of the three.

Frames: `forecast-hours`, `-days`, `-next` (128, 200 and 312 px: the
compact form in the 128), `-hours-wide`, `-days-wide`, `-next-wide`
(640), `forecast-compact` and `-compact-12h` (128 down to 62 px: the
two lines with the icon, then without it, then the icon over the time,
then the icon alone),
`forecast-home-*` (beside the clock and the weather on Home),
`forecast-not-set-up`, `-no-data`, `-lost`.

#### Next change and parts (`next-parts`, the default, 2026-12-05)

Matt's choice, in his words: "Next change + 3 parts. One card shows the
next change in words AND three small columns: morning, evening,
tomorrow." Provisional in its details, which are Matt's to overturn.

- **What shows.** The sentence of `next` on one line at the left
  ("Rain from 15:00"), with no icon (the columns carry the weather);
  beside it three columns like the hours': the part's name (`LABEL`,
  TEXT2) over its icon (17) and temperature (TEXT), the rain bar under
  them from 30 %. Where one line does not fit (Home), the sentence goes
  over two, as the `next` card's medium form: "Rain from" (`BODY`) over
  "15:00" (`LABEL`). Each line is centred in its column's fixed box, and the columns
  spread over the room right of the widest sentence.
- **Which parts** (`forecast::parts`, by the place's local hour):
  before 12:00 "Morning", "Afternoon", "Evening" (it was "Morning",
  "Evening", "Tomorrow" until 2026-12-24: "Rain from 15:00" stood beside
  no afternoon); 12:00 to 17:59
  "Afternoon", "Evening", "Tomorrow"; from 18:00 "Tonight", "Morning",
  "Afternoon". The periods: morning 06–12, afternoon 12–18, evening
  18–24, night 00–06; tonight is the evening's rest and the night after
  it, to 06:00. Before 06:00 the morning is the one about to start and
  the night under way is not shown. After 18:00 tomorrow's morning and
  afternoon are "Morning" and "Afternoon", not "Tomorrow AM" / "PM":
  they follow "Tonight", which says whose they are, and "Tomorrow AM"
  (about 120 px at 18 px) leaves no room for three columns in a 444 px
  zone.
- **What a column says** (`Part::summarise`): from every hour of the
  part still to come (from the hour now is in), the most significant
  WMO code (the highest; a rain code under `RAIN_SHOWN` counts as
  cloud), the high for a day part and the low for the evening and
  tonight (with a night icon), and the highest chance of rain.
  "Tomorrow" is the daily forecast's next day: its high, code and
  chance. Every hour, not the three-hour columns: those would leave the
  morning empty from 09:01 to 11:59 (no column starts in it) and miss a
  high between two of them. The source publishes them as `weather.p1`
  … `p3` (`part` key, `temp`, `code`, `rain`) from the same request;
  the words are made on the strip (`Part::word`).
- **Fixed layout.** Laid out for every sentence the change can be at
  the widest hour ("Drizzle from 88 PM"), every part's name and the
  widest temperature in the unit ("888°", "-88°"), never the ones now:
  nothing moves as the time of day, the change or the values do. The
  largest step that fits the card, names always at `LABEL` 18: the
  sentence on one line at `TITLE` 20, temperatures `NUM_SECOND_SMALL`
  20 (from a 516 px zone; 640 across the strip); the sentence on one
  line at `LABEL` 18, temperatures `NUM_SECOND_NAMED` 18 (from 501);
  the sentence over two lines, "Drizzle from" (`BODY`) over "88 PM"
  (`LABEL`), temperatures 18 (from 439). Names are cut by `fit` if ever
  too long; numbers never are. (*Changed 2026-12-06*: the names stepped
  to 14 and 12 px; see No exception to the floor.)
- **The least width** is a **439 px zone** (`forecast::PARTS_LEAST_WIDTH`,
  measured for 12 h and °F in Rubik, the widest word face; asserted in
  `widget.rs`). Home's 444 beside the clock holds it with every word
  face. Narrower it is `next`: the sentence alone (icon 30 and
  `TITLE_BIG` at hero, the medium forms under 300); compact, the icon
  and time. Without all three parts (an older daemon, a short answer)
  it is `next` too.
- **Layouts with no `show`** used to mean `next` and now mean
  `next-parts`, as Matt's answer implies; a layout that says
  `show = "next"` keeps the sentence alone. The window's store writes
  `show` with every forecast, so a layout saved from the window keeps
  what it had; only hand-written TOML without `show` moves.
- **The window** offers it first in the forecast's Show control as
  "Next change + day", with the example forecast drawn under it while
  no real one has come.

Frames: `forecast-parts-morning-home`, `-afternoon-home`,
`-evening-home` (07:00 °C 24 h, 13:00 °F 12 h, 19:00 °C 12 h, beside
Home's 196 px clock at 444), `forecast-parts-*-wide` (640),
`forecast-parts-narrow` (420, 128 and 88 px: the sentence alone, then
the compact form), `forecast-next-parts` (128, 200, 312),
`forecast-next-parts-wide`, `forecast-home-next-parts`. The sheet
(`forecast_sheet`) adds `parts-3x.png`: each time of day at 640, 512,
444 and the fallbacks.

### The default layout

Five pages; controls get whole pages; no page is another page stretched.

| Page | Widgets (zone widths) | Why |
|---|---|---|
| 1 Home | clock 196, weather 138, CPU 110, media 196 | The glance: time, weather, the hottest part, and music under a finger. Weather's 138 px zone draws it at 40 / 26; the CPU gave the room and is "CPU 115°" at 22 (open question 17), its name before it, so it is not read as a second temperature beside the weather (Reading cards). |
| 2 Music | media 428 (three transport keys), volume slider 212 | Control: play, skip, set the volume. |
| 3 System | CPU + load 192, GPU + load 192, memory 128, network 128 | The machine, every reading with its fixed bar, on one baseline: "CPU 115°", "GPU 106°" and "RAM 31%" at 28 (load at 18), "↓ 12 kB/s" at 22, each sized for its widest (Reading cards; open questions 16, 17). |
| 4 Launch | clock 128, keys Browser, Files, Settings, Music (128 each) | Control: launchers, with the time kept. Settings opens the settings window (no terminal by default). Music opens the default music player, or shows the Music page when none is set (a long press skips to the next track, as on Home's music card, since 2026-12-25; it played or paused; open question 15): a games launcher is not on every desktop, and a key that opens nothing is worse than none. |
| 5 Desk | clock 332, weather 308 | Across the room: the biggest figures, full date, the day's high and low. |

Frames: `default-p1-home.png` … `default-p5-desk.png`, and
`default-night-desk.png`.

## Elevation & Depth

Flat and tonal. Depth has three steps, all by lightness: ground (L 0.18),
card (0.24), key (0.37) with a 1 px lighter top edge (`KEY_LIFT`), the
only "raised" signal. No shadows except the volume takeover, which sits on
a 3 px rim of ground colour so it reads as on top of the page. No glows,
except the soft accent halo around a held slider thumb.

## Shapes

- Cards: `CARD_R` 10 px on all four corners, floating with ground around
  them (not flush to an edge like C's keycaps).
- Keys: `KEY_R` 9 px, `KEY_H` 33 px, centred in the card (`KEY_Y`).
- Bars, slider tracks, progress lines, page markers: pills (radius half
  the height).
- Thumbs: discs. Artwork: 7–8 px rounded squares.
- "Not set up": the card's outline only, dashed (`DASH` 5 on, 4 off,
  `DASH_W` 1.5 px) in the accent. Nothing else on the strip is dashed
  except the empty music sleeve, which is a quiet TEXT3 dash.

## Components

### The bar (fixed scale)

A pill track `BAR_H_BANDED` 5 px at `BAR_Y_COMPACT` row 40 in every
size class, its warning and critical zones marked, with 3 px notches
(`NOTCH_W`) at each limit sticking out `NOTCH_OUT` 2 px above and below.
The fill grows from the left in FILL, or WARN on a warning card, or white
on a critical card. The bar always has its own band and **never crosses
its number**. Scales are fixed; the same length means the same value
every minute.

**A low reading is a short bar, never a dot** (`BAR_MIN_FILL` 12 px).
The fill is drawn at least 12 px long (the whole bar if that is
shorter), where it was at least the bar's height: 2 % of a 40 px bar was
a 5 px round full stop, and "GPU 106° . 2%" read as punctuation
(critiques G and H). The cost is the bottom of the scale: every reading
under 12 px draws the same length (a tenth of a 120 px bar, an eighth of
the bar on Home's CPU). One guard: a reading under its first limit
stops a notch's width (3 px of track) short of that limit's notch,
however short the bar, so a calm reading never looks as if it had
reached it (on a 40 px card's 19 px bar, 44 °C would otherwise have run
into the 75 °C notch; it is 8 px there, never less than the bar's
height). Tested in `a_low_reading_is_a_short_bar_never_a_dot`.

**Limits are calm at rest** (*changed 2026-12-06*, the second fresh
critique, both reviewers). While the reading is well under its first
limit (its `warn`, else its `crit`), the zones are `ZONE_REST`, a step
above TRACK, and the notches `NOTCH_REST` (TEXT3: 3.15:1 on
ZONE_REST, 3.7:1 on TRACK, 5.1:1 on CARD): the
scale and where its limits stand still show, in the neutrals. They take
their colours, WARN_ZONE and CRIT_ZONE with WARN and CRIT notches, once
the reading is **near** its first limit: within `LIMIT_NEAR`, a tenth of
the bar, below it (7 °C on the temperature scale, so a CPU warning at
75 °C lights from 68 °C; 10 points of a percentage, memory from 75 %),
or past it. A warning or critical card always shows them lit, and on a
critical card the notches under the white fill stay CRIT_DEEP, as
before. A bar with no reading (no data, lost) is at rest
(`widget::limits_lit`, tested). Why: the rule is "amber and red are
trouble; nothing else has colour", and every healthy bar carried an amber
and a red notch and tinted tails, eight trouble marks on a calm System
page, which read from the seat as small warning lights and taught the
eye to see the trouble hues as decoration. Now amber and red on a bar
mean "now, or soon".

*Changed 2026-12-06* (critiques G and H, marks only, merged with
Matt's approval): the notches were 2 px (0.4 mm) and TICK at rest, 2.0:1 on the
rest zone they stand on, under the 3:1 a mark needs and under what reads
from the seat. They are 3 px (0.6 mm, 3.4 arcmin at 60 cm) and TEXT3,
lit colours unchanged.

| Reading | Scale | Limits drawn |
|---|---|---|
| Temperature (CPU, GPU, any °) | 30–100 °C (86–212 °F), linear, `TEMP_LO`/`TEMP_HI` | The reading's `warn` and `crit` (CPU 75/90 °C = 167/194 °F; GPU crit 90 °C, warn assumed 80 °C = 176 °F) |
| Load | 0–100 %, linear | None by default (a GPU at 97 % in a game is normal); drawn if the user sets them |
| Memory | 0–100 %, linear | Defaults warn 85 %, crit 95 % (`MEM_WARN`, `MEM_CRIT`) |
| Network | 1 kB/s – 1 GB/s, logarithmic (`NET_LO`, `NET_HI`) | None |
| Volume | 0–100 %, linear; a slider, not a bar (thumb, accent fill) | None |
| Media progress | 0 – track length; a 3 px line, no thumb (information) | None |

There are no history graphs on the strip in this system: at 48 px tall a
graph either crosses the number or is too faint to read from the seat
(U1's own finding). See Open questions.

### Keys and touch affordances

What can be touched looks like it; what cannot does not.

| Looks like | Means | Where |
|---|---|---|
| A raised face (KEY, lit top edge) with an accent glyph | Tap | Transport keys, launch keys |
| A face filled with the accent, dark glyph | The main tap here | Play/pause (the alarm's OK is white on red instead) |
| A cream disc with an accent ring on a pill track | Drag sideways | Sliders |
| A whole card raised (KEY, lit top edge) with an accent glyph | Tap | Launch keys; a media card with nothing playing that can open the player; a news card with a headline (the newspaper is the accent glyph where the source fits; otherwise the raised card alone says it; the headline itself stays cream) |
| A card with an accent chevron at its right edge (`OPEN_MARK_*`), its words grey | Tap to see why in the settings window, which opens at this widget | Any card whose source is lost or has sent nothing yet, with no tap of its own, or lost with one that only shows a page (below) |
| A dashed accent outline with accent words | Tap to set this up (opens the settings window there) | Any widget not set up with no tap of its own |
| Any flat card with its top right corner lit in the accent (`TAP_MARK`) | Tap: something of the widget's own | A reading, clock, weather or forecast with a `tap`, lost ones too; a compact media card beside its play key, where a tap opens the player |
| Any card with a bar in the accent on its left edge (`HOLD_MARK_*`) | Hold: something of the widget's own, not the layout picker | Any key or card with a `hold`; a news headline (the next one) |
| Flat card, no accent | Inert: swipe passes through | Readings, clock, weather with no `tap` or `hold`, while they show what they should |

- **Minimum target**: `TARGET_MIN` 44 px wide (8.7 mm), the full card
  height. Transport keys are 44 × 33; in the now-playing takeover 50 × 33.
- **Pressed** (`MS_PRESS` 60 ms in): the face drops 1 px (glyph and label
  move down 1 px), turns `Accent::soft` (the primary key: accent mixed 25 %
  toward ink) with a 1.5 px accent rim. Shown in `specimen-key-pressed.png`,
  `specimen-media-pressed.png`, `takeover-alarm-ok-pressed.png`.
- **Holding**: a finger kept within `HOLD_STILL` 24 px of where it landed
  for 0.5 s (`MS_HOLD`) **arms** the long press, and it fires when the
  finger lifts (provisional, 2026-11-22; before, it fired at 0.5 s with
  the finger down). On the way, the key's face fills from the left with
  KEY mixed `HOLD_MIX` 36 % toward the accent, linearly in time; full, it
  is armed and stays full until the lift. Sliding the armed finger
  `HOLD_SLIDE` 24 px away cancels it and opens the layout picker
  instead (Layout picker, below). Where the spot has no hold action, the
  picker opens as the finger arms. `specimen-key-holding.png` shows 60 %.
- **The words of a hold** (`Pen::hold_words`, *added 2026-12-25*; the lit
  edge said that a hold did something, never what). Half way to armed
  (`HOLD_WORDS_AT`, 0.25 s after the finger lands) the card says what the
  lift will do, in place of what it showed: "Next track", "Play or pause",
  "Next headline", "Go to System". They stay while it is armed, for that
  is when the finger decides, and go with the lift or the slide away.
  - *Never on a tap*: the longest recorded tap is 0.22 s.
  - *In place of the content, not beside it*: no card has a free line at
    18 px, and a card that shrank its reading to make one would jump twice.
    The reading is out of sight only while a finger is on it.
  - *Away from the finger*: on the side of the card the finger is not on,
    and clear of it by `FINGER_HALF` 32 px wherever the words fit so. A
    compact card (128 px) is hardly two fingers wide: there they stand
    against the far edge, partly under a finger in the middle.
  - *Size*: the largest of the class that fits on one line (`TITLE_BIG`,
    `TITLE`, `LABEL`), else two lines at `LABEL`; a long name is cut with
    "…"; on a key with no room for four letters there are none.
  - *What they say* (`layout::action_words`) is read off the action: a
    program by its file name ("Run lutris"), an address by its site ("Open
    example.org"), a file by its name; a shell or another program that
    only starts one is "Run a command". Never a path, an argument or a
    command line.
  - *Not where they would say nothing new*: a hold that opens the picker
    (the picker opens as it arms), and a hero key whose second line says
    it (`says_hold`).
  - *Tried on paper, and why not*: on the name card in the middle of the
    strip: far from the finger and over the neighbours, and it covers a
    critical card for a skip of a track; under the content at a smaller
    size: below the 18 px floor; only when armed: too late to be read
    before the lift.
  - Frames: `hold-home-media-*`, `hold-launch-music-*` (in the page, on the
    way, armed, by night), `specimen-hold-words-*`, `specimen-news-holding`,
    `specimen-mark-hold-*`. Tested: `a_filling_card_says_what_its_hold_does`,
    `a_hold_is_named_while_it_can_still_be_called_off`,
    `an_action_says_itself_in_a_few_words`.
- **Words on a pressed or filling face are all TEXT** (`Pen::ink`), the
  quieter tones and the accent's alike, but a warning's amber and a
  critical card's white: a lost card's grey on them was as low as 1.8:1.
  Every one is at 4.5:1 or better on the pressed face and on the fill, for
  any accent, by day and by night
  (`words_read_on_pressed_and_filling_faces`). For that a key's fill went
  from 45 % toward the accent to 36 %, and `theme::hold_fill` gives a flat
  card 27 %, a warning card 15 %, and a critical card, where white has no
  room for a lighter red, its pressed face lifted 28 %.
- **Sliders are relative**: landing changes nothing; dragging moves the
  value by the finger's travel (full track width = 0–100). At rest the
  thumb is `THUMB_R` 7.5 px; while held it grows to `THUMB_R_HELD` 10 px,
  fills with the accent and gets a soft `THUMB_HALO` glow; the number
  stays cream (a value is information). `specimen-slider-dragging.png`.

#### Marks for taps and holds

*Added 2026-12-24* (merged with Matt's approval; critiques O, Q and R: nothing on the
strip showed what can be tapped or held). Default Home's clock and CPU
took a tap and looked exactly like the weather between them, which does
not; a hold ran a key's own action in one place and opened the layout
picker in the next, and only a hero key's words said which.

- **A tap: the lit corner** (`has_tap_mark`, `draw::corner`). The card's
  top right corner, cut off straight `TAP_MARK` 11 px along both edges:
  3.6 px across at its middle (0.7 mm, 4 arcmin), about 14 px long. The
  sign for a page's folded corner: there is more behind this. On every
  flat card that takes a tap, and only there: a raised key, a news
  headline, "Tap to open music", a dashed set-up card, a card with the
  settings chevron and a medium media card (which is its play key)
  already look like what they are. A tap that only plays and pauses is
  shown by the media card's own play key.
- **One tap is left unsaid**: on a media card with three transport keys,
  a tap beside them opens the player and nothing shows it. The corner
  stood 3 px from the skip key there (under 2 in the now-playing
  takeover) and looked like that key's; a sign for the wrong key is worse
  than none (Matt, 2026-12-24).
- **A hold: the lit edge** (`has_hold_mark`). A bar on the card's left
  edge, `HOLD_MARK_W` 3 × `HOLD_MARK_H` 21 px, as tall as the edge is
  straight. It is where the hold's fill starts: hold, and the card fills
  from the mark. On every card and key whose hold does something of its
  own, raised or flat, at every size. Where a hold only opens the picker
  there is none: the layout hint says where that works.
- **Not said twice**: a hero key whose second line names the hold ("Hold
  for a new window") has no bar. That line is the owner's own text, so it
  is read for the word (`says_hold`: "hold", or the strip's language's);
  a line that says something else ("Console") leaves the bar on, and so
  does a wording it does not know: a hold said twice, never hidden.
- **Not the chevron.** The accent chevron means one thing, "opens the
  settings window to say why". The corner has the accent in common with
  it, because both are touch, and nothing else: another shape, another
  place, a step darker, and never on the same card.
- **Quiet**: `Accent::fill`, 5.0–5.6:1 on CARD and 3.1–3.5:1 on KEY in
  the presets, where the accent's words and chevron have 9.7 and up on
  CARD. On a warning card
  `Accent::text` (6.6 and up); on a critical one CRIT_INK, as everything
  there; pressed or held, TEXT, as a key's glyph. By night the corner is
  2.6:1: it fades with the page, as a sign for a finger may.
- **Never on the content.** The marks are drawn on the card's face, under
  everything it shows, and the content is laid out as without them: no
  numeral steps down and no name is cut for one. With a reading, nothing
  comes within a clear pixel of either, but for a clock that fills its
  card (up to a 97 px zone, where its time runs over the card anyway,
  and at 150 and 311–315 with AM or PM). A lost card with a tap stands
  up to half a pad further left, away from the corner; its degree sign
  still meets the corner at some widths between 116 and 123 px.
- **Under trouble's own signs**: the edge flag's patch of ground at the
  strip's left end covers a hold bar there while the warning lasts.
- **Tried, and why not**: *a tick on the right edge*, mirrored for a
  hold: it stands where the chevron does, close against the clock's date,
  and Home's CPU tick and the media card's faced each other across the
  gutter as one pair. *A lit top edge*, as a key's face has: 2 px, and as
  long as the card, the loudest thing on Home; it ran along under the
  page markers and touched a name set over its number. *A dot for a tap
  and a dash for a hold* in the corner: under the blur of the seat the
  dot is gone, and the dash lands on the media card's play key. *A lit
  corner for both*, the hold's at the bottom left: it cannot be told
  from the tap's by shape, and stands on the bar of a reading. *The whole
  left edge for a hold*: louder than a tap for the rarer action.
- Frames: `specimen-mark-*` (each mark at the three sizes, pressed, held,
  at a warning, critical, by night), `default-p1-home`, `default-p4-launch`,
  `news-page`, `specimen-key-*`. Tested:
  `a_mark_shows_exactly_where_a_tap_or_a_hold_acts` (every widget type,
  against what the engine does), `nothing_on_a_card_touches_its_marks`,
  `words_that_name_the_hold_stand_for_its_mark`,
  `sliders_and_play_keys_have_no_marks`.

#### A card with nothing to show is a key

*Added 2026-12-06*, from critique J (P1: "Lost 10:41" and "No reading yet"
were dead ends; the strip said something was wrong and offered no way on).
A card whose source is lost, has sent nothing yet, or is not set up opens
the settings window **at that widget** when tapped. There the inspector's
first row, "Source", says the same words as the strip ("Lost 10:41",
"No reading yet") with what they mean and a button, "Open the log…",
because the log says why a source stopped or never started. With no
reading yet the Reading row's own line ("Nothing has sent this reading
yet") is left out, so it is said once; a lost reading's line stays
("Last 115°, before its source stopped"), since it gives the kept value.

- **Which cards**: a value, rate (network), weather, forecast or news card
  whose reading is lost or has none yet, and any widget not set up. Not a
  card that shows what it should: a live reading stays flat and inert.
- **The owner's tap wins, if it does something.** A widget whose own `tap`
  runs, opens, plays or publishes keeps it, lost or not: the card is
  drawn flat, with the tap's lit corner and no chevron. *2026-12-24*
  (Matt): a tap that only shows a page gives way while the reading is
  lost, and only then. The card has the chevron and opens the settings
  window at itself; the page is back with the reading. Before the first
  reading the page still shows: every card is there for a moment after a
  start. Home's CPU is the case: lost, its tap showed System and nothing
  on Home led to why (`homes_lost_cpu_says_why`). What it costs: the
  chevron's room, so Home's 110 px card says "CPU" over "Lost", without
  the kept number and the time.
- **How it looks** (*changed 2026-12-06*, critique L, merged with
  Matt's approval): lost or no reading yet, **one accent mark**, the same at every
  size class: a chevron (›) at the card's right edge on its middle row,
  `OPEN_MARK_H` 12 px tall and `OPEN_MARK_STROKE` 2.5 px, the picker's
  "more" chevron in size, in `Accent::text` (9.9:1 on CARD in lilac,
  9.7–10.3 in the presets); its ink is 8.5 × 14.5 px (1.7 × 2.9 mm), rows
  19–34, ending `OPEN_MARK_RIGHT` 3 px in from the card's edge
  (`open_mark_centre`). The card's content is laid out `OPEN_MARK_ROOM`
  9 px narrower, so nothing (name, number, why, bar) comes within 6.5 px
  of it: with 4.5 px, "Lost›" and "2%›" read as one. A chevron at a row's
  end is the settings-list sign for "this opens something about it", and
  the accent is the strip's sign for touch: the card says it is a key at
  every size, in the one colour that means touch.
- **The face is flat**: CARD, as any card. The RAISED face it had (1.19:1
  from CARD) was too faint to read as a key from the seat and, with grey
  words on it, read as *disabled* (critique L); with the mark it adds
  nothing, and on CARD the grey words are back to 5.06:1 (TEXT3; TEXT2
  9.45:1) where RAISED held them at 4.25:1 (7.94). On a partial takeover
  the card is RAISED with the KEY_TOP rim, as every card there.
- **Not set up has no mark**: its dashed accent outline, accent glyph
  (plus, pin) and accent words ("Tap to set up", "Add your town") already
  say it in the touch colour; the chevron beside them said it twice, cut
  a compact "Forecast" to "Foreca…", and crowded the glyph on a 40 px
  key. It opens the window all the same.
- **Pressed and held** like any key: the pressed face (`Accent::soft`, the
  1.5 px accent rim; the content does not drop) with the words and the
  mark in TEXT, as a key's glyph (see Keys); and the hold fill
  (`specimen-value-lost-holding`). A broken-link badge's cut-out ring
  takes the surface under it, the hold fill's colour where the fill has
  reached it. A hold is not a tap: with no hold action the layout picker
  opens as anywhere else. Not set up gets the same pressed face under its
  dashed outline.
- **No words for the tap**: the grey " · Tap" that medium and hero cards
  showed where it fitted (never compact, missing on the medium GPU and on
  every no-reading card but the value) is gone; the mark says it on every
  card. A lost news card names its source again ("Lost 10:53 · Harbour
  Gazette" where it fits).
- **Room**: a card's kept number steps down (28 to 18) until its name
  fits before it in what the mark leaves, and goes where it still does
  not, never the name nor "Lost" (`quiet_readings`: with the mark, "115°"
  under a 112 px zone, "46°" under 100, "31%" under 111, "100%" under
  123; without it, 14 px less, so Home's CPU keeps its number).
  A compact news card with no headline yet
  centres its newspaper (22, else 17) and "No news" / "yet" from half a
  pad, the words never past its room.
- **Locked, dark, the alarm, the picker**: nothing. These take every touch
  before a card sees it, as they do for any key.
- **When the window cannot open**: the strip says "Settings did not open"
  (When a key's action fails, below) and the daemon logs why. When the widget cannot be found in the stored layout, the window
  opens anyway, without the place, and the daemon logs that too.
- **How the window is opened**: the daemon runs its own binary,
  `nexusd ui --widget ID` (under systemd, through `systemd-run --user`, as
  a layout's `run` action is). A window already open is raised over its
  socket with `show widget ID` (was `show`), and goes to the widget's page
  or takeover and selects it. The engine says which card
  (`Effect::OpenSettings` with the page or takeover and zone); the daemon
  turns that into the widget's stored ID.
- Tested: `every_card_with_nothing_to_show_has_the_same_mark` (value,
  value with a second reading, rate, weather, news and forecast, lost and
  no reading, at 106–444 px: the same accent pixels at the same place from
  the card's right edge, and none with the owner's tap or not set up),
  `a_status_word_never_labels_a_number_nor_takes_a_name` (no word within
  6 px of the mark), `a_lost_card_opens_the_settings_window_at_it`,
  `no_reading_and_not_set_up_open_the_settings_window_too`,
  `a_lost_cards_own_tap_wins_unless_it_only_shows_a_page`,
  `a_lost_card_does_nothing_while_locked_under_the_alarm_or_held`,
  `a_lost_card_on_a_takeover_names_the_takeover`, and the trace
  `tests/traces/tap-lost-card.trace`.
- Known: at daemon start every reading card has no reading for a moment,
  so it carries the mark until the first readings come.

### States

| State | How it looks | Frame |
|---|---|---|
| Normal | CARD, cream numeral, FILL bar, its limits in the neutrals until the reading nears them (The bar) | `specimen-value-normal` |
| Warning | Whole card WARN_SURFACE; the warning reading's numeral, icon and bar WARN, a second reading that is fine stays cream (so an amber numeral always means warning); seen from another page, its page marker WARN and longer, and the edge flag, one "!" in WARN | `specimen-value-warning`, `specimen-value2-warning`, `3-hot` |
| Critical | Whole card CRIT; everything white; track CRIT_DEEP, and limit notches under the white fill CRIT_DEEP so they stay visible; a hero card names the critical limit, as the alarm does, in white, with a second reading too (`a_hero_card_names_its_limit_with_a_second_reading_too`); seen from another page, its page marker CRIT and longest, and the critical band at that end of the strip, the end card narrowed beside it (Page markers), its reading named on the name card for a moment as the band comes to stand for it; plus the alarm | `specimen-value-critical`, `specimen-value2-critical`, `specimen-value2-critical-wide`, `takeover-after-ok-system`, `takeover-after-ok-home`, `crit-band-*`, `crit-name-*` |
| No data (source works, no reading yet) | A key to the settings window, with the accent chevron at its right edge, unless the widget has a tap of its own (then the tap's lit corner; see "A card with nothing to show is a key"); the numeral is two TEXT3 dashes; the words say why in TEXT2, the longest that fits, where a reading's bar was, under its name and dashes, as "Lost" does: "No reading yet" / "No reading", from a 123 px zone with the mark (a compact card said nothing until 2026-12-24); narrower, "CPU ––" on the page's baseline over its empty bar says it alone. The weather says "No weather yet" (medium: in place of the dashes, "No weather" over "yet" where one line is too short; it said "No forecast yet", the forecast card's words, until critique round seven); the forecast "No forecast yet"; news "No news yet". One family of words: "No *thing* yet", short form without "yet"; never "No data" | `specimen-value-no-data`, `specimen-weather-no-data`, `forecast-no-data` |
| Source lost / stale | **One phrase on every widget: "Lost 10:41"**, the time it was last heard from as the clock writes it, shortened whole to "Lost" (never cut), in TEXT2 at `LABEL`, so it is read, not decoded. The last value kept in TEXT3 (a rate too, with its unit, where it fits; it showed dashes until critique round seven); the weather's and forecast's icon becomes a cloud-slash. **The reading's name is never removed for the word, and the word never stands where it labels a number** (over it, or just before it on its line): it goes where the bar was. Value, at every size: the name and the kept number (28 at most) a row up on `BASE_KEPT`, all in TEXT3, and the word under them on `BASE_STATUS`; a second reading keeps its column, its name over its number. Rate: see Size classes. A kept number that does not fit after its name goes, never the name ("CPU" over "Lost", a 110 px zone with the mark in °F). Nothing that names or is a number stands after the word on its line, at any distance (*changed 2026-12-06*, critique round seven: the hero card with a second reading read "Lost load 2%", and the test looked only for a figure within 14 px). Weather: compact as a value card (the word in the band); medium and hero, the condition it was in TEXT3 over the word, where the high and low were. Forecast: "Forecast" over the word (compact: the icon and the word). News: below. A second reading on a lost card is drawn lost too (TEXT3), so a lost card never carries a bright number. Dimmed is never mistaken for lost (Idle and night). *Changed 2026-12-06* (the second fresh critique, both reviewers): the same state said "Lost 10:41", "Lost at 10:41", "From 09:30" (read as a start time), "Forecast from 10:52" and, on compact weather, nothing; the hero card dropped the reading's name for "Lost at 10:41"; and a named card's "Lost" stood over its second number, read as "lost 2%". The card is a key to the settings window at this widget unless the widget has a tap of its own that does more than show a page (*changed 2026-12-06*, critique J), marked by the accent chevron at its right edge at every size (critique L: was a raised face and " · Tap" where it fitted). Tested: `a_status_word_never_labels_a_number_nor_takes_a_name` | `specimen-value-lost`, `specimen-value2-lost`, `specimen-value2-no-data`, `specimen-network-lost`, `specimen-weather-stale`, `forecast-lost`, `specimen-news-lost`, `default-night-system-lost`, `default-day-system-lost`, `default-day-system-compact-lost`, `specimen-value-lost-pressed`, `specimen-value-lost-holding`, `default-day-home-lost` (its own tap shows a page: the chevron) and `specimen-value-lost-own-tap` (its own tap runs a program: the lit corner, no chevron) |
| Not set up | No fill; dashed accent outline; plus or pin icon; "Weather / Set up" (compact), "Weather / Add your town"; a tap opens the settings window at it, with the pressed face under the outline. No chevron: the outline, glyph and words are in the accent already | `specimen-*-not-set-up`, `specimen-value-not-set-up-pressed`, `6-first-run` |
| Empty page | A page with no widgets: no card, outline, icon or accent; "Empty page" (`LABEL`) / "Add widgets in Settings" (`BODY`), both TEXT2, centred on the strip at `EMPTY_BASE1` 22 and `EMPTY_BASE2` 42 (17 px apart, the "g" of "page" touched the line below). The page markers as on any page. Quiet, so it is taken for neither a fault nor a control (before, the page drew nothing and looked broken) | `live-p6-empty-page` |
| Pressed, holding, dragging | See Keys | |
| Paused | Play glyph in the key, artwork dimmed, title in TEXT2, "Paused" in place of the artist (a medium card whose title takes both lines has no artist line: the glyph, artwork and TEXT2 title say it), progress line TEXT3 | `specimen-media-paused` |
| Nothing playing | When the layout says how to open the music player (the media widget's own `tap`, or a Music key, by the `music-notes` icon or the label "Music", whose tap opens the default player, runs or opens something; `Config::music_action`): the whole card is a key, the note in the accent, "Nothing playing" / "Tap to open music" ("Open music" where that is cut; "Open" / "music" at compact), and a tap does that. The default layout's Music key opens the default player, so out of the box the card is a key. A Music key that only shows a page opens no player, and with nothing to open the card stays quiet: a dashed TEXT3 sleeve with a note, "Nothing playing" / "Play something", no key look | `specimen-media-nothing-playing`, `specimen-media-nothing-playing-opens`, `-opens-pressed` |
| Muted | Speaker with a cross; "Muted" in place of the number at every size (the hero's once sat under its track and touched the thumb; critique I, 2026-12-06); fill and ring grey | `specimen-slider-muted` |
| News: a headline | The whole card a key (see the size classes); tap opens the article, hold shows the next headline, with the usual press and hold fill | `specimen-news-live`, `-pressed`, `-holding`, `-short`, `news-page` |
| News: no headline yet | The feeds work (or are being read for the first time) and nothing has come: a key to the settings window with the accent chevron (unless the widget has a tap of its own), the newspaper in outline in TEXT3, "No news yet" in TEXT2 (`BODY` at medium, `TITLE` at hero, "No news" / "yet" at compact, centred with the newspaper at 22 or 17, from half a pad). Before 2026-12-06 not a key ("nothing to open"); now it opens the window, where the log says why nothing came | `specimen-news-no-data` |
| News: lost | Every feed failing and the last headline older than `max_age`: that headline kept, everything TEXT3, a key to the settings window with the accent chevron unless the widget has a tap of its own that does more than show a page. Line one the headline's start, cut by `fit`; line two always the newspaper with the broken-link badge and "Lost 10:41" in TEXT2, then " · Harbour Gazette" in TEXT3 where it fits (cut to four letters at least, else left out); compact, the newspaper and "Lost". The headline's age is not shown: the word says how old. Never an error message: what failed goes to the log | `specimen-news-lost` |
| News: not set up | No feeds: the dashed outline, plus icon, "News / Add a feed in Settings" ("Add a feed" where that is cut; "News / Set up" at compact) | `specimen-news-not-set-up` |

"No data", "not set up" and "source lost" never look alike: dashes on a
card, a dashed outline with no card, and a grey number with
the word "Lost" under it.

### Long titles

A title that does not fit is **never cut by accident**, and no text
anywhere ends in a letter cut through. At rest it ends in an ellipsis,
as every other text that does not fit (`fit`): after a whole word when
that keeps at least 60 % of what a cut between letters would ("Weird…"
in a medium media card, "Weird Fishes…" in a hero one), else between
letters ("Radiohe…"), separators ("/", "–", "·") dropped before it.
Only while it moves does it fade into the card at the edge it slides
under (`text_fade`, 18 px). It scrolls as a marquee: after `MS_MARQUEE_REST` 2.5 s it scrolls left at
`MARQUEE_PX_PER_S` 28 px/s until its end shows, rests 2.5 s, fades back
to the start, and does this **once per track change and once per tap**,
then stays at rest (so it never moves in the corner of the eye for
long). The full title is always shown in the now-playing takeover
(`TITLE_BIG` 26 px; 22 characters fit with room to spare; a longer one
uses the same marquee there).

A **news headline never moves**: it wraps onto a second line, which
ends in an ellipsis by the same `fit` rule, and the next one replaces it
after `rotate`. A marquee runs once per change; with a new headline
every 12 s it would never rest. Tap the card to read the article.

**Two lines, not one (provisional, 2026-11-22).** Variant A put the
headline on one line at `TITLE` 20 and "Source · age" under it; even a
512 px card showed about 45 characters, and headlines run 60 to 90.
Variant B, built, sets the headline over both lines at `LABEL` 18 and
gives the source the room left after it, on hero cards only. Compared
at 200, 320, 440 and 512 px with headlines of 40 to 110 characters, B
shows about twice as much (a whole 60-character headline from 320 px,
up to 90 at 512) at the strip's smallest legible size, and still reads
as one card: one colour, one size, no motion. What it costs: the source
and the accent newspaper go when the headline needs the room, so a
medium card, and a hero card with a long headline, say "tap me" by the
raised card alone. To be confirmed on the panel.

### Numbers are never cut

A number or a time never ends in an ellipsis: "43…" or "19…" is a
different number. `fit` never cuts through a word with a figure in it
(it cuts before that word), and every place a number can meet the edge
shortens it in whole forms instead (`first_fit`, laid out for the
widest form so it does not flip as the value ticks):

| Where | Shortened as |
|---|---|
| A value card's numeral | Never shortened: sized for its widest (above) |
| Seek slider, compact media, hero media times | "9:26 / 43:12", then "9:26", then a style smaller, then none |
| Weather's high and low | "61° / 49°", "61°/49°", then none |
| "Lost 10:41" (any widget, old or lost) | "Lost 10:41", then "Lost" |
| A headline's age ("12 min") | Whole or none (compact card, source line) |

Frames: `live-p5-seek`, `live-p5-seek-hours`, `specimen-slider-seek`,
`specimen-slider-seek-hours`, `specimen-media-hours`.

### Page markers

Small pills along the top edge, rows 1–4 (`MARKER_Y` 1, `MARKER_H` 4,
row 5 still clear over the cards), centred, `MARKER_GAP` 6 apart: **one
per page and nothing else** (`marker_pills`). Each is `MARKER_W` 16 px
in `MARKER_INACTIVE` (TEXT3, 5.8:1 on GROUND); the current one
`MARKER_W_CURRENT` 32 px and TEXT. A page to either side holding a
warning reading turns **its own marker** WARN and `MARKER_W_WARN` 36 px
long, one holding a critical reading CRIT and `MARKER_W_CRIT` 48 px, so
warning and critical differ by length as well as hue; trouble is never
dimmed. The current page's marker stays cream whatever is on the page:
its trouble is on its own cards, in view, lit amber or red.
Takeovers leave the markers visible; the alarm covers them.

**Trouble is judged by reading, not by page** (`Engine::trouble_beyond`).
Another page's marker, the edge flag and the critical band count only
the readings that page has and the page shown does not draw (any widget
showing the signal, second readings included): they say "something you
cannot see is wrong, that way". In the default layout the CPU is on
Home and on System, so on System a hot CPU, amber or red on its own
card, raises no marker, flag or band for Home (`3-hot`,
`crit-cpu-in-view-system`); seen from Music, which shows neither, both
pages are marked. The band's 10 s hold (question 19) is kept per
reading too, and a held reading the page shown draws is left out, so a
hold never puts up a band for a reading in view
(`a_held_band_never_stands_for_a_reading_in_view`). Idle dimming still
asks whether any reading anywhere is at a warning (`page_severity`,
every reading on the page). *Changed 2026-12-06* (critique round
three, E: P1, F: P2): the markers took each page's worst reading,
so the strip pointed at Home for the CPU already lit in view, and with
a critical CPU the band narrowed the end card on System for it.

**The page's name after a swipe** (`page-name.png`). When a swipe turns
the page, or a tap on a critical band shows one
(`page-name-after-band-tap.png`), the page's name shows for a moment on
the layout name's card (`Renderer::render_name`, the same element and
fade): one card across the lane, "Page" in `LABEL` TEXT2 and the name
in `TITLE_BIG` TEXT, no accent, the markers above it. It fades in as a
takeover does and straight out again (`MS_PAGE_NAME` 0, about 0.5 s in
all): it covers the page it names, the one the owner swiped to see, so
it does not stay (Matt, 2026-12-06, over a 1 s stay; the layout's 1.5 s
is for a name read after a flick). **While the owner is learning the
pages it stays a second** (`MS_PAGE_NAME_LEARNING` 1,000 ms between its
fades, about 1.5 s in all; `page-name-learning.png` is the same card a
moment into that second): learning is the first `LEARN_PAGE_NAMES` 20
names that stood their whole held second, counted across every layout
and kept across restarts. A name a touch ended sooner was not read and
does not count, so a quick run through the pages costs nothing of it.
After the twentieth, the name fades in and straight out as before.
*Changed 2026-12-06 (visible navigation, merged with Matt's
approval; critique J: "the name shows for about 0.5 s").* The
engine is told what has been learned (`Input::Learning`) and hands each
step back (`Effect::Learned`); the daemon keeps it in `nexusd.learned`
beside the store (not in it: no setting, no layout, no schema change),
and deleting that file starts the learning over. A touch on the strip ends it at once and the
touch goes to the page under it, as with the layout's name, so it never
takes a tap. Not for a page changed for the strip (the window's
ShowPage, a step, a key's page action, a layout switch, which names the
layout), nor for a swipe that springs back, nor under a finger (a page
grabbed mid-spring), nor over the alarm or the picker, nor while locked
or dark; a page with no name shows nothing. It is the page's, so it
dims with the page by night or idle (a layout's name, like a takeover,
stands at the brightness setting). Where the page landed on has a band
for a reading not yet named beside it, the page's name stands alone:
that reading counts as named and is named when a band next appears or
comes to stand for another (the band names its reading, below; Matt,
2026-12-06: the two in turn covered the page for about 2.3 s). *Added 2026-12-06* (critique round
three: pages are unnamed dashes; both reviewers
suggested this; Matt chose it).

*Changed 2026-12-06* (critiques G and H, marks only; merged with
Matt's approval): the markers were 3 px tall (rows 2–4), the inactive
ones 14 px in TICK (3.7:1) and the current one 26 px, and both reviewers
called them 0.6 mm specks from the seat. They are 4 px tall, 16 and 32
px, the inactive ones TEXT3. **The fourth row goes on top, in row 1**,
not under them in row 5: row 1 is one of the `SAFE` rows the bezel or
the angle may hide (only the bottom rows were read on the panel, in U0,
and the bezel hid none there), but nothing is lost if it is hidden: rows
2–4 still show a marker as tall as before, at the new length and
brightness. Row 5 stays clear, so a marker never touches the card under
it (in rows 2–5 it would sit on the card's top edge and read as a tab
of that card). Rows 2–5 is the other way, one token (`MARKER_Y` =
`SAFE`), if the panel turns out to hide row 1. Warning and critical
markers keep 36 and 48 px; the current one, 32, is still the shortest
of the three, and differs from a warning by hue.

*Changed 2026-12-06* (the fresh critique, both reviewers): the markers
were 2 px tall (3 in trouble) and the inactive ones TEXT3 at 55 %,
2.1–2.6:1 on the ground, under what reads from the seat; and trouble on
the current page was a separate segment after its cream marker, so five
pages drew six segments. 2 px had been chosen in U3 because 3 crowded
the margin over the cards (open question 11); the fresh review weighed
legibility over that.

**Trouble on another page** (the U3 review: a 2 px marker alone was too
easy to miss). Besides its marker, the strip's end on the side of the
page in trouble says so, the worst on that side.

- **A warning: an edge flag** (`edge_flags`). A warning may not take the
  strip over (Principle 2), so it stays quiet but has a shape: one "!"
  in WARN on ground, inside the `SAFE` columns (from column 2, or to
  column 637) and centred on the card band, a stem `EDGE_FLAG_STEM_WARN`
  14 px over a dot, `EDGE_FLAG_H_WARN` 22 px in all. Every stroke is
  `EDGE_FLAG_W` 5 px wide (1 mm, about 5.6 arcmin at 60 cm), and the
  dot sits `EDGE_FLAG_DOT_GAP` 3 px under its stem. A patch of ground
  `EDGE_FLAG_RING` 4 px around it cuts it out of the end card and
  reaches that card's content edge (column 11, or 629): a key, a word
  or a bar beside the flag is 4 px of ground away, never a sliver of
  card, so it reads as a flag and not as part of the card. It covers
  the end card's outer padding only, where no widget draws, so nothing
  moves for it (`flag-small-cards`; a compact card keeps that side's
  padding whole at all times, flag or not. Tested:
  `a_small_card_at_the_strips_end_keeps_clear_of_the_flag`). The critical flag, shown only while a band waits for a
  finger to lift (below), is the band's own mark in CRIT: one "!"
  `EDGE_FLAG_H_CRIT` 40 px tall (stem `EDGE_FLAG_STEM_CRIT` 32), against
  the warning's 22, so the two differ by length as the markers do, as
  well as by hue. *Changed 2026-12-06* with the band (it was "!!", two
  "!" stacked): the same stacked marks in red on ground would read as the
  same kebab, and the stand-in should carry the mark of the band it
  stands in for.
- **A critical reading** (after its alarm was answered with OK, or
  swiped away): **a band** (`draw_crit_bands`, `Bands`). A full-height
  band of CRIT at that end, `CRIT_BAND_W` 15 px wide from the `SAFE`
  column (columns 2–16, or 623–637; its fill runs on into the two
  columns the bezel may hide, so it is flush with the strip's end), its
  inner corners rounded `CRIT_BAND_R` (= `CARD_R` 10). On it, in
  CRIT_INK (4.7:1), **the reading it stands for**, for as long as it
  stands (`Renderer::draw_bands`):
  - **Its name in capitals down the band** where that is three letters or
    fewer (`band_letters`: "GPU", "CPU", "RAM"), in `LABEL` 18, on rows
    16, 30 and 44 (`CRIT_BAND_LETTER_BASE`, `CRIT_BAND_LETTER_PITCH`):
    three 13 px capitals and their gaps, 41 px, inside the safe rows. A
    fourth does not fit. No "!": the red says that.
  - **A longer name's icon** (`CRIT_BAND_ICON` 14, filled, on row 11) over
    the warning flag's 22 px "!" from row `CRIT_BAND_BANG_Y` 21, and so
    for **any load**, whatever its card calls it: "GPU" beside a red GPU
    temperature in view reads as that alarm again; a gauge does not
    (`severity`).
  - With no reading to show (it left while a finger held the band in
    place), the critical "!" alone, 40 px.

  The reading is the one the name card names and a tap leads to
  (`Engine::band_names`), so the three always agree. *Added 2026-12-24*,
  merged with Matt's approval: its icon alone was tried first,
  and from the seat the GPU's and the RAM's were one white block.
  *Changed 2026-12-06* (critiques G and H, merged with Matt's approval): it
  was "!!", two "!" stacked with 9 px stems, and from the seat both
  reviewers read the four short marks as a kebab menu "⋮" or as dashes,
  a thing to open rather than an alarm. One "!" the same height keeps
  the band's size, place, tap and hold. The band is
  set off from the end card by `CRIT_BAND_GAP` (= `GUTTER` 4) of
  ground, as one card from the next. **The end card narrows to make
  room**: the zones on that side give up `CRIT_BAND_TAKE` 19 px (band,
  gap, less the zone's own inset), and the engine's zones, which are
  the touch spans, are the narrowed ones (`Engine::lane`, `fit_lane`),
  so a tap always lands on what it sees. **A tap on the band goes
  there** (below). The end zone gives first, down to `MIN_WIDGET_WIDTH` 40, and only
  then the next (a page of 40 px keys loses a key's worth from its two
  end keys rather than one key of 21 px). A row that stops short of the
  strip's end gives up its spare columns first. The narrowed card is
  drawn at its new width as any card is, so it may lay out differently
  and even step down a size class (a 300–318 px hero zone becomes
  medium); Matt accepted that reflow. When no reading that way is
  critical any more, the band goes and the card widens back.
  Frames: `takeover-after-ok-home` (Home: the media card narrowed),
  `crit-band-right-music` (a slider), `crit-band-left-launch` (the
  clock), `crit-band-both`, `severity`.

*Why 15 px.* The review asked for 12–16. The mark is 5 px; at 15 it
stands on whole pixels with 5 px of red on either side, as much red as
its stroke, so it reads as a white mark on a red band and not as a white
bar in a red outline (13 leaves 4 px; 14 or 16 put the mark on half
pixels, or off centre). 15 px is 3.0 mm, about 17 arcmin from the seat,
720 px of red against the old flag's 200, and it costs the end card 19
px. Wider would cost the card more for little gain: at 15 the band is
already the second-largest red on the strip after a critical card.

**A tap on the band shows its page** (`Engine::go_band`). A tap on the
band's columns or the gap beside it (all `CRIT_BAND_TAKE` columns at
that end, which no zone takes: 19 px, about 3.8 mm, at the strip's edge,
where a finger that overshoots still lands, as on the alarm's OK) shows
the nearest page that way holding a critical reading out of view (as
the band counts it, its 10 s hold included), sliding in from that side
on the page spring, as a swipe brings a page, even past pages between
(from Desk, System comes in over Launch). Only a tap: a swipe that
starts on the band turns one page, as from anywhere; a hold there is
the strip's hold (the picker, with two layouts or more), never the
band's. Locked, it does nothing, as no touch on the locked strip does.
Matt's own taps reach it: one in `tap-matt.trace` landed at x 1
(`tap-band-ends.trace`, `taps_at_the_strip_ends_land_on_the_bands`).
The band is not lit under the finger: the page moving at once is the
answer. *Changed 2026-12-06* (critique round three, both reviewers: it
looked pressable and took no tap; Matt chose to make it the shortcut).

**Both sides** at once (pages either way critical): a band at each end,
both end cards narrowed (`crit-band-both`: a key at the left, a slider
at the right). A side with a warning keeps its flag beside a band at the
other end (`crit-band-right-music`).

**The band names its reading on the name card, for a moment**
(`Engine::offer_crit_name`, `Renderer::render_crit_names`; *merged
2026-12-06 with Matt's approval*: critique J's P1 #1 and
critique K's change #1, "beside a red card already in view a second
critical reading reads as the same alarm"). The band itself keeps its
15 px, its place, its tap, its hold. When a band comes to stand
for a reading the strip has not yet named beside it, the layout name's
card (one card across the lane, the bands standing beside it) says which,
and fades away:

- **What it says** (`crit-name-home.png`): the band in small, a chip of
  CRIT `CRIT_BAND_W` 15 × `CRIT_NAME_CHIP_H` 30 px, corners
  `CRIT_NAME_CHIP_R` 4, with the warning flag's "!" (22 px, 5 px
  strokes) in CRIT_INK (4.7:1); `CRIT_NAME_GAP` 10 on, the reading's name
  in `TITLE_BIG` 26 TEXT, as its card names it ("GPU"; memory "RAM" as
  its narrow card names it, unless the owner named the card; a card's second reading by the
  card's name and its own, "GPU load", as the alarm names it); a word
  space (`CRIT_NAME_VALUE_GAP` 7) on, its number as the card writes it
  ("199°", "97%") in `NUM_SECOND` 26 TEXT, live; then
  `LAYOUT_NAME_GAP` 12 on, "on System" in `LABEL` 18 TEXT2 (9.45:1), the
  page a tap on the band shows. All of it centred on the card, on the
  name's baseline (`LAYOUT_NAME_BASE` 36). Where it does not all fit,
  "on System" is left out first, then the name ends in an ellipsis; the
  number is never cut. The red is the chip's alone: the words stay cream,
  as the name card's are, and the chip ties the card to the band by
  colour and mark (the alarm's red card has just gone; a red name or a
  red card would read as the alarm again).
- **A reading already back under its limit** (its band is held for
  `ALARM_CLEARS`) is named as that: **"RAM back to 80%"**, one sentence in
  `TITLE_BIG` TEXT with no chip, then "on System"
  (`crit-name-memory-held-home.png`; beside one still critical,
  `crit-name-both-one-back.png`). It follows the reading while it stands:
  "! GPU 199°" turns to "GPU back to 183°" as it drops, and back if it
  rises again. Red on this card is for trouble now. *Changed 2026-12-25:*
  it said a red "!" and "RAM 80%", a fault at a number under even its
  warning. The other way was not to name it: then the band would stand
  red with nothing to say why, and a longer name or a load, which the
  band does not spell, would not be named at all. "back to" and not the
  alarm's "was too high", which has no room for the number beside it in
  half a strip. A reading whose source has gone is not named, and its
  name goes if it is up: its last number is not one it came back to.
  Tested: `a_reading_back_under_is_never_named_as_critical`.
- **Which reading**: the one the band stands for (`band_names`): on the
  page a tap on the band shows (the nearest that way), its first critical
  reading the page shown does not draw, in that page's order, else the
  first held under its 10 s hold. So the card names where the tap goes,
  and two readings trading places do not swap it.
- **When**: whenever a band on the strip stands for a reading not yet
  named beside it (`crit_named`). That is when its alarm has been
  answered (on the OK's lift, or at once for OK from the window); when a
  page shown (not by a swipe: below) brings a band back for a reading
  that was in view; when a reading goes
  critical again within its 30 s re-arm, after its band had gone, and so
  raises no alarm (the one case where nothing else named it); and when
  the band comes to stand for another reading (a nearer page or an
  earlier card goes critical; the one it stood for comes back and the
  next is still critical). **Once**: named as it shows, read or not, it
  is not named again while that reading is critical or held, a page away
  and back included, and is named again only after its band has gone
  (back under and its hold run out). A layout switch or an edit from the
  window keeps what was named.
- **At once, not at a calm moment.** The layout hint waits 3 s after a
  lift because it teaches something the owner can learn later; this
  names trouble. Right after OK the owner is looking at the strip, the
  alarm has just gone and the band has just appeared: that is when "this
  red band is the GPU" is learnt. 3 s later they are likely back at the
  screen, and the band would stand anonymous meanwhile.
- **Not**: over the alarm, under a finger, over the picker, while the
  page moves, while the strip is locked or dark (the locked strip shows
  nothing personal, and the band beside the clock carries no name or
  number: the name waits for the unlock or the wake, and shows then),
  nor over a takeover (it waits for the takeover to go; a takeover coming
  up, a knob turned or a new track, ends it at once: what the owner just
  did shows). **After a swipe** the page's name alone, as always: the readings
  that page's bands stand for count as named and are not shown after it
  (Matt, 2026-12-06: the page's name then the reading covered the page
  for about 2.3 s); a band that next appears or comes to stand for
  another names its reading. **A tap on the band** still shows
  its page and the page's name; the reading tapped for is then in view,
  so there is nothing more to name. A page shown for the strip (the
  window's ShowPage, a step) ends it.
- **How long**: it fades in as a takeover does, stands `MS_CRIT_NAME`
  1.2 s and fades out (about 1.7 s in all). It covers the page; the page
  name fades in and straight out for that reason (Matt, 2026-12-06), but
  this is a name, a number and a page to read, once per reading, so it
  stands for a moment, shorter than the layout's name (1.5 s). A touch
  ends it at once and the touch goes to the page under it, as with a
  page's name.
- **Both sides at once** (`crit-name-both.png`): both readings on one
  card's place, split into two cards a `GUTTER` apart, each reading
  centred on its own half, on its band's side ("CPU 199° on Desk" by the
  left band, "GPU 199° on System" by the right). One reading both bands
  stand for (the same signal on pages either way) is named once, on the
  side of the nearer page (the right, at a tie). A side whose reading
  was named already is left out: only the new one shows.
- **Bright**: it is trouble, so it stands at the brightness setting, as
  the band does (the frame at the brightness setting while it shows, as
  for the layout's name and a takeover); the page dims again as it goes.
- **Left open**: a reading that goes critical behind a band already
  standing for an earlier reading that way (memory on System, after the
  GPU) is not named: the band still stands for the GPU and a tap still
  goes to System; its alarm named it. Open question 23.

Tested: `a_band_names_its_reading_on_the_name_card_once`,
`a_band_names_each_reading_it_comes_to_stand_for`,
`a_bands_reading_is_named_when_the_strip_is_free`,
`both_bands_are_named_at_once`. The band frames (`crit-band-*`,
`severity`, `takeover-after-ok-home`) show the strip after the moment.

**Never under a finger** (`Engine::sync_bands`). The band comes and goes
with the reading, but the reflow waits while a finger is on the strip
(a tap, a hold, a slider being dragged, or a touch the alarm made
ignore), and while a page slides: a key or a slider is never moved from
under a finger, and a drag's bar never changes length mid-drag. On the
lift the strip reflows, before the next touch can land. Meanwhile
nothing moves: a band that is going stays; one that is coming shows as
the critical edge flag (the band's long "!" in CRIT on its ground
patch), which lives in the end card's padding and moves nothing. Tested in
`a_band_waits_for_the_finger_to_lift`.

**Still.** The band does not breathe or pulse: the alarm's breathing is
the only looping motion (Motion), and an answered alarm has been seen.
It is a layout, not a signal that wants an answer; it appears and goes
at once, as a card's severity does (no fade, no slide of the card).

**Over everything else on the page.** A takeover leaves it standing and
gives it the same columns: a full-width takeover (Now playing) or one
over that end (Volume, `crit-band-volume`) narrows on that side, and its
touch spans with it. The layout's name after a switch, and a page's
after a swipe, are set in the same lane. During a swipe each page carries its own band in its
snapshot, so the band slides away with the page it belongs to and the
next page brings its own. The layout picker and the alarm cover the
whole strip, band included, as they cover the markers: the band returns
when they go. Locked and dark: see Locked and dark.

*Changed 2026-12-06 (Matt's decision, accepting the reflow).* Until
then a critical reading on another page had only its marker and the
critical edge flag, two "!" stacked in CRIT on ground in the end card's
padding: a GPU at 199° for an hour after OK showed as a 1 mm mark (the
isolated critique C, P1 #1 and its first of three changes). The band
was held back because it narrows the end card whenever another page
changes state, a layout rule and not a mark; Matt chose it knowing that,
and the finger rule above keeps the reflow from ever moving a control
under a touch. The thin "!" flag stays, for warnings only (and as the
stand-in above).

*Changed 2026-12-06*: the flag was 4 × 28 px at columns 0–3, half in
the band the bezel may hide, the same shape for warning and critical
(hue alone), and in `3-hot` it touched the amber card beside it.

*Changed 2026-12-06 (second review)*: the flag was a 6 px pill with
"!" knocked out of it in 2 px strokes, and a 1.5 px ring. Both reviews
found the "!" did not resolve from the seat (a 2 px stroke is about
2 arcmin, under a 0.7 px blur it is gone), so the flag read as a
coloured sliver and warning and critical differed only by 22 against
36 px of height; and on Home the critical flag stood 1.5 px of ground
and 1.5 px of card from the pause key, so it read as that key's edge.
The glyph is now the flag, at 5 px strokes, and the ground reaches the
content edge. Tested in `edge_flags_point_the_way_inside_the_safe_area`
(the 4 px gap) and `a_critical_band_stands_at_its_end_inside_the_safe_area`.

*Not done, and why:* a chip naming the reading ("CPU 172°") does not fit.
The marker margin is rows 2–5 (rows 0–1 are `SAFE`), four rows against
13 px for 18 px text, and a chip anywhere lower covers a card's
content. Nor a named end tile (*withdrawn by Matt, 2026-12-06*): a 64 px
tile with the reading's name and number took the end control's place
(Home's pause key moved 140 px, so a habitual pause tap turned the
page), and its rework, which kept every control in place, left no room
for the name on most pages of the default layout. The name goes on the
name card for a moment instead (above).

### Takeovers

- **Now playing** (`takeover-now-playing.png`): when the track changes,
  the whole card band (rows 6–46) becomes B's media scene: artwork 35 px,
  the artist, a progress line, "1:37 / 5:18", the full title at 26 px
  on `BASE_SCENE_TITLE` 41 (its descenders end on the card's last row;
  on 43 until 2026-12-06 they ran into the bezel rows: critique G),
  and prev / play-pause / next keys 50 px wide. The artist and times are
  TEXT2 and the progress line cream (information, not touch). Markers
  stay.
  Same timing as today's takeovers (`seconds`, kept up while touched).
- **Volume** (`takeover-volume-right.png`, `takeover-volume-left-held.png`):
  a card over **part** of the page, aligned `right` (default) or `left`,
  with a set `width` snapped to the card edges of the page under it (the
  nearest edge within 40 % of the width, `TAKEOVER_SNAP` in `engine.rs`,
  but never narrower than `TAKEOVER_MIN` 320 px or the width given, so
  its slider keeps a track of about 125 px or more;
  `takeover-volume-snapped-system` shows 320 snapping out to 448 over
  System, since 256 is under `TAKEOVER_MIN`),
  so what it leaves stays where the eye left it and no card is cut in
  two. On Home the clock stays; since the weather widened (open
  question 17), CPU and media make 306 px, so the volume snaps out to
  444 and covers the weather too (`5-volume`). Speaker, the new level at 40 px, the change in TEXT2
  ("+15"), and a slider whose part from the old level (a cream
  ghost mark at 40) to the new is bright and the rest calm. It has an
  accent rim, because it can be dragged. Where the page already shows the
  slider, there is no takeover; the slider moves.
- **Critical alarm** (`4-critical.png`, `takeover-alarm.png`): when a
  reading with a `crit` rises past it, the **whole strip** turns CRIT:
  warning icon, "GPU is too hot" with the reading's icon, "Over its 194°
  limit · check the fans", the reading at 50 px, and one white **OK** key
  (84 × 36). Every word is `CRIT_INK`, the action line too
  (`ALARM_DETAIL`, 4.7:1 on CRIT, AA; asserted in `theme.rs`): the
  headline outranks it by size and weight, not by tone. *Changed
  2026-12-06* (the second fresh critique): the action line was CRIT_INK
  mixed 18 % toward the red, 3.6:1, the lowest contrast on the alarm for
  the words that say what to do. It stays until the user taps OK or swipes it away, or the
  reading has been back under its limit for 10 s. The OK key's touch
  zone runs from x 546 to the strip's right end (`alarm_ok_span`), wider
  than the key drawn, so a hurried tap at the edge still lands. After OK the page
  returns; that reading's card stays in its critical style
  (`takeover-after-ok-system.png`); seen from a page that does not show
  it, its page's marker stays red and the critical band stands at that
  end (`takeover-after-ok-home.png`). The alarm re-arms only
  after the reading has stayed below the limit for 30 s. While up, it
  breathes: its red eases between 100 % and 88 % brightness over
  `MS_ALARM_BREATHE` 2.4 s, the only looping motion in the system.
- **The alarm with several readings** (`alarm-*.png`; *added
  2026-12-25*, chosen by Matt; critique S's P1). It named the newest
  alone and one OK acknowledged them all, so an owner could dismiss a
  fault he had never seen. It now **names every one, side by side on the
  same red strip with the same OK**, the first to go critical first, so
  a newcomer never takes the place of one being read. The alarm for one
  reading is as it was, to the pixel.
  - **Two** (`alarm-two`, `alarm-two-load`): half the room each
    (`ALARM_ROOM` 476 px), a `ALARM_RULE_W` 2 px rule between. The name
    in `TITLE_BIG` 26 (both in `TITLE` 20 where one does not fit whole),
    under it what is the matter in `BODY` ("too hot", "too high"), and
    the number at 36 after them.
  - **Three or more** (`alarm-three`): name and number on one line,
    `TITLE` 20 and 28 px (26 where that is what it takes to fit), "too
    hot" under them. Each number has the room of three figures and each
    state the room of "was too high", so nothing moves as they change.
  - **More than fit** (`alarm-five`, `alarm-three-long-names`): as many
    as do, two at least, then a last column, **"+2" over "more"**. The
    default layout has three that can alarm, and all three fit. A name is
    cut with an ellipsis before a second reading loses its place; a
    number never is.
  - **One back under its limit** says so where the others say "too hot":
    "was too hot", with its number now (`alarm-two-one-back`,
    `alarm-three-one-back`). It leaves by itself after its 10 s and the
    others stay.
  - **Two cards of one name** are told apart in words (`told_apart`): a
    load beside another "GPU" is "GPU load" (`alarm-same-name`); any
    others still alike take the word their signals differ in ("Disk
    nvme0"). Settled over the layout, not over what is up, so a name does
    not change as others come and go. One reading alone still goes by its
    card's label.
  - **What goes**: "Over its 194° limit · check the fans" and the
    reading's icon have no room beside another reading. Which readings,
    and how high, come first.
- **OK answers for what the strip has shown, and nothing else**
  (`Engine::answer`). A tap on OK, or a swipe, acknowledges the readings
  the alarm had been naming for at least `ALARM_SEEN` 0.5 s when the
  finger landed. Any other stays, and the alarm goes on with it: one that
  did not fit (`alarm-five-after-ok`: OK, and the last two come up), one
  that went critical as the finger was on its way, or one that did while
  it was on OK. So three readings are one OK, five are two. The half
  second is what a person needs to see that something came up and to hold
  back a finger; it holds for a lone alarm too, which used to go under a
  tap meant for the key it had just covered. A finger that landed sooner
  answers nothing, and OK does not light under it. *Not chosen:* OK
  stepping through them one at a time. Each would have the whole strip,
  but three faults would take three taps in the same place, each hiding
  that there are more, and a hurried double tap is just how one is
  dismissed unread. Tested:
  `several_critical_readings_are_all_named_and_ok_takes_what_it_names`,
  `a_reading_that_appears_as_a_finger_lands_is_not_answered`,
  `what_does_not_fit_on_the_alarm_comes_up_after_ok`,
  `a_reading_that_clears_itself_leaves_the_others_up`,
  `readings_of_one_name_are_told_apart`,
  `the_alarm_names_what_fits_and_counts_the_rest`.

### Layout picker

*Provisional (2026-11-22), Matt's to overturn.* Pages go left and right;
layouts would be the other axis, but the strip senses no vertical
position (`docs/USB_PROTOCOL.md`), so **hold, then slide** stands in for
an up or down swipe.

- **Gesture.** A finger held within `HOLD_STILL` 24 px for 0.5 s arms.
  *Provisional (2026-12-05, second change), Matt's to overturn:* where
  the spot under the finger has no hold action of its own (and there are
  two or more layouts), **the picker opens as it arms**, with the finger
  still (`picker-armed.png`), so the row is on the strip before the
  finger moves. On a
  spot with a hold action (a key's `hold`, a transport key, a news card
  with a headline) arming waits for the lift as before: the hold fires
  on the lift, and moving `HOLD_SLIDE` 24 px away opens the picker
  instead. Either way the row starts to follow the finger once it has
  moved `HOLD_SLIDE` from where it armed (a short, sure push, so a
  resting finger never moves it). Before, the picker opened only at
  that 24 px, which in Matt's tries (held 0.6–0.9 s, then a 150–200 px
  flick at 1,000–3,000 px/s, lifted mid-flick) left it on the strip
  for 0.1–0.2 s: "too quick to see". **Lifting never chooses and never
  closes** (*provisional, 2026-12-05, third change*): the row stays
  open as a menu (below). Lifting while the finger still moves faster
  than `FLICK_SPEED` 800 px/s (the slowest flick that turns a page) is a
  **flick**, and scrolls the row exactly one card from where the
  highlight was when the finger landed, in the flick's direction (a
  finger moving left brings the next), however far it went; at the end
  of the list it stays. Until the third change a flick chose that layout
  and switched to it. It opens only with two or
  more layouts; with one, the slide ends quietly (no hold action, no
  swipe). A swipe
  never opens it: none stays within 24 px for half a second first
  (`swipe-slow.trace`, `swipe-matt.trace`); nor does a tap or a brush.
  It never opens from a slider: past its 4 px dead zone a slider moves,
  even after a still hold.
- **The scene** (`picker-*.png`) covers the whole strip, page markers
  and any critical band too. Left to right (*the 2026-12-06 critique, both reviewers: no
  title, no visible way out, an unreadable "current" dot, cut cards read
  as blank keys*):
  - **Its title**, "Layouts" (`LABEL`, TEXT2, on the ground) from
    `PICKER_LEAD_X` 8, on the cards' baseline (`PICKER_BASE` 34), 71 px
    of the title's 74 px of room (`PICKER_TITLE_ROOM`; a longer
    translation is cut by `fit`). The same in every state, open under
    the finger or left open as a menu. It is information, so never the
    accent. *Changed 2026-12-25:* once the finger lifted it said "Tap
    one", and over the name of the layout in use that read as an
    instruction to tap that layout ("Tap one / Gaming"), which only
    closes the picker. No instruction fits there while a name stands
    under it; the raised cards, none filled, say what to do. **Under it,
    the layout in use by name** (`picker-*.png`: "Layouts" over
    "Movies"): two `LABEL` lines at the news headline's 18 px pitch
    (`PICKER_TITLE_BASE1` 23.5, `PICKER_TITLE_BASE2` 41.5), the title in
    TEXT2 and the name in TEXT, cream as its card's name is. Only a name
    that fits the 74 px whole (about eight letters: "Default", "Gaming");
    a longer one ("Late-night streaming with chat") leaves the title on
    its own line at `PICKER_BASE`, as before, and its card's bar says it.
    *Added 2026-12-06 (visible navigation, merged with Matt's
    approval; critique J: "Show the current layout's name in the picker's
    title slot rather than only an underline").* "Layouts · Desk" on one
    line is 130 px, so the name goes under the title.
  - **A "more" slot** `PICKER_MORE_W` 16 px wide: while more layouts lie
    beyond the lane that way and the row stands still, a chevron
    (`PICKER_MORE_H` 12 px, `PICKER_MORE_STROKE` 2.5) in TEXT2. While a
    card slides through the slot it says so itself, and the chevron
    gives way.
  - **The lane**, x 102–574 (`PICKER_LANE_L`, `PICKER_LANE_R`): one row
    of `PICKER_CARD_W` 152 px cards, `PICKER_GAP` 8 apart, in the
    store's order (by name). The lane is exactly three cards and their
    gaps wide, so a row at rest never shows a card cut by its end. A
    card sliding past either end fades out over `PICKER_GAP` into the
    slot (the row is drawn on its own and laid into the lane,
    `Canvas::blend_columns`), never cut through a letter, and is gone
    before the title or the key.
  - **The other slot**, then **the close key** at the strip's right end:
    a raised key face `PICKER_CLOSE_W` 44 (`TARGET_MIN`) by the card
    band, from x 594 (`PICKER_CLOSE_X`, `EDGE` from the end), with the
    `x` glyph in the accent, as any key's. A tap anywhere from the lane's
    end to the strip's end closes the picker with no switch
    (`picker_close_span`), so a hurried tap at the edge still lands, as
    the alarm's OK does.
  - **A chevron is a control** (`picker_scroll_at`): a tap on it scrolls
    the row one card that way and the picker stays open. The left one
    takes all the room before the lane, the title included; the right
    one the 20 px between the lane and the close key, too narrow for
    `TARGET_MIN`: a miss to the right closes the picker, one to the left
    picks the card there. A slide scrolls the row too, with no aiming.
    With nothing that way there is no chevron, and the slot and the
    title close the picker. Before 2026-12-24 a tap on either closed it.

  Cards are key faces (KEY, lit top edge) with the name in `TITLE`, cut
  by `fit` (152 px leaves 134 for the name: "Forecast test" whole).
  **The accent fill marks the card a finger is acting on, and only while
  it is** (`Engine::picker_lit`), name in the accent's ink: under the
  finger that opened the row, the highlight its slide has reached (the
  layout in use before it moves); under a finger resting on the open
  menu, the card a tap there would choose (`picker-finger-on-card.png`),
  or none on the title, a slot or the close key; under a finger
  scrolling the menu, the highlight again; and the tapped card while it
  confirms (`picker-tapped.png`). **With no finger on the strip no card
  is filled** (`picker-waiting.png`, `picker-lifted.png`): lifting
  chooses nothing, so nothing may look chosen. *Changed 2026-12-06*
  (critique round three, both reviewers' P1, Matt's choice of fix): the
  fill stayed on the card the lift left the highlight on, which read as
  chosen, and the quiet close then read as a failed switch. The gesture
  and its timings did not change. **The layout in use has a bar under its name**, as wide as the
  name's room (`PAD` in from each side), `PICKER_NOW_H` 3 px tall from
  row `PICKER_NOW_Y` 41, below any descender, in the name's colour:
  cream on KEY, the accent's ink when it is also the highlighted card.
  It is information, so never the accent, and it moves nothing: the card
  and the name stay where they were (`picker-select-1.png` shows the
  highlight one card from it). Was: a dot `PICKER_DOT_R` 2 px under the
  name, under 1 mm on the panel, which neither reviewer could see from
  the seat. Three whole cards fit; with more, the row at rest stands
  flush with the lane's ends (`picker-many-end.png`). With fewer, the
  lane beyond the last card is bare ground (`picker-two.png`).
- **The row moves with the finger, as pages do** (*provisional,
  2026-12-05*). A finger moving left slides the row left and brings the
  next layout (the one to the right) to the middle of the lane; moving right brings
  the previous one. The row travels one card per `PICKER_STEP` 72 px
  (about 14 mm) of finger travel from where the picker opened, so it
  moves 2.2 times as far as the finger (2.6 with the 180 px cards before 2026-12-06); the highlight is on the card
  nearest the lane's middle (`picker-sliding.png`: 43 px left of the opening
  point, Night has come nearer the centre than Movies). So the selection
  is `current − round(dx / PICKER_STEP)`, each card's span centred on it,
  and it stops at the ends without wrapping, the row with it. The row
  moves only once the finger has gone 2 px from where it last moved it,
  so a resting finger's pixel of wobble does not shake it. Until
  2026-12-05 the highlight moved the way the finger did over a still
  row, which made a leftward flick (the page swipe's "next") pick the
  previous layout.
- **Once open, it is a menu** (*provisional, 2026-12-05, third change,
  Matt's to overturn*). Matt opened the row, lifted, and then tapped the
  card he wanted, 50–136 ms after the lift; the lift closed the row (or
  started its switch) and the tap was thrown away as the lift's bounce,
  so he could not pick (`menu-matt-*.trace`).
  - **The lift leaves it open**, the highlight where the finger left it
    (unlit: it only says where the row stands and where the next slide
    starts): the row eases onto the highlighted card over
    `MS_PICKER_SETTLE` 200 ms (ease-out, as a takeover fades;
    `picker-settling.png`, a quarter of the way back from a flick that
    carried the row half a card past Night) and stands there, no card
    filled (`picker-lifted.png`).
  - **A tap on a card switches to it**: the card is highlighted where it
    stands (the row does not move under the finger;
    `picker-tapped.png`), and the switch follows `MS_PICKER_CONFIRM`
    150 ms later, so the choice is seen before it is made. A slow tap
    (held past half a second) counts as a tap. A tap between two cards
    goes to the nearer. A tap on the current layout's card closes the
    picker with no switch.
  - **A swipe or a drag scrolls it** as the opening slide did: the row
    moves with the finger, one card per `PICKER_STEP`, from where it
    stood when the finger landed (a finger landing while it eases stops
    it there, as a page grabbed mid-spring does), and the highlight on
    the card at the centre; a flick scrolls one card. Lifting after it
    leaves the row open again.
  - **It closes with no switch** on a tap on the close key, or anywhere
    else that is not a card (the title, a slot, the bare ground beyond
    either end of a short row), or after `MS_PICKER_QUIET` 5 s with no
    finger on the strip (a finger resting on it holds the time off; each
    lift starts it again). A card counts only inside the lane, where it
    is drawn whole (`picker_card_at`), so a tap never picks a layout
    whose name it cannot see. The close key draws what was already
    there: until 2026-12-06 the bare ground closed it too, but nothing
    on the strip said so.
  - **Bounce.** While it is open, a touch that starts 40 ms
    (`CHATTER`) or more after a lift is a new touch, even inside the
    250 ms a slide's lift otherwise ignores; one sooner is the
    hardware's chatter and ignored, and a contact under 30 ms
    (`MIN_TAP`) is still a brush. Matt's taps came 50–136 ms after the
    lift; neither recording of his picker tries has a re-contact under
    50 ms.
- **A touch during the confirmation** ends the wait: the switch goes out
  first, as the finger lands, and the touch is then the strip's like any
  other (a tap acts, a swipe swipes); the new layout's name is not shown
  under that finger. Chatter within 40 ms of the tap's lift is no new
  touch. No takeover comes up over the picker, open or confirming. If the
  window switches or renames a layout while it is open, it closes: what
  it offered is out of date.
- **The alarm wins.** Over the alarm a hold-then-slide is a swipe (it
  puts the alarm away) and the picker never opens; if the alarm rises
  while it is open, with a finger on it or not, even while a tapped card
  confirms, it closes without switching (a new layout could stop
  watching the reading that raised it).
- **After a switch** the new layout shows from its first page (the
  engine keeps no page per layout), under its name for a moment
  (`layout-name.png`): one full-width card, "Layout" in `LABEL` TEXT2 and
  the name in `TITLE_BIG` TEXT, no accent, page markers above. It fades
  in as a takeover does, stays `MS_LAYOUT_NAME` 1.5 s (1 s until
  2026-12-05, provisional) and fades out; a touch on the strip ends it at
  once. A switch made from the window or `nexusctl` shows
  no name and keeps the page, as before.
- The switch is the window's own edit (`Edit::Activate`), so it is
  undoable as "Switch layout" and the window follows it live.
- **A hint, until it is used** (`layout-hint.png`; *added 2026-12-06,
  visible navigation, merged with Matt's approval*: critique J's H6,
  "layouts sit behind an invisible hold-then-slide"; *repeats since
  2026-12-24; says where since 2026-12-25*). While two layouts or more
  exist and the owner has never opened the picker, the strip says **"Hold
  anywhere for layouts"**, or where a hold does (below), now
  and then, on the name's card (one card across the lane, the sentence in `TITLE_BIG`
  TEXT, no word before it, no accent: it is information). It comes at a
  calm moment: `HINT_CALM` 3 s after a finger last lifted (the owner has
  just used the strip and is likely still looking; whatever the touch did
  has happened and a page's name has gone), and not later than
  `HINT_LATE` 10 s after it; only with nothing else over the page or on
  its way (a takeover, a name, the picker, a switch, the alarm), no
  finger down, the page still, someone at the screen, and no reading
  critical anywhere. It fades in as a takeover does, stays
  `MS_LAYOUT_HINT` 2.5 s, and fades out; it dims with the page. A touch
  ends it at once and goes to the page, as with a name.
- **Only what is true of the page under it** (*2026-12-25*, critiques S
  and T: "anywhere" was false on default Home, where a hold on the media
  card skips the track, on Launch and on a headline, and a slider never
  opens the picker). "Hold anywhere for layouts" where a hold opens the
  picker all along the page (System, Desk). Else the first card from the
  left that opens it wherever it is held, by the name it has for itself:
  "Hold the clock for layouts" (Home, Launch; `layout-hint-home`), "Hold
  CPU for layouts". A page with no such card (Music while a track plays:
  a slider, and a card with keys on it) shows no hint; it waits for the
  next calm moment on a page that has one. `Engine::layout_hint` feels
  along the page with the hold's own test (`holds_at`, `slider_at`), so
  there is no second list to go stale, and the hint goes at once if it
  stops being true while it stands (another page, a first headline).
  *Tried on paper, and why not*: "Hold a card with no lit edge": a slider
  has no lit edge either and never opens the picker, nor has a hero key
  that says its hold in words, and it teaches one sign by another; the
  hint only on pages where "anywhere" is true: default Home, the page
  most looked at, would never have it; a picker that opens from any
  longer hold: changes what a hold does, for a sentence's sake. Tested:
  `the_layout_hint_is_true_of_the_page_it_shows_over` (by holding a
  finger all along what each hint names).
- **How often** (`Learning::hint_due`; *changed 2026-12-24*, chosen by
  Matt; critiques Q and R: it showed once ever, and an owner who missed
  those 2.5 s had no route to layouts). Each time it has stood its whole
  time it waits twice as long: a day, then 2, 4, 8, 16, then
  `HINT_DAYS_MAX` 30 days each time. An owner who touches the strip daily
  sees it on days 0, 1, 3, 7, 15 and 31, then monthly: 15 s in the first
  month, never twice in a day once it has been read. The first week is
  when it teaches; after a month of leaving it alone the owner likely
  does not care, and a line a month keeps the way there from being lost.
  A hint a touch ended was not read and does not count, but is not
  offered again for an hour (`HINT_AGAIN`): it came at the next calm
  moment, which for an owner busy with the strip was every few seconds.
- **Opening the picker ends it for good**, however it was opened, on the
  strip or with `nexusctl hold`. The daemon keeps the count, the time it
  last stood and that the picker was opened in `nexusd.learned` beside
  the store (docs/STORAGE.md); deleting the file starts it over. An owner
  the once-ever hint was shown to counts as having seen it once, and it
  is due again: the old file did not say whether they ever used it. One
  who did sees it on the same schedule until they next open the picker.

#### When a key's action fails

*Added 2026-12-25* (the reviews: a key whose program was missing answered
the press and then did nothing, for ever; the log had it at most). The
name card says so in one sentence, `failed-key`:

| What was touched | What it says |
|---|---|
| A key with a label that runs a program | "Browser did not start" |
| A key with a label that opens something, or the music player | "Files did not open" |
| A card or key without a label | "The program did not start", "The app did not open", "The music player did not open" |
| A headline | "The article did not open" |
| A card that opens the settings window | "Settings did not open" |

- **What counts** (`actions::start` in the daemon): the program could not
  be started, or the service manager's launcher says that it could not
  start it, or there was nothing to start (no music player and no page to
  show instead, a news link that is refused). A program that starts and
  then ends with an error has *not* failed: many launchers end so with
  the app up, and a strip that cries wolf is not believed. So a program
  that starts, finds nothing to open and gives up is not reported either.
- **Never the command**: not the program, a path or an address; the log
  has those. A label longer than 20 letters is cut (`in_sentence`). A card
  that shows a reading is not named: "CPU did not start" is about the CPU.
- **When**: at once if the strip is free. It waits for a finger to lift,
  another name on the card (a critical reading's goes first), the picker,
  a moving page, the alarm and the lock, and is dropped `FAILED_STALE` 8 s
  after the touch: later it is no longer about what was just done. The
  layout hint waits for it. The alarm, a touch, the lock and the picker
  end it. It does come over a takeover: the key may be on one.
- **A way on** (*2026-12-25*, critiques U and V: a dead end): where a
  card's own action failed, a key stands beside the words, the same as Launch's own Settings key
  (`FAILED_KEY_W` 128, at the lane's right end), and opens the settings
  window at that card, where its action can be changed. The card then
  stands `MS_FAILED_KEY` 4 s: read, decided, reached. Only the key takes
  the tap; touched anywhere else the words go and the touch is the
  page's, so the same key tapped again is tried again. A swipe from the
  key is a swipe. No key for an article (its settings would not help) or
  for the settings window itself. The strip still does not say why: the
  log does. `failed-key`, `failed-key-pressed`, `failed-key-long`;
  tested: `beside_a_failure_a_key_leads_to_the_cards_settings`.
- Without a key it stands `MS_FAILED` 2 s, at the brightness setting by night as a
  layout's name does: it answers a touch. Not red or amber: those are
  readings' colours, and nothing is in danger.
- *Tried on paper, and why not*: words on the key itself: 128 px holds
  "Browser" and no sentence, and the page may have turned; a mark left on
  the key: one more sign to learn, and it would need a rule for going;
  naming the program ("firefox not found"): the owner's own label is what
  they touched.
- Tested: `a_key_that_could_not_start_says_so_by_its_label`,
  `a_failure_waits_for_a_free_strip_and_goes_stale`,
  `a_failure_is_put_in_plain_words`, and in the daemon
  `only_a_program_that_cannot_start_has_failed`,
  `a_failed_effect_goes_back_to_the_engine`.

### Motion

Calm and quick, never bouncy. All eases are ease-out (decelerating, like
something settling), except where noted.

| Event | Duration | Feel |
|---|---|---|
| Key press in / out | `MS_PRESS` 60 ms in, 120 ms out | The face sinks at once and lifts gently |
| Hold fill | `MS_HOLD` 500 ms, linear | Steady, so the user can time it |
| Words of a hold | at `HOLD_WORDS_AT`, half way through the fill, until the lift | At once, no fade: there is a quarter of a second to read them before it is armed |
| Value change (numeral, bar) | `MS_VALUE` 400 ms | Bars glide to the new length; numerals change at once (no rolling digits) |
| Page swipe | follows the finger; release settles in `MS_PAGE` 280 ms | Existing gesture physics; ease-out |
| Takeover in | `MS_TAKEOVER_IN` 220 ms | Fades and rises 3 px into place |
| Takeover out | `MS_TAKEOVER_OUT` 320 ms | Fades; slower out than in |
| Layout picker | immediate (opens as the hold arms); the row follows the finger, the highlight on the card at the centre | Moves as pages do, one card per 72 px |
| Layout picker, lift | `MS_PICKER_SETTLE` 200 ms onto the highlighted card, then open, no card lit, until a tap or `MS_PICKER_QUIET` 5 s | Ease-out, as a takeover |
| Layout picker, tap on a card | highlighted at once, the switch `MS_PICKER_CONFIRM` 150 ms later | The choice is seen before it is made |
| Layout name after a switch | takeover in, `MS_LAYOUT_NAME` 1.5 s, takeover out | As a takeover |
| Page name after a swipe or a band's tap | takeover in, then takeover out (`MS_PAGE_NAME` 0); while learning (the first 20 that stood), `MS_PAGE_NAME_LEARNING` 1 s between | As a takeover; a touch ends it |
| Layout hint, ever more rarely until the picker has been opened | `HINT_CALM` 3 s after a lift: takeover in, `MS_LAYOUT_HINT` 2.5 s, takeover out | As a takeover; a touch ends it |
| A key's action that failed | takeover in, `MS_FAILED` 2 s, takeover out, once the strip is free | As a takeover; a touch ends it |
| Alarm in | immediate cut | Never animated in: it must not be missed |
| Critical band in or out | immediate, once no finger is on the strip | Still: no breathing, no fade; the end card's reflow waits for the lift |
| A band's reading named (once per reading and band) | at once when the strip is free: takeover in, `MS_CRIT_NAME` 1.2 s, takeover out; after a page's name, not with it | As a takeover; a touch ends it |
| Alarm breathing | `MS_ALARM_BREATHE` 2.4 s, sine | Slow, like breathing, not flashing |
| Thumb grow on hold | `MS_PRESS` | |
| Marquee | see Long titles | |
| New headline | immediate | Replaced at once, no fade or slide: every `rotate` (12 s) is too often for motion in the corner of the eye. Never a takeover |

### Brightness, idle and night

- **Brightness** (setting, `brightness`, 40 to 100 %; Settings offers
  40, 60, 80 and 100): how bright the strip is drawn at its brightest.
  It is drawn in the frame, through the same tone-preserving dim as idle
  and night; the panel's backlight is not touched (docs/USB_PROTOCOL.md,
  "Brightness Control"). Frames: `brightness-80-home`, `-60-home`,
  `-40-home`.
- **Idle**: after `IDLE_DIM_AFTER_S` 300 s with no touch and nothing at
  warning, the whole frame dims to `IDLE_DIM` 60 %. A touch, a takeover or
  a warning brings it back at once.
- **Night**: between the user's night hours (setting), the frame dims to
  `NIGHT_DIM` 35 % (`default-night-desk.png`); nothing is redrawn smaller.
- **How they compose**: idle and night dim *below* the brightness, never
  above it, and do not add up with each other: the frame is drawn at
  `brightness × min(night, idle)`, but never under `DIM_FLOOR` 25 %. The
  floor is U0's legibility card: "Aa reads from #484848" (`GREY_READ`),
  and at 25 % a lost reading's TEXT3, the quietest words on the strip,
  is still that light (`theme` test `the_dimmest_frame_still_reads`).
  So 40 % at night is 25 %, not 14 %.
- **What stays at the brightness**: warning and critical cards, the
  trouble markers, edge flags and critical bands, a band's reading named
  on the name card, a key's failure said there, a takeover's cover, the
  layout picker and the layout name after a switch are drawn at the brightness, not
  dimmed below it: trouble and what a finger just asked for are never
  dimmer than the user chose. Frames: `brightness-60-night-system-hot`
  (the warning card at 60 %, the rest at the floor),
  `crit-band-night-60-home` (the band and the warning card at 60 %).
- **The alarm is always full brightness**, whatever the setting, the
  hour, the lock or the displays.
- **How it dims** (`theme::dimmed`): not evenly. The ground and cards keep
  the dim level; the lightest pixels lose only `DIM_FIGURES` (half) of
  what they do, eased by lightness so the order of tones never changes.
  At night a cream numeral keeps about 68 % and a lost reading's TEXT3
  about 59 %, so live figures stay brighter than a lost reading is even
  by day, and at twice its contrast in the same frame. Before the U3
  polish the whole frame scaled to 35 % and a live number at night
  looked lost. Lost keeps its own marks besides contrast: the broken
  link, and its time where there is room. Frames:
  `default-night-system-lost` beside `default-day-system-lost`.
- When nothing matters (idle, nothing playing), the strip shows the user's
  first page as it is; it never invents a screensaver.

### Locked and dark

The strip follows the screen (`Input::Presence`; the session source,
`nexus-sources/src/session.rs`, says how it is read on each system).

- **Locked** (the session's screen lock is up): the strip stops showing
  anything personal. It shows the time alone: one full-width clock card
  (narrowed only for a critical band, below),
  the clock widget at hero size, with no page markers, dimmed as idle
  is (`IDLE_DIM` × brightness, or the night dim in night hours) and still
  ticking. Frames: `locked`, `locked-night-12h`. Not a blank strip: a
  strip that goes black when the screen locks looks unplugged or broken,
  and a desk clock is what a glance at a locked desk wants. Not the
  first page: a track title, a headline and a launcher are the user's
  business, and a key that does nothing while locked must not look like
  one. A clock on a flat card offers nothing to touch (Keys and touch
  affordances), so nothing invites a finger.
- **Dark** (the displays are asleep, or the machine is about to sleep):
  the strip draws black (`theme::OFF`) and stays so until they wake. The
  strip goes to sleep with the screen it sits under; a clock alone in a
  dark room is a light left on. Before the machine sleeps the black
  frame is sent first (a logind delay inhibitor waits for it), so a
  machine that keeps USB powered in sleep does not show a stale page all
  night.
- **Touch while locked or dark does nothing**: no tap, hold, slide,
  swipe or picker. A touch under way when the lock comes is dropped
  whole; it does not fire on the lift. Nothing takes over (a volume
  change, a new track), and a takeover or the picker that was up goes
  (the picker without switching), as does the layout name.
- **A critical band shows while locked** (*2026-12-06*), beside the
  clock, at the end it stands at on the page that will come back, the
  clock card narrowed for it (`crit-band-locked`), at the brightness
  setting like all trouble. It is not personal (no name, no number,
  nothing to touch), and critical asks for action, as the alarm does:
  a reading answered with OK and still critical should not vanish
  because the screen locked. The side is the page's, so unlocking
  moves nothing. The name card does not name its reading while locked
  (that would put a name and a number on the locked strip); it names it
  as the strip comes back, if it has not been named beside its band
  yet. **Dark, it does not show**: the strip stays black, as
  the screen above it is; the alarm is what wakes it, and an answered
  one does not rise again until the reading has been under for 30 s.
- **The alarm still shows**, locked or dark, at full brightness, as
  anywhere: a GPU at 95 °C matters more than a locked screen. Its OK
  key and swipe answer it as usual; they are the only touches taken
  while locked. When it clears, the strip goes back to the clock or to
  black. A warning short of critical waits for the unlock, where its
  card and marker are as they were: it asks for a look, not for action.
- **Coming back**: unlocking, or the displays waking, puts back the page
  that was showing, at full brightness (as a touch would: the idle
  timer starts again).

### Icons

**Phosphor** 2.1.2 (MIT, `@phosphor-icons/web`), two weights subset into
`assets/fonts/Phosphor-Fill.ttf` and `Phosphor-Bold.ttf` (70 glyphs,
`pyftsubset`; licence in `assets/fonts/licenses/Phosphor-LICENSE.txt`).
Phosphor's rounded joins and terminals match Rubik; Font Awesome (still
bundled for the shipped widgets) is blockier and is not used here.

| Glyph | Code point | Weight | For |
|---|---|---|---|
| cpu | U+E610 | Fill | CPU temperature |
| graphics-card | U+E612 | Fill | GPU temperature |
| memory | U+E9C4 | Fill | Memory |
| gauge | U+E628 | Fill | Load (as its own widget) |
| arrow-down / arrow-up | U+E03E / U+E08E | Bold | Network down / up |
| cloud (and cloud-sun, cloud-rain, cloud-moon, sun, moon) | U+E1AA, E540, E1B4, E53E, E472, E330 | Fill | Weather condition |
| cloud-slash | U+E1B6 | Fill | Weather with no data or stale |
| cloud-snow, cloud-lightning, cloud-fog | U+E1B8, E1B2, E53C | Fill | Snow, storms and fog (WMO 71–77 and 85–86, 95–99, 45 and 48). Drawn for the weather only: a layout cannot name them until the window's own subset has them (`icons::WEATHER_ONLY`) |
| speaker-high / speaker-low / speaker-x | U+E44A / E44C / E45C | Fill | Volume; muted |
| play / pause / skip-back / skip-forward | U+E3D0 / E39E / E5A4 / E5A6 | Fill | Transport |
| music-note | U+E33C | Bold | Nothing playing |
| map-pin-plus | U+E314 | Fill | Weather not set up |
| plus | U+E3D4 | Fill | Anything else not set up |
| link-break | U+E2E4 | Fill | Source lost |
| newspaper | U+E344 | Bold | News (Bold: the card is a key) |
| warning | U+E4E0 | Fill | The alarm |
| globe-simple, folder-simple, gear, game-controller | U+E28E, E25A, E270, E26E | Bold | Default launch keys |

The subset also carries icons for user keys (house, gear, camera,
envelope, chat, bell, code, calculator, rocket, browser, wifi, lightning,
fan, drop, thermometer, clock, calendar, headphones, power, image and
others). Fill is for things, Bold for actions on keys and for empty
states. Icon sizes: `ICON_HERO` 30, `ICON_MEDIUM` 26, `ICON_COMPACT` 22,
`ICON_KEY` 22, `ICON_SMALL` 17.

### Artwork

Album artwork when the player gives it (`mpris:artUrl`, where the
layout's `[media] album_art` allows it; docs/LAYOUT.md); otherwise a
generated placeholder: a warm two-colour sky, a sun and two soft hills,
seeded by the title (`draw::art`). The placeholder also shows while the
artwork is on its way and whenever it cannot be read; the change to the
artwork is instant (nothing on the strip fades in place).

Artwork is prepared once per track (`nexus_core::art`), off the render
thread, at exactly the sizes drawn: `ART` 33 px on medium and hero
cards, `ART_SCENE` 35 px in the media scene and the now-playing
takeover. The middle square of the image (a wide or tall one is cropped
to it), scaled by area averaging in linear light, so fine detail
becomes its true average tone and never moiré or a darkened edge. The
corners are rounded as it is drawn, as the placeholder's: `ART_R` 7 px,
8 in the scene. Paused artwork, real or generated, is dimmed 55 %
toward the card. A compact card shows none.

Never real artwork in mockups or frames: the frames with artwork
(`specimen-media-art-playing`, `-paused`, `takeover-now-playing-art`,
`-paused`) draw `art::test_card`, a two-colour geometric card with a
checker, a diagonal, a ring and a border that make a scaling fault show.

## Layout format additions

All optional; existing layouts keep working unchanged.

| Key | Where | Value | Meaning |
|---|---|---|---|
| `accent` | `[settings]` | `"#b6a2ff"` or a preset name (`lilac`, `sky`, `teal`, `mint`, `rose`, `lemon`) | The user's accent; default `lilac`; hues in amber and red's band move out of it |
| `night` | `[settings]` | `{ from = "22:30", to = "07:00" }` | Night dimming hours; none by default |
| `idle_dim` | `[settings]` | `true` / `false` | Idle dimming; default `true` |
| `brightness` | `[settings]` | 40 to 100 | How bright the strip is drawn, in percent; default 100. Idle and night dim below it (Brightness, idle and night) |
| `second` | `value` widget | a signal name, e.g. `"cpu.load"` | A second reading beside the first, from medium up |
| `second_label` | `value` widget | text | The second reading's name where it is named: the alarm says "GPU load". Default: the signal's last word there, and its icon on the card |
| `scale` | `value` widget | `[min, max]` in base units | Override the fixed scale (defaults per signal kind above) |
| `icon` | any widget | a Phosphor name, e.g. `"fan"` | Override the default icon (which comes from the signal). A value card shows its name instead, and its icon only where no number fits (Reading cards) |
| `align` | `[[takeover]]` | `"full"` (default), `"left"`, `"right"` | A takeover narrower than the strip covers only that side |
| `width` | `[[takeover]]` | px | Its width when `align` is `left` or `right`; snapped to the nearest card edge of the page under it when that is within 40 % of it |
| `type = "key"` | widget | with `icon`, optional `label`, `sub`, `tap`, `hold` | The new key widget: runs `tap` (any existing action: `run`, `open`, `page`, `media`, `publish`); `hold` arms at 0.5 s and fires on the lift |
| `critical` | `[[takeover]]`-like rule, built in | – | The alarm needs no key: any widget with `crit` arms it |
| `[news]` | top level | `feeds`, `rotate`, `max_age` | The feeds to read; see docs/LAYOUT.md |
| `album_art` | `[media]` | `"all"` (default), `"local"`, `"off"` | Where the media widget's artwork may come from; `"all"` fetches covers from the player's image host. See docs/LAYOUT.md |
| `type = "news"` | widget | optional `tap`, `hold` | One headline at a time; tap opens it, hold shows the next |
| `type = "forecast"` | widget | optional `show` (`"next-parts"`, the default; `"next"`; `"hours"`; `"days"`), `tap`, `hold` | The weather to come (Forecast) |
| `news = "open"` / `"next"` | action | – | Open the headline showing; show the next one |

`graph = "area" | "line"` on existing `value` widgets is accepted and drawn
as the fixed-scale bar (see Open questions). `warn` and `crit` stay in the
signal's base unit (°C).

## Do's and Don'ts

- Do put the accent only on things a finger can act on. Don't use it for
  a reading, a page marker, a heading or decoration.
- Do change area and brightness for severity. Don't signal trouble with
  colour on a number alone, or with a dot.
- Do keep a calm page free of amber and red. Don't colour a limit before
  its reading nears it.
- Do keep every bar on a fixed scale, in its own band. Don't autoscale,
  and don't let a bar or graph touch its numeral.
- Do write plain words in sentence case ("Add your town"). Don't show
  signal identifiers, shell commands or uppercase labels on the strip.
- Do keep every size in `theme.rs`. Don't put a number in a widget's code
  that a measurement on the panel might change.
- Don't draw anything essential in rows 0–1 or 46–47.
- Don't add a second text face, monospace, glows on black, or a second
  accent.

## Open questions

1. **Every size**, until U0's legibility card is read on the panel: is 15
   px LABEL readable at 60 cm, are KEY and TRACK (1.3–1.4:1 on CARD)
   visible, does WARN_SURFACE (L 0.35) read as "lit" on the LCD, does the
   bezel hide rows 46–47.
2. **History graphs**: dropped from the strip. If wanted back, the only
   honest place is a hero card at 480 px or more, in its own band above
   the bar, on the same fixed scale. Matt to decide.
3. **GPU warning limit**: assumed 80 °C (176 °F); the brief gives only the
   critical limit.
4. **Accent from album art** (PRODUCT.md, undecided): the derivation above
   would take a hue from the art just as from a setting; whether to offer
   it is open.
5. **Rubik's lack of hinting** on the real panel; and whether Rubik should
   also replace the five font choices or sit beside them.
6. **The Desk page** shows the same two things as Home (clock, weather),
   bigger and with more detail. It passes "not stretched", narrowly.
7. Whether the alarm should also sound or notify the desktop (not drawn).
8. Weather conditions beyond "cloudy" are mapped to Phosphor icons. Rain,
   snow and storms are now drawn in the forecast frames (2026-11-22);
   fog is not.
9. **Accents near amber.** The isolated review read a marigold
   slider beside a warning card as "a second warning". Settled in U3: a
   hue in the band 15°–105° moves to its nearer end (see Colour), and the
   presets are all outside it. The settings window should still say so
   when a pick is moved.
10. **Secondary text size.** The same review found 15–17 px labels (2.1 mm
    caps), including "limit 167°", small for 60 cm. Raised to 18 in the
    U3 polish (Typography lists what it costs); provisional until U0's
    card is read on the panel.
11. **Page markers** sat one row above the cards (rows 2–4, cards from 6)
    and read as crowded into the top margin. Settled in U3 by making them
    2 px tall (rows 2–3), leaving two clear rows; the cards stay put, so
    the hero numeral keeps its room. *Reopened and changed 2026-12-06:*
    the fresh critique found 2 px under what reads from the seat; they
    are 3 px again (rows 2–4, row 5 clear), the inactive ones at 3.7:1.
    *Changed again 2026-12-06 (critiques G and H, merged with
    Matt's approval):* 4 px, rows 1–4 (one `SAFE` row), 16 / 32 px, the inactive
    ones TEXT3 at 5.8:1; row 5 still clear. Whether that crowds the
    margin, and whether row 1 shows at all, is Matt's to judge on the
    panel; rows 2–5 is the one-token alternative.
12. **The hero reading's scale.** A hero reading's numeral is 40 px, not
    50, so its bar can run the card (the U3 review: a hero bar was
    shorter than a medium one). Clock, weather and the alarm keep 50.
    Provisional, Matt's to overturn; the other way is 50 px with no bar
    at hero.
13. *Closed (2026-12-06):* **edge flags** sat partly in columns 0–1,
    which the bezel may hide (`SAFE`). They now start at column 2 (end
    at 637), 6 px wide, inside the safe area. (Second review: 5 px
    strokes, the flag drawn as the "!" itself, still columns 2 and 637.)
14. *Closed (U3 polish 2, provisional, Matt to overturn):* a card's
    layout never changes with its value. The medium value card with a
    second reading is laid out for both at their widest and its sizes
    step down (to 28 / 20 px at 200 px) so the second's icon always fits.
15. *Closed (Matt, 2026-12-05):* **opening the music player on the
    default layout.** The daemon resolves it: a new action,
    `{ player = { fallback = "Music" } }`, asks `xdg-mime query default
    audio/mpeg` for the default player's desktop file and starts it with
    `gtk-launch`, off the daemon thread, the file name passed as one
    argument with no shell. With either program missing or no default
    set it shows the fallback page, as the key did before, and logs one
    line; nothing is said on the strip, unless that page is the one
    showing already (*changed 2026-12-25*, When a key's action fails). The default Music key uses it, so
    the idle media card on Home is now a key ("Open music") out of the
    box. Was: the Music key showed the Music page, which opened no player.
16. *Closed (Matt, 2026-12-05; changed 2026-12-06):* **the System page names CPU and GPU.**
    A medium value card with a second reading now names itself: its
    `label`, else the reading's short name ("CPU", "GPU"), top right at
    `LABEL`, over the second reading. Every numeral steps down a size to
    make room (32 / 20 became 28 / 18; the second at the new
    `NUM_SECOND_NAMED` 18), and the card is still laid out for the widest
    values and its name, never the values now. A name that does not fit
    ends in an ellipsis; numbers are never cut. Was: at medium the two
    cards differed by icon alone (the U3 polish 2 review). Frames:
    `default-p3-system`, `3-hot`, `specimen-value2-*`. Changed
    2026-12-06: the fresh critique read "CPU" over "6%" as one item, so
    each name now stands by its own number: "CPU" before 115°, "load"
    over 6% (see the size classes). *2026-12-24:* every reading card has
    this order now (Reading cards), the load's name and number from its
    bar's left edge, and the CPU's is 32 from a 199 px zone.
17. *Closed (Matt, 2026-12-05):* **wider default zones, not shorter
    units.** In the bundled default layout only (a stored layout is
    never changed, and nothing is migrated): System is CPU 192, GPU 192
    (from 204 each), memory 128 (from 108: "54%" at 32 / 22) and
    network 128 (from 124: "12 kB/s" at 22 / 17, over 20); Home is clock
    196, weather 138 (from 124: 40 / 26), CPU 110 (from 124: the same
    28 px numeral, its icon 17), media 196. "kB/s" keeps its "/s". The
    compact media card of the question is on the owner's layout (a 107
    px zone); no default layout has one (Home's media is a medium card,
    which shows no time), so it is unchanged. A cost: on Home, CPU and
    media now make 306 px, under the volume takeover's 320, so it snaps
    out over the weather too (the clock's date needs its 196). Frames:
    `default-p1-home`,
    `default-p3-system`, the scenes and takeovers over those pages. The
    *2026-12-24:* Home's CPU is 22 px, its name before it; 28 again
    would take 11 px more, which the weather can give only by going from
    40 to 32 px, and the media only by cutting "Nothing playing"
    (Reading cards). The
    question as it stood: **what "widest" costs on the owner's and the
    default layouts** (provisional, 2026-11-22). Laying compact cards
    out for "212°" and "100%" means: memory on the default System page
    (108 px) draws "54%" at 22 px with a 17 px icon, where it was 32 /
    22 until it reached 100% (and then lost its icon); a compact media
    card in a 107 px zone has no room for "9:26" and shows only its
    progress line (before, the time ran into the card's padding, and
    past an hour off the card). *Changed 2026-12-06 (visible
    navigation, merged with Matt's approval; critique J: the
    compact media card "is a lilac play key and a bare 3 px line: no
    title, no time"):* the time now has 41 px there, enough for a song's
    "9:26" (40); a track of ten minutes or more, whose time is laid out
    for "88:88", shows its whole minutes instead ("9" over "min",
    `live-p1-*`; "62" past an hour, `specimen-media-hours`; it was "9m"
    until critique round seven, which could be minutes left). A title word was the
    other way: "Weird" is 49 px, and a title's first word rarely says
    which song ("The", "A"), so the time won. Rate and weather, laid out the same
    way: network on the default System page (124 px) is "12 kB/s" at
    20 px, where it was 32 and ran off the card at "999 MB/s"; the
    owner's 106 px rate stacks its unit over a 20 px number; weather on
    Home (124 px) is 32 px, not 40, and in the owner's 107 px zone 28.
    Ways out: wider zones for those widgets; or "kB" without "/s",
    if Matt reads it as a rate.
18. *Closed (Matt, 2026-12-05):* **the forecast's default `show`** is
    `next-parts`, the next change and three parts of the day (see Next
    change and parts). Was: `next` (provisional,
    2026-11-22, Matt to choose by looking; see Forecast). Hours and
    days are one setting away; the forecast is not on the default
    layout.
19. *Closed (Matt, 2026-12-06):* **a critical band that flaps.** The
    band is held until its reading has been under its limit for
    `ALARM_CLEARS` (10 s), the alarm's own time to clear, so a reading
    hovering at its limit (a GPU throttling at 90 °C) does not narrow and
    widen the end card by 19 px at every crossing. The page marker
    follows the reading at once, as the card's colour does; only the
    band, which moves the layout, is held. A new layout holds none.
    Tested: `a_band_is_held_until_its_reading_has_been_under_a_while`.
    *2026-12-06:* the hold is now kept per reading, and never counts a
    reading the page shown draws (Page markers).
20. **A reading in view, judged differently.** Trouble elsewhere leaves
    out every reading the page shown *draws* (Matt's rule, 2026-12-06).
    Two layouts the default does not have are left to that rule: the
    same signal with lower limits on the other page (warn 70 there, 80
    here: at 75 the other page is amber, this card is calm, and no flag
    says so), and a card that shows the signal with no limits at all.
    Both would point the owner at a reading whose number is in front of
    them. Open: leave them out (as now), or count a reading the page
    shown draws when the other page judges it worse.
21. **What the page name covers.** It
    reuses the layout name's card, so it covers the page it names, the
    reading a band's tap went to see included
    (`page-name-after-band-tap`). It fades in and straight out, about
    0.5 s in all, rather than staying 1 s; a touch ends it at once
    (Matt, 2026-12-06). *Reopened 2026-12-06 (visible navigation, merged
    with Matt's approval):* while the owner is learning (the
    first 20 names that stood their time) it stays a second, about 1.5 s
    in all, and so covers the page that much longer; after that it is
    the 0.5 s fade again. Open: whether 20 is the right count, per
    layout rather than overall, and whether a held name should cover
    only the lane's middle rather than the whole page. *2026-12-06 (merged with
    Matt's approval):* the same card names a band's reading for about
    1.7 s, once per reading, after the page's name and never with it
    (question 23).
22. **The marks, at the seat** (merged with Matt's approval, 2026-12-06).
    Critiques G and H's P1 was legibility at the seat: the marks half is
    built (markers 4 px, notches 3 px, a 12 px least fill, one "!" on
    the band); the words half (18 px secondary text, or 20) waits on
    Matt's read at the panel. Open with it: the bar's empty TRACK is
    1.35:1 on CARD, so a fixed-scale bar's scale is close to invisible
    and a fill can read as floating; brightening TRACK is one token but
    also moves sliders and the progress line.
23. **Naming the band's reading** (critiques I and J, P1: the band names
    nothing). *The named end tile is withdrawn (Matt, 2026-12-06).* A
    64 px tile with the reading's name over its number was built
    (`agent-ab137e16ec3ab62cd`) and reworked so no control moves
    (`agent-ae6a7e898cc184673`); Matt rejected both: the first took the
    end control's place (Home's pause key moved 140 px, critique K's
    P1), and keeping controls in place left no room for the name on
    most pages of the default layout. The band stays 15 px, and since
    2026-12-24 carries its reading's name (Page markers).
    *merged 2026-12-06 with Matt's approval:* the name card names
    the band's reading for a moment as the band comes to stand for it
    (Page markers, "The band names its reading on the name card"). Open
    with it: (a) a reading that goes critical behind a band already
    standing for an earlier one that way is not named, since the band
    still stands for the first (its alarm named it; the markers and the
    tap still lead there); naming every new reading behind a band would
    mean the card can name one the band does not; (b) 1.2 s, against
    the page name's no stay and the layout name's 1.5 s; (c) after a
    swipe onto a page whose band has not been named (the reading was in
    view where the owner came from) it follows the page's name: about
    2.3 s of covered page after that swipe, once per reading; leaving it
    out there (counting it named) is the other way; (d) *closed
    2026-12-25:* the held case named a number back under its limit beside
    a red chip ("RAM 80%"); it now says "RAM back to 80%", with no chip;
    (e) "on System" at 18 px is on the floor
    Matt has yet to read at the panel (question 22). The name card also
    covers the page as question 21 says, now for this too.
24. *Decided 2026-12-24 (Matt):* a lost card whose own tap only shows a
    page opens the settings window while it is lost ("A card with nothing
    to show is a key").
25. **The marks at the seat** (2026-12-24): whether 3.6 px of corner in
    the accent's darker step reads on the panel. `Accent::text` for both
    marks is one token brighter.

## Shared identity

What the desktop settings window (Slint, `crates/nexus-ui`) must take from
this system so the two surfaces belong together:

- **Accent handling**: the same setting, the same OKLCH derivation
  (`Accent::from`), the same rule: accent means "you can act on this"
  (primary buttons, toggles, sliders, focus rings, the resize grip on the
  selected widget), never data, never warnings. The window's colour picker previews the four roles.
- **Neutrals**: the same warm browns and creams. In dark mode GROUND,
  CARD, KEY and TEXT map directly to window background, surface, raised
  control and text. A light mode inverts the lightness ladder at the same
  hue (about 60) and chroma: paper cream ground, walnut text, never
  blue-grey.
- **Severity**: the same WARN and CRIT, and the same rule (area and
  brightness, plus words, never hue alone).
- **Typeface**: Rubik, with the same weights (600 figures and titles,
  480–560 words), sentence case, tabular figures for any number.
- **Icon set**: Phosphor, Fill for things, Bold for actions, the same
  glyph for the same thing (the CPU chip on the strip is the CPU chip in
  the signal picker).
- **Corner language**: rounded throughout: 10 px surfaces, 9 px controls,
  pills for small chips and tracks, discs for thumbs; no sharp corners, no
  one-sided borders.
- **Tone of voice**: plain words that say what happened and what to do
  next ("Add your town", "Quit Steam and Nexus Open takes the strip back
  by itself"), never a shell command as the only fix. One state, one
  story: a message never takes back its own first line, and a button is
  offered only when pressing it does something the app is not already
  doing by itself.
- **Marks on the strip in the window** (Edit), each its own shape, so none
  depends on where it sits:
  - the page being edited: its bezel's edge, one 2 px neutral line
    (`text-2`);
  - the selected widget: a cream outline alone (2 px at 1x, 3 px at 2x;
    a corner tab was tried and read as a folded page), and the accent
    grip, 14 px wide, on its right edge when that edge can move (none at
    the strip's right end, so a full-width widget or takeover has none);
  - keyboard focus: the accent ring, 2 px clear of the whole strip, shown
    only when focus came by Tab or the arrow keys;
  - a widget not yet set up: the strip's own dashed accent outline.
- **When the strip is not showing the layout** (the service is down or
  starting, or the strip is unplugged, held by another program, without
  access, or needs a replug), the previews dim and a banner under the
  header says why and what to do: a heading (with the waiting dots
  inline while it starts), its words at a measure of about 70 characters,
  and one row of buttons, the first the one primary: beside the words
  when the banner is wide, under them when it is narrow. Its height is
  its content's. A critical banner is red in its icon, heading and edge,
  never its fill: on a red fill the accent primary clashed, and a primary
  of another colour in one state read as another kind of button, so the
  primary is the accent in every state. When the
  service started but does not answer, the primary is Restart the
  service (`systemctl --user restart`); Report is secondary. The status
  chip's popover hangs from the chip, right edges aligned, a caret on
  the chip, and is as tall as what it holds: with a banner up, only Copy
  diagnostics and the terminal commands that fit the state, one to a
  line in a monospace face, each copied on its own. A chip with nothing
  the banner does not already say opens nothing. When the service comes
  back after being down a while, "Connected again" shows once at the
  window's foot and fades by itself. A window opened while the service is
  down reads the stored layout straight from the store, read-only, and
  shows its pages dimmed; it never writes to the store then. The chip is a fixed slot whose colour, icon and word
  change and nothing else, and it stays neutral: it is a state, not a
  reading. Only a
  start that failed is critical, and the chip and the heading always
  tell the same story. While the service runs, editing stays on and says
  so; while it does not, every editing control (fields, Add, Equal
  widths, Delete page, Remove, Undo and Redo, the keyboard row) keeps its
  own shape and fades to 40%, never gaining a fill or box it does not have
  when on, stops responding, and one line names the lock (the banner says
  what to do). A press on a locked page is still answered: the banner's
  edge pulses once in the accent and a line by the pointer says what
  would unlock it ("Start the service to edit"), gone in two seconds.
  Every service state has one set of names (chip, heading, lock line,
  that hint) in one table in status.rs; nothing else names a state. A
  refused run from the window says so first, with why and what to do. A start that fails twice says so in its heading and
  offers to run the service from the window, and to report the problem;
  the chip then says "Running here" and the banner "Running here, from
  this window, for now". Terminal commands appear only in the chip's
  popover.
- **The inspector** (the form for the selected page, widget or takeover)
  is a column of its own beside the pages when the window is 1,200 px or
  wider, scrolling by itself, so a tall form never pushes the pages
  below the fold; the pages then show at 1x, or 2x when the window has
  room for both. Narrower, it sits under the selected page.
- **Fields are wells, buttons are faces**: every text field and dropdown
  is drawn in `field` (the ground in dark mode, sunk below its card; the
  plain surface in light) with a hairline border; only
  buttons have a filled, raised face. People see "reading", never
  "signal".
- **The strip itself**: wherever the window shows the strip, it shows these
  exact pixels (the preview is the live frame), so the window should frame
  it like an object on a walnut desk, not redraw it.

## Brand mark

The product's mark is **the companion**: a small walnut-framed screen
with two cream eyes, sitting on a lilac key. With the one-colour
lettering wordmark "nexus open" beside it, it makes the lockup. The
approved files are in `packaging/icons` (app icons) and
`docs/media/brand` (lockups, wordmarks, social card, favicons).

**Colours.** Mark-only colours are not UI palette: none of them goes on
the strip or in the window's own controls.

| Part | Hex | Note |
|---|---|---|
| Screen | #14110f | the strip's GROUND |
| Bezel | #7a5a40 | walnut; mark only |
| Bezel lit edge | #b08a66 | the drawn sizes (128 px and up); mark only |
| Bezel lit top row | #b8916b | the hand-pixelled sizes (64 px and under), a solid row for a crisp edge on dark grounds; mark only |
| Eyes | #fbf1e3 | the strip's TEXT |
| Key | #b6a2ff | the default accent, lilac |
| Key skirt | #9583d5 | mark only |
| Key lit edge | #e9e0ff | mark only |
| Wordmark | #fbf1e3 on dark, #14110f on light | one colour, never two |
| Touch-icon ground | #241e1a | the iOS touch icon only |
| Symbolic | #2e3436 | follows the theme's text colour (`currentColor`) |

**Clear space.** One wordmark x-height on every side of the lockup.

**Minimum sizes.** The lockup at 24 px tall. Below 64 px use the
hand-pixelled PNGs (16, 22, 24, 32, 48, 64); never downscale the master.
The window draws the mark natively from those grids (`Mark` in
`crates/nexus-ui/ui/app.slint`): the 32 px art at 30x24 in the toolbar,
the 64 px art at 60x48 in About.

**Don'ts.**

- No tile or plate behind the icon; the iOS touch icon is the only
  opaque ground.
- Don't recolour, tilt or stretch the companion. Tilts and other eyes
  are for in-product expressions only.
- No amber beside it.
- No yellow and black, no sails, nothing that looks like Corsair made it.
- Don't reset the wordmark in Rubik: it is lettering, not type.

**Copy.** Nexus Open is an app, never a "Linux driver". It is on Linux
today, with macOS and Windows planned, so product-level copy (taglines,
About, the software-centre summary, the social card) names no platform;
only install instructions and system requirements do. The primary line
is "A home screen and control surface for the Corsair iCUE Nexus touch
strip".
