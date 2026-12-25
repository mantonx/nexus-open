//! Design tokens: every colour, size, spacing and timing the strip is
//! drawn with, in one place. `DESIGN.md` at the repository root names the
//! same constants and says why each is what it is.
//!
//! All sizes are provisional: the panel has not been measured yet (the
//! legibility card of `docs/DESIGN_PLAN.md`, U0). When it has, change the
//! numbers here and nowhere else; no widget code holds a size of its own.

/// An opaque sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Builds a colour from `0xRRGGBB`.
    pub const fn hex(v: u32) -> Self {
        Self {
            r: (v >> 16) as u8,
            g: (v >> 8) as u8,
            b: v as u8,
        }
    }

    /// This colour moved `t` (0–1) of the way to `other`, in sRGB.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
        Rgb {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
        }
    }

    /// Every channel scaled by `k` (0–1), as a dimmed backlight shows it.
    pub fn scaled(self, k: f32) -> Rgb {
        let f = |v: u8| (f32::from(v) * k).round() as u8;
        Rgb {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
        }
    }
}

// ---------------------------------------------------------------- colour

/// Neutrals: warm and brown-black, never blue (OKLCH hue about 60).
pub const GROUND: Rgb = Rgb::hex(0x14110f);
pub const CARD: Rgb = Rgb::hex(0x241e1a);
/// Raised key faces: two steps lighter than a card, so a key never looks
/// like a reading.
pub const KEY: Rgb = Rgb::hex(0x4a3e35);
/// The 1 px lit top edge of a key.
pub const KEY_TOP: Rgb = Rgb::hex(0x65564a);
/// The empty part of bars, sliders and progress lines.
pub const TRACK: Rgb = Rgb::hex(0x3d342d);
/// Scale ticks under a hero slider.
pub const TICK: Rgb = Rgb::hex(0x7a6b5e);
/// Numerals and titles: paper cream.
pub const TEXT: Rgb = Rgb::hex(0xfbf1e3);
/// Second lines, labels, data icons.
pub const TEXT2: Rgb = Rgb::hex(0xd2c2ad);
/// Quiet words, "no data" dashes, lost readings.
pub const TEXT3: Rgb = Rgb::hex(0x9c8c7c);
/// A bar's fill when nothing is wrong.
pub const FILL: Rgb = Rgb::hex(0xe6d6c0);

/// Severity. Fixed: never taken from the accent.
pub const WARN: Rgb = Rgb::hex(0xffb23e);
pub const WARN_SURFACE: Rgb = Rgb::hex(0x4f3612);
pub const WARN_ZONE: Rgb = Rgb::hex(0x6b4a1d);
pub const CRIT: Rgb = Rgb::hex(0xd93425);
pub const CRIT_INK: Rgb = Rgb::hex(0xffffff);
pub const CRIT_DEEP: Rgb = Rgb::hex(0x8a1d14);
pub const CRIT_ZONE: Rgb = Rgb::hex(0x6e2a22);

/// The surface of a takeover that covers part of a page: a step above a
/// card, so it reads as on top.
pub const RAISED: Rgb = Rgb::hex(0x342b25);

// ---------------------------------------------------------------- the accent

/// The accent's roles, derived from the user's colour by `Accent::from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    /// Key faces, slider thumbs, the dashed "set up" outline, the badge.
    pub base: Rgb,
    /// Glyphs and text drawn on `base`.
    pub ink: Rgb,
    /// Accent words and icons on a card.
    pub text: Rgb,
    /// Slider fill: a step darker, so a long fill stays calm.
    pub fill: Rgb,
    /// Pressed key faces, the halo round a held thumb.
    pub soft: Rgb,
}

/// The accent when the user has chosen none: lilac.
pub const ACCENT_DEFAULT: Rgb = Rgb::hex(0xb6a2ff);

/// Accents by name, as the `accent` setting accepts them. Every one is
/// outside the band `ACCENT_AVOID` keeps clear of amber and red.
pub const ACCENT_PRESETS: [(&str, Rgb); 6] = [
    ("lilac", ACCENT_DEFAULT),
    ("sky", Rgb::hex(0x5fb4ff)),
    ("teal", Rgb::hex(0x4fd1c5)),
    ("mint", Rgb::hex(0x7ad9b0)),
    ("rose", Rgb::hex(0xff8fb1)),
    ("lemon", Rgb::hex(0xd8e04a)),
];

/// Lightness and chroma per accent role, in OKLCH. The user's colour gives
/// only the hue (and caps the chroma); every role's lightness is fixed, so
/// any accent sits at the same brightness and severity stays the brightest
/// and largest thing on the strip.
pub const ACCENT_L: f32 = 0.80;
pub const ACCENT_C_MAX: f32 = 0.15;
pub const ACCENT_TEXT_L: f32 = 0.84;
pub const ACCENT_TEXT_C_MAX: f32 = 0.12;
pub const ACCENT_FILL_L: f32 = 0.66;
pub const ACCENT_FILL_C_MAX: f32 = 0.12;
pub const ACCENT_SOFT_L: f32 = 0.38;
pub const ACCENT_SOFT_C_MAX: f32 = 0.07;
/// Below this chroma the user's colour counts as grey; the roles stay grey.
pub const ACCENT_GREY_C: f32 = 0.02;
/// Hues (OKLCH degrees) an accent may not take: from a little below CRIT's
/// hue (30) to well past WARN's (73). A colour picked inside is moved to the
/// nearer end, so no accent can be read as a warning or an alarm. The top
/// sits 32° past WARN: at 98° a snapped marigold still read as amber's
/// mustard cousin beside a warning card; lemon (112°) stays outside.
pub const ACCENT_AVOID: (f32, f32) = (15.0, 105.0);

impl Accent {
    /// The roles for the colour the user picked (`None`: the default).
    pub fn from(user: Option<Rgb>) -> Self {
        let (_, c, h) = oklch(user.unwrap_or(ACCENT_DEFAULT));
        let h = allowed_hue(h);
        let role = |l: f32, cmax: f32| {
            let c = if c < ACCENT_GREY_C { 0.0 } else { c.min(cmax) };
            from_oklch(l, c, h)
        };
        Self {
            base: role(ACCENT_L, ACCENT_C_MAX),
            ink: GROUND,
            text: role(ACCENT_TEXT_L, ACCENT_TEXT_C_MAX),
            fill: role(ACCENT_FILL_L, ACCENT_FILL_C_MAX),
            soft: role(ACCENT_SOFT_L, ACCENT_SOFT_C_MAX),
        }
    }
}

/// `h` moved out of `ACCENT_AVOID` to its nearer end.
pub fn allowed_hue(h: f32) -> f32 {
    let (lo, hi) = ACCENT_AVOID;
    if h > lo && h < hi {
        if h - lo <= hi - h { lo } else { hi }
    } else {
        h
    }
}

/// The preset with this name.
pub fn accent_preset(name: &str) -> Option<Rgb> {
    ACCENT_PRESETS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
        .map(|(_, c)| *c)
}

/// The name of the preset that is exactly this colour.
pub fn accent_preset_name(c: Rgb) -> Option<&'static str> {
    ACCENT_PRESETS
        .iter()
        .find(|(_, p)| *p == c)
        .map(|(n, _)| *n)
}

// ---------------------------------------------------------------- OKLCH

fn lin(u: u8) -> f32 {
    let c = f32::from(u) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn gam(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB to OKLCH: (lightness 0–1, chroma, hue in degrees).
pub fn oklch(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    let ll = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let bb = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    let h = bb.atan2(a).to_degrees().rem_euclid(360.0);
    (ll, (a * a + bb * bb).sqrt(), h)
}

fn oklch_to_linear(l: f32, c: f32, h: f32) -> [f32; 3] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3,
        -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3,
    ]
}

/// OKLCH to sRGB. Out-of-gamut colours lose chroma (hue and lightness
/// kept) until they fit.
pub fn from_oklch(l: f32, c: f32, h: f32) -> Rgb {
    let mut c = c;
    let mut rgb = oklch_to_linear(l, c, h);
    while c > 0.0 && rgb.iter().any(|v| !(-0.0001..=1.0001).contains(v)) {
        c -= 0.002;
        rgb = oklch_to_linear(l, c.max(0.0), h);
    }
    let u = |v: f32| (gam(v.clamp(0.0, 1.0)) * 255.0).round() as u8;
    Rgb {
        r: u(rgb[0]),
        g: u(rgb[1]),
        b: u(rgb[2]),
    }
}

/// WCAG contrast ratio of two colours.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let y = |c: Rgb| 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
    let (ya, yb) = (y(a), y(b));
    (ya.max(yb) + 0.05) / (ya.min(yb) + 0.05)
}

// ---------------------------------------------------------------- type

/// One text style: a size in pixels, a weight, a width, the kind of figures
/// and extra space between letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    /// CSS-style weight (400 regular, 500 medium). Only applies to variable fonts.
    pub weight: f32,
    /// Value on the font's `wdth` axis, in percent of normal: 100 is normal,
    /// 87.5 semi-condensed, 75 condensed (the CSS `font-width` names). Only applies to fonts with a width axis (see
    /// `Font::width_range`); others draw at their one width. Values outside
    /// a font's range are clamped to it.
    pub width: f32,
    /// Tabular figures (OpenType `tnum`): every digit has the same advance,
    /// so a changing number does not shift sideways. Fonts whose digits are
    /// proportional and lack `tnum` keep proportional digits (see
    /// `Font::has_tabular_figures`).
    pub tabular: bool,
    /// Extra pixels added after every character.
    pub tracking: f32,
}

const fn style(size: f32, weight: f32, tracking: f32) -> TextStyle {
    TextStyle {
        size,
        weight,
        width: 100.0,
        tabular: true,
        tracking,
    }
}

/// Weights: numerals and titles, words on keys and labels, body text.
pub const W_NUM: f32 = 600.0;
pub const W_TITLE: f32 = 560.0;
pub const W_BODY: f32 = 480.0;

/// Hero numerals, the alarm's reading.
pub const NUM_HERO: TextStyle = style(50.0, W_NUM, -0.5);
/// Medium numerals with no bar below (clock, weather), weather at compact.
pub const NUM_MEDIUM: TextStyle = style(40.0, W_NUM, -0.4);
/// Hero numerals above a bar band (a reading's card): a step under
/// `NUM_HERO`, so the bar can run the whole card under the figures.
pub const NUM_HERO_BANDED: TextStyle = style(40.0, W_NUM, -0.4);
/// Medium numerals above a bar band.
pub const NUM_BANDED: TextStyle = style(36.0, W_NUM, -0.4);
/// Compact numerals; the medium slider's number.
pub const NUM_COMPACT: TextStyle = style(32.0, W_NUM, -0.3);
/// A compact numeral that would not fit at `NUM_COMPACT` (three digits in
/// a narrow card) steps down to this before anything is cut.
pub const NUM_COMPACT_TIGHT: TextStyle = style(28.0, W_NUM, -0.3);
/// A second reading on the first's line; the upload rate at hero.
pub const NUM_SECOND: TextStyle = style(26.0, W_NUM, -0.2);
/// A reading after its name in a 110 px zone (Home's CPU); the rate on
/// System's network card.
pub const NUM_SECOND_TIGHT: TextStyle = style(22.0, W_NUM, -0.2);
/// The least a reading is after its name (a 106 px zone); narrower, its
/// name goes over it, at this size too.
pub const NUM_SECOND_SMALL: TextStyle = style(20.0, W_NUM, -0.2);
/// A second reading under its own name ("load" over "6%"): a step under `NUM_SECOND_SMALL`,
/// so its figures clear the name. At `TEXT_FLOOR`, never under it.
pub const NUM_SECOND_NAMED: TextStyle = style(18.0, W_NUM, -0.2);
/// The track title in the now-playing takeover.
pub const TITLE_BIG: TextStyle = style(26.0, W_TITLE, -0.2);
/// "%" after a hero numeral.
pub const UNIT_HERO: TextStyle = style(22.0, W_TITLE, 0.0);
/// The alarm's OK.
pub const OK_LABEL: TextStyle = style(22.0, W_NUM, 0.5);
/// Track title, weekday, weather condition, alarm headline, compact
/// slider number.
pub const TITLE: TextStyle = style(20.0, W_TITLE, 0.0);
/// Key labels; the short words on compact "set up" cards.
pub const KEY_LABEL: TextStyle = style(18.0, W_TITLE, 0.0);
/// "%" and rates' units after a numeral, on its baseline.
pub const UNIT: TextStyle = style(18.0, W_TITLE, 0.0);
/// Artist, date, second lines, hints.
pub const BODY: TextStyle = style(18.0, W_BODY, 0.1);
/// Reading names, times, "warn 167°". The smallest text.
pub const LABEL: TextStyle = style(18.0, W_TITLE, 0.2);
/// Nothing on the strip is smaller than this. Provisional, like every
/// size: 18 px (2.5 mm caps) is the review's ask for 60 cm, not yet read
/// on the panel (U0's legibility card).
pub const TEXT_FLOOR: f32 = 18.0;

/// Every text style, for checks such as the floor.
pub const TEXT_STYLES: [TextStyle; 18] = [
    NUM_HERO,
    NUM_MEDIUM,
    NUM_HERO_BANDED,
    NUM_BANDED,
    NUM_COMPACT,
    NUM_COMPACT_TIGHT,
    NUM_SECOND,
    NUM_SECOND_TIGHT,
    NUM_SECOND_SMALL,
    NUM_SECOND_NAMED,
    TITLE_BIG,
    UNIT_HERO,
    OK_LABEL,
    TITLE,
    KEY_LABEL,
    UNIT,
    BODY,
    LABEL,
];

/// Icons (Phosphor), by the em size of the glyph.
pub const ICON_HERO: f32 = 30.0;
pub const ICON_MEDIUM: f32 = 26.0;
pub const ICON_COMPACT: f32 = 22.0;
pub const ICON_KEY: f32 = 22.0;
pub const ICON_SMALL: f32 = 17.0;
/// The play/pause glyph on the badge of a medium media card.
pub const ICON_BADGE: f32 = 10.0;

// ---------------------------------------------------------------- geometry

/// Rows and columns the bezel or the viewing angle may hide. Nothing
/// essential is drawn in them; card fills may run into them.
pub const SAFE: f32 = 2.0;
/// Ground between a card and the edge of its zone. A layout's widths are
/// zones that add up to 640; each card is its zone less this on both
/// sides, which leaves `GUTTER` between two cards and `EDGE` at the ends.
pub const CARD_INSET: f32 = 2.0;
pub const EDGE: f32 = CARD_INSET;
pub const GUTTER: f32 = 2.0 * CARD_INSET;
/// Cards: top edge, height and corner radius. The rows above hold the
/// page markers.
pub const CARD_Y: f32 = 6.0;
pub const CARD_H: f32 = 41.0;
pub const CARD_R: f32 = 10.0;
/// Inner padding at a card's left and right.
pub const PAD: f32 = 9.0;
/// Between an icon and the numeral it labels.
pub const ICON_GAP: f32 = 6.0;
/// Between a numeral and its smaller unit.
pub const UNIT_GAP: f32 = 2.0;

/// Size classes, by the widget's width (its zone, as the layout gives it):
/// compact up to `COMPACT_MAX`, medium up to `MEDIUM_MAX`, hero above.
pub const COMPACT_MAX: u32 = 149;
pub const MEDIUM_MAX: u32 = 299;

/// Baselines inside a card, in strip rows.
pub const BASE_HERO: f32 = 44.0;
pub const BASE_MEDIUM: f32 = 41.0;
/// Every reading's numeral, over its bar, at every width (`DESIGN.md`,
/// Reading cards); a compact weather's under `NUM_MEDIUM` too.
pub const BASE_COMPACT: f32 = 36.0;
pub const BASE_LINE1: f32 = 24.0;
pub const BASE_LINE2: f32 = 42.0;
/// A news headline over two lines at `LABEL` size: an 18 px pitch, the
/// pair centred on the card.
pub const NEWS_BASE1: f32 = 23.5;
pub const NEWS_BASE2: f32 = 41.5;
/// The least room between a clock card's ends and its time and date, the
/// same at both.
pub const CLOCK_EDGE_MIN: f32 = 3.0;
/// A page with no widgets: its two lines, 20 px apart, where 17 let the
/// "g" of "page" touch the line under it.
pub const EMPTY_BASE1: f32 = 22.0;
pub const EMPTY_BASE2: f32 = 42.0;
/// A headline on one line with nothing under it, centred on the card.
pub const NEWS_BASE_ONE: f32 = 33.0;
/// Between a headline's end and the newspaper and "Source · 12 min".
pub const NEWS_FROM_GAP: f32 = 12.0;
/// A reading's name over its number, where the card is too narrow for it
/// before the number (on `BASE_COMPACT`).
pub const BASE_NAME_ABOVE: f32 = 20.0;
/// A card whose number is missing or old says why in the bar band: the
/// numerals (and names) move up to `BASE_KEPT`, and the word ("Lost
/// 10:41", "No reading yet") sits on `BASE_STATUS`, where the bar was.
/// The kept numerals' tops clear the card's edge by two rows, the word's
/// capitals clear them by three, and its descenders ("No reading yet")
/// end on the card's last row.
pub const BASE_KEPT: f32 = 28.0;
pub const BASE_STATUS: f32 = 43.0;
/// The rows a name's tail ("g", "y") must end above on `BASE_COMPACT` and
/// on `BASE_KEPT`: the top of the bar's notches, two clear rows over the
/// bar, and a clear row over the letters on `BASE_STATUS`.
pub const FLOOR_COMPACT: f32 = BAR_Y_COMPACT - 2.0;
pub const FLOOR_KEPT: f32 = 29.0;
/// The title of the whole-strip media card (the now-playing takeover),
/// under the artist line: its `TITLE_BIG` descenders ("Arpeggi") end on
/// the card's last row, as `BASE_STATUS`'s do, and its capitals clear
/// the artist's descenders. 43 until 2026-12-06, which ran "pgg" through
/// the rows the bezel may hide (critique G).
pub const BASE_SCENE_TITLE: f32 = 41.0;

/// The fixed-scale bar's band, under the numeral, at every size: it runs
/// the card's width (less a second reading's share at medium).
pub const BAR_Y_COMPACT: f32 = 40.0;
pub const BAR_H_BANDED: f32 = 5.0;
/// The least length a bar's fill is drawn, so a low reading reads as a
/// short bar and never as a dot: at the bar's own height, 2 % of a 40 px
/// bar was a 5 px round full stop ("GPU 106° . 2%", critiques G and H).
/// The cost is the bottom of the scale: every reading under 12 px draws
/// the same length (a tenth of a 120 px bar, an eighth of Home's CPU);
/// no limit stands that low by default.
pub const BAR_MIN_FILL: f32 = 12.0;
/// Notches at the limits stick out this far above and below the track,
/// `NOTCH_W` wide: 3 px (0.6 mm), where 2 px was under what reads from
/// the seat (critique G).
pub const NOTCH_OUT: f32 = 2.0;
pub const NOTCH_W: f32 = 3.0;
/// Limits at rest: while a reading is well under its first limit, its
/// bar's notches are `NOTCH_REST` and its zones `ZONE_REST` (a step above
/// TRACK), so a calm page carries no amber or red. They take WARN and CRIT
/// (and WARN_ZONE, CRIT_ZONE) once the reading is within `LIMIT_NEAR` of
/// the bar below its first limit, or past it: 7 °C on the temperature
/// scale, 10 points of a percentage. A notch at rest is TEXT3: 3.15:1 on
/// `ZONE_REST`, 3.7:1 on TRACK, 5.1:1 on CARD (TICK was 2.0:1 on the zone,
/// under the 3:1 a mark needs against what it stands on).
pub const LIMIT_NEAR: f32 = 0.10;
pub const NOTCH_REST: Rgb = TEXT3;
pub const ZONE_REST: Rgb = Rgb::hex(0x493f37);
/// A media widget's progress line.
pub const PROGRESS_H: f32 = 3.0;

/// The smallest width of anything a finger is meant to hit: 44 px is
/// 8.7 mm on this panel (about 128 px per inch).
pub const TARGET_MIN: f32 = 44.0;
/// Keys inside a card (transport keys).
pub const KEY_H: f32 = 33.0;
pub const KEY_R: f32 = 9.0;
pub const KEY_Y: f32 = CARD_Y + (CARD_H - KEY_H) / 2.0;
pub const KEY_GAP: f32 = 4.0;
/// The raised look: a lighter face over a 1 px lighter top edge.
pub const KEY_LIFT: f32 = 1.0;
/// A key widget this wide or wider shows its label beside its icon.
pub const KEY_LABEL_MIN: u32 = 96;
/// A media widget this wide shows prev and next beside play/pause.
pub const MEDIA_KEYS_MIN: u32 = 400;
/// A media widget this wide is the media scene: big title, bigger keys.
pub const MEDIA_SCENE_MIN: u32 = 560;
/// Transport keys in the media scene.
pub const SCENE_KEY_W: f32 = 50.0;
/// The play/pause key drawn on a medium media card (the whole card is the
/// hit zone; this is what says so).
pub const MEDIA_KEY_W: f32 = 36.0;
/// The room a hero media card keeps for the artist beside the elapsed
/// time: with less, the time goes rather than leave "…" there.
pub const MEDIA_ARTIST_MIN: f32 = 40.0;
/// Artwork: a rounded square.
pub const ART: f32 = 33.0;
pub const ART_SCENE: f32 = 35.0;
pub const ART_R: f32 = 7.0;
/// How far the hold fill mixes a face toward the accent (`hold_fill`): a
/// key's, a flat card's, a warning card's, and a critical card's pressed
/// face. As far as leaves every word on it at 4.5:1 or better, for any
/// accent (`words_read_on_pressed_and_filling_faces`); a key's was 0.45
/// until 2026-12-25, where cream was 4.0:1.
pub const HOLD_MIX: f32 = 0.36;
pub const HOLD_MIX_CARD: f32 = 0.27;
pub const HOLD_MIX_WARN: f32 = 0.15;
pub const HOLD_MIX_CRIT: f32 = 0.28;
/// A flat card's surface under a finger.
pub fn pressed_card(surface: Rgb) -> Rgb {
    surface.mix(KEY, 0.4)
}
/// The colour a long press fills `surface` with, `base` the accent's.
/// Red has no room to go lighter under white, so a critical card's is its
/// pressed face, darker, lifted part of the way back.
pub fn hold_fill(surface: Rgb, base: Rgb) -> Rgb {
    match surface {
        KEY => surface.mix(base, HOLD_MIX),
        WARN_SURFACE => surface.mix(base, HOLD_MIX_WARN),
        CRIT => pressed_card(surface).mix(base, HOLD_MIX_CRIT),
        _ => surface.mix(base, HOLD_MIX_CARD),
    }
}
/// How far a long press has come when its card says what it does
/// (`Zone::holds`): a quarter of a second in. The longest of the recorded
/// taps (`tests/traces`) is 0.22 s, so a tap never flashes the words.
pub const HOLD_WORDS_AT: f32 = 0.5;
/// Half a fingertip on the strip, about 6 mm: the words keep this far
/// from where the finger landed, where the card has the room.
pub const FINGER_HALF: f32 = 32.0;
/// The rim of anything pressed.
pub const PRESS_RIM: f32 = 1.5;
/// Slider thumb radius at rest, while held, and its halo.
pub const THUMB_R: f32 = 7.5;
pub const THUMB_R_HELD: f32 = 10.0;
pub const THUMB_HALO: f32 = 19.0;
pub const SLIDER_TRACK_H: f32 = 8.0;
/// The mark on a card a tap opens the settings window from (lost, no
/// reading yet, not set up; `Zone::opens_settings`): a chevron in the
/// accent (`Accent::text`, `TEXT` while pressed, as a key's glyph), the
/// picker's "more" chevron in size, standing at the card's right edge on
/// its middle row, the same at every size class. Its ink ends
/// `OPEN_MARK_RIGHT` in from the card's edge; the card's content gives up
/// `OPEN_MARK_ROOM` at the right for it, so nothing comes nearer than
/// 6.5 px (a word right against it read as "Lost›"). 8.5 px wide and
/// 14.5 tall, rows 19–34: clear of the names above and the bar below.
pub const OPEN_MARK_H: f32 = PICKER_MORE_H;
pub const OPEN_MARK_STROKE: f32 = PICKER_MORE_STROKE;
pub const OPEN_MARK_RIGHT: f32 = 3.0;
pub const OPEN_MARK_ROOM: f32 = 9.0;
/// The mark's centre on a card from `x`, `w` wide: its ink is `h / 2`
/// wide plus the stroke, ending `OPEN_MARK_RIGHT` from the card's edge.
pub fn open_mark_centre(x: f32, w: f32) -> (f32, f32) {
    let half = OPEN_MARK_H / 4.0 + OPEN_MARK_STROKE / 2.0;
    (x + w - OPEN_MARK_RIGHT - half, CARD_Y + CARD_H / 2.0)
}
/// The mark on a flat card that takes a tap (`widget::has_tap_mark`): its
/// top right corner lit in the accent (`Accent::fill`), cut straight
/// `TAP_MARK` along both edges, so 3.6 px across at its middle (0.7 mm,
/// 4 arcmin at 60 cm). The one corner no card's content reaches.
pub const TAP_MARK: f32 = 11.0;
/// The mark on a card whose hold does something of its own
/// (`widget::has_hold_mark`): a bar on its left edge, where the hold's
/// fill starts, as tall as the edge is straight.
pub const HOLD_MARK_W: f32 = 3.0;
pub const HOLD_MARK_H: f32 = CARD_H - 2.0 * CARD_R;
/// Dashes of the "not set up" outline: on, off; and its line width.
pub const DASH: (f32, f32) = (5.0, 4.0);
pub const DASH_W: f32 = 1.5;
/// A title that does not fit fades out over this many pixels.
pub const FADE: f32 = 18.0;
/// The ground rim round a partial takeover, so it reads as on top.
pub const TAKEOVER_RIM: f32 = 3.0;

/// The alarm's OK key: its size and its distance from the strip's right
/// end. It is the only thing on the alarm a finger can hit.
pub const ALARM_OK_W: f32 = 84.0;
pub const ALARM_OK_H: f32 = 36.0;
pub const ALARM_OK_RIGHT: f32 = 10.0;
/// The alarm's second line, the one that says what to do ("Over its 194°
/// limit · check the fans"): CRIT_INK itself, 4.7:1 on CRIT, never a tint
/// of it toward the red.
pub const ALARM_DETAIL: Rgb = CRIT_INK;

/// The alarm's words: from `ALARM_X`, `ALARM_SIGN_GAP` after the warning
/// sign, for `ALARM_ROOM`, 16 px short of OK; on two lines.
pub const ALARM_SIGN_GAP: f32 = 12.0;
pub const ALARM_X: f32 = EDGE + 10.0 + ICON_HERO + ALARM_SIGN_GAP;
pub const ALARM_ROOM: f32 = crate::WIDTH as f32 - ALARM_OK_RIGHT - ALARM_OK_W - 16.0 - ALARM_X;
pub const ALARM_BASE1: f32 = 22.0;
pub const ALARM_BASE2: f32 = 42.0;
/// Several readings on the alarm: two at a number of 36 px after their
/// words (`ALARM_BASE_TWO`); three or more with the number after the name,
/// `ALARM_NUM_GAP` on, 28 or 26 px on `ALARM_BASE_ROW`. At least
/// `ALARM_GAP` between readings, with a rule in the middle of it.
pub const ALARM_BASE_TWO: f32 = 36.0;
pub const ALARM_BASE_ROW: f32 = 23.0;
pub const ALARM_NUM_GAP: f32 = 7.0;
pub const ALARM_GAP: f32 = 18.0;
pub const ALARM_RULE_W: f32 = 2.0;
pub const ALARM_RULE_H: f32 = 32.0;

/// The layout picker, left to right: its title ("Layouts", `LABEL` in
/// TEXT2) from `PICKER_LEAD_X`; a `PICKER_MORE_W` slot where a chevron
/// says more layouts lie that way; the lane, where the row of cards stands,
/// exactly three cards and their gaps wide, so a row at rest never shows a
/// card cut by its end; the other slot; and the close key at the strip's
/// right end, `TARGET_MIN` wide. Cards sliding past the lane fade out over
/// `PICKER_GAP` into the slots and are gone before the title or the key.
pub const PICKER_CARD_W: f32 = 152.0;
pub const PICKER_GAP: f32 = 8.0;
pub const PICKER_LEAD_X: f32 = SAFE + 6.0;
pub const PICKER_MORE_W: f32 = 16.0;
pub const PICKER_CLOSE_W: f32 = TARGET_MIN;
pub const PICKER_CLOSE_X: f32 = crate::WIDTH as f32 - EDGE - PICKER_CLOSE_W;
/// The gap between the right slot and the close key.
pub const PICKER_CLOSE_GAP: f32 = 4.0;
pub const PICKER_LANE_R: f32 = PICKER_CLOSE_X - PICKER_CLOSE_GAP - PICKER_MORE_W;
pub const PICKER_LANE_L: f32 = PICKER_LANE_R - (3.0 * PICKER_CARD_W + 2.0 * PICKER_GAP);
/// The title's room: from `PICKER_LEAD_X` to 4 px short of the left slot.
/// A longer title (a translation) is cut by `fit`.
pub const PICKER_TITLE_ROOM: f32 = PICKER_LANE_L - PICKER_MORE_W - 4.0 - PICKER_LEAD_X;
/// Baselines: a name on a picker card (`TITLE`) and the title before the
/// row (`LABEL`), and the new layout's name after a switch (`TITLE_BIG`,
/// with "Layout" before it in `LABEL`).
pub const PICKER_BASE: f32 = 34.0;
/// The title over the layout in use, two `LABEL` lines at the news
/// headline's 18 px pitch, centred on the card band: "Layouts" over
/// "Desk".
pub const PICKER_TITLE_BASE1: f32 = NEWS_BASE1;
pub const PICKER_TITLE_BASE2: f32 = NEWS_BASE2;
/// The layout in use: a bar the width of its card's name room (`PAD` in
/// from each side), `PICKER_NOW_H` tall from row `PICKER_NOW_Y`, in the
/// name's colour. Below the lowest descender (row 38) and above the
/// bottom `SAFE` rows; the name does not move.
pub const PICKER_NOW_Y: f32 = 41.0;
pub const PICKER_NOW_H: f32 = 3.0;
/// The chevron in a "more" slot: its height and stroke.
pub const PICKER_MORE_H: f32 = 12.0;
pub const PICKER_MORE_STROKE: f32 = 2.5;
pub const LAYOUT_NAME_BASE: f32 = 36.0;
/// Between "Layout" and the name.
pub const LAYOUT_NAME_GAP: f32 = 12.0;

/// Page markers: small pills above the cards, centred, one per page, all
/// `MARKER_H` tall: rows 1–4, so row 5 stays clear above the cards. Their
/// top row is one of the `SAFE` rows: if the bezel hides it, rows 2–4
/// still show, as tall as the markers were before (3 px), and nothing on
/// them is lost. The others are `MARKER_INACTIVE`, the current one longer
/// and TEXT. 4 × 16 px and TEXT3, where 3 × 14 px in TICK were specks
/// from the seat (critiques G and H).
pub const MARKER_Y: f32 = SAFE - 1.0;
pub const MARKER_H: f32 = 4.0;
pub const MARKER_W: f32 = 16.0;
pub const MARKER_W_CURRENT: f32 = 32.0;
pub const MARKER_GAP: f32 = 6.0;
/// Another page in trouble: its own marker in WARN or CRIT, and longer,
/// critical longest, so the two differ by length as well as hue.
pub const MARKER_W_WARN: f32 = 36.0;
pub const MARKER_W_CRIT: f32 = 48.0;
/// An inactive page's marker: 5.8:1 on GROUND (`TEXT3`; TICK was 3.7).
pub const MARKER_INACTIVE: Rgb = TEXT3;
/// Trouble on a page to one side of the one shown: a flag standing at
/// that end of the strip, inside the `SAFE` columns, over the end card's
/// outer padding (content starts `PAD` in), never over a widget's content,
/// and cut out of the card by a `EDGE_FLAG_RING` of ground that reaches
/// the card's content edge, so a key or a word beside it is 4 px of
/// ground away and the flag never reads as part of that card. The flag is
/// the mark itself, in WARN or CRIT on that ground: one "!" (a stem over a
/// dot), `EDGE_FLAG_H_WARN` tall for a warning and `EDGE_FLAG_H_CRIT`,
/// nearly twice that, for a critical reading, the critical band's own
/// mark. They differ by length, not by hue alone (as the markers do), and
/// every stroke is `EDGE_FLAG_W` wide
/// (1 mm, 5.6 arcmin at 60 cm), where the old 2 px "!" knocked out of a
/// 6 px pill did not resolve.
pub const EDGE_FLAG_W: f32 = 5.0;
pub const EDGE_FLAG_RING: f32 = 4.0;
/// A "!": its stem, warning and critical, and the gap to its dot (a
/// `EDGE_FLAG_W` square). The critical one is a single "!" 40 px tall
/// (rows 4–43 on the band), where two stacked "!!" read as a kebab menu
/// "⋮" from the seat (critiques G and H).
pub const EDGE_FLAG_STEM_WARN: f32 = 14.0;
pub const EDGE_FLAG_STEM_CRIT: f32 = 32.0;
pub const EDGE_FLAG_DOT_GAP: f32 = 3.0;
pub const EDGE_FLAG_H_WARN: f32 = EDGE_FLAG_STEM_WARN + EDGE_FLAG_DOT_GAP + EDGE_FLAG_W;
pub const EDGE_FLAG_H_CRIT: f32 = EDGE_FLAG_STEM_CRIT + EDGE_FLAG_DOT_GAP + EDGE_FLAG_W;
/// A reading critical on a page to one side (its alarm answered): a band
/// of CRIT the strip's whole height at that end, `CRIT_BAND_W` wide from
/// the `SAFE` column (its fill runs on into the hidden columns, flush with
/// the strip's end), with the reading it stands for on it in CRIT_INK: its
/// name (`CRIT_BAND_LETTERS`), or its icon over a short "!", or with no
/// reading to show the critical flag's long "!", at `EDGE_FLAG_W` strokes. 15 is odd, so the 5 px mark stands on whole
/// pixels with 5 px of red either side, as wide as its stroke: a white
/// mark on a red band, not a white bar in a red outline (13 leaves 4 px,
/// 16 puts the mark on half pixels). `CRIT_BAND_R` rounds its inner
/// corners as a card's are. `CRIT_BAND_GAP` of ground stands between it
/// and the end card, a `GUTTER`, as between two cards: the end card
/// narrows by `CRIT_BAND_TAKE` and its touch spans with it.
pub const CRIT_BAND_W: f32 = 15.0;
/// On the band, the name of the reading it stands for, spelled down it in
/// capitals (`LABEL`), `CRIT_BAND_LETTERS` at most: the first of three on
/// row `CRIT_BAND_LETTER_BASE`, the next `CRIT_BAND_LETTER_PITCH` under it.
/// Three 13 px capitals and their gaps are 41 px, inside the safe rows.
pub const CRIT_BAND_LETTERS: usize = 3;
pub const CRIT_BAND_LETTER_BASE: f32 = 16.0;
pub const CRIT_BAND_LETTER_PITCH: f32 = 14.0;
/// A longer name's band: its icon (its size and the row its ink is
/// centred on) over a short "!" (the warning flag's) from row
/// `CRIT_BAND_BANG_Y`.
pub const CRIT_BAND_ICON: f32 = 14.0;
pub const CRIT_BAND_ICON_Y: f32 = 11.0;
pub const CRIT_BAND_BANG_Y: f32 = 21.0;
pub const CRIT_BAND_R: f32 = CARD_R;
pub const CRIT_BAND_GAP: f32 = GUTTER;
/// The columns a band takes from that end's zone: the band, its gap, less
/// the zone's own `CARD_INSET`, which is ground already.
pub const CRIT_BAND_TAKE: u32 = (SAFE + CRIT_BAND_W + CRIT_BAND_GAP - CARD_INSET) as u32;
/// A band's reading named on the name card (`MS_CRIT_NAME`): before the
/// name, the band in small, a chip of CRIT `CRIT_BAND_W` wide and
/// `CRIT_NAME_CHIP_H` tall (the warning flag's "!" with `EDGE_FLAG_RING`
/// of red round it), corners `CRIT_NAME_CHIP_R`, the "!" in CRIT_INK, so
/// the card is tied to the band by its colour. Centred on
/// the card, rows 12–41; the name's caps (`TITLE_BIG` on
/// `LAYOUT_NAME_BASE`) stand in rows 18–36 beside it.
pub const CRIT_NAME_CHIP_H: f32 = EDGE_FLAG_H_WARN + 2.0 * EDGE_FLAG_RING;
pub const CRIT_NAME_CHIP_R: f32 = 4.0;
/// From the chip to the name, and from the name to its number (a word
/// space at `TITLE_BIG`, between two faces).
pub const CRIT_NAME_GAP: f32 = 10.0;
pub const CRIT_NAME_VALUE_GAP: f32 = 7.0;

// ---------------------------------------------------------------- forecast

/// The least space between two forecast columns.
pub const FORECAST_COL_GAP: f32 = 8.0;
/// Between a column's icon and its temperature.
pub const FORECAST_ICON_GAP: f32 = 4.0;
/// A column's first line (its hour or day): a row above `BASE_LINE1`, so
/// it clears the 20 px figures under it.
pub const FORECAST_BASE1: f32 = 23.0;
/// Between a day's high and its low.
pub const FORECAST_LOW_GAP: f32 = 7.0;
/// Between the next change's sentence and the first part column in the
/// `next-parts` forecast.
pub const FORECAST_PARTS_GAP: f32 = 16.0;
/// A column's chance of rain: a bar under its icon and temperature, from
/// row `FORECAST_RAIN_Y`, `FORECAST_RAIN_H` tall, across the column's
/// box, filled from the left on a fixed 0–100 % scale; drawn only from
/// `forecast::RAIN_SHOWN`, where the icon shows rain too. Lying flat
/// under the figures it cannot be taken for a divider between columns,
/// as the upright pill at a column's left was.
pub const FORECAST_RAIN_Y: f32 = 43.0;
pub const FORECAST_RAIN_H: f32 = 3.0;
/// The rain bars' key: one Phosphor drop (fill, TEXT2), `FORECAST_DROP`
/// px (its ink `FORECAST_DROP_INK` 8 wide, 9 high), before the first bar
/// on the card (critique round seven: the bars had no legend and read as
/// a reading's fill). It stands in the gap, so it takes no column's room.
pub const FORECAST_DROP: f32 = 10.0;
pub const FORECAST_DROP_INK: f32 = 8.0;
/// From the drop's centre to its bar's start: its ink ends 2 px before.
pub const FORECAST_DROP_INSET: f32 = 6.0;
/// Its ink's least distance from the card's edge, clear of the corner.
pub const FORECAST_DROP_EDGE: f32 = 4.0;
/// A compact forecast's first line, the weather to come ("Rain"), over
/// the icon and when ("15:00") on `BASE_LINE2`.
pub const FORECAST_COMPACT_BASE: f32 = 21.0;

// ---------------------------------------------------------------- scales

/// Temperatures share one fixed scale, in °C (86–212 °F).
pub const TEMP_LO: f64 = 30.0;
pub const TEMP_HI: f64 = 100.0;
/// Network rates: logarithmic, 1 kB/s to 1 GB/s, in bytes per second.
pub const NET_LO: f64 = 1_000.0;
pub const NET_HI: f64 = 1_000_000_000.0;

// ---------------------------------------------------------------- motion

/// In milliseconds.
pub const MS_PRESS: u32 = 60;
pub const MS_HOLD: u32 = 500;
pub const MS_TAKEOVER_IN: u32 = 220;
pub const MS_TAKEOVER_OUT: u32 = 320;
pub const MS_ALARM_BREATHE: u32 = 2400;
pub const MS_MARQUEE_REST: u32 = 2500;
/// How far a takeover rises as it fades in, in pixels.
pub const TAKEOVER_RISE: f32 = 3.0;
/// After a switch from the strip, the new layout's name stays this long
/// between fading in and fading out. 1,000 ms until 2026-12-05, which
/// Matt found too quick to read after a flick.
pub const MS_LAYOUT_NAME: u32 = 1500;
/// After a swipe (or a tap on a critical band) turns the page, the page's
/// name stays this long between fading in and fading out, on the same
/// card: not at all. It covers the page it names, the one the owner
/// swiped to see, so it fades in and straight out (about half a second).
/// Matt chose this on 2026-12-06 over a 1 s stay.
pub const MS_PAGE_NAME: u32 = 0;
/// While the owner is still learning the pages (the first
/// `engine::LEARN_PAGE_NAMES` names that stood their time), a page's name
/// stays this long instead, so it can be read. A touch still ends it at
/// once. Matt approved holding it while learning, 2026-12-06.
pub const MS_PAGE_NAME_LEARNING: u32 = 1000;
/// The layout hint ("Hold anywhere for layouts") stays this long
/// between its fades: a short sentence, read once, so longer than a
/// name's 1.5 s. A touch ends it at once.
pub const MS_LAYOUT_HINT: u32 = 2500;
/// When a critical band comes to stand for a reading the strip has not
/// named beside it yet, the reading's name, number and page stay this
/// long on the name card between its fades (about 1.7 s in all): long
/// enough to read "GPU 199°" and where, at a glance; it covers the page,
/// so not as long as the layout's name. A touch ends it at once.
pub const MS_CRIT_NAME: u32 = 1200;
/// What a tap or a hold asked for that could not be done ("Browser did
/// not start") stays this long on the name card between its fades: a short
/// sentence, unexpected, so longer than a name. A touch ends it at once.
pub const MS_FAILED: u32 = 2000;
/// With a key beside it that opens the settings window at the card
/// touched, it stays this long: read, then decided, then reached.
pub const MS_FAILED_KEY: u32 = 4000;
/// That key: as wide as Launch's own Settings key, which it looks like.
pub const FAILED_KEY_W: u32 = 128;
/// When the finger lifts off the layout picker, its row eases (as a
/// takeover fades, ease-out) onto the highlighted card over this long, and
/// stays open there.
pub const MS_PICKER_SETTLE: u32 = 200;
/// A tap on a card of the open picker highlights it this long before the
/// switch, so the choice is seen before it is made. (Until 2026-12-05 the
/// lift chose, and the row stood on the choice 400 ms.)
pub const MS_PICKER_CONFIRM: u32 = 150;
/// The open picker closes, switching nothing, after this long with no
/// finger on the strip.
pub const MS_PICKER_QUIET: u32 = 5000;
/// The alarm's red eases down to this brightness and back.
pub const ALARM_BREATHE_LOW: f32 = 0.88;
pub const MARQUEE_PX_PER_S: f32 = 28.0;
/// Idle dimming: after this long with no touch and nothing at warning.
pub const IDLE_DIM_AFTER_S: u32 = 300;
/// Brightness kept when idle, and at night: what the ground and the cards
/// keep. Figures keep more (`DIM_FIGURES`), so a dimmed live number never
/// sinks to a lost one's grey.
pub const IDLE_DIM: f32 = 0.6;
pub const NIGHT_DIM: f32 = 0.35;
/// The least a frame is ever drawn at, however the brightness setting,
/// night and idle multiply: there a lost reading's TEXT3 is still as light
/// as `GREY_READ`, the darkest grey U0's legibility card read on the
/// strip (asserted below).
pub const DIM_FLOOR: f32 = 0.25;
/// The darkest grey whose "Aa" read on the strip from Matt's seat (U0's
/// legibility card, patch 7, 2026-12-05).
pub const GREY_READ: Rgb = Rgb::hex(0x484848);
/// What the strip shows while the displays sleep: nothing. The panel's
/// backlight stays on (nexusd does not switch it), so black is as dark as
/// a frame can make it.
pub const OFF: Rgb = Rgb::hex(0x000000);
/// How much of the dimming the brightest pixels (figures, cream text) are
/// spared: they lose this share of what the surfaces lose. At night the
/// surfaces keep 35 % and cream figures about 68 %; pixels between are
/// eased by their lightness, so the order of tones never changes.
pub const DIM_FIGURES: f32 = 0.5;

/// A colour as a frame dimmed to `k` shows it: dark surfaces keep `k`,
/// light figures keep more (`DIM_FIGURES`), by the colour's lightness.
pub fn dimmed(c: Rgb, k: f32) -> Rgb {
    if k >= 1.0 {
        return c;
    }
    let k = k.max(0.0);
    let hi = 1.0 - (1.0 - k) * DIM_FIGURES;
    let luma =
        (0.2126 * f32::from(c.r) + 0.7152 * f32::from(c.g) + 0.0722 * f32::from(c.b)) / 255.0;
    // Ground and cards (luma under 0.15) take the full dimming; cream
    // (over 0.75) the least.
    let t = ((luma - 0.15) / 0.6).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    c.scaled(k + (hi - k) * t)
}

/// What frames are drawn with: the accent roles from the user's colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The accent colour the user chose (`settings.accent`), or `None` for
    /// the default.
    pub accent: Option<Rgb>,
    /// The roles drawn with, from `accent`.
    pub roles: Accent,
}

impl Theme {
    pub fn new(accent: Option<Rgb>) -> Self {
        Self {
            accent,
            roles: Accent::from(accent),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_accent_is_lilac_as_designed() {
        let a = Accent::from(None);
        assert_eq!(a.base, Rgb::hex(0xc0b0fe));
        assert_eq!(a.text, Rgb::hex(0xccc1fe));
        assert_eq!(a.fill, Rgb::hex(0x9583d5));
        assert_eq!(a.soft, Rgb::hex(0x443b64));
        assert_eq!(a.ink, GROUND);
    }

    #[test]
    fn any_accent_keeps_its_lightness_and_stays_off_amber_and_red() {
        for user in [
            Rgb::hex(0xffc53a), // marigold: amber's neighbour
            Rgb::hex(0xff9a62), // apricot
            Rgb::hex(0xff2010), // red
            Rgb::hex(0x00ff00),
            Rgb::hex(0x0000ff),
        ] {
            let a = Accent::from(Some(user));
            let (l, _, h) = oklch(a.base);
            assert!((l - ACCENT_L).abs() < 0.01, "{user:?}: L {l}");
            assert!(
                !(ACCENT_AVOID.0 + 0.5..ACCENT_AVOID.1 - 0.5).contains(&h),
                "{user:?}: hue {h}"
            );
            assert!(contrast(a.ink, a.base) > 7.0);
        }
        assert_eq!(allowed_hue(80.0), ACCENT_AVOID.1);
        assert_eq!(allowed_hue(40.0), ACCENT_AVOID.0);
        assert_eq!(allowed_hue(290.0), 290.0);
    }

    #[test]
    fn a_grey_pick_gives_grey_roles() {
        let a = Accent::from(Some(Rgb::hex(0x808080)));
        let (_, c, _) = oklch(a.base);
        assert!(c < 0.01, "{c}");
    }

    #[test]
    fn presets_are_named_and_allowed() {
        assert_eq!(accent_preset("Lilac"), Some(ACCENT_DEFAULT));
        assert_eq!(accent_preset("nope"), None);
        for (name, c) in ACCENT_PRESETS {
            assert_eq!(accent_preset_name(c), Some(name));
            let h = oklch(c).2;
            assert_eq!(allowed_hue(h), h, "{name} sits in the avoided band");
        }
    }

    #[test]
    fn dimmed_live_figures_stay_above_lost_ones() {
        for k in [NIGHT_DIM, IDLE_DIM] {
            let live = contrast(dimmed(TEXT, k), dimmed(CARD, k));
            // A lost reading is TEXT3: undimmed by day, dimmed beside it.
            assert!(live > contrast(TEXT3, CARD), "{k}: {live}");
            let lost = contrast(dimmed(TEXT3, k), dimmed(CARD, k));
            assert!(live > lost * 1.5, "{k}: {live} vs {lost}");
            // The ground and cards lose more than the figures.
            assert!(dimmed(CARD, k).r < CARD.scaled(k).r + 1);
            assert!(dimmed(TEXT, k).r > TEXT.scaled(k).r);
        }
        assert_eq!(dimmed(TEXT, 1.0), TEXT);
    }

    /// The brightness setting times night or idle never puts the quietest
    /// words under what the panel showed reads: the frame stops at
    /// `DIM_FLOOR`, where TEXT3 is still as light as `GREY_READ`.
    #[test]
    fn the_dimmest_frame_still_reads() {
        let lightness = |c: Rgb| oklch(c).0;
        let floor = dimmed(TEXT3, DIM_FLOOR);
        assert!(lightness(floor) >= lightness(GREY_READ), "{floor:?}");
        // Each dim alone stays above the floor; only their product meets it.
        let least = f32::from(*crate::config::BRIGHTNESS.start()) / 100.0;
        for k in [NIGHT_DIM, IDLE_DIM, least] {
            assert!(k > DIM_FLOOR, "{k}");
        }
        assert!(least * NIGHT_DIM < DIM_FLOOR);
    }

    /// Every word on the alarm, the action line included, reads at AA on
    /// its red, at the red's brightest (the breathing only darkens it).
    #[test]
    fn the_alarm_reads_at_aa() {
        assert!(contrast(ALARM_DETAIL, CRIT) >= 4.5);
        assert!(contrast(CRIT_INK, CRIT) >= 4.5);
        assert!(contrast(ALARM_DETAIL, CRIT.scaled(ALARM_BREATHE_LOW)) >= 4.5);
    }

    /// Every word on a card or key under a finger reads at 4.5:1 or
    /// better, on its pressed face and on the hold's fill, for every
    /// accent: words there are TEXT (`Pen::lit`), a warning's keep WARN,
    /// a critical card's are CRIT_INK.
    #[test]
    fn words_read_on_pressed_and_filling_faces() {
        let hues = (0..36).map(|i| from_oklch(0.7, 0.15, i as f32 * 10.0));
        let presets = ACCENT_PRESETS.iter().map(|(_, c)| *c);
        for user in hues.chain(presets).chain([Rgb::hex(0x808080)]) {
            let a = Accent::from(Some(user));
            for (surface, ink) in [
                (KEY, TEXT),
                (CARD, TEXT),
                (RAISED, TEXT),
                (WARN_SURFACE, WARN),
                (WARN_SURFACE, TEXT),
                (CRIT, CRIT_INK),
            ] {
                let pressed = if surface == KEY {
                    a.soft
                } else {
                    pressed_card(surface)
                };
                let fill = hold_fill(surface, a.base);
                for face in [pressed, fill] {
                    let c = contrast(ink, face);
                    assert!(c >= 4.5, "{user:?} {surface:?}: {c} on {face:?}");
                    if [WARN_SURFACE, CRIT].contains(&surface) {
                        // Never dimmed by night (`Canvas::dim`).
                        continue;
                    }
                    let c = contrast(dimmed(ink, NIGHT_DIM), dimmed(face, NIGHT_DIM));
                    assert!(c >= 4.5, "by night, {user:?} {surface:?}: {c} on {face:?}");
                }
                // And the fill can be told from the face it runs over.
                let c = contrast(fill, pressed);
                assert!(c >= 1.25, "{user:?} {surface:?}: {c}");
            }
        }
    }

    /// Every style is at the floor or over it. This test once let the
    /// forecast's part names (12 and 14 px) through: they were left out of
    /// `TEXT_STYLES` as a documented exception and asserted only against
    /// a lower bar. There is no exception now, and `widget.rs`'s
    /// `no_drawn_text_is_below_the_floor` checks what every frame draws,
    /// so a style kept out of this list cannot slip under it either.
    #[test]
    fn no_text_is_below_the_floor() {
        for s in TEXT_STYLES {
            assert!(s.size >= TEXT_FLOOR, "{s:?}");
        }
    }
}
