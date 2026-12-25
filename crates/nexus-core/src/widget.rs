//! Widgets and the page renderer: the design of `DESIGN.md`, drawn.
//!
//! A page is a row of zones. Each zone has a width and a `WidgetView`: the
//! already-formatted data a widget shows. Turning live signals into views
//! (formatting, thresholds, scales) happens before this point (`layout`),
//! so drawing stays a pure function of view, touch, theme and fonts.
//!
//! Every zone holds one card, `theme::CARD_INSET` in from its edges, so
//! zones that add up to 640 leave the design's gutters between cards.
//! What a card shows depends on its size class (`class`): more width shows
//! more, or shows it bigger. Every size and colour comes from `theme`.

use std::ops::Range;
use std::sync::Arc;

use tiny_skia::Path;

use crate::art::Art;
use crate::canvas::Canvas;
use crate::config::MediaCommand;
use crate::draw::{self, rrect_path};
use crate::icons;
use crate::text::{Font, TextEngine};
use crate::theme::*;
use crate::{HEIGHT, WIDTH};

/// The fonts a renderer draws with.
#[derive(Clone)]
pub struct Fonts {
    /// Words: titles, labels, key labels, dates. Rubik unless the user
    /// chose another face.
    pub text: Font,
    /// Numerals and their units, always: Rubik, with tabular figures.
    pub numerals: Font,
    /// Tried in order for characters the faces above lack, such as arrows
    /// or symbols in a song title.
    pub fallback: Vec<Font>,
    /// Icons for things: Phosphor Fill.
    pub icon: Font,
    /// Icons for actions on keys and for empty states: Phosphor Bold.
    pub icon_bold: Font,
}

/// How a value is judged against its thresholds.
/// Ordered from calm to critical, so the worst of several is their `max`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    #[default]
    Ok,
    Warn,
    Crit,
}

/// Whether a reading has something to show. The three ways of having
/// nothing never look alike: dashes on a normal card (no data), a dashed
/// outline with no card (not set up), a grey number with a broken link
/// (source lost).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Avail {
    #[default]
    Live,
    /// The source works but has given no reading yet.
    NoData,
    /// Nothing is chosen to show: no signal, no weather location.
    NotSetUp,
    /// The source stopped; the last value is kept, with the time it was
    /// last heard from ("10:41").
    Lost(String),
}

/// A reading's place on its fixed scale and the scale's limits, as
/// fractions 0–1 of the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bar {
    pub value: Option<f32>,
    pub warn: Option<f32>,
    pub crit: Option<f32>,
}

/// One reading, formatted.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Its name: "CPU", "load".
    pub name: String,
    /// The numeral as shown: "115°", "62", "1.3".
    pub value: String,
    /// Drawn smaller after the numeral: "%", "kB/s"; or empty.
    pub unit: String,
    pub severity: Severity,
    pub avail: Avail,
    /// Its fixed-scale bar; `None` for a reading with no scale.
    pub bar: Option<Bar>,
    /// The value and unit at their widest for this signal ("100°", "100"
    /// and "%"), known before the first reading: what a card that must
    /// not rearrange as the value changes is laid out for.
    pub widest: (String, String),
}

/// A track as the media widget shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    /// Empty when the player gives none.
    pub artist: String,
    /// Seconds in, and the track's length; `None` when unknown.
    pub position: Option<f64>,
    pub length: Option<f64>,
    /// False while paused.
    pub playing: bool,
    /// Seconds since the title last started its scroll, while it may still
    /// be scrolling; `None` at rest.
    pub marquee: Option<f32>,
    /// The player's artwork, once it has arrived; until then, and when
    /// there is none, the generated placeholder is drawn.
    pub art: Option<Arc<Art>>,
}

impl Track {
    /// 0–1 through the track, when its length is known.
    pub fn progress(&self) -> Option<f32> {
        let len = self.length.filter(|l| *l > 0.0)?;
        Some((self.position.unwrap_or(0.0) / len).clamp(0.0, 1.0) as f32)
    }
}

/// What a zone shows, already formatted.
#[derive(Clone, Debug, PartialEq)]
pub enum WidgetView {
    Clock {
        /// "10:53"
        time: String,
        /// "PM" on a 12-hour clock.
        meridiem: Option<String>,
        /// "Sunday", "Sun"
        weekday: String,
        weekday_short: String,
        /// "November 22", "Nov 22"
        date: String,
        date_short: String,
    },
    /// A reading with its bar, and optionally a second one beside it.
    Value {
        icon: char,
        reading: Reading,
        /// The limit in words on hero cards: "warn 167°", and "limit
        /// 194°" once the reading is critical.
        limit: Option<String>,
        second: Option<Reading>,
        /// The second reading's icon, which names it where its name does
        /// not fit (medium cards).
        second_icon: char,
    },
    Weather {
        icon: char,
        /// "58°"
        temp: String,
        /// "Cloudy"
        condition: String,
        /// "61° / 49°"
        high_low: Option<String>,
        avail: Avail,
    },
    /// Download and upload rates, each on a logarithmic bar.
    Rate { down: Reading, up: Reading },
    /// The track playing, or `None` when nothing is.
    Media(Option<Track>),
    /// Nothing playing, and a tap opens the music player (the widget's
    /// own `tap`, or `Config::music_action`): drawn as a key.
    OpenMusic,
    Slider {
        icon: char,
        label: String,
        /// "40", "Muted", "1:05 / 4:20", or "––" with nothing to show.
        value: String,
        /// "%" after a number.
        unit: String,
        /// 0–1; `None` when there is nothing to show.
        fraction: Option<f32>,
        /// A finger is on it: the thumb grows and glows.
        active: bool,
        muted: bool,
        /// The value before the change that brought the takeover up: shown
        /// as a mark, with the change from it.
        from: Option<f32>,
    },
    /// One news headline. Live, the whole card is a key (a tap opens the
    /// article); the words stay in the text ramp, since they are
    /// information.
    News {
        icon: char,
        /// The headline, whole: cut to fit when drawn.
        headline: String,
        /// The feed's name: "BBC News".
        source: String,
        /// "12 min", "now".
        age: String,
        avail: Avail,
    },
    /// The weather to come (`ForecastView`).
    Forecast(Box<ForecastView>),
    /// A control to press.
    Key {
        icon: Option<char>,
        label: Option<String>,
        sub: Option<String>,
        /// False when it does nothing yet: drawn as "set up".
        set_up: bool,
    },
}

impl WidgetView {
    /// How bad its readings are, for dimming and page markers.
    pub fn severity(&self) -> Severity {
        match self {
            WidgetView::Value {
                reading, second, ..
            } => second
                .as_ref()
                .map_or(reading.severity, |s| s.severity.max(reading.severity)),
            _ => Severity::Ok,
        }
    }

    /// Why the card has nothing live to show, if it has not: its source
    /// lost, no reading yet, or nothing chosen (a key with no action is
    /// not set up either). `None` for a card showing what it should, and
    /// for widgets with no source to lose (the clock, media, sliders).
    pub fn unavailable(&self) -> Option<&Avail> {
        static NOT_SET_UP: Avail = Avail::NotSetUp;
        let avail = match self {
            WidgetView::Value { reading, .. } => &reading.avail,
            WidgetView::Rate { down, .. } => &down.avail,
            WidgetView::Weather { avail, .. } | WidgetView::News { avail, .. } => avail,
            WidgetView::Forecast(f) => &f.avail,
            WidgetView::Key { set_up: false, .. } => &NOT_SET_UP,
            _ => return None,
        };
        (*avail != Avail::Live).then_some(avail)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub width: u32,
    pub view: WidgetView,
    /// A tap opens the settings window at this widget: it has nothing live
    /// to show (`WidgetView::unavailable`) and no tap action of its own, or
    /// it is lost and its own tap only shows a page.
    /// Lost or with no reading yet, the card carries the accent mark that
    /// says so (`has_open_mark`).
    pub opens_settings: bool,
    /// A tap does something of the widget's own (`layout::tap_of`). A card
    /// that does not look it says so with a mark (`has_tap_mark`).
    pub taps: bool,
    /// What a hold does, in words ("Next track"), where it does something
    /// of the widget's own (`layout::hold_of`): shown while the hold fills
    /// (`Pen::hold_words`), and marked at rest (`has_hold_mark`). `None`
    /// where it opens the layout picker, as elsewhere.
    pub holds: Option<String>,
}

/// A finger on a row: the zone under it, the part of the zone (a
/// transport key) if any, and how far a long press has come.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub zone: usize,
    pub part: Option<usize>,
    /// 0–1 of the way to the long press firing, while one is on its way.
    pub hold: Option<f32>,
    /// Where that finger landed, in pixels from the zone's left edge.
    pub at: f32,
}

/// One page's marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub current: bool,
    pub severity: Severity,
}

/// One page marker as it is drawn: where it starts, how long it is, its
/// colour, and whether it shows trouble (which is never dimmed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerPill {
    pub x: f32,
    pub w: f32,
    pub colour: Rgb,
    pub trouble: bool,
}

/// The page markers: one pill per page and nothing else, centred along
/// the top. The current page's is TEXT and `MARKER_W_CURRENT` long,
/// whatever is on it: its trouble is on its own cards, in view. Another
/// page's is `MARKER_INACTIVE`; in trouble, its own marker turns WARN or
/// CRIT and grows to `MARKER_W_WARN` or `MARKER_W_CRIT`, so warning and
/// critical differ by length as well as by hue. None for a single page.
pub fn marker_pills(markers: &[Marker]) -> Vec<MarkerPill> {
    if markers.len() < 2 {
        return Vec::new();
    }
    let look = |m: &Marker| match (m.current, m.severity) {
        (true, _) => (MARKER_W_CURRENT, TEXT, false),
        (false, Severity::Ok) => (MARKER_W, MARKER_INACTIVE, false),
        (false, Severity::Warn) => (MARKER_W_WARN, WARN, true),
        (false, Severity::Crit) => (MARKER_W_CRIT, CRIT, true),
    };
    let total: f32 =
        markers.iter().map(|m| look(m).0).sum::<f32>() + MARKER_GAP * (markers.len() - 1) as f32;
    let mut x = ((WIDTH as f32 - total) / 2.0).round();
    markers
        .iter()
        .map(|m| {
            let (w, colour, trouble) = look(m);
            let pill = MarkerPill {
                x,
                w,
                colour,
                trouble,
            };
            x += w + MARKER_GAP;
            pill
        })
        .collect()
}

/// A flag at one end of the strip: trouble on a page that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeFlag {
    /// Its left edge and top row.
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub severity: Severity,
}

/// Which ends of the strip hold a critical band (`CRIT_BAND_W`): a
/// reading critical on a page that way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bands {
    pub left: bool,
    pub right: bool,
}

impl Bands {
    /// A band on each side of the page shown whose pages hold a critical
    /// reading. The page shown has its trouble on its own cards.
    pub fn of(markers: &[Marker]) -> Self {
        let Some(here) = markers.iter().position(|m| m.current) else {
            return Self::default();
        };
        let crit = |ms: &[Marker]| ms.iter().any(|m| m.severity == Severity::Crit);
        Self {
            left: crit(&markers[..here]),
            right: crit(&markers[here + 1..]),
        }
    }

    /// The columns the zones of a row may use: the strip, less
    /// `CRIT_BAND_TAKE` at each end with a band. A zone's card is
    /// `CARD_INSET` inside it, so a card meets a band `CRIT_BAND_GAP` away.
    pub fn lane(self) -> Range<u32> {
        let take = |on: bool| if on { CRIT_BAND_TAKE } else { 0 };
        take(self.left)..WIDTH - take(self.right)
    }
}

/// The flags for trouble on the pages either side of the one shown, the
/// worst on each side: at the strip's left end for a page to the left,
/// the right end for one to the right, so it says which way to swipe.
/// Inside the `SAFE` columns and centred on the card band; a warning
/// `EDGE_FLAG_H_WARN` tall, a critical reading `EDGE_FLAG_H_CRIT`. None
/// on a side with a band (`bands`): a critical reading has its band, and
/// its flag only while the band waits for a finger to lift.
pub fn edge_flags(markers: &[Marker], bands: Bands) -> Vec<EdgeFlag> {
    let Some(here) = markers.iter().position(|m| m.current) else {
        return Vec::new();
    };
    let worst = |ms: &[Marker], band: bool| {
        if band {
            return Severity::Ok;
        }
        ms.iter().map(|m| m.severity).max().unwrap_or_default()
    };
    let sides = [
        (worst(&markers[..here], bands.left), SAFE),
        (
            worst(&markers[here + 1..], bands.right),
            WIDTH as f32 - SAFE - EDGE_FLAG_W,
        ),
    ];
    sides
        .into_iter()
        .filter_map(|(severity, x)| {
            let h = match severity {
                Severity::Ok => return None,
                Severity::Warn => EDGE_FLAG_H_WARN,
                Severity::Crit => EDGE_FLAG_H_CRIT,
            };
            let y = (CARD_Y + CARD_H / 2.0 - h / 2.0).round();
            Some(EdgeFlag { x, y, h, severity })
        })
        .collect()
}

/// A "!" from `y` down at column `x`, `EDGE_FLAG_W` strokes: a `stem`,
/// then its dot.
fn bang(canvas: &mut Canvas, x: f32, y: f32, stem: f32, fill: Rgb) {
    let w = EDGE_FLAG_W;
    draw::rrect(canvas, x, y, w, stem, w / 2.0, fill);
    draw::rrect(canvas, x, y + stem + EDGE_FLAG_DOT_GAP, w, w, w / 2.0, fill);
}

/// An edge flag: one "!", short for a warning and long for a critical
/// reading (the band's own mark), drawn whole in WARN or CRIT on a patch
/// of ground cut out of whatever card it stands on. `level` is the
/// brightness setting: like the trouble markers, the flag is dimmed by it
/// alone, never by idle or night.
fn edge_flag(canvas: &mut Canvas, f: &EdgeFlag, level: f32) {
    let (w, ring) = (EDGE_FLAG_W, EDGE_FLAG_RING);
    let (fill, stem) = match f.severity {
        Severity::Ok => return,
        Severity::Warn => (WARN, EDGE_FLAG_STEM_WARN),
        Severity::Crit => (CRIT, EDGE_FLAG_STEM_CRIT),
    };
    let rw = w + 2.0 * ring;
    draw::rrect(
        canvas,
        f.x - ring,
        f.y - ring,
        rw,
        f.h + 2.0 * ring,
        rw / 2.0,
        GROUND,
    );
    bang(canvas, f.x, f.y, stem, dimmed(fill, level));
}

/// Where a band stands: its first column and the column after it, on the
/// strip (`SAFE` in from the end, `CRIT_BAND_W` wide), left or right.
pub fn crit_band_span(right: bool) -> Range<f32> {
    if right {
        WIDTH as f32 - SAFE - CRIT_BAND_W..WIDTH as f32 - SAFE
    } else {
        SAFE..SAFE + CRIT_BAND_W
    }
}

/// The critical bands: at each end `bands` names, ground from the strip's
/// end to `CRIT_BAND_GAP` past the band, then the band in CRIT the whole
/// height, flush with the end (its outer corners off the strip, its inner
/// ones rounded `CRIT_BAND_R`), and on it, in CRIT_INK and centred on its
/// visible width, what `mark` draws for that side: it is given the side
/// and the band's middle column, and says whether it drew anything. If it
/// did not (no reading to show), the critical flag's long "!". Still: it
/// does not breathe, the alarm alone does. Dimmed by the brightness
/// setting `level` alone, as all trouble is.
fn draw_crit_bands(
    canvas: &mut Canvas,
    bands: Bands,
    level: f32,
    mut mark: impl FnMut(&mut Canvas, bool, f32, Rgb) -> bool,
) {
    let (red, ink) = (dimmed(CRIT, level), dimmed(CRIT_INK, level));
    let h = HEIGHT as f32;
    let r = CRIT_BAND_R;
    for (on, right) in [(bands.left, false), (bands.right, true)] {
        if !on {
            continue;
        }
        let band = crit_band_span(right);
        // Ground to the gap's end, then the band from beyond the strip's
        // end, so only its inner corners show.
        let cut = SAFE + CRIT_BAND_W + CRIT_BAND_GAP;
        let (gx, bx) = if right {
            (WIDTH as f32 - cut, band.start)
        } else {
            (0.0, -r)
        };
        canvas.fill_rect(gx as u32, 0, cut as u32, HEIGHT, GROUND);
        let bw = band.end - band.start + SAFE + r;
        draw::rrect(canvas, bx, 0.0, bw, h, r, red);
        let x = band.start + (CRIT_BAND_W - EDGE_FLAG_W) / 2.0;
        let cx = band.start + CRIT_BAND_W / 2.0;
        if !mark(canvas, right, cx, ink) {
            let y = ((h - EDGE_FLAG_H_CRIT) / 2.0).round();
            bang(canvas, x, y, EDGE_FLAG_STEM_CRIT, ink);
        }
    }
}

/// The letters a critical band spells a reading's name with, top to
/// bottom, when it has `CRIT_BAND_LETTERS` at most ("GPU", "RAM"); `None`
/// for a longer one ("Living"), which a band has no room for, and for a
/// load, whatever its card calls it: "GPU" beside a red GPU temperature
/// in view would read as that alarm again, and its gauge does not.
fn band_letters(signal: &str, name: &str) -> Option<Vec<String>> {
    if signal.ends_with(".load") {
        return None;
    }
    let letters: Vec<String> = name
        .trim()
        .chars()
        .map(|c| c.to_uppercase().collect())
        .collect();
    let plain = name.trim().chars().all(char::is_alphanumeric);
    (plain && (1..=CRIT_BAND_LETTERS).contains(&letters.len())).then_some(letters)
}

/// The reading a critical band stands for, as the name card names it:
/// the name its card gives it ("GPU", "RAM", "GPU load"), its number as
/// the card writes it ("199°"; "97" and "%"), and the page it is on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BandReading {
    pub signal: String,
    /// The icon its card draws beside it.
    pub icon: char,
    pub name: String,
    pub value: String,
    pub unit: String,
    pub page: String,
    /// It is critical now. `false`: back under its limit, its band held
    /// for a moment more, and the name card says so ("RAM back to 80%").
    pub critical: bool,
}

/// What the band at each end stands for, where it has a reading to name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BandNames {
    pub left: Option<BandReading>,
    pub right: Option<BandReading>,
}

impl BandNames {
    /// The signals named.
    pub fn signals(&self) -> impl Iterator<Item = &str> {
        [&self.left, &self.right]
            .into_iter()
            .flatten()
            .map(|r| r.signal.as_str())
    }

    /// Nothing named on either side.
    pub fn is_empty(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }
}

/// A reading on the critical alarm, worded.
#[derive(Clone, Debug, PartialEq)]
pub struct AlarmView {
    /// The reading's icon.
    pub icon: char,
    /// "GPU is too hot"
    pub headline: String,
    /// "Over its 90° limit · check the fans"
    pub detail: String,
    /// "GPU", named beside others.
    pub name: String,
    /// "too hot", under its name beside others.
    pub state: String,
    /// "92°"
    pub value: String,
}

/// Size classes, by the widget's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Compact,
    Medium,
    Hero,
}

pub fn class(width: u32) -> Class {
    if width <= COMPACT_MAX {
        Class::Compact
    } else if width <= MEDIUM_MAX {
        Class::Medium
    } else {
        Class::Hero
    }
}

/// A touch target inside a media widget.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaKey {
    /// Its pixels, from the zone's left edge.
    pub span: Range<f32>,
    pub command: MediaCommand,
    /// Drawn as a key (a long press is a slow tap), rather than the whole
    /// card standing for one (a long press is the widget's own).
    pub key: bool,
}

/// The touch targets of a media widget `width` wide that shows a track:
/// the keys it draws, or the whole card at medium width, which is the
/// play/pause key. Shared by drawing and the engine's hit test, so what is
/// drawn is what is hit.
/// "Harbour Gazette · 12 min", or whichever of the two there is.
fn news_from_text(source: &str, age: &str) -> String {
    match (source.is_empty(), age.is_empty()) {
        (false, false) => format!("{source} · {age}"),
        (false, true) => source.to_string(),
        _ => age.to_string(),
    }
}

pub fn media_keys(width: u32) -> Vec<MediaKey> {
    let x = CARD_INSET;
    let w = width as f32 - 2.0 * CARD_INSET;
    let key = |at: f32, kw: f32, command| MediaKey {
        span: at..at + kw,
        command,
        key: true,
    };
    let three = |x0: f32, kw: f32| {
        [
            MediaCommand::Previous,
            MediaCommand::PlayPause,
            MediaCommand::Next,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, c)| key(x0 + i as f32 * (kw + KEY_GAP), kw, c))
        .collect()
    };
    if width >= MEDIA_SCENE_MIN {
        let keys_w = 3.0 * SCENE_KEY_W + 2.0 * KEY_GAP;
        return three(x + w - 4.0 - keys_w, SCENE_KEY_W);
    }
    match class(width) {
        Class::Compact => vec![key(x + PAD - 3.0, TARGET_MIN, MediaCommand::PlayPause)],
        Class::Medium => vec![MediaKey {
            span: x..x + w,
            command: MediaCommand::PlayPause,
            key: false,
        }],
        Class::Hero => {
            if width >= MEDIA_KEYS_MIN {
                let keys_w = 3.0 * TARGET_MIN + 2.0 * KEY_GAP;
                three(x + w - PAD + 3.0 - keys_w, TARGET_MIN)
            } else {
                let kx = x + w - PAD + 3.0 - TARGET_MIN;
                vec![key(kx, TARGET_MIN, MediaCommand::PlayPause)]
            }
        }
    }
}

/// Colours for a card at one severity.
#[derive(Clone, Copy)]
struct Ink {
    surface: Rgb,
    num: Rgb,
    label: Rgb,
    quiet: Rgb,
    icon: Rgb,
    fill: Rgb,
    track: Rgb,
}

/// The ink for one reading on a card of `card` severity. On a warning card
/// a reading that is itself fine keeps the calm colours, so only the one at
/// fault is amber: an amber numeral always means a warning. A critical card
/// is white throughout.
fn reading_ink(card: Severity, own: Severity) -> Ink {
    let k = ink(card);
    if card == Severity::Warn && own == Severity::Ok {
        Ink {
            surface: k.surface,
            track: k.track,
            ..ink(Severity::Ok)
        }
    } else {
        k
    }
}

fn ink(sev: Severity) -> Ink {
    match sev {
        Severity::Ok => Ink {
            surface: CARD,
            num: TEXT,
            label: TEXT2,
            quiet: TEXT3,
            icon: TEXT2,
            fill: FILL,
            track: TRACK,
        },
        Severity::Warn => Ink {
            surface: WARN_SURFACE,
            num: WARN,
            label: WARN.mix(TEXT, 0.55),
            quiet: WARN.mix(TEXT, 0.55),
            icon: WARN,
            fill: WARN,
            track: WARN_SURFACE.mix(GROUND, 0.55),
        },
        Severity::Crit => Ink {
            surface: CRIT,
            num: CRIT_INK,
            label: CRIT_INK,
            quiet: CRIT_INK,
            icon: CRIT_INK,
            fill: CRIT_INK,
            track: CRIT_DEEP,
        },
    }
}

/// Whether a bar's limits are drawn in their colours: once its reading is
/// near its first limit (within `LIMIT_NEAR` of the bar below it) or past
/// it. Well under it, or with no reading, they are neutral, so amber and
/// red on a calm page always mean "now" (`DESIGN.md`, The bar).
pub fn limits_lit(bar: &Bar) -> bool {
    match (bar.value, bar.warn.or(bar.crit)) {
        (Some(v), Some(first)) => v >= first - LIMIT_NEAR,
        _ => false,
    }
}

/// Draws pages. Keep one per display: it caches rasterized glyphs.
pub struct Renderer {
    theme: Theme,
    fonts: Fonts,
    /// Words: the text face, then Rubik, then the fallbacks.
    words: Vec<Font>,
    /// Numerals: Rubik, then the fallbacks.
    nums: Vec<Font>,
    text: TextEngine,
    /// The columns of warning and critical cards in the last frame drawn.
    alerts: Vec<Range<u32>>,
    /// A title in the last frame drawn is part way through its scroll.
    moving: bool,
}

/// Which face a piece of text is set in.
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Num,
    Word,
}

/// The state a card is drawn in, from the touch on its row.
#[derive(Clone, Copy, Default)]
struct Press {
    /// A finger is on it (or on `part`), and lifting would act.
    on: bool,
    part: Option<usize>,
    hold: Option<f32>,
    /// `Touch::at`.
    at: f32,
}

impl Renderer {
    pub fn new(theme: Theme, fonts: Fonts) -> Self {
        let mut words = vec![fonts.text.clone(), fonts.numerals.clone()];
        words.extend(fonts.fallback.iter().cloned());
        let mut nums = vec![fonts.numerals.clone()];
        nums.extend(fonts.fallback.iter().cloned());
        Self {
            theme,
            fonts,
            words,
            nums,
            text: TextEngine::new(),
            alerts: Vec::new(),
            moving: false,
        }
    }

    /// The theme it draws with, the user's accent included.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The columns of the warning and critical cards in the last row
    /// drawn, from its left edge: dimming leaves them bright.
    pub fn alerts(&self) -> &[Range<u32>] {
        &self.alerts
    }

    /// Whether a title in the last row drawn is still in its scroll, so
    /// more frames are due.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// One page of zones, left to right, on the whole strip, without its
    /// page markers (`draw_markers` adds them). A page with no widgets
    /// says so quietly, so it is not taken for a fault.
    pub fn render_page(&mut self, zones: &[Zone], touch: Option<Touch>) -> Canvas {
        self.render_page_at(zones, touch, 0)
    }

    /// `render_page` with its first zone at column `left`, where a
    /// critical band at the left end has taken the strip's first columns
    /// (`Bands::lane`).
    pub fn render_page_at(&mut self, zones: &[Zone], touch: Option<Touch>, left: u32) -> Canvas {
        let mut canvas = self.row(zones, touch, WIDTH, left, false);
        if zones.is_empty() {
            self.pen(&mut canvas).empty_page();
        }
        canvas
    }

    /// A row of zones in a new frame `width` pixels wide: a page is the
    /// whole strip, a takeover over one end of it less. `raised` draws its
    /// cards as on top of a page.
    pub fn render_row(
        &mut self,
        zones: &[Zone],
        touch: Option<Touch>,
        width: u32,
        raised: bool,
    ) -> Canvas {
        self.row(zones, touch, width, 0, raised)
    }

    fn row(
        &mut self,
        zones: &[Zone],
        touch: Option<Touch>,
        width: u32,
        left: u32,
        raised: bool,
    ) -> Canvas {
        let mut canvas = Canvas::new(width, HEIGHT, GROUND);
        self.alerts.clear();
        self.moving = false;
        let mut x = left;
        for (i, zone) in zones.iter().enumerate() {
            let press = match touch {
                Some(t) if t.zone == i => Press {
                    on: true,
                    part: t.part,
                    hold: t.hold,
                    at: t.at,
                },
                _ => Press::default(),
            };
            // A zone a band has squeezed to nothing holds no card.
            if zone.width as f32 <= 2.0 * CARD_INSET {
                x += zone.width;
                continue;
            }
            if zone.view.severity() >= Severity::Warn {
                self.alerts.push(x..x + zone.width);
            }
            let mut pen = self.pen(&mut canvas);
            pen.raised = raised;
            pen.opens = zone.opens_settings;
            pen.tap_mark = has_tap_mark(zone);
            pen.hold_mark = has_hold_mark(zone);
            pen.hold_says = zone.holds.as_deref().filter(|_| pen.hold_mark);
            // Only a whole page has the strip's ends. A critical band there
            // stands between the card and the end, and the card is laid out
            // as before it came.
            let whole = width == WIDTH;
            pen.at_left = whole && i == 0;
            pen.at_right =
                whole && i + 1 == zones.len() && x + zone.width + CRIT_BAND_TAKE >= WIDTH;
            pen.zone(x as f32, zone.width, &zone.view, press);
            self.moving |= pen.moving;
            x += zone.width;
        }
        canvas
    }

    /// The critical bands (`draw_crit_bands`), each saying which reading it
    /// stands for (`names`), if it still has one: its name in capitals
    /// down the band where it is short enough (`band_letters`: "GPU"),
    /// else its icon over a short "!".
    pub fn draw_bands(&mut self, canvas: &mut Canvas, bands: Bands, names: &BandNames, level: f32) {
        let (text, words, icons) = (&mut self.text, &self.words, &self.fonts.icon);
        draw_crit_bands(canvas, bands, level, |canvas, right, cx, ink| {
            let side = if right { &names.right } else { &names.left };
            let Some(r) = side else {
                return false;
            };
            if let Some(letters) = band_letters(&r.signal, &r.name) {
                let ws: Vec<f32> = letters
                    .iter()
                    .map(|l| text.measure(words, &LABEL, l))
                    .collect();
                if ws.iter().all(|w| *w <= CRIT_BAND_W) {
                    let above = (CRIT_BAND_LETTERS - letters.len()) as f32 / 2.0;
                    for (i, (l, w)) in letters.iter().zip(ws).enumerate() {
                        let base = CRIT_BAND_LETTER_BASE
                            + ((i as f32 + above) * CRIT_BAND_LETTER_PITCH).round();
                        let at = ((cx - w / 2.0).round(), base);
                        text.draw(canvas, words, &LABEL, l, at, ink);
                    }
                    return true;
                }
            }
            let y = CRIT_BAND_ICON_Y;
            if text.draw_icon(canvas, icons, CRIT_BAND_ICON, r.icon, cx, y, ink) == 0.0 {
                return false;
            }
            let x = cx - EDGE_FLAG_W / 2.0;
            bang(canvas, x, CRIT_BAND_BANG_Y, EDGE_FLAG_STEM_WARN, ink);
            true
        });
    }

    /// The page markers along the top (`marker_pills`), and a flag at
    /// either end of the strip for trouble on a page that way
    /// (`edge_flags`), except at an end with a critical band (`bands`,
    /// drawn by `draw_bands`). `dim` is the brightness the frame is
    /// drawn at, and `level` the brightness setting, which is all that
    /// dims trouble.
    pub fn draw_markers(
        &mut self,
        canvas: &mut Canvas,
        markers: &[Marker],
        bands: Bands,
        dim: f32,
        level: f32,
    ) {
        for p in marker_pills(markers) {
            // Trouble is dimmed by the brightness setting alone; the rest is
            // as bright as the frame.
            let c = if p.trouble {
                dimmed(p.colour, level)
            } else {
                dimmed(p.colour, dim)
            };
            let h = MARKER_H;
            draw::rrect(canvas, p.x, MARKER_Y, p.w, h, h / 2.0, c);
        }
        for f in edge_flags(markers, bands) {
            edge_flag(canvas, &f, level);
        }
    }

    /// The critical alarm: the whole strip red, and one white OK key. One
    /// reading has the strip to itself: what is too hot and by how much in
    /// plain words, the reading large. Several are named side by side, in
    /// the order given, as many as fit; how many of them the strip names is
    /// returned with the picture, since OK answers for those alone.
    /// `breathe` (0–1) is where the red is in its slow breathing.
    pub fn render_alarm(
        &mut self,
        readings: &[AlarmView],
        ok_pressed: bool,
        breathe: f32,
    ) -> (Canvas, usize) {
        let low = ALARM_BREATHE_LOW;
        let k = 1.0 - (1.0 - low) * breathe.clamp(0.0, 1.0);
        let red = CRIT.scaled(k);
        let mut canvas = Canvas::new(WIDTH, HEIGHT, red);
        self.alerts.clear();
        self.alerts.push(0..WIDTH);
        self.moving = false;
        let mut p = self.pen(&mut canvas);
        p.alarm_frame(ok_pressed, red);
        let named = match readings {
            [] => 0,
            [one] => {
                p.alarm_one(one);
                1
            }
            [a, b] => {
                p.alarm_two(a, b, red);
                2
            }
            more => p.alarm_several(more, red),
        };
        (canvas, named)
    }

    fn pen<'a>(&'a mut self, canvas: &'a mut Canvas) -> Pen<'a> {
        Pen {
            c: canvas,
            text: &mut self.text,
            words: &self.words,
            nums: &self.nums,
            fill: &self.fonts.icon,
            bold: &self.fonts.icon_bold,
            a: self.theme.roles,
            raised: false,
            control: false,
            opens: false,
            tap_mark: false,
            hold_mark: false,
            hold_says: None,
            lit: false,
            card_w: 0.0,
            at_left: false,
            at_right: false,
            face: CARD,
            cls: Class::Medium,
            moving: false,
        }
    }
}

/// The alarm's OK key on the strip: its first column and its width.
pub fn alarm_ok_span() -> Range<u32> {
    let x = WIDTH as f32 - ALARM_OK_RIGHT - ALARM_OK_W;
    x as u32..(x + ALARM_OK_W) as u32
}

/// Everything one zone is drawn with.
struct Pen<'a> {
    c: &'a mut Canvas,
    text: &'a mut TextEngine,
    words: &'a [Font],
    nums: &'a [Font],
    fill: &'a Font,
    bold: &'a Font,
    a: Accent,
    /// Cards are on top of a page (a partial takeover).
    raised: bool,
    /// The card being drawn can be acted on (a key, a slider, media): only
    /// then is a raised card rimmed in the accent.
    control: bool,
    /// A tap opens the settings window at this card (`Zone::opens_settings`):
    /// lost or with no reading yet, it carries the accent chevron at its
    /// right edge (`has_open_mark`), its content `OPEN_MARK_ROOM` narrower;
    /// pressed, it has a key's pressed face.
    opens: bool,
    /// The card says it takes a tap, or a hold, with a mark (`marks`).
    tap_mark: bool,
    hold_mark: bool,
    /// What a hold on it does, for the words shown while it fills
    /// (`hold_words`), unless the card says it already.
    hold_says: Option<&'a str>,
    /// The card's face is pressed or filling: its words are all TEXT, since
    /// the quieter tones do not read on it (`Pen::ink`).
    lit: bool,
    /// The card's whole width, for its face and mark, where the content's
    /// room is narrower (`has_open_mark`).
    card_w: f32,
    /// The card is at the strip's left or right end (`half_pads`).
    at_left: bool,
    at_right: bool,
    /// The surface the card was last drawn with, for what is cut out of
    /// it (the ring round a broken-link badge).
    face: Rgb,
    /// The size class of the card being drawn.
    cls: Class,
    /// A title is mid-scroll.
    moving: bool,
}

/// Whether a card carries the mark that says a tap opens the settings
/// window (`open_mark`): it does (`Zone::opens_settings`) and it is lost
/// or has no reading yet. A card not set up says it with its dashed
/// accent outline, accent glyph and "Tap to set up" instead: a chevron
/// beside them said it twice, and cost a narrow card its words.
pub fn has_open_mark(opens: bool, view: &WidgetView) -> bool {
    opens && matches!(view.unavailable(), Some(Avail::Lost(_) | Avail::NoData))
}

/// Whether a card carries the mark that says it takes a tap (`tap_mark`):
/// it does (`Zone::taps`) and nothing else about it says so. A key, a news
/// headline and "Tap to open music" are raised, a dashed outline says to
/// set it up, and a medium media card is its play key; a compact one takes
/// another tap beside its key. A media card with three transport keys takes
/// one too and does not say so: the corner would stand 3 px from the skip
/// key and look like that key's.
pub fn has_tap_mark(zone: &Zone) -> bool {
    let flat = match &zone.view {
        WidgetView::Key { .. } | WidgetView::OpenMusic | WidgetView::Slider { .. } => false,
        WidgetView::Media(Some(_)) => {
            matches!(media_keys(zone.width)[..], [MediaKey { key: true, .. }])
        }
        WidgetView::News { avail, .. } => *avail != Avail::Live,
        _ => true,
    };
    zone.taps && flat && zone.view.unavailable() != Some(&Avail::NotSetUp)
}

/// Whether a card carries the mark that says a hold does something of its
/// own there (`hold_mark`): it does (`Zone::holds`), and the card does not
/// already say it in words, as a hero key's second line may.
pub fn has_hold_mark(zone: &Zone) -> bool {
    let said = match &zone.view {
        WidgetView::Key {
            label: Some(label),
            sub: Some(sub),
            set_up: true,
            ..
        } => class(zone.width) == Class::Hero && !label.is_empty() && says_hold(sub),
        WidgetView::Slider { .. } => true,
        _ => false,
    };
    zone.holds.is_some() && !said
}

/// Whether a key's second line, the owner's own words, says what a hold
/// does ("Hold for a new window"): it has the word, in English or the
/// strip's language. Words it does not know leave the mark on, so a hold
/// is at worst said twice, never hidden.
fn says_hold(sub: &str) -> bool {
    // Translators: the word a key's second line would use for pressing and
    // holding it, as in "Hold for a new window": in small letters, or as
    // much of its start as every form of the word shares.
    let local = trc!("in a key's second line", "hold").to_lowercase();
    sub.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.starts_with("hold") || (!local.is_empty() && w.starts_with(&local)))
}

/// Vertical centre of a numeral's figures for a style and baseline.
fn fig_mid(num: &TextStyle, base: f32) -> f32 {
    base - num.size * 0.35
}

/// Why a reading shows no number now, longest form first, in the words
/// every card uses (`DESIGN.md`, States): "Lost" and when, and "No
/// reading yet". Empty for a live reading. That a tap opens the settings
/// window is said by the card's mark (`open_mark`), not in words.
fn status_words(avail: &Avail) -> Vec<String> {
    match avail {
        // Translators: a reading that stopped arriving.
        Avail::Lost(t) if t.trim().is_empty() => vec![tr!("Lost").into()],
        Avail::Lost(t) => vec![
            // Translators: a reading that stopped arriving, and when it
            // last came: "Lost 10:41", "Lost 5m".
            tr!("Lost {time}", time = t.trim()),
            tr!("Lost").into(),
        ],
        Avail::NoData => vec![tr!("No reading yet").into(), tr!("No reading").into()],
        _ => Vec::new(),
    }
}

/// The value to lay a card out for, so it does not rearrange as the
/// reading changes: its digits as 8s (tabular, all one width), and at
/// least `min` of them. A value with no digits ("––") is `min` 8s.
fn wide_probe(t: &str, min: usize) -> String {
    let digits = t.chars().filter(char::is_ascii_digit).count();
    let mut out: String = if digits == 0 {
        String::new()
    } else {
        t.chars()
            .map(|c| if c.is_ascii_digit() { '8' } else { c })
            .collect()
    };
    for _ in digits..min {
        out.insert(0, '8');
    }
    out
}

/// The first numerals of a reading card, from the largest down: hero from
/// the top, medium and compact from the second. The numeral steps down
/// until the card's widest reading fits on one line after its name.
const NUM_STEPS: [TextStyle; 7] = [
    NUM_HERO_BANDED,
    NUM_BANDED,
    NUM_COMPACT,
    NUM_COMPACT_TIGHT,
    NUM_SECOND,
    NUM_SECOND_TIGHT,
    NUM_SECOND_SMALL,
];
/// A second reading's numerals on the first's line, after its name.
const NUM_STEPS_SECOND: [TextStyle; 3] = [NUM_SECOND, NUM_SECOND_TIGHT, NUM_SECOND_SMALL];
/// The numerals that fit between a name above and the bar below.
const NUM_STEPS_ABOVE: [TextStyle; 2] = [NUM_SECOND_SMALL, NUM_SECOND_NAMED];
/// The numerals a row up, with the words that say why under them.
const NUM_STEPS_KEPT: [TextStyle; 5] = [
    NUM_COMPACT_TIGHT,
    NUM_SECOND,
    NUM_SECOND_TIGHT,
    NUM_SECOND_SMALL,
    NUM_SECOND_NAMED,
];

/// One reading as every reading card draws it (`DESIGN.md`, Reading
/// cards): its name, its number and its bar, always in that order.
struct Cell {
    name: String,
    /// Its icon, standing for a blank name, and alone on a card too
    /// narrow for any number.
    icon: char,
    txt: String,
    unit: String,
    /// The value it is laid out for, not the one now, while it changes.
    widest: Option<(String, String)>,
    bar: Option<Bar>,
    ink: Ink,
}

impl Cell {
    /// The cell of a reading in `ink`: greyed with no number now, dashes
    /// where none came yet, and no fill in its bar for either.
    fn of(r: &Reading, icon: char, ink: Ink) -> Self {
        let live = r.avail == Avail::Live;
        let (txt, unit) = match r.avail {
            Avail::Live | Avail::Lost(_) => (r.value.clone(), r.unit.clone()),
            _ => (DASHES.to_string(), String::new()),
        };
        Cell {
            name: r.name.clone(),
            icon,
            widest: Some((wide_probe(&r.widest.0, 3), r.widest.1.clone())),
            bar: r.bar.map(|b| Bar {
                value: b.value.filter(|_| live),
                ..b
            }),
            ink: if live {
                ink
            } else {
                Ink {
                    num: TEXT3,
                    label: TEXT3,
                    icon: TEXT3,
                    ..ink
                }
            },
            txt,
            unit,
        }
    }

    /// The same cell laid out for the value it has, which no longer
    /// changes.
    fn kept(&self) -> Self {
        Cell {
            widest: None,
            name: self.name.clone(),
            txt: self.txt.clone(),
            unit: self.unit.clone(),
            ..*self
        }
    }
}

/// Where a reading's name stands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NameAt {
    /// Before the number, on its baseline: the grammar.
    Left,
    /// Over the number: the one fallback, where the card is too narrow.
    Above,
}

/// How a cell is laid out in its room (`Pen::spot`).
#[derive(Clone, Debug)]
struct Spot {
    at: NameAt,
    /// The name as shown: whole, its first word, or cut.
    name: String,
    num: TextStyle,
    /// From the cell's left edge to the number.
    lead: f32,
    /// The widest the cell can be, whatever the reading.
    w: f32,
}

/// Between a name and the number after it; before a second reading's
/// column, and before a second reading on the first's line; and before the
/// limit's words.
const NAME_GAP: f32 = 4.0;
const COLUMN_GAP: f32 = 8.0;
const SECOND_GAP: f32 = 14.0;
const LIMIT_GAP: f32 = 10.0;

/// A compact weather or rate card's numeral and icon sizes, from the
/// largest down, tried until its widest value fits beside its icon: the
/// numeral gives a step first, then the icon, then the numeral again.
const COMPACT_STEPS: [(TextStyle, f32); 6] = [
    (NUM_COMPACT, ICON_COMPACT),
    (NUM_COMPACT_TIGHT, ICON_COMPACT),
    (NUM_COMPACT_TIGHT, ICON_SMALL),
    (NUM_SECOND, ICON_SMALL),
    (NUM_SECOND_TIGHT, ICON_SMALL),
    (NUM_SECOND_SMALL, ICON_SMALL),
];

/// Every unit a rate is shown in (`layout::format_rate`), for laying a
/// rate card out for the widest.
const RATE_UNITS: [&str; 5] = ["B/s", "kB/s", "MB/s", "GB/s", "TB/s"];

/// The number's baseline on a stacked compact rate, the unit under it on
/// `BASE_COMPACT`: "↓ 8" over "kB/s".
const RATE_STACK_BASE: f32 = 21.0;

/// The room a rate's arrow takes before its number, gap included.
fn rate_arrow_w(icon: f32) -> f32 {
    icon - 2.0
}

/// How a compact rate card is laid out (`Pen::rate_plan`).
enum RatePlan {
    /// "↓ 12 kB/s" on one line; `width` is the widest number and unit.
    Line {
        num: TextStyle,
        icon: f32,
        width: f32,
    },
    /// The arrow and the number, the unit under the number; `block` is
    /// the arrow and the wider of the widest number and unit.
    Stacked { block: f32, num: TextStyle },
    /// Not even that fits: the arrow alone.
    Arrow,
}

fn fmt_time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// The ways to show a time, longest first, for `Pen::first_fit`: "9:26 /
/// 43:12" in the first style, then "9:26" in each style. Each is laid out
/// for its widest (the elapsed time as long as the total can be), so a
/// form is chosen once per track, not as the seconds tick.
fn time_forms(
    elapsed: &str,
    total: Option<&str>,
    with_total: bool,
    styles: &[TextStyle],
) -> Vec<(String, String, TextStyle)> {
    let probe = wide_probe(total.unwrap_or(elapsed), 0);
    let mut forms = Vec::new();
    if let (Some(t), true, Some(s)) = (total, with_total, styles.first()) {
        forms.push((format!("{elapsed} / {t}"), format!("{probe} / {t}"), *s));
    }
    for s in styles {
        forms.push((elapsed.to_string(), probe.clone(), *s));
    }
    forms
}

/// A narrow music card's whole minutes over "min", and the progress line
/// under both: the baselines and the line's top.
const MINUTES_BASE1: f32 = 21.0;
const MINUTES_BASE2: f32 = 36.0;
const MINUTES_LINE: f32 = 40.0;

/// The dashes shown where a number has not arrived.
const DASHES: &str = "––";

impl Pen<'_> {
    // ------------------------------------------------------------ text

    fn measure(&mut self, f: Face, s: &TextStyle, t: &str) -> f32 {
        let fonts = match f {
            Face::Num => self.nums,
            Face::Word => self.words,
        };
        self.text.measure(fonts, s, t)
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, f: Face, s: &TextStyle, t: &str, x: f32, base: f32, c: Rgb) -> f32 {
        let fonts = match f {
            Face::Num => self.nums,
            Face::Word => self.words,
        };
        let c = self.ink(c);
        self.text.draw(self.c, fonts, s, t, (x, base), c)
    }

    /// A word's or an icon's colour on the card's face as it is now: under
    /// a finger, the quieter tones give way to TEXT (`lit`).
    fn ink(&self, c: Rgb) -> Rgb {
        match c {
            TEXT2 | TEXT3 if self.lit => TEXT,
            c => c,
        }
    }

    fn text_r(&mut self, f: Face, s: &TextStyle, t: &str, right: f32, base: f32, c: Rgb) -> f32 {
        let w = self.measure(f, s, t);
        self.text(f, s, t, right - w, base, c);
        w
    }

    fn text_c(&mut self, f: Face, s: &TextStyle, t: &str, cx: f32, base: f32, c: Rgb) -> f32 {
        let w = self.measure(f, s, t);
        self.text(f, s, t, (cx - w / 2.0).round(), base, c);
        w
    }

    /// `t`, or as much of it as fits in `room` with an ellipsis: cut after
    /// a whole word when that keeps most of what a cut between letters
    /// would ("Weird Fishes…" over "Weird Fishes / Ar…"), else between
    /// letters. Never a letter cut through, and never a word with a figure
    /// in it: numbers and times are shown whole or not at all (`first_fit`
    /// chooses among their shorter forms).
    fn fit(&mut self, f: Face, s: &TextStyle, t: &str, room: f32) -> String {
        if self.measure(f, s, t) <= room {
            return t.to_string();
        }
        let trim = |p: &str| {
            p.trim_end_matches([' ', '/', '-', '–', '·', ',', ':', '&'])
                .to_string()
        };
        let mut glyph = 0;
        for (e, _) in t.char_indices().skip(1) {
            if self.measure(f, s, &format!("{}…", trim(&t[..e]))) <= room {
                glyph = e;
            } else {
                break;
            }
        }
        // A number is never cut: a cut through a word with a figure in it
        // ("43:12", "194°") goes before that word instead.
        let start = t[..glyph].rfind(' ').map_or(0, |i| i + 1);
        let end = t[glyph..].find(' ').map_or(t.len(), |i| glyph + i);
        if glyph < end && t[start..end].chars().any(|c| c.is_ascii_digit()) {
            glyph = start;
        }
        let kept = trim(&t[..glyph]);
        let word = t[..glyph]
            .rfind(' ')
            .map(|i| trim(&t[..i]))
            .filter(|w| !w.is_empty() && w.chars().count() * 5 >= kept.chars().count() * 3);
        let cut = word.unwrap_or(kept);
        if cut.is_empty() {
            "…".to_string()
        } else {
            format!("{cut}…")
        }
    }

    /// The first of `forms` (each a text and its style, longest first)
    /// whose `widest` fits `room`, drawn as its text: how a number or a
    /// time is shortened, since it is never cut. `None` when none fits.
    fn first_fit(
        &mut self,
        f: Face,
        forms: &[(String, String, TextStyle)],
        room: f32,
    ) -> Option<(String, TextStyle, f32)> {
        forms.iter().find_map(|(text, widest, s)| {
            let w = self.measure(f, s, widest).max(self.measure(f, s, text));
            (w <= room).then(|| (text.clone(), *s, w))
        })
    }

    /// A title that may not fit between `x` and `right`: at rest it fades
    /// out into the card; with `marquee` it scrolls once to its end, rests,
    /// and comes back (`DESIGN.md`, Long titles).
    #[allow(clippy::too_many_arguments)]
    fn title(
        &mut self,
        f: Face,
        s: &TextStyle,
        t: &str,
        x: f32,
        right: f32,
        base: f32,
        c: Rgb,
        surface: Rgb,
        marquee: Option<f32>,
    ) {
        let c = self.ink(c);
        let w = self.measure(f, s, t);
        if x + w <= right {
            self.text(f, s, t, x, base, c);
            return;
        }
        let over = x + w - right + FADE;
        let rest = MS_MARQUEE_REST as f32 / 1000.0;
        let scroll = over / MARQUEE_PX_PER_S;
        let back = 0.4;
        // At rest the title ends in an ellipsis after a whole word, as every
        // other text that does not fit; only a moving title fades at the
        // edge it slides under.
        if !marquee.is_some_and(|m| m < 2.0 * rest + scroll + back) {
            let fitted = self.fit(f, s, t, right - x);
            self.text(f, s, &fitted, x, base, c);
            return;
        }
        let (offset, alpha) = match marquee {
            Some(m) if m < rest => (0.0, 1.0),
            Some(m) if m < rest + scroll => ((m - rest) * MARQUEE_PX_PER_S, 1.0),
            Some(m) if m < 2.0 * rest + scroll => (over, 1.0),
            Some(m) if m < 2.0 * rest + scroll + back => {
                (over, 1.0 - (m - 2.0 * rest - scroll) / back)
            }
            _ => (0.0, 1.0),
        };
        self.moving |= marquee.is_some_and(|m| m < 2.0 * rest + scroll + back);
        let fonts = match f {
            Face::Num => self.nums,
            Face::Word => self.words,
        };
        let left_fade = if offset > 0.0 { FADE } else { 0.0 };
        self.text.draw_faded(
            self.c,
            fonts,
            s,
            t,
            (x - offset.round(), base),
            surface.mix(c, alpha),
            (x, right),
            (left_fade, FADE),
        );
        if alpha < 1.0 {
            // Coming back: the start of the title fades in where it rests.
            self.text.draw_faded(
                self.c,
                fonts,
                s,
                t,
                (x, base),
                surface.mix(c, 1.0 - alpha),
                (x, right),
                (0.0, FADE),
            );
        }
    }

    /// A numeral with a smaller unit after it on its baseline; returns the
    /// width.
    #[allow(clippy::too_many_arguments)]
    fn num_unit(
        &mut self,
        num: &TextStyle,
        t: &str,
        unit: &str,
        unit_st: &TextStyle,
        x: f32,
        base: f32,
        c: Rgb,
        uc: Rgb,
    ) -> f32 {
        let w = self.text(Face::Num, num, t, x, base, c);
        if unit.is_empty() {
            return w;
        }
        w + UNIT_GAP + self.text(Face::Num, unit_st, unit, x + w + UNIT_GAP, base, uc)
    }

    fn num_unit_w(&mut self, num: &TextStyle, t: &str, unit: &str, unit_st: &TextStyle) -> f32 {
        let w = self.measure(Face::Num, num, t);
        if unit.is_empty() {
            w
        } else {
            w + UNIT_GAP + self.measure(Face::Num, unit_st, unit)
        }
    }

    fn icon(&mut self, bold: bool, ch: char, size: f32, cx: f32, cy: f32, c: Rgb) -> f32 {
        let font = if bold { self.bold } else { self.fill };
        let c = self.ink(c);
        self.text.draw_icon(self.c, font, size, ch, cx, cy, c)
    }

    // ------------------------------------------------------------ shapes

    /// The largest of `nums` at which the cell's widest reading fits
    /// `room` with its name `at` its place, and the longest form of the
    /// name that does: whole, else its first word ("CPU" of "CPU load":
    /// the "%" says load), and above the number, where nothing else is on
    /// its line, else cut (`fit`). `None` where the number does not fit.
    fn spot(&mut self, c: &Cell, nums: &[TextStyle], at: NameAt, room: f32) -> Option<Spot> {
        let whole = c.name.trim();
        let first = whole.split(' ').next().unwrap_or_default();
        for num in nums {
            let mut nw = self.num_unit_w(num, &c.txt, &c.unit, &UNIT);
            if let Some((t, u)) = &c.widest {
                nw = nw.max(self.num_unit_w(num, t, u, &UNIT));
            }
            let mut forms = vec![whole.to_string(), first.to_string()];
            if at == NameAt::Above && nw <= room {
                forms.push(self.fit(Face::Word, &LABEL, first, room));
            }
            for name in forms {
                // A blank name has its icon in its place.
                let word = match name.is_empty() {
                    true => ICON_SMALL,
                    false => self.measure(Face::Word, &LABEL, &name),
                };
                let (lead, w) = match at {
                    NameAt::Left => (word + NAME_GAP, word + NAME_GAP + nw),
                    NameAt::Above => (0.0, word.max(nw)),
                };
                if w <= room {
                    let num = *num;
                    return Some(Spot {
                        at,
                        name,
                        num,
                        lead,
                        w,
                    });
                }
            }
        }
        None
    }

    /// Where a card's readings stand in `room`: the first's name before
    /// its number, on the page's one baseline (`BASE_COMPACT`), at the
    /// largest numeral that fits; and the second in the same order at the
    /// right where the first keeps its full size beside it, else with its
    /// name above its number, the first stepping down for it. Where the
    /// first does not fit after its name even at `NUM_SECOND_SMALL`, its
    /// name goes above it too. A second that does not fit even so is left
    /// out, and a first that does not is `None`: the card shows its icon.
    /// `extra` is the limit's room beside the first number.
    fn spots(
        &mut self,
        first: &Cell,
        second: Option<&Cell>,
        nums: &[TextStyle],
        extra: f32,
        room: f32,
    ) -> (Option<Spot>, Option<Spot>) {
        use NameAt::{Above, Left};
        if let Some(s) = second {
            if let Some(a) = self.spot(first, &nums[..1], Left, room - extra) {
                let rest = room - extra - a.w - SECOND_GAP;
                let b = self.spot(s, &NUM_STEPS_SECOND, Left, rest);
                if b.is_some() {
                    return (Some(a), b);
                }
            }
            if let Some(b) = self.spot(s, &NUM_STEPS_ABOVE[1..], Above, room) {
                let rest = room - b.w - COLUMN_GAP;
                let a = self
                    .spot(first, nums, Left, rest - extra)
                    .or_else(|| self.spot(first, &NUM_STEPS_ABOVE, Above, rest));
                if a.is_some() {
                    return (a, Some(b));
                }
            }
        }
        let a = self
            .spot(first, nums, Left, room - extra)
            .or_else(|| self.spot(first, &NUM_STEPS_ABOVE, Above, room));
        (a, None)
    }

    /// A cell's name before its number at `x`, the number on `base`; or
    /// the name on `BASE_NAME_ABOVE` over it.
    fn cell(&mut self, c: &Cell, s: &Spot, x: f32, base: f32) {
        self.cell_name(c, &s.name, &s.num, s.at, x, base);
        self.num_unit(
            &s.num,
            &c.txt,
            &c.unit,
            &UNIT,
            x + s.lead,
            base,
            c.ink.num,
            c.ink.label,
        );
    }

    /// The baseline of a word on the numerals' line at `base`: raised by
    /// what its tail needs ("Living", "Storage") to end above what is drawn
    /// under the line. The line is set for figures, which have no tails.
    fn word_base(&mut self, word: &str, base: f32) -> f32 {
        let floor = if base == BASE_KEPT {
            FLOOR_KEPT
        } else {
            FLOOR_COMPACT
        };
        base.min(floor - self.text.descent(self.words, &LABEL, word))
    }

    fn cell_name(&mut self, c: &Cell, name: &str, num: &TextStyle, at: NameAt, x: f32, base: f32) {
        let (nb, mid) = match at {
            NameAt::Left => (self.word_base(name, base), fig_mid(num, base)),
            NameAt::Above => (BASE_NAME_ABOVE, fig_mid(&LABEL, BASE_NAME_ABOVE)),
        };
        if name.is_empty() {
            let cx = x + ICON_SMALL / 2.0;
            self.icon(false, c.icon, ICON_SMALL, cx, mid, c.ink.icon);
        } else {
            self.text(Face::Word, &LABEL, name, x, nb, c.ink.label);
        }
    }

    /// The left edge and the room of a reading card's content. A medium or
    /// hero card keeps `PAD` at both sides; on a compact one the padding
    /// gives way, down to half (as the compact weather's), before the
    /// numeral steps down, but never beside the settings mark.
    fn reading_room(&self, w: f32) -> (f32, f32) {
        let marked = w < self.card_w;
        match self.cls {
            Class::Compact if marked => (self.half_pads().0, PAD),
            Class::Compact => self.half_pads(),
            _ => (PAD, PAD),
        }
    }

    /// The least padding at the left and right of a compact card whose
    /// number needs the room: half, but whole on a side at the strip's
    /// end, where the edge flag stands (`edge_flag`). Whether a flag shows
    /// now or not, so that nothing moves when one does.
    fn half_pads(&self) -> (f32, f32) {
        let pad = |end: bool| if end { PAD } else { PAD / 2.0 };
        (pad(self.at_left), pad(self.at_right))
    }

    /// Every reading card (`DESIGN.md`, Reading cards): the first reading,
    /// the second at the right where there is one, and each one's bar
    /// under it.
    fn readings(
        &mut self,
        x: f32,
        w: f32,
        first: &Cell,
        second: Option<&Cell>,
        limit: Option<&str>,
        avail: &Avail,
    ) {
        let second = second.filter(|_| self.cls != Class::Compact);
        let (pl, pr) = self.reading_room(w);
        let room = w - pl - pr;
        if *avail != Avail::Live && self.quiet_readings(x, w, first, second, avail) {
            return;
        }
        // Too narrow to say why: the name and the dashes (or the kept
        // number), laid out for themselves, on the page's baseline.
        let kept = (*avail != Avail::Live).then(|| first.kept());
        let (first, nums) = match (&kept, self.cls) {
            (Some(kept), _) => (kept, &NUM_STEPS_KEPT[..]),
            (None, Class::Hero) => (first, &NUM_STEPS[..]),
            (None, _) => (first, &NUM_STEPS[1..]),
        };
        let limit = limit.filter(|_| self.cls == Class::Hero && *avail == Avail::Live);
        let lw = limit.map_or(0.0, |l| self.measure(Face::Word, &LABEL, l));
        let extra = if lw > 0.0 { LIMIT_GAP + lw } else { 0.0 };
        let (a, b) = self.spots(first, second, nums, extra, room);
        let Some(a) = a else {
            // No number fits: the icon alone says what the card would show.
            let (cx, cy) = (x + w / 2.0, CARD_Y + 15.0);
            let lost = matches!(avail, Avail::Lost(_));
            self.reading_icon(lost, first.icon, ICON_SMALL, cx, cy, first.ink.icon);
            if let Some(bar) = &first.bar {
                let bw = w - 2.0 * PAD;
                self.bar(x + PAD, BAR_Y_COMPACT, bw, BAR_H_BANDED, bar, &first.ink);
            }
            return;
        };
        // The padding is whole where the widest reading leaves it.
        let spare = w - a.w;
        let pad = match (self.cls, pr > pl) {
            (Class::Compact, false) => (spare / 2.0).floor().clamp(pl, PAD),
            (Class::Compact, true) => (spare - pr).floor().clamp(pl, PAD),
            _ => PAD,
        };
        let left = x + pad;
        let right = x + w - pad.max(pr);
        let mut end = right;
        if let (Some(s), Some(b)) = (second, &b) {
            let sx = right - b.w;
            self.cell(s, b, sx, BASE_COMPACT);
            if let Some(bar) = &s.bar {
                self.bar(sx, BAR_Y_COMPACT, b.w, BAR_H_BANDED, bar, &s.ink);
            }
            end = match b.at {
                NameAt::Left => sx - SECOND_GAP,
                NameAt::Above => sx - COLUMN_GAP,
            };
        }
        self.cell(first, &a, left, BASE_COMPACT);
        if let Some(bar) = &first.bar {
            let bw = end - left;
            self.bar(left, BAR_Y_COMPACT, bw, BAR_H_BANDED, bar, &first.ink);
        }
        if let Some(l) = limit.filter(|_| left + a.w + extra <= end) {
            let base = self.word_base(l, BASE_COMPACT);
            self.text_r(Face::Word, &LABEL, l, end, base, first.ink.quiet);
        }
    }

    /// A reading card with no number now (lost, or none yet): the first's
    /// name and its kept number (or dashes) a row up, on `BASE_KEPT`, and
    /// under them, where its bar was, why ("Lost 10:41", "No reading yet",
    /// or the short forms), in TEXT2. A second reading keeps its column,
    /// its name over its number. The word never stands over a number or
    /// before one on its line, where it would label it. A number that does
    /// not fit after its name is left out, never the name; `false`, with
    /// nothing drawn, where the word does not fit.
    fn quiet_readings(
        &mut self,
        x: f32,
        w: f32,
        first: &Cell,
        second: Option<&Cell>,
        avail: &Avail,
    ) -> bool {
        let (pl, pr) = self.reading_room(w);
        let room = w - pl - pr;
        let why: Vec<_> = status_words(avail)
            .into_iter()
            .map(|t| (t.clone(), t, LABEL))
            .collect();
        // A kept number does not change: laid out for itself. The second's
        // column is as wide as it is live where the first has its room so.
        let kept = first.kept();
        let kept_second = second.map(Cell::kept);
        let column = [second, kept_second.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|s| {
                let b = self.spot(s, &NUM_STEPS_ABOVE[1..], NameAt::Above, room)?;
                let rest = room - b.w - COLUMN_GAP;
                let a = self.spot(&kept, &NUM_STEPS_KEPT, NameAt::Left, rest)?;
                let why = self.first_fit(Face::Word, &why, rest)?;
                Some((Some((s, b)), Some(a), why))
            });
        let alone = |pen: &mut Self| {
            let a = pen.spot(&kept, &NUM_STEPS_KEPT, NameAt::Left, room);
            let why = pen.first_fit(Face::Word, &why, room)?;
            Some((None, a, why))
        };
        let Some((column, a, (why, _, ww))) = column.or_else(|| alone(self)) else {
            return false;
        };
        let wide = a.as_ref().map_or(0.0, |a| a.w).max(ww);
        // Clear of the tap's corner, which the kept number's degree sign,
        // a row up, would stand against: as far left as there is room.
        let clear = if self.tap_mark { PAD } else { pr };
        let left = x + match self.cls {
            Class::Compact => (w - clear - wide).floor().clamp(pl, PAD),
            _ => PAD,
        };
        match &a {
            Some(a) => self.cell(&kept, a, left, BASE_KEPT),
            None => {
                let name = self.fit(Face::Word, &LABEL, kept.name.trim(), room);
                self.cell_name(&kept, &name, &LABEL, NameAt::Left, left, BASE_KEPT);
            }
        }
        if let Some((s, b)) = column {
            self.cell(s, &b, x + w - pr - b.w, BASE_COMPACT);
        }
        self.text(Face::Word, &LABEL, &why, left, BASE_STATUS, TEXT2);
        true
    }

    /// A compact weather card's numeral, icon and numeral width in a card
    /// `w` wide, `t` the temperature now: the largest of `NUM_MEDIUM` and
    /// `COMPACT_STEPS` that holds the widest temperature ("888°", "-88°")
    /// beside its icon, with `half_pads` at the sides; `None` when none
    /// does.
    fn weather_line(&mut self, w: f32, t: &str) -> Option<(TextStyle, f32, f32)> {
        let (pl, pr) = self.half_pads();
        let room = w - pl - pr;
        let steps = [(NUM_MEDIUM, ICON_MEDIUM)].into_iter().chain(COMPACT_STEPS);
        for (num, isz) in steps {
            let tw = ["888°", "-88°", t]
                .iter()
                .map(|v| self.measure(Face::Num, &num, v))
                .fold(0.0, f32::max);
            if isz + ICON_GAP + tw <= room {
                return Some((num, isz, tw));
            }
        }
        None
    }

    /// How a compact rate card fits "↓ 12 kB/s" in a card `w` wide: laid
    /// out for the widest rate on its scale, three figures in its longest
    /// unit ("888 MB/s"), never the rate now. One line at the largest of
    /// `COMPACT_STEPS` that holds it; else stacked, the arrow and a
    /// `NUM_SECOND_SMALL` number over the unit; else the arrow alone.
    fn rate_plan(&mut self, w: f32, txt: &str, unit: &str) -> RatePlan {
        let room = w - 2.0 * PAD;
        let units = RATE_UNITS.iter().copied().chain([unit]);
        let widest = |pen: &mut Self, num: &TextStyle| {
            let mut best = pen.num_unit_w(num, txt, unit, &LABEL);
            for u in units.clone() {
                best = best.max(pen.num_unit_w(num, "888", u, &LABEL));
            }
            best
        };
        for (num, icon) in COMPACT_STEPS {
            let width = widest(self, &num);
            if rate_arrow_w(icon) + width <= room {
                return RatePlan::Line { num, icon, width };
            }
        }
        let num = NUM_SECOND_SMALL;
        let mut unit_w = 0.0f32;
        for u in units.clone() {
            unit_w = unit_w.max(self.measure(Face::Num, &LABEL, u));
        }
        let nw = self
            .measure(Face::Num, &num, "888")
            .max(self.measure(Face::Num, &num, txt));
        let block = rate_arrow_w(ICON_SMALL) + nw.max(unit_w);
        if block <= room {
            RatePlan::Stacked { block, num }
        } else {
            RatePlan::Arrow
        }
    }

    /// A reading's icon; a lost one carries a broken-link badge at its
    /// lower right, cut out of the icon by a ring of the card.
    fn reading_icon(&mut self, lost: bool, ch: char, size: f32, cx: f32, cy: f32, c: Rgb) {
        // Big enough to read as a broken link at 60 cm: 14 px on a medium
        // icon, 11 on the second reading's. The ring takes the surface
        // under the badge, read before the icon covers it: the card's
        // face, or a hold fill's colour where one has reached it.
        let bs = (size * 0.55).max(ICON_BADGE + 1.0);
        let (bx, by) = (cx + size * 0.36, cy + size * 0.3);
        let under = self.under(bx, by);
        self.icon(false, ch, size, cx, cy, c);
        if lost {
            self.circle(bx, by, bs * 0.62 + 1.0, under);
            self.icon(true, icons::LINK_BREAK, bs, bx, by, TEXT2);
        }
    }

    /// The surface at a point, for a ring cut out of it (a broken-link
    /// badge's): the card's face, or a hold fill where one has reached it.
    fn under(&self, x: f32, y: f32) -> Rgb {
        let (px, py) = (x as u32, y as u32);
        if x >= 0.0 && px < self.c.width() && py < self.c.height() {
            self.c.pixel(px, py)
        } else {
            self.face
        }
    }

    fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) {
        draw::rrect(self.c, x, y, w, h, r, c);
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        draw::circle(self.c, cx, cy, r, c);
    }

    fn card_path(x: f32, w: f32) -> Option<Path> {
        rrect_path(x, CARD_Y, w, CARD_H, CARD_R)
    }

    /// Why the card shows no number now, longest first (`status_words`).
    fn why(&self, avail: &Avail) -> Vec<String> {
        status_words(avail)
    }

    /// A card's surface, in its pressed or holding state if touched. A
    /// card that opens the settings window (lost, or no reading yet) is
    /// drawn its whole width (`card_w`: its content is narrower, for the
    /// mark), flat at rest as any card (the mark says it is a key, and
    /// its grey words keep 5.1:1 on CARD), and pressed as every key is.
    fn card(&mut self, x: f32, w: f32, surface: Rgb, press: Press) {
        let w = if self.opens { self.card_w } else { w };
        self.lit = press.on && press.part.is_none();
        if self.opens && self.lit {
            self.raised_card(x, w, press);
            self.face = self.a.soft;
            return;
        }
        self.face = surface;
        let surface = if self.raised && surface == CARD {
            RAISED
        } else {
            surface
        };
        if self.lit {
            self.rrect(x, CARD_Y, w, CARD_H, CARD_R, pressed_card(surface));
            self.hold_fill(x, w, surface, press);
            draw::rrect_line(
                self.c,
                x,
                CARD_Y,
                w,
                CARD_H,
                CARD_R,
                self.a.base,
                PRESS_RIM,
                None,
            );
        } else {
            self.rrect(x, CARD_Y, w, CARD_H, CARD_R, surface);
        }
        if self.raised {
            // On top of the page: a rim, in the accent only on a control.
            let rim = if self.control {
                self.a.base.mix(surface, 0.35)
            } else {
                KEY_TOP
            };
            draw::rrect_line(self.c, x, CARD_Y, w, CARD_H, CARD_R, rim, PRESS_RIM, None);
        }
        self.marks(x, self.face, press);
    }

    /// The quiet marks on a card that takes a tap or a hold it does not
    /// look like it takes (`has_tap_mark`, `has_hold_mark`): its top right
    /// corner lit for a tap, and for a hold a bar on its left edge, where
    /// the hold's fill starts. On the card's face, over the fill and under
    /// everything the card shows, so they never cover a word or a number.
    /// In the accent, as everything a finger can act on; on a critical card
    /// (`surface` CRIT) white, as everything there; pressed, cream, as a
    /// key's glyph.
    fn marks(&mut self, x: f32, surface: Rgb, press: Press) {
        let c = match surface {
            CRIT => CRIT_INK,
            _ if press.on && press.part.is_none() => TEXT,
            WARN_SURFACE => self.a.text,
            _ => self.a.fill,
        };
        if self.tap_mark {
            draw::corner(self.c, x + self.card_w, CARD_Y, TAP_MARK, CARD_R, c);
        }
        if self.hold_mark {
            let y = CARD_Y + (CARD_H - HOLD_MARK_H) / 2.0;
            let r = HOLD_MARK_W / 2.0;
            self.rrect(x, y, HOLD_MARK_W, HOLD_MARK_H, r, c);
        }
    }

    /// A whole card that is a key: a raised face, lit under a finger, the
    /// hold's fill over it, and its marks.
    fn raised_card(&mut self, x: f32, w: f32, press: Press) {
        self.lit = press.on;
        self.key_face(x, CARD_Y, w, CARD_H, CARD_R, press.on, false);
        self.hold_fill(x, w, KEY, press);
        self.marks(x, KEY, press);
    }

    /// The long press on its way: the face of a card of `surface` fills
    /// from the left.
    fn hold_fill(&mut self, x: f32, w: f32, surface: Rgb, press: Press) {
        let Some(p) = press.hold else { return };
        let c = hold_fill(surface, self.a.base);
        let fw = (w * p).max(CARD_R * 2.0);
        if let (Some(fill), Some(clip)) = (
            rrect_path(x, CARD_Y + KEY_LIFT, fw, CARD_H - KEY_LIFT, CARD_R),
            Self::card_path(x, w),
        ) {
            draw::fill_clipped(self.c, &fill, c, &clip);
        }
    }

    /// The "not set up" outline: dashed, in the accent, no fill.
    fn setup_card(&mut self, x: f32, w: f32) {
        draw::rrect_line(
            self.c,
            x,
            CARD_Y,
            w,
            CARD_H,
            CARD_R,
            self.a.base,
            DASH_W,
            Some(DASH),
        );
    }

    /// A raised key face; pressed, it sinks and lights.
    #[allow(clippy::too_many_arguments)]
    fn key_face(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, pressed: bool, primary: bool) {
        if pressed {
            let face = if primary {
                self.a.base.mix(self.a.ink, 0.25)
            } else {
                self.a.soft
            };
            self.rrect(x, y, w, h, r, face);
            draw::rrect_line(self.c, x, y, w, h, r, self.a.base, PRESS_RIM, None);
            return;
        }
        let (face, top) = if primary {
            (self.a.base, self.a.base.mix(TEXT, 0.45))
        } else {
            (KEY, KEY_TOP)
        };
        self.rrect(x, y, w, h, r, top);
        self.rrect(x, y + KEY_LIFT, w, h - KEY_LIFT, r, face);
    }

    /// The fixed-scale bar with its warning and critical zones notched.
    /// Calm at rest (`limits_lit`): while the reading is well under its
    /// first limit, the zones and notches are drawn in neutral tones, and
    /// take their amber and red only as it nears or passes it.
    fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, bar: &Bar, k: &Ink) {
        let r = h / 2.0;
        let Some(track) = rrect_path(x, y, w, h, r) else {
            return;
        };
        draw::fill(self.c, &track, k.track, 255);
        let crit_card = k.surface == CRIT;
        let lit = limits_lit(bar) || k.surface != CARD;
        let (warn_zone, crit_zone) = if lit {
            (WARN_ZONE, CRIT_ZONE)
        } else {
            (ZONE_REST, ZONE_REST)
        };
        if !crit_card {
            if let Some(wv) = bar.warn {
                let x0 = x + w * wv;
                let x1 = bar.crit.map_or(x + w, |c| x + w * c);
                if let Some(p) = rrect_path(x0, y, x1 - x0, h, 0.0) {
                    draw::fill_clipped(self.c, &p, warn_zone, &track);
                }
            }
            if let Some(cv) = bar.crit {
                let x0 = x + w * cv;
                if let Some(p) = rrect_path(x0, y, x + w - x0, h, 0.0) {
                    draw::fill_clipped(self.c, &p, crit_zone, &track);
                }
            }
        }
        if let Some(v) = bar.value {
            // Never a dot: at least `BAR_MIN_FILL`, or the whole bar if
            // that is shorter. But a reading under its first limit stops a
            // notch's width short of that limit's notch, so on a short bar
            // a calm reading never looks as if it has reached it (a 40 px
            // card's 19 px bar: 44 °C would have run into the 75 °C notch),
            // and is never shorter than the bar is tall, as before.
            let next = [bar.warn, bar.crit]
                .into_iter()
                .flatten()
                .filter(|l| v < *l)
                .fold(f32::INFINITY, f32::min);
            let clear = w * next - NOTCH_W / 2.0 - NOTCH_W;
            let fw = (w * v).max(BAR_MIN_FILL.min(w).min(clear).max(h));
            if let Some(p) = rrect_path(x, y, fw, h, r) {
                draw::fill_clipped(self.c, &p, k.fill, &track);
            }
        }
        for (lim, c) in [(bar.warn, WARN), (bar.crit, CRIT)] {
            let Some(lv) = lim else { continue };
            let nx = (x + w * lv - NOTCH_W / 2.0).round();
            let under_fill = bar.value.is_some_and(|v| v > lv);
            let col = if crit_card && under_fill {
                // White on the white fill would vanish just when it counts.
                CRIT_DEEP
            } else if crit_card {
                CRIT_INK
            } else if !lit {
                NOTCH_REST
            } else if k.surface == WARN_SURFACE && c == WARN {
                TEXT
            } else {
                c.mix(TEXT, 0.15)
            };
            self.rrect(
                nx,
                y - NOTCH_OUT,
                NOTCH_W,
                h + 2.0 * NOTCH_OUT,
                NOTCH_W / 2.0,
                col,
            );
        }
    }

    // ------------------------------------------------------------ widgets

    fn zone(&mut self, zx: f32, zw: u32, view: &WidgetView, press: Press) {
        let x = zx + CARD_INSET;
        let w = zw as f32 - 2.0 * CARD_INSET;
        self.card_w = w;
        // A card with nothing to show that opens the settings window gives
        // the right of its padding to the mark that says so (`open_mark`):
        // its content is laid out `OPEN_MARK_ROOM` narrower, so nothing
        // runs into it. Not set up has no mark: its dashed outline, glyph
        // and words are in the accent already.
        let marked = has_open_mark(self.opens, view);
        let w = if marked { w - OPEN_MARK_ROOM } else { w };
        let cls = class(zw);
        self.cls = cls;
        self.control = matches!(
            view,
            WidgetView::Slider { .. }
                | WidgetView::Key { .. }
                | WidgetView::Media(Some(_))
                | WidgetView::OpenMusic
                | WidgetView::News {
                    avail: Avail::Live,
                    ..
                }
        );
        // "Tap to set up", pressed: the key's pressed face under the
        // dashed outline the prompt draws (`setup_prompt` has no fill).
        if view.unavailable() == Some(&Avail::NotSetUp) {
            if press.on {
                self.raised_card(x, self.card_w, press);
            } else {
                self.marks(x, CARD, press);
            }
        }
        match self.hold_words(x, w, press) {
            Some(lines) => {
                self.held_face(x, w, view, press);
                // White on a critical card, as everything there: cream is
                // under 4.5:1 on its fill.
                let c = match view.severity() {
                    Severity::Crit => CRIT_INK,
                    _ => TEXT,
                };
                for (words, style, x, base) in lines {
                    self.text(Face::Word, &style, &words, x, base, c);
                }
            }
            None => self.content(x, w, zx, zw, cls, view, press),
        }
        if marked {
            self.open_mark(x, self.card_w, press.on && press.part.is_none());
        }
    }

    /// What the hold filling this card will do, laid out: each line with
    /// its style, start and baseline. `None` before `HOLD_WORDS_AT` (a tap
    /// shows none), where the card has nothing of its own to say
    /// (`hold_says`), and on a key too narrow for a word, which keeps its
    /// glyph and its fill.
    ///
    /// In place of what the card shows, not among it: there is no other
    /// room at 18 px, and the card is back on the lift. On the side of the
    /// card away from the finger, clear of it where there is room for the
    /// words, and against that edge where there is not. On one line as
    /// large as the card's class has, else on two at `LABEL`; cut only when
    /// even that does not hold them.
    fn hold_words(
        &mut self,
        x: f32,
        w: f32,
        press: Press,
    ) -> Option<Vec<(String, TextStyle, f32, f32)>> {
        press.hold.filter(|p| *p >= HOLD_WORDS_AT)?;
        let says = self.hold_says?;
        let (left, right) = (x + PAD, x + w - PAD);
        let finger = x - CARD_INSET + press.at;
        let to_left = finger > (left + right) / 2.0;
        let clear = if to_left {
            finger - FINGER_HALF - left
        } else {
            right - finger - FINGER_HALF
        };
        let styles = match self.cls {
            Class::Hero => &[
                (TITLE_BIG, LAYOUT_NAME_BASE),
                (TITLE, PICKER_BASE),
                (LABEL, NEWS_BASE_ONE),
            ][..],
            Class::Medium => &[(TITLE, PICKER_BASE), (LABEL, NEWS_BASE_ONE)],
            Class::Compact => &[(LABEL, NEWS_BASE_ONE)],
        };
        let two =
            |(l1, l2): (String, String)| vec![(l1, LABEL, NEWS_BASE1), (l2, LABEL, NEWS_BASE2)];
        let mut lines = None;
        for room in [clear, right - left] {
            for (style, base) in styles {
                if lines.is_none() && self.measure(Face::Word, style, says) <= room {
                    lines = Some(vec![(says.to_string(), *style, *base)]);
                }
            }
            if lines.is_none() {
                let (l1, l2) = self.two_lines(says, room);
                lines = (!l1.ends_with('…') && !l2.ends_with('…')).then(|| two((l1, l2)));
            }
        }
        let lines = lines.or_else(|| {
            let (l1, l2) = self.two_lines(says, right - left);
            // Whole, or cut to four letters at least, as a news source is.
            let reads = |l: &str| !l.ends_with('…') || l.chars().count() > 4;
            match l2.is_empty() {
                true => reads(&l1).then(|| vec![(l1, LABEL, NEWS_BASE_ONE)]),
                false => reads(&l2).then(|| two((l1, l2))),
            }
        })?;
        let placed = lines.into_iter().map(|(t, style, base)| {
            let x = if to_left {
                left
            } else {
                right - self.measure(Face::Word, &style, &t)
            };
            (t, style, x.round(), base)
        });
        Some(placed.collect())
    }

    /// The face of a card saying what its hold will do: as `content` draws
    /// it, with nothing on it. Lit whole, though a medium music card is a
    /// play key all over (`press.part`): the hold is the card's.
    fn held_face(&mut self, x: f32, w: f32, view: &WidgetView, press: Press) {
        let press = Press {
            part: None,
            ..press
        };
        match view {
            // Drawn already, but for its outline.
            v if v.unavailable() == Some(&Avail::NotSetUp) => self.setup_card(x, self.card_w),
            WidgetView::Key { .. }
            | WidgetView::OpenMusic
            | WidgetView::News {
                avail: Avail::Live, ..
            } => self.raised_card(x, w, press),
            v => self.card(x, w, ink(v.severity()).surface, press),
        }
    }

    /// The mark on a card a tap opens the settings window from: an accent
    /// chevron at its right edge, on its middle row, the same at every
    /// size (`OPEN_MARK_H`, `open_mark_centre`). `pressed`, it is cream,
    /// as a key's glyph is on its pressed face.
    fn open_mark(&mut self, x: f32, w: f32, pressed: bool) {
        let (cx, cy) = open_mark_centre(x, w);
        let c = if pressed { TEXT } else { self.a.text };
        draw::chevron(self.c, cx, cy, OPEN_MARK_H, OPEN_MARK_STROKE, false, c);
    }

    /// What a zone shows, in its content's room (`x`, `w`).
    #[allow(clippy::too_many_arguments)]
    fn content(
        &mut self,
        x: f32,
        w: f32,
        zx: f32,
        zw: u32,
        cls: Class,
        view: &WidgetView,
        press: Press,
    ) {
        match view {
            WidgetView::Clock {
                time,
                meridiem,
                weekday,
                weekday_short,
                date,
                date_short,
            } => {
                self.card(x, w, CARD, press);
                let (day, d) = match cls {
                    Class::Hero => (weekday.as_str(), date.as_str()),
                    _ => (weekday_short.as_str(), date_short.as_str()),
                };
                self.clock(x, w, cls, time, meridiem.as_deref(), day, d);
            }
            WidgetView::Value {
                icon,
                reading,
                limit,
                second,
                second_icon,
            } => self.value(
                x,
                w,
                cls,
                *icon,
                reading,
                limit.as_deref(),
                second.as_ref().map(|s| (*second_icon, s)),
                press,
            ),
            WidgetView::Weather {
                icon,
                temp,
                condition,
                high_low,
                avail,
            } => self.weather(
                x,
                w,
                cls,
                *icon,
                temp,
                condition,
                high_low.as_deref(),
                avail,
                press,
            ),
            WidgetView::Rate { down, up } => self.network(x, w, cls, down, up, press),
            WidgetView::Media(track) => self.media(zx, x, w, zw, track.as_ref(), press),
            WidgetView::OpenMusic => self.media_open(x, w, cls, press),
            WidgetView::Slider {
                icon,
                value,
                unit,
                fraction,
                active,
                muted,
                from,
                ..
            } => {
                let s = SliderLook {
                    icon: *icon,
                    value,
                    unit,
                    fraction: *fraction,
                    held: *active,
                    muted: *muted,
                };
                match from {
                    Some(from) => self.volume_change(x, w, &s, *from),
                    None => self.slider(x, w, cls, &s),
                }
            }
            WidgetView::News {
                icon,
                headline,
                source,
                age,
                avail,
            } => self.news(x, w, cls, *icon, headline, source, age, avail, press),
            WidgetView::Forecast(f) => self.forecast(x, w, cls, f, press),
            WidgetView::Key {
                icon,
                label,
                sub,
                set_up,
            } => {
                if *set_up {
                    self.key(
                        x,
                        w,
                        zw,
                        *icon,
                        label.as_deref().unwrap_or(""),
                        sub.as_deref().unwrap_or(""),
                        press,
                    );
                } else {
                    self.setup_prompt(
                        x,
                        w,
                        cls,
                        icons::PLUS,
                        tr!("Add a key"),
                        tr!("Tap to set up"),
                        // Translators: a key on the strip, a button that
                        // runs an action; "Key" over "Set up" on a narrow
                        // card.
                        tr!("Key"),
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn clock(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        time: &str,
        meridiem: Option<&str>,
        day: &str,
        date: &str,
    ) {
        let num = match cls {
            Class::Compact => NUM_COMPACT,
            Class::Medium => NUM_MEDIUM,
            Class::Hero => NUM_HERO,
        };
        let unit_st = if cls == Class::Hero { UNIT_HERO } else { UNIT };
        let m = meridiem.unwrap_or("");
        let tw = self.num_unit_w(&num, time, m, &unit_st);
        if cls == Class::Compact {
            let (t, m) = if tw <= w - 2.0 * PAD {
                (tw, m)
            } else {
                (self.measure(Face::Num, &num, time), "")
            };
            let x0 = x + (w - t) / 2.0;
            self.num_unit(&num, time, m, &unit_st, x0, BASE_COMPACT + 1.0, TEXT, TEXT2);
            return;
        }
        let gap = if cls == Class::Hero { 14.0 } else { 8.0 };
        let base = if cls == Class::Hero {
            BASE_HERO
        } else {
            BASE_MEDIUM
        };
        let dw = self
            .measure(Face::Word, &TITLE, day)
            .max(self.measure(Face::Word, &BODY, date));
        // The two may stand closer to the card's ends than the padding
        // (`CLOCK_EDGE_MIN`): a date a little tight beats no date.
        let show_date = tw + gap + dw <= w - 2.0 * CLOCK_EDGE_MIN;
        let total = if show_date { tw + gap + dw } else { tw };
        // Centred. Where the two fill the card, what is left is shared by
        // both ends: kept whole at the left, it stood the date 2 px from
        // the right edge.
        let x0 = x + ((w - total) / 2.0).floor().max(0.0);
        self.num_unit(&num, time, m, &unit_st, x0, base, TEXT, TEXT2);
        if show_date {
            let dx = x0 + tw + gap;
            self.text(Face::Word, &TITLE, day, dx, BASE_LINE1, TEXT);
            self.text(Face::Word, &BODY, date, dx, BASE_LINE2 - 1.0, TEXT2);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn value(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        icon: char,
        r: &Reading,
        limit: Option<&str>,
        second: Option<(char, &Reading)>,
        press: Press,
    ) {
        let (second_icon, second) = (second.map(|s| s.0), second.map(|s| s.1));
        // A lost card says so all over: a second reading on it is drawn lost
        // too, never a bright number beside a grey one.
        let relost = match (second, &r.avail) {
            (Some(s), Avail::Lost(_)) if s.avail == Avail::Live => Some(Reading {
                avail: r.avail.clone(),
                bar: s.bar.map(|b| Bar { value: None, ..b }),
                ..s.clone()
            }),
            _ => None,
        };
        let second = relost.as_ref().or(second);
        if r.avail == Avail::NotSetUp {
            self.setup_prompt(
                x,
                w,
                cls,
                icons::PLUS,
                tr!("Pick a sensor"),
                tr!("Tap to set up"),
                tr!("Sensor"),
            );
            return;
        }
        // The card takes the worse of the two severities: area, not a dot.
        let sev = second.map_or(r.severity, |s| s.severity.max(r.severity));
        self.card(x, w, ink(sev).surface, press);
        let first = Cell::of(r, icon, reading_ink(sev, r.severity));
        let second = second.map(|s| {
            let icon = second_icon.unwrap_or(icons::GAUGE);
            Cell::of(s, icon, reading_ink(sev, s.severity))
        });
        self.readings(x, w, &first, second.as_ref(), limit, &r.avail);
    }

    fn network(&mut self, x: f32, w: f32, cls: Class, down: &Reading, up: &Reading, press: Press) {
        if down.avail == Avail::NotSetUp {
            self.setup_prompt(
                x,
                w,
                cls,
                icons::PLUS,
                tr!("Pick a network"),
                tr!("Tap to set up"),
                tr!("Network"),
            );
            return;
        }
        let k = ink(Severity::Ok);
        self.card(x, w, k.surface, press);
        // No number now: no reading yet shows dashes; lost keeps the last
        // rates in TEXT3, as every lost card keeps its value (critique
        // round seven: a lost rate showed dashes, read as "no reading").
        let quiet = down.avail != Avail::Live;
        let lost = matches!(down.avail, Avail::Lost(_));
        let txt = |r: &Reading| {
            if quiet && !lost {
                DASHES.to_string()
            } else {
                r.value.clone()
            }
        };
        let unit_of = |r: &Reading| {
            if quiet && !lost {
                String::new()
            } else {
                r.unit.clone()
            }
        };
        let bar = |r: &Reading| {
            r.bar.map(|b| Bar {
                value: if quiet { None } else { b.value },
                ..b
            })
        };
        let num_c = if quiet { TEXT3 } else { TEXT };
        let unit_c = if quiet { TEXT3 } else { TEXT2 };
        let why_forms = |pen: &Self| -> Vec<(String, String, TextStyle)> {
            pen.why(&down.avail)
                .into_iter()
                .map(|t| (t.clone(), t, LABEL))
                .collect()
        };
        let down_txt = txt(down);
        let unit = unit_of(down);
        match cls {
            Class::Compact => {
                let arrow = |pen: &mut Self, size: f32, ax: f32, cy: f32| {
                    pen.icon(
                        true,
                        icons::ARROW_DOWN,
                        size,
                        ax + size / 2.0 - 3.0,
                        cy,
                        TEXT2,
                    );
                };
                if lost {
                    // Lost: the last rate with its unit, a row up, and why
                    // where the bar was, as a compact value card says it.
                    // A kept rate does not change, so it is laid out for
                    // itself: at 20 with its arrow, at 18, then without
                    // the arrow; a number is never shown without its
                    // unit, so where none fits, the arrow alone.
                    let room = w - 2.0 * PAD;
                    let forms = [
                        (NUM_SECOND_SMALL, true),
                        (NUM_SECOND_NAMED, true),
                        (NUM_SECOND_NAMED, false),
                    ];
                    let form = forms.into_iter().find(|(num, with_arrow)| {
                        let aw = if *with_arrow {
                            rate_arrow_w(ICON_SMALL)
                        } else {
                            0.0
                        };
                        aw + self.num_unit_w(num, &down_txt, &unit, &LABEL) <= room
                    });
                    let base = BASE_KEPT;
                    let ax = x + PAD;
                    match form {
                        Some((num, true)) => {
                            arrow(self, ICON_SMALL, ax, fig_mid(&num, base));
                            let nx = ax + rate_arrow_w(ICON_SMALL);
                            let (t, u) = (down_txt.as_str(), unit.as_str());
                            self.num_unit(&num, t, u, &LABEL, nx, base, num_c, unit_c);
                        }
                        Some((num, false)) => {
                            let (t, u) = (down_txt.as_str(), unit.as_str());
                            self.num_unit(&num, t, u, &LABEL, ax, base, num_c, unit_c);
                        }
                        None => {
                            let num = NUM_SECOND_SMALL;
                            arrow(self, ICON_SMALL, ax, fig_mid(&num, base));
                        }
                    }
                    let forms = why_forms(self);
                    if let Some((t, _, _)) = self.first_fit(Face::Word, &forms, room) {
                        self.text(Face::Word, &LABEL, &t, x + PAD, BASE_STATUS, TEXT2);
                    }
                    return;
                }
                if quiet {
                    // No reading yet: the arrow and the dashes on one
                    // line over the empty bar; at compact the dashes say
                    // it, as a value card's do.
                    let num = NUM_SECOND_SMALL;
                    let ax = x + PAD;
                    arrow(self, ICON_SMALL, ax, fig_mid(&num, BASE_COMPACT));
                    let nx = ax + rate_arrow_w(ICON_SMALL);
                    self.text(Face::Num, &num, &down_txt, nx, BASE_COMPACT, num_c);
                    if let Some(b) = bar(down) {
                        self.bar(x + PAD, BAR_Y_COMPACT, w - 2.0 * PAD, BAR_H_BANDED, &b, &k);
                    }
                    return;
                }
                match self.rate_plan(w, &down_txt, &unit) {
                    // ↓ 12 kB/s on one line, sized for "888 MB/s".
                    RatePlan::Line { num, icon, width } => {
                        let ax = x + PAD;
                        arrow(self, icon, ax, fig_mid(&num, BASE_COMPACT));
                        let nx = ax + rate_arrow_w(icon);
                        let room = x + w - PAD - nx;
                        let nx = nx + ((room - width) / 2.0).max(0.0).floor();
                        let (t, u) = (down_txt.as_str(), unit.as_str());
                        self.num_unit(&num, t, u, &LABEL, nx, BASE_COMPACT, num_c, TEXT2);
                    }
                    // Too narrow for the number and its unit on one line:
                    // the arrow and the number, then the unit under the
                    // number, so it reads in order, "8" then "kB/s" (it
                    // was the unit over the number, read as a heading over
                    // a count: critique round seven). The unit is never
                    // shortened: "12 kB" would read as an amount.
                    RatePlan::Stacked { block, num } => {
                        let ax = (x + (w - block) / 2.0).floor();
                        arrow(self, ICON_SMALL, ax, fig_mid(&num, RATE_STACK_BASE));
                        let nx = ax + rate_arrow_w(ICON_SMALL);
                        self.text(Face::Num, &num, &down_txt, nx, RATE_STACK_BASE, num_c);
                        self.text(Face::Num, &LABEL, &unit, nx, BASE_COMPACT, TEXT2);
                    }
                    RatePlan::Arrow => {
                        arrow(self, ICON_SMALL, x + w / 2.0 - 5.0, CARD_Y + 15.0);
                    }
                }
                if let Some(b) = bar(down) {
                    self.bar(x + PAD, BAR_Y_COMPACT, w - 2.0 * PAD, BAR_H_BANDED, &b, &k);
                }
            }
            Class::Medium | Class::Hero => {
                // Down is the primary reading; up sits beside it, each
                // with its unit and over its own bar, where both fit at
                // their widest ("888 MB/s"), else in two rows. Laid out
                // for the widest, so nothing moves or flips between the
                // two as the rates change. Up had no unit at medium when
                // it shared down's ("↑3": critique round seven).
                let hero = cls == Class::Hero;
                let (num, isz) = if hero {
                    (NUM_BANDED, ICON_MEDIUM)
                } else {
                    (NUM_COMPACT, ICON_COMPACT)
                };
                let right = x + w - PAD;
                let nx = x + PAD + isz + 1.0;
                let widest = |pen: &mut Self, s: &TextStyle| {
                    RATE_UNITS
                        .iter()
                        .map(|u| pen.num_unit_w(s, "888", u, &UNIT))
                        .fold(0.0, f32::max)
                };
                let dw = widest(self, &num);
                let up_st = [NUM_SECOND, NUM_SECOND_TIGHT, NUM_SECOND_SMALL]
                    .into_iter()
                    .map(|s| (s, widest(self, &s)))
                    .find(|(_, uw)| right - uw - ICON_SMALL - 4.0 - 8.0 >= nx + dw);
                let Some((up_st, uw)) = up_st else {
                    self.rate_rows(
                        x,
                        right,
                        &[(down, icons::ARROW_DOWN), (up, icons::ARROW_UP)],
                        quiet.then_some(&down.avail),
                    );
                    return;
                };
                let ux = right - uw;
                let up_txt = txt(up);
                let up_unit = unit_of(up);
                if quiet {
                    // No number now: both a row up, kept (lost) or dashes,
                    // and under the down rate, where its bar was, why.
                    // Nothing after the word on its line.
                    let (dn, un) = (NUM_COMPACT_TIGHT, NUM_SECOND_TIGHT);
                    let base = BASE_KEPT;
                    let ix = x + PAD + ICON_COMPACT / 2.0 - 2.0;
                    let cy = fig_mid(&dn, base);
                    self.icon(true, icons::ARROW_DOWN, ICON_COMPACT, ix, cy, TEXT3);
                    let nx = x + PAD + ICON_COMPACT + 1.0;
                    self.num_unit(&dn, &down_txt, &unit, &UNIT, nx, base, num_c, unit_c);
                    let ucy = fig_mid(&un, base);
                    let uix = ux - 3.0 - ICON_SMALL / 2.0;
                    self.icon(true, icons::ARROW_UP, ICON_SMALL, uix, ucy, TEXT3);
                    self.num_unit(&un, &up_txt, &up_unit, &UNIT, ux, base, num_c, unit_c);
                    let forms = why_forms(self);
                    let room = ux - ICON_SMALL - 8.0 - (x + PAD);
                    if let Some((t, _, _)) = self.first_fit(Face::Word, &forms, room) {
                        self.text(Face::Word, &LABEL, &t, x + PAD, BASE_STATUS, TEXT2);
                    }
                    return;
                }
                let base = BASE_COMPACT;
                let ix = x + PAD + isz / 2.0 - 2.0;
                self.icon(true, icons::ARROW_DOWN, isz, ix, fig_mid(&num, base), TEXT2);
                self.num_unit(&num, &down_txt, &unit, &UNIT, nx, base, num_c, TEXT2);
                self.num_unit(&up_st, &up_txt, &up_unit, &UNIT, ux, base, num_c, TEXT2);
                let uix = ux - 3.0 - ICON_SMALL / 2.0;
                let ucy = fig_mid(&up_st, base);
                self.icon(true, icons::ARROW_UP, ICON_SMALL, uix, ucy, TEXT2);
                let split = ux - ICON_SMALL - 6.0;
                if let Some(b) = bar(down) {
                    let bw = split - 10.0 - (x + PAD);
                    self.bar(x + PAD, BAR_Y_COMPACT, bw, BAR_H_BANDED, &b, &k);
                }
                if let Some(b) = bar(up) {
                    self.bar(split, BAR_Y_COMPACT, right - split, BAR_H_BANDED, &b, &k);
                }
            }
        }
    }

    /// Rates as rows: an arrow, the number with its unit, and its bar to
    /// the right, one row per reading: a medium card too narrow for both
    /// rates side by side at their widest. Laid out for the widest
    /// ("888 MB/s"), so the bars start at one place whatever the rates.
    /// With no number now (`quiet`), the rates are kept (lost) or dashes,
    /// in TEXT3, and why stands in the bars' place, after both.
    fn rate_rows(&mut self, x: f32, right: f32, rows: &[(&Reading, char)], quiet: Option<&Avail>) {
        let k = ink(Severity::Ok);
        let bases = [22.0, 41.0];
        let lost = matches!(quiet, Some(Avail::Lost(_)));
        let shown = |r: &Reading| match quiet {
            Some(_) if !lost => (DASHES.to_string(), String::new()),
            _ => (r.value.clone(), r.unit.clone()),
        };
        let mut widest = 0.0f32;
        for (r, _) in rows {
            let (t, u) = shown(r);
            widest = widest.max(self.num_unit_w(&TITLE, &t, &u, &UNIT));
            if quiet.is_none() {
                for u in RATE_UNITS {
                    widest = widest.max(self.num_unit_w(&TITLE, "888", u, &UNIT));
                }
            }
        }
        let (c, uc) = if quiet.is_some() {
            (TEXT3, TEXT3)
        } else {
            (TEXT, TEXT2)
        };
        let tx = x + PAD + ICON_SMALL + 3.0;
        let bx = tx + widest + 10.0;
        for ((r, glyph), base) in rows.iter().zip(bases) {
            let mid = fig_mid(&TITLE, base);
            let gc = if quiet.is_some() { TEXT3 } else { TEXT2 };
            self.icon(
                true,
                *glyph,
                ICON_SMALL,
                x + PAD + ICON_SMALL / 2.0 - 1.0,
                mid,
                gc,
            );
            let (t, u) = shown(r);
            self.num_unit(&TITLE, &t, &u, &UNIT, tx, base, c, uc);
            if let (Some(b), None) = (r.bar, quiet)
                && right - bx > 20.0
            {
                let h = BAR_H_BANDED - 1.0;
                self.bar(bx, (mid - h / 2.0).round(), right - bx, h, &b, &k);
            }
        }
        if let Some(avail) = quiet {
            let forms: Vec<_> = self
                .why(avail)
                .into_iter()
                .map(|t| (t.clone(), t, LABEL))
                .collect();
            if let Some((t, _, _)) = self.first_fit(Face::Word, &forms, right - bx) {
                let base = (bases[0] + bases[1]) / 2.0 - TITLE.size * 0.35 + LABEL.size * 0.35;
                self.text(Face::Word, &LABEL, &t, bx, base.round(), TEXT2);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn weather(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        icon: char,
        temp: &str,
        cond: &str,
        high_low: Option<&str>,
        avail: &Avail,
        press: Press,
    ) {
        if *avail == Avail::NotSetUp {
            self.setup_prompt(
                x,
                w,
                cls,
                icons::MAP_PIN_PLUS,
                tr!("Weather"),
                tr!("Add your town"),
                tr!("Weather"),
            );
            return;
        }
        self.card(x, w, CARD, press);
        let (t, tc, ic, glyph, words): (&str, Rgb, Rgb, char, String) = match avail {
            Avail::NoData => (
                DASHES,
                TEXT3,
                TEXT3,
                icons::CLOUD_SLASH,
                // Translators: the weather card, before the first weather
                // has come; one family with "No reading yet", "No news yet".
                tr!("No weather yet").into(),
            ),
            Avail::Lost(_) => (temp, TEXT3, TEXT3, icons::CLOUD_SLASH, cond.to_string()),
            _ => (temp, TEXT, TEXT2, icon, cond.to_string()),
        };
        let live = *avail == Avail::Live;
        // Old weather says so in the words every card uses ("Lost 09:30",
        // "Lost"), whole or in its short form, in TEXT2.
        let why: Vec<_> = match avail {
            Avail::Lost(_) => self
                .why(avail)
                .into_iter()
                .map(|t| (t.clone(), t, LABEL))
                .collect(),
            _ => Vec::new(),
        };
        // Where something `tw` wide starts in the middle of a compact card,
        // inside its padding.
        let (from, to) = (x + self.half_pads().0, x + w - self.half_pads().1);
        let middle = |tw: f32| {
            let at = (x + (w - tw) / 2.0).floor();
            at.min((to - tw).floor()).max(from.floor())
        };
        match cls {
            Class::Compact if !why.is_empty() => {
                // As a lost compact reading: the icon and the kept
                // temperature a step up and smaller, the word under them
                // where a bar would be.
                let (pl, pr) = self.half_pads();
                let room = w - pl - pr;
                let cx = x + w / 2.0;
                let steps = COMPACT_STEPS
                    .into_iter()
                    .filter(|s| s.0.size <= NUM_COMPACT_TIGHT.size);
                let mut drawn = false;
                for (num, isz) in steps {
                    let isz = isz.min(ICON_SMALL + 2.0);
                    let tw = self.measure(Face::Num, &num, t);
                    if isz + ICON_GAP + tw <= room {
                        let x0 = middle(isz + ICON_GAP + tw);
                        let base = BASE_KEPT;
                        self.icon(false, glyph, isz, x0 + isz / 2.0, fig_mid(&num, base), ic);
                        self.text(Face::Num, &num, t, x0 + isz + ICON_GAP, base, tc);
                        drawn = true;
                        break;
                    }
                }
                if !drawn {
                    self.icon(
                        false,
                        glyph,
                        ICON_SMALL,
                        cx,
                        fig_mid(&NUM_SECOND_SMALL, BASE_KEPT),
                        ic,
                    );
                }
                if let Some((why, _, _)) = self.first_fit(Face::Word, &why, w - 2.0 * PAD) {
                    self.text_c(Face::Word, &LABEL, &why, cx, BASE_STATUS, TEXT2);
                }
            }
            Class::Compact => {
                // Laid out for the widest temperature ("888°", "-88°"),
                // never the one now: the largest step that holds it beside
                // the icon; else the icon above a small number; else the
                // icon alone.
                let (pl, pr) = self.half_pads();
                let room = w - pl - pr;
                let widest = |pen: &mut Self, num: &TextStyle| {
                    ["888°", "-88°", t]
                        .iter()
                        .map(|v| pen.measure(Face::Num, num, v))
                        .fold(0.0, f32::max)
                };
                let line = self.weather_line(w, t);
                let cx = x + w / 2.0;
                match line {
                    Some((num, isz, tw)) => {
                        let x0 = middle(isz + ICON_GAP + tw);
                        // At the reading cards' sizes, on their baseline; at
                        // `NUM_MEDIUM`, on the medium clock's.
                        let base = if num == NUM_MEDIUM {
                            BASE_MEDIUM
                        } else {
                            BASE_COMPACT
                        };
                        self.icon(false, glyph, isz, x0 + isz / 2.0, fig_mid(&num, base), ic);
                        self.text(Face::Num, &num, t, x0 + isz + ICON_GAP, base, tc);
                    }
                    None => {
                        let num = NUM_SECOND_SMALL;
                        let tw = widest(self, &num);
                        if tw <= room {
                            let cy = fig_mid(&LABEL, BASE_NAME_ABOVE);
                            self.icon(false, glyph, ICON_SMALL, cx, cy, ic);
                            let nx = middle(tw);
                            self.text(Face::Num, &num, t, nx, BASE_COMPACT, tc);
                        } else {
                            let cy = CARD_Y + CARD_H / 2.0;
                            self.icon(false, glyph, ICON_SMALL, cx, cy, ic);
                        }
                    }
                }
            }
            Class::Medium => {
                let x0 = x + PAD;
                self.icon(
                    false,
                    glyph,
                    ICON_MEDIUM,
                    x0 + ICON_MEDIUM / 2.0,
                    fig_mid(&NUM_MEDIUM, BASE_MEDIUM),
                    ic,
                );
                let nx = x0 + ICON_MEDIUM + ICON_GAP;
                // No weather yet says so in the words every card uses, in
                // place of the dashes, which would leave them no room: "No
                // weather yet" on one line, or "No weather" over "yet". It
                // said "No forecast yet", the forecast card's words, on a
                // card that shows the weather now (critique round seven).
                if *avail == Avail::NoData {
                    let room = x + w - PAD - nx;
                    let whole = tr!("No weather yet");
                    if self.measure(Face::Word, &BODY, whole) <= room {
                        self.text(Face::Word, &BODY, whole, nx, 32.0, TEXT2);
                    } else {
                        // Translators: "No weather yet" split over two
                        // lines on a narrow weather card: this first line
                        // over "yet".
                        let l1 = trc!("No weather yet, on two lines", "No weather");
                        let l1 = self.fit(Face::Word, &BODY, l1, room);
                        self.text(Face::Word, &BODY, &l1, nx, BASE_LINE1, TEXT2);
                        // Translators: the second line of "No weather yet"
                        // on a narrow weather card, under "No weather".
                        let l2 = trc!("No weather yet, on two lines", "yet");
                        self.text(Face::Word, &BODY, l2, nx, BASE_LINE2 - 1.0, TEXT2);
                    }
                    return;
                }
                let nw = self.text(Face::Num, &NUM_MEDIUM, t, nx, BASE_MEDIUM, tc);
                let dx = nx + nw + 8.0;
                let room = x + w - PAD - dx;
                // Two short lines; words chosen to fit, never cut. Old, the
                // condition it was stays, greyed, over why ("Lost 09:30").
                if !why.is_empty() {
                    let l1 = self.fit(Face::Word, &BODY, &words, room);
                    let l2 = self.first_fit(Face::Word, &why, room);
                    match l2 {
                        Some((l2, _, _)) if !words.is_empty() => {
                            self.text(Face::Word, &BODY, &l1, dx, BASE_LINE1, TEXT3);
                            self.text(Face::Word, &LABEL, &l2, dx, BASE_LINE2 - 1.0, TEXT2);
                        }
                        Some((l2, _, _)) => {
                            self.text(Face::Word, &LABEL, &l2, dx, 32.0, TEXT2);
                        }
                        None => {}
                    }
                    return;
                }
                let l1 = words;
                let l2 = high_low.unwrap_or("").to_string();
                let c1 = if live { TEXT } else { TEXT3 };
                let l1 = self.fit(Face::Word, &BODY, &l1, room);
                let l2 = self.high_low(&l2, room);
                if l2.is_empty() {
                    self.text(Face::Word, &BODY, &l1, dx, 32.0, c1);
                } else {
                    self.text(Face::Word, &BODY, &l1, dx, BASE_LINE1, c1);
                    self.text(Face::Num, &BODY, &l2, dx, BASE_LINE2 - 1.0, TEXT2);
                }
            }
            Class::Hero => {
                let x0 = x + PAD + 4.0;
                self.icon(
                    false,
                    glyph,
                    ICON_HERO,
                    x0 + ICON_HERO / 2.0,
                    fig_mid(&NUM_HERO, BASE_HERO),
                    ic,
                );
                let nx = x0 + ICON_HERO + ICON_GAP + 2.0;
                let nw = self.text(Face::Num, &NUM_HERO, t, nx, BASE_HERO, tc);
                let dx = nx + nw + 14.0;
                let room = x + w - PAD - dx;
                // Old, the condition it was stays, greyed, over why ("Lost
                // 09:30", shortened whole, never cut); a condition may be
                // cut.
                if !why.is_empty() {
                    let l1 = self.fit(Face::Word, &TITLE, &words, room);
                    if let Some((l2, _, _)) = self.first_fit(Face::Word, &why, room) {
                        if l1.is_empty() {
                            self.text(Face::Word, &LABEL, &l2, dx, 32.0, TEXT2);
                        } else {
                            self.text(Face::Word, &TITLE, &l1, dx, BASE_LINE1, TEXT3);
                            self.text(Face::Word, &LABEL, &l2, dx, BASE_LINE2 - 1.0, TEXT2);
                        }
                    }
                    return;
                }
                let line1 = self.fit(Face::Word, &TITLE, &words, room);
                let c1 = match avail {
                    Avail::Live => TEXT,
                    Avail::NoData => TEXT2,
                    _ => TEXT3,
                };
                let l2 = if live {
                    self.high_low(high_low.unwrap_or(""), room)
                } else {
                    String::new()
                };
                if l2.is_empty() {
                    self.text(Face::Word, &TITLE, &line1, dx, 32.0, c1);
                } else {
                    self.text(Face::Word, &TITLE, &line1, dx, BASE_LINE1, c1);
                    self.text(Face::Num, &BODY, &l2, dx, BASE_LINE2 - 1.0, TEXT2);
                }
            }
        }
    }

    /// The day's high and low ("61° / 49°") in `room` at `BODY`: closed
    /// up ("61°/49°") before it would be cut, and left out before that.
    /// Also any other short line of figures, such as a time.
    fn high_low(&mut self, l2: &str, room: f32) -> String {
        let tight = l2.replace(" / ", "/");
        [l2.to_string(), tight]
            .into_iter()
            .find(|t| self.measure(Face::Num, &BODY, t) <= room)
            .unwrap_or_default()
    }

    fn media(&mut self, zx: f32, x: f32, w: f32, zw: u32, track: Option<&Track>, press: Press) {
        let Some(t) = track else {
            self.card(x, w, CARD, press);
            self.media_nothing(x, w, class(zw));
            return;
        };
        let keys = media_keys(zw);
        // A finger on the whole-card key lights the card.
        let card_press = Press {
            on: press.on && (press.part.is_none() || keys.iter().all(|k| !k.key)),
            part: None,
            hold: press.hold,
            at: press.at,
        };
        self.card(x, w, CARD, card_press);
        let pressed = |i: usize| press.on && press.part == Some(i);
        let glyph = if t.playing { icons::PAUSE } else { icons::PLAY };
        let tc = if t.playing { TEXT } else { TEXT2 };
        let line2 = if t.playing {
            t.artist.as_str()
        } else {
            // Translators: music that is paused, under its title.
            tr!("Paused")
        };
        let art_y = CARD_Y + (CARD_H - ART) / 2.0;
        if zw >= MEDIA_SCENE_MIN {
            self.media_scene(zx, x, w, t, &keys, press);
            return;
        }
        match class(zw) {
            Class::Compact => {
                let k = &keys[0];
                let (kx, kw) = (zx + k.span.start, k.span.end - k.span.start);
                self.key_face(kx, KEY_Y, kw, KEY_H, KEY_R, pressed(0), true);
                let dy = if pressed(0) { 1.0 } else { 0.0 };
                let cy = KEY_Y + KEY_H / 2.0 + dy;
                self.icon(false, glyph, ICON_KEY, kx + kw / 2.0, cy, self.a.ink);
                // Beside the key, what is playing: the elapsed time over
                // the progress line. They run from `ICON_GAP` past the key
                // to as far into the right padding as the key stands in the
                // left, so "9:26" fits a 107 px zone (it had 36 px there,
                // under the 40 it needs, and the card showed a bare line).
                let tx = kx + kw + ICON_GAP;
                let right = x + w - (kx - x);
                let mut line_y = 34.0;
                if let Some(pos) = t.position {
                    // Elapsed only, laid out for the track's widest; a step
                    // smaller; then, for a long track, its whole minutes
                    // over "min" ("9m" read as time left, or metres); never
                    // cut.
                    let el = fmt_time(pos);
                    let len = t.length.map(fmt_time);
                    let forms = time_forms(&el, len.as_deref(), false, &[TITLE, BODY]);
                    if let Some((el, st, _)) = self.first_fit(Face::Num, &forms, right - tx) {
                        self.text(Face::Num, &st, &el, tx, BASE_LINE1 + 1.0, tc);
                    } else {
                        let whole = ((pos.max(0.0) / 60.0).floor() as u64).to_string();
                        // Translators: minutes, under how many of a track
                        // have played, on a narrow music card.
                        let unit = trc!("under a number", "min");
                        if self.measure(Face::Num, &BODY, &whole) <= right - tx
                            && self.measure(Face::Word, &LABEL, unit) <= right - tx
                        {
                            self.text(Face::Num, &BODY, &whole, tx, MINUTES_BASE1, tc);
                            self.text(Face::Word, &LABEL, unit, tx, MINUTES_BASE2, TEXT2);
                            line_y = MINUTES_LINE;
                        }
                    }
                }
                if let Some(f) = t.progress() {
                    self.progress(tx, line_y, right - tx, f, t.playing);
                }
            }
            Class::Medium => {
                let ax = x + PAD - 3.0;
                self.artwork(ax, art_y, ART, ART_R, t);
                // The whole card is play/pause; a raised key at its right,
                // as the hero card has, says so. It sinks with the card.
                let kx = x + w - PAD - MEDIA_KEY_W;
                self.key_face(kx, KEY_Y, MEDIA_KEY_W, KEY_H, KEY_R, card_press.on, true);
                let dy = if card_press.on { 1.0 } else { 0.0 };
                let cy = KEY_Y + KEY_H / 2.0 + dy;
                let icx = kx + MEDIA_KEY_W / 2.0;
                self.icon(false, glyph, ICON_KEY - 2.0, icx, cy, self.a.ink);
                let tx = ax + ART + 10.0;
                let right = kx - 5.0;
                // A title too long for its line takes the artist's too, at
                // `LABEL` as a headline is set ("Weird Fishes / Arpeggi"
                // was "Weird…" over "Radiohead"): the title is what says
                // which song. Paused, the play glyph, dimmed artwork and the
                // title in TEXT2 still say so.
                let room = right - tx;
                if self.measure(Face::Word, &TITLE, &t.title) > room {
                    let (l1, l2) = self.two_lines(&t.title, room);
                    if !l2.is_empty() {
                        self.text(Face::Word, &LABEL, &l1, tx, NEWS_BASE1, tc);
                        self.text(Face::Word, &LABEL, &l2, tx, NEWS_BASE2, tc);
                        return;
                    }
                }
                self.title(
                    Face::Word,
                    &TITLE,
                    &t.title,
                    tx,
                    right,
                    BASE_LINE1,
                    tc,
                    CARD,
                    t.marquee,
                );
                self.title(
                    Face::Word,
                    &BODY,
                    line2,
                    tx,
                    right,
                    BASE_LINE2 - 1.0,
                    TEXT2,
                    CARD,
                    None,
                );
            }
            Class::Hero => {
                let ax = x + PAD - 3.0;
                self.artwork(ax, art_y, ART, ART_R, t);
                self.transport(zx, &keys, t.playing, press, ICON_KEY - 2.0);
                let kx0 = zx + keys[0].span.start;
                let tx = ax + ART + 10.0;
                let right = kx0 - 10.0;
                self.title(
                    Face::Word,
                    &TITLE,
                    &t.title,
                    tx,
                    right,
                    BASE_LINE1,
                    tc,
                    CARD,
                    t.marquee,
                );
                // The length goes before the artist would be cut: the
                // elapsed time is what changes. Measured against the artist
                // even while paused, so pausing never moves the times, and
                // for the times' widest, so the seconds ticking never do.
                // The elapsed time goes too before it would be cut, or
                // leave the artist no room.
                let aw = self.measure(Face::Word, &BODY, line2).max(self.measure(
                    Face::Word,
                    &BODY,
                    &t.artist,
                ));
                let len = t.length.filter(|l| *l > 0.0).map(fmt_time);
                let (times, tw) = match t.position {
                    Some(p) => {
                        let el = fmt_time(p);
                        let forms = time_forms(&el, len.as_deref(), true, &[LABEL]);
                        let (whole, short) = forms.split_at(forms.len() - 1);
                        let short_room = right - tx - 10.0 - MEDIA_ARTIST_MIN;
                        self.first_fit(Face::Num, whole, right - tx - aw - 10.0)
                            .or_else(|| self.first_fit(Face::Num, short, short_room))
                            .map_or((String::new(), 0.0), |(v, _, w)| (v, w))
                    }
                    None => (String::new(), 0.0),
                };
                let artist_right = if times.is_empty() {
                    right
                } else {
                    right - tw - 10.0
                };
                self.title(
                    Face::Word,
                    &BODY,
                    line2,
                    tx,
                    artist_right,
                    BASE_LINE2 - 1.0,
                    TEXT2,
                    CARD,
                    None,
                );
                if !times.is_empty() {
                    self.text_r(Face::Num, &LABEL, &times, right, BASE_LINE2 - 1.0, TEXT3);
                }
            }
        }
    }

    /// Transport keys: play/pause filled with the accent, prev and next
    /// raised with accent glyphs.
    fn transport(&mut self, zx: f32, keys: &[MediaKey], playing: bool, press: Press, size: f32) {
        for (i, k) in keys.iter().enumerate() {
            let (kx, kw) = (zx + k.span.start, k.span.end - k.span.start);
            let p = press.on && press.part == Some(i);
            let primary = k.command == MediaCommand::PlayPause;
            self.key_face(kx, KEY_Y, kw, KEY_H, KEY_R, p, primary);
            let glyph = match k.command {
                MediaCommand::Previous => icons::SKIP_BACK,
                MediaCommand::Next => icons::SKIP_FWD,
                _ if playing => icons::PAUSE,
                _ => icons::PLAY,
            };
            let c = if primary {
                self.a.ink
            } else if p {
                TEXT
            } else {
                self.a.text
            };
            let dy = if p { 1.0 } else { 0.0 };
            self.icon(
                false,
                glyph,
                size,
                kx + kw / 2.0,
                KEY_Y + KEY_H / 2.0 + dy,
                c,
            );
        }
    }

    /// The media scene (a media widget as wide as the strip, as the
    /// now-playing takeover is): bigger artwork and keys, the full title
    /// large, the artist and the times in the text ramp.
    fn media_scene(&mut self, zx: f32, x: f32, w: f32, t: &Track, keys: &[MediaKey], press: Press) {
        let s = ART_SCENE;
        let ay = CARD_Y + (CARD_H - s) / 2.0;
        self.artwork(x + 4.0, ay, s, ART_R + 1.0, t);
        self.transport(zx, keys, t.playing, press, ICON_KEY);
        let kx0 = zx + keys[0].span.start;
        let tx = x + 4.0 + s + 12.0;
        let right = kx0 - 14.0;
        let _ = w;
        // The artist stays when paused: the key and the dimmed art say so.
        let artist = t.artist.as_str();
        let aw = if artist.is_empty() {
            0.0
        } else {
            let a = self.fit(Face::Word, &BODY, artist, (right - tx) / 2.0);
            // Information, so the text ramp: the accent is for what a
            // finger can act on.
            self.text(Face::Word, &BODY, &a, tx, 20.0, TEXT2)
        };
        let times = match (t.position, t.length.filter(|l| *l > 0.0)) {
            (Some(p), Some(l)) => format!("{} / {}", fmt_time(p), fmt_time(l)),
            (Some(p), None) => fmt_time(p),
            _ => String::new(),
        };
        let tw = if times.is_empty() {
            0.0
        } else {
            self.text_r(Face::Num, &LABEL, &times, right, 20.0, TEXT2)
        };
        let px0 = tx + aw + if aw > 0.0 { 12.0 } else { 0.0 };
        let px1 = right - tw - 12.0;
        if let Some(f) = t.progress()
            && px1 - px0 > 30.0
        {
            self.progress(px0, 14.0, px1 - px0, f, t.playing);
        }
        let tc = if t.playing { TEXT } else { TEXT2 };
        self.title(
            Face::Word,
            &TITLE_BIG,
            &t.title,
            tx,
            right,
            BASE_SCENE_TITLE,
            tc,
            CARD,
            t.marquee,
        );
    }

    /// The track's artwork, or the placeholder seeded by its title when
    /// the player gave none (or it has not arrived, or failed); dimmed
    /// while paused.
    fn artwork(&mut self, x: f32, y: f32, s: f32, r: f32, t: &Track) {
        let drawn = t
            .art
            .as_deref()
            .is_some_and(|a| draw::artwork(self.c, x, y, s, r, a, !t.playing));
        if !drawn {
            draw::art(self.c, x, y, s, r, &t.title, !t.playing);
        }
    }

    /// A thin progress line with no thumb: information, not a control.
    fn progress(&mut self, x: f32, y: f32, w: f32, f: f32, playing: bool) {
        if w <= PROGRESS_H {
            return;
        }
        let h = PROGRESS_H;
        self.rrect(x, y, w, h, h / 2.0, TRACK);
        // Information, not a control: cream, quieter when paused.
        let c = if playing { TEXT2 } else { TEXT3 };
        self.rrect(x, y, (w * f).max(h), h, h / 2.0, c);
    }

    fn media_nothing(&mut self, x: f32, w: f32, cls: Class) {
        // An empty sleeve: a dashed rounded square in a quiet neutral.
        // Narrower cards give the sleeve's room to the words, at 18 px.
        let (s, gap) = if cls == Class::Hero {
            (31.0, 9.0)
        } else {
            (27.0, 7.0)
        };
        let sx = x + PAD - 3.0;
        let sy = CARD_Y + (CARD_H - s) / 2.0;
        draw::rrect_line(self.c, sx, sy, s, s, ART_R, TEXT3, 1.2, Some((3.0, 3.0)));
        self.icon(
            true,
            icons::MUSIC,
            ICON_SMALL,
            sx + s / 2.0,
            sy + s / 2.0,
            TEXT3,
        );
        let tx = sx + s + gap;
        let room = x + w - PAD - tx;
        match cls {
            Class::Compact => {
                let l1 = trc!("Nothing playing, on two lines", "Nothing");
                self.text(Face::Word, &LABEL, l1, tx, BASE_LINE1 - 1.0, TEXT2);
                let l2 = trc!("Nothing playing, on two lines", "playing");
                self.text(Face::Word, &LABEL, l2, tx, BASE_LINE2 - 3.0, TEXT2);
            }
            _ => {
                let st1 = if cls == Class::Hero { TITLE } else { BODY };
                let l1 = self.fit(Face::Word, &st1, tr!("Nothing playing"), room);
                self.text(Face::Word, &st1, &l1, tx, BASE_LINE1, TEXT2);
                let hint = self.fit(Face::Word, &BODY, tr!("Play something"), room);
                self.text(Face::Word, &BODY, &hint, tx, BASE_LINE2 - 1.0, TEXT3);
            }
        }
    }

    /// Nothing playing, and a tap opens the music player: the whole card
    /// is a key (raised face, lit top edge, accent glyph), and says what
    /// a tap does.
    fn media_open(&mut self, x: f32, w: f32, cls: Class, press: Press) {
        let pressed = press.on;
        self.raised_card(x, w, press);
        let dy = if pressed { 1.0 } else { 0.0 };
        let ic = if pressed { TEXT } else { self.a.text };
        let cy = CARD_Y + CARD_H / 2.0 + 0.5 + dy;
        let isz = match cls {
            Class::Compact => ICON_KEY,
            Class::Medium => ICON_MEDIUM - 2.0,
            Class::Hero => ICON_HERO - 2.0,
        };
        let ix = x + PAD + 2.0 + isz / 2.0;
        self.icon(true, icons::MUSIC, isz, ix, cy, ic);
        let tx = x + PAD + 2.0 + isz + 9.0;
        let room = x + w - PAD - tx;
        let (l1, l2, st1) = match cls {
            Class::Compact => (
                trc!("Open music, on two lines", "Open"),
                trc!("Open music, on two lines", "music"),
                LABEL,
            ),
            Class::Medium => (tr!("Nothing playing"), tr!("Tap to open music"), BODY),
            Class::Hero => (tr!("Nothing playing"), tr!("Tap to open music"), TITLE),
        };
        let l1 = self.fit(Face::Word, &st1, l1, room);
        let l2 = if self.measure(Face::Word, &BODY, l2) <= room {
            l2
        } else {
            // Translators: the shorter hint, where "Tap to open music"
            // does not fit.
            tr!("Open music")
        };
        let l2 = self.fit(Face::Word, &BODY, l2, room);
        self.text(Face::Word, &st1, &l1, tx, BASE_LINE1 + dy, TEXT);
        self.text(Face::Word, &BODY, &l2, tx, BASE_LINE2 - 1.0 + dy, TEXT2);
    }

    fn slider(&mut self, x: f32, w: f32, cls: Class, s: &SliderLook) {
        self.card(x, w, CARD, Press::default());
        let value = s.fraction.map_or(0.0, |f| f * 100.0);
        let ic = if s.muted { TEXT3 } else { TEXT2 };
        // The level is information even while dragged: the held thumb is
        // what shows the finger, in the accent.
        let num_c = if s.muted || s.fraction.is_none() {
            TEXT3
        } else {
            TEXT
        };
        // A number with a unit, or words ("Muted", "1:05 / 4:20").
        let numeric = !s.unit.is_empty();
        match cls {
            Class::Compact => {
                let ix = x + PAD + 9.0;
                self.icon(false, s.icon, ICON_SMALL + 1.0, ix, 18.0, ic);
                let nx = x + PAD + 22.0;
                if numeric {
                    self.num_unit(&TITLE, s.value, s.unit, &LABEL, nx, 25.0, num_c, TEXT2);
                } else if let Some((v, st, _)) =
                    self.slider_words(s.value, &[BODY], x + w - PAD - nx)
                {
                    self.text(Face::Num, &st, &v, nx, 24.0, TEXT2);
                }
                self.slider_track(
                    x + PAD + 2.0,
                    37.0,
                    w - 2.0 * PAD - 4.0,
                    value,
                    s,
                    None,
                    false,
                );
            }
            Class::Medium => {
                let base = 37.0;
                let ix = x + PAD + ICON_COMPACT / 2.0;
                self.icon(
                    false,
                    s.icon,
                    ICON_COMPACT,
                    ix,
                    fig_mid(&NUM_COMPACT, base),
                    ic,
                );
                let nx = x + PAD + ICON_COMPACT + ICON_GAP - 1.0;
                let nw = if numeric {
                    self.num_unit(
                        &NUM_COMPACT,
                        s.value,
                        s.unit,
                        &LABEL,
                        nx,
                        base,
                        num_c,
                        TEXT2,
                    )
                } else {
                    // Laid out for the words' widest, so the track does not
                    // move as a time ticks.
                    match self.slider_words(s.value, &[BODY], (w - 2.0 * PAD) / 2.0) {
                        Some((v, st, vw)) => {
                            self.text(Face::Num, &st, &v, nx, 32.0, TEXT2);
                            vw
                        }
                        None => 0.0,
                    }
                };
                let min = self.measure(Face::Num, &NUM_COMPACT, "00");
                let tx = nx + nw.max(min) + 12.0;
                let tw = x + w - PAD - 4.0 - tx;
                self.slider_track(tx, 26.5, tw, value, s, None, false);
            }
            Class::Hero => {
                let ix = x + PAD + 2.0 + ICON_HERO / 2.0;
                self.icon(
                    false,
                    s.icon,
                    ICON_HERO,
                    ix,
                    fig_mid(&NUM_HERO, BASE_HERO),
                    ic,
                );
                let nx = x + PAD + 2.0 + ICON_HERO + ICON_GAP + 2.0;
                let nw = if numeric {
                    self.num_unit(
                        &NUM_HERO, s.value, s.unit, &UNIT_HERO, nx, BASE_HERO, num_c, TEXT2,
                    )
                } else {
                    // Words in the number's place, as on the smaller cards:
                    // "Muted" (the dimmed track keeps the level), a time.
                    let room = (w - 2.0 * PAD) / 2.0;
                    match self.slider_words(s.value, &[TITLE, BODY], room) {
                        Some((v, st, vw)) => {
                            self.text(Face::Num, &st, &v, nx, 33.0, TEXT2);
                            vw
                        }
                        None => 0.0,
                    }
                };
                let tx = nx + nw + 18.0;
                let tw = x + w - PAD - 6.0 - tx;
                self.slider_track(tx, 24.0, tw, value, s, None, !s.muted);
            }
        }
    }

    /// A slider's words in `room`, in the first of `styles` that holds
    /// them, with the width they are laid out for. A time ("9:26 / 43:12")
    /// is never cut: it drops "/ 43:12", then takes the next style, then
    /// goes. Other words ("Muted") end in an ellipsis as usual.
    fn slider_words(
        &mut self,
        value: &str,
        styles: &[TextStyle],
        room: f32,
    ) -> Option<(String, TextStyle, f32)> {
        if let Some((elapsed, total)) = value.split_once(" / ") {
            let forms = time_forms(elapsed, Some(total), true, styles);
            return self.first_fit(Face::Num, &forms, room);
        }
        let st = *styles.first()?;
        let v = self.fit(Face::Num, &st, value, room);
        let vw = self.measure(Face::Num, &st, &v);
        Some((v, st, vw))
    }

    /// A slider track with its thumb. `from` marks where the value was
    /// before a change (the volume takeover's mark); `ticks` adds a scale.
    #[allow(clippy::too_many_arguments)]
    fn slider_track(
        &mut self,
        x: f32,
        cy: f32,
        w: f32,
        value: f32,
        s: &SliderLook,
        from: Option<f32>,
        ticks: bool,
    ) {
        if w < 2.0 * THUMB_R {
            return;
        }
        let h = SLIDER_TRACK_H;
        let y = cy - h / 2.0;
        if ticks {
            for i in 0..=4 {
                let tx = (x + w * i as f32 / 4.0).round() - 1.0;
                let th = if i % 2 == 0 { 6.0 } else { 4.0 };
                self.rrect(tx, y + h + 6.0, 2.0, th, 1.0, TICK);
            }
        }
        self.rrect(x, y, w, h, h / 2.0, TRACK);
        if s.fraction.is_none() {
            return;
        }
        let f = (value / 100.0).clamp(0.0, 1.0);
        let tx = x + w * f;
        let surface = if self.raised { RAISED } else { CARD };
        if let Some(fr) = from {
            // The change just made is bright; what was there before calm.
            let fx = x + w * fr.clamp(0.0, 1.0);
            let (lo, hi) = (fx.min(tx), fx.max(tx));
            self.rrect(
                x,
                y,
                (tx - x).max(h),
                h,
                h / 2.0,
                self.a.fill.mix(surface, 0.5),
            );
            self.rrect(lo - h / 2.0, y, hi - lo + h, h, h / 2.0, self.a.base);
            self.rrect((fx - 1.0).round(), y - 4.0, 2.0, h + 8.0, 1.0, TEXT2);
        } else {
            let fill = if s.muted {
                TEXT3.mix(CARD, 0.35)
            } else {
                self.a.fill
            };
            self.rrect(x, y, (tx - x).max(h), h, h / 2.0, fill);
        }
        if s.held {
            draw::glow(self.c, tx, cy, THUMB_HALO, self.a.base, 110);
            self.circle(tx, cy, THUMB_R_HELD + 1.5, surface);
            self.circle(tx, cy, THUMB_R_HELD, self.a.base);
            self.circle(tx, cy, 3.0, self.a.ink);
        } else {
            // A cream disc with an accent ring: something to take hold of.
            let ring = if s.muted { TEXT3 } else { self.a.base };
            self.circle(tx, cy, THUMB_R + 1.5, surface);
            self.circle(tx, cy, THUMB_R, ring);
            self.circle(tx, cy, THUMB_R - 2.5, TEXT);
        }
    }

    /// A slider over part of a page after a change (the volume takeover):
    /// the new level large, the change beside it in the text ramp, and a track whose
    /// part from the old level to the new is bright.
    fn volume_change(&mut self, x: f32, w: f32, s: &SliderLook, from: f32) {
        self.card(x, w, CARD, Press::default());
        let to = s.fraction.unwrap_or(0.0);
        let ix = x + PAD + 2.0 + ICON_MEDIUM / 2.0;
        let ic = if s.muted { TEXT3 } else { TEXT2 };
        self.icon(
            false,
            s.icon,
            ICON_MEDIUM,
            ix,
            fig_mid(&NUM_MEDIUM, BASE_MEDIUM),
            ic,
        );
        let nx = x + PAD + 2.0 + ICON_MEDIUM + ICON_GAP;
        let nw = if s.unit.is_empty() {
            self.text(Face::Num, &TITLE, s.value, nx, 32.0, TEXT2)
        } else {
            self.num_unit(
                &NUM_MEDIUM,
                s.value,
                s.unit,
                &UNIT,
                nx,
                BASE_MEDIUM,
                TEXT,
                TEXT2,
            )
        };
        let d = ((to - from) * 100.0).round() as i32;
        let delta = match d {
            0 => String::new(),
            d if d > 0 => format!("+{d}"),
            d => format!("−{}", -d),
        };
        let dx = nx + nw + 8.0;
        let dw = if delta.is_empty() {
            0.0
        } else {
            // The change is information: the text ramp, not the accent.
            self.text(Face::Num, &LABEL, &delta, dx, 22.0, TEXT2)
        };
        let tx = dx + dw.max(22.0) + 12.0;
        let tw = x + w - PAD - 8.0 - tx;
        self.slider_track(tx, 26.5, tw, to * 100.0, s, Some(from), false);
    }

    #[allow(clippy::too_many_arguments)]
    fn key(
        &mut self,
        x: f32,
        w: f32,
        zw: u32,
        icon: Option<char>,
        label: &str,
        sub: &str,
        press: Press,
    ) {
        let pressed = press.on;
        // The whole card is the key: raised face, lit top edge.
        self.raised_card(x, w, press);
        let dy = if pressed { 1.0 } else { 0.0 };
        let ic = if pressed { TEXT } else { self.a.text };
        let cy = CARD_Y + CARD_H / 2.0 + 0.5 + dy;
        let show_label = zw >= KEY_LABEL_MIN && !label.is_empty();
        let isz_for = |cls: Class| {
            if cls == Class::Compact {
                ICON_KEY
            } else {
                ICON_MEDIUM - 2.0
            }
        };
        match (class(zw), icon) {
            (Class::Hero, _) if !sub.is_empty() && !label.is_empty() => {
                let lw = self.measure(Face::Word, &TITLE, label).max(self.measure(
                    Face::Word,
                    &BODY,
                    sub,
                ));
                let iw = if icon.is_some() {
                    ICON_HERO + 12.0
                } else {
                    0.0
                };
                let total = iw + lw;
                let x0 = x + ((w - total) / 2.0).max(PAD);
                if let Some(i) = icon {
                    self.icon(true, i, ICON_HERO - 2.0, x0 + ICON_HERO / 2.0, cy, ic);
                }
                let tx = x0 + iw;
                let room = x + w - PAD - tx;
                let l = self.fit(Face::Word, &TITLE, label, room);
                self.text(Face::Word, &TITLE, &l, tx, BASE_LINE1 + dy, TEXT);
                let s = self.fit(Face::Word, &BODY, sub, room);
                self.text(Face::Word, &BODY, &s, tx, BASE_LINE2 - 1.0 + dy, TEXT2);
            }
            (cls, Some(i)) if show_label => {
                let isz = isz_for(cls);
                let lw = self.measure(Face::Word, &KEY_LABEL, label);
                let room = w - 2.0 * PAD - isz - 7.0;
                let label = self.fit(Face::Word, &KEY_LABEL, label, room);
                let lw = lw.min(room);
                let total = isz + 7.0 + lw;
                let x0 = x + ((w - total) / 2.0).max(PAD);
                self.icon(true, i, isz, x0 + isz / 2.0, cy, ic);
                self.text(
                    Face::Word,
                    &KEY_LABEL,
                    &label,
                    x0 + isz + 7.0,
                    cy + 6.5,
                    TEXT,
                );
            }
            (_, Some(i)) => {
                self.icon(true, i, ICON_MEDIUM, x + w / 2.0, cy, ic);
            }
            (_, None) => {
                let l = self.fit(Face::Word, &KEY_LABEL, label, w - 2.0 * PAD);
                self.text_c(Face::Word, &KEY_LABEL, &l, x + w / 2.0, cy + 6.5, TEXT);
            }
        }
    }

    /// A news headline. Live, the whole card is a key, as a launch key is:
    /// raised face, lit top edge, and the newspaper in the accent, since a
    /// tap opens the article; the headline and its source stay in the text
    /// ramp. From medium up the headline runs over two lines
    /// (`news_lines`) and never scrolls. A compact card has no room for a
    /// headline that can be read, so it shows the newspaper and the
    /// headline's age.
    #[allow(clippy::too_many_arguments)]
    fn news(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        icon: char,
        headline: &str,
        source: &str,
        age: &str,
        avail: &Avail,
        press: Press,
    ) {
        if *avail == Avail::NotSetUp {
            let long = tr!("Add a feed in Settings");
            let room = x + w - PAD - (x + PAD + 2.0 + ICON_MEDIUM + 9.0);
            let hint = if self.measure(Face::Word, &BODY, long) <= room {
                long
            } else {
                // Translators: the shorter hint, where "Add a feed in
                // Settings" does not fit.
                tr!("Add a feed")
            };
            self.setup_prompt(x, w, cls, icons::PLUS, tr!("News"), hint, tr!("News"));
            return;
        }
        if *avail == Avail::NoData {
            // Waiting for the first headline: a quiet card with the
            // newspaper in outline; a tap opens the settings window at it
            // (`Zone::opens_settings`), as on any card with nothing yet.
            self.card(x, w, CARD, press);
            let cy = CARD_Y + CARD_H / 2.0 + 0.5;
            if cls == Class::Compact {
                // The newspaper and the two lines centred in the card's
                // room, the newspaper left out where both do not fit:
                // the words never run past the room (into the mark).
                let l1 = trc!("No news yet, on two lines", "No news");
                let l2 = trc!("No news yet, on two lines", "yet");
                // Half a pad at the left, as a compact "set up" card has.
                let room = w - 1.5 * PAD;
                let tw =
                    self.measure(Face::Word, &LABEL, l1)
                        .max(self.measure(Face::Word, &LABEL, l2));
                let isz = [ICON_COMPACT, ICON_SMALL]
                    .into_iter()
                    .find(|s| s + ICON_GAP + tw <= room);
                let iw = isz.map_or(0.0, |s| s + ICON_GAP);
                let x0 = x + PAD / 2.0 + ((room - iw - tw) / 2.0).max(0.0).floor();
                if let Some(s) = isz {
                    self.icon(true, icon, s, x0 + s / 2.0, cy, TEXT3);
                }
                let tx = x0 + iw;
                let l1 = self.fit(Face::Word, &LABEL, l1, room);
                self.text(Face::Word, &LABEL, &l1, tx, BASE_LINE1 - 1.0, TEXT2);
                let l2 = self.fit(Face::Word, &LABEL, l2, room);
                self.text(Face::Word, &LABEL, &l2, tx, BASE_LINE2 - 3.0, TEXT2);
            } else {
                let isz = ICON_MEDIUM;
                self.icon(true, icon, isz, x + PAD + isz / 2.0, cy, TEXT3);
                let tx = x + PAD + isz + 8.0;
                let room = x + w - PAD - tx;
                let st = if cls == Class::Hero { TITLE } else { BODY };
                let l = self.fit(Face::Word, &st, tr!("No news yet"), room);
                self.text(Face::Word, &st, &l, tx, 32.0, TEXT2);
            }
            return;
        }
        let live = *avail == Avail::Live;
        let pressed = live && press.on;
        let dy = if pressed { 1.0 } else { 0.0 };
        if live {
            self.raised_card(x, w, press);
        } else {
            // Lost: every feed failing and the last headline too old.
            // Everything in TEXT3 with the broken link; the card is a key
            // to the settings window (`Zone::opens_settings`).
            self.card(x, w, CARD, press);
        }
        let glyph_c = if pressed { TEXT } else { self.a.text };
        let head_c = if live { TEXT } else { TEXT3 };
        let why: Vec<_> = self
            .why(avail)
            .into_iter()
            .map(|t| (t.clone(), t, LABEL))
            .collect();
        if cls == Class::Compact && !live {
            // Lost: the broken newspaper and why ("Lost 10:41", "Lost"),
            // in place of the age.
            let cy = CARD_Y + CARD_H / 2.0 + 0.5;
            let room = w - 2.0 * PAD - ICON_KEY - ICON_GAP;
            let fit = self.first_fit(Face::Word, &why, room);
            let tw = fit.as_ref().map_or(0.0, |f| f.2);
            let total = ICON_KEY + if tw > 0.0 { ICON_GAP + tw } else { 0.0 };
            let x0 = x + ((w - total) / 2.0).max(PAD);
            self.news_glyph(false, icon, ICON_KEY, x0 + ICON_KEY / 2.0, cy, TEXT3);
            if let Some((t, _, _)) = fit {
                let base = (cy + LABEL.size * 0.35).round();
                self.text(
                    Face::Word,
                    &LABEL,
                    &t,
                    x0 + ICON_KEY + ICON_GAP,
                    base,
                    TEXT2,
                );
            }
            return;
        }
        if cls == Class::Compact {
            let tw = self.measure(Face::Word, &TITLE, age);
            let total = ICON_KEY + ICON_GAP + tw;
            let x0 = x + ((w - total) / 2.0).max(PAD);
            let cy = CARD_Y + CARD_H / 2.0 + 0.5 + dy;
            self.news_glyph(live, icon, ICON_KEY, x0 + ICON_KEY / 2.0, cy, glyph_c);
            let tx = x0 + ICON_KEY + ICON_GAP;
            // The age whole ("12 min"), or not at all: never "12…".
            if tx + tw <= x + w - PAD {
                self.text(Face::Word, &TITLE, age, tx, cy + 7.0, head_c);
            }
            return;
        }
        let (left, right) = (x + PAD, x + w - PAD);
        if live {
            let hero = cls == Class::Hero;
            self.news_lines(left, right, dy, hero, icon, headline, source, age, glyph_c);
        } else {
            // Lost: the headline's start, and under it the broken link
            // with why, in the words every card uses ("Lost 10:41"), and
            // where the headline was from when that fits too.
            let line1 = self.fit(Face::Word, &LABEL, headline, right - left);
            self.text(Face::Word, &LABEL, &line1, left, NEWS_BASE1, TEXT3);
            let icy = NEWS_BASE2 - LABEL.size * 0.35;
            self.news_glyph(false, icon, ICON_SMALL, left + ICON_SMALL / 2.0, icy, TEXT3);
            let lx = left + ICON_SMALL + ICON_GAP;
            if let Some((t, _, tw)) = self.first_fit(Face::Word, &why, right - lx) {
                self.text(Face::Word, &LABEL, &t, lx, NEWS_BASE2, TEXT2);
                let sep = " · ";
                let sx = lx + tw;
                let room = right - sx - self.measure(Face::Word, &LABEL, sep);
                let from = self.fit(Face::Word, &LABEL, source, room);
                // Whole, or cut to four letters at least, else left out.
                if from.trim_end_matches('…').chars().count() >= 4 {
                    let sw = self.text(Face::Word, &LABEL, sep, sx, NEWS_BASE2, TEXT3);
                    self.text(Face::Word, &LABEL, &from, sx + sw, NEWS_BASE2, TEXT3);
                }
            }
        }
    }

    /// `t` over two lines of `room` at `LABEL`: as many whole words as fit
    /// on the first, the rest on the second cut by `fit` (empty when it all
    /// fits on one). One word longer than the room is cut, and stops there.
    fn two_lines(&mut self, t: &str, room: f32) -> (String, String) {
        let words: Vec<&str> = t.split_whitespace().collect();
        let mut n = 0;
        while n < words.len() && self.measure(Face::Word, &LABEL, &words[..=n].join(" ")) <= room {
            n += 1;
        }
        if n == 0 {
            return (self.fit(Face::Word, &LABEL, t, room), String::new());
        }
        let rest = words[n..].join(" ");
        (
            words[..n].join(" "),
            self.fit(Face::Word, &LABEL, &rest, room),
        )
    }

    /// A live headline from medium up: over two lines at `LABEL` size, as
    /// many whole words as fit on the first, the rest on the second, cut
    /// there with an ellipsis by the shared rule. On a hero card the
    /// newspaper and "Source · 12 min" follow the headline's end on the
    /// second line when they fit there, and are left out when they do not:
    /// the headline matters more. A headline on one line with nothing under
    /// it is centred on the card.
    #[allow(clippy::too_many_arguments)]
    fn news_lines(
        &mut self,
        left: f32,
        right: f32,
        dy: f32,
        hero: bool,
        icon: char,
        headline: &str,
        source: &str,
        age: &str,
        glyph_c: Rgb,
    ) {
        let (line1, rest) = self.two_lines(headline, right - left);
        let from = news_from_text(source, age);
        let after = if rest.is_empty() {
            left
        } else {
            left + self.measure(Face::Word, &LABEL, &rest) + NEWS_FROM_GAP
        };
        let from_w = ICON_SMALL + ICON_GAP + self.measure(Face::Word, &LABEL, &from);
        let show_from = hero && !from.is_empty() && after + from_w <= right;
        if rest.is_empty() && !show_from {
            self.text(Face::Word, &LABEL, &line1, left, NEWS_BASE_ONE + dy, TEXT);
            return;
        }
        self.text(Face::Word, &LABEL, &line1, left, NEWS_BASE1 + dy, TEXT);
        self.text(Face::Word, &LABEL, &rest, left, NEWS_BASE2 + dy, TEXT);
        if show_from {
            self.news_from(
                after,
                right,
                NEWS_BASE2 + dy,
                true,
                icon,
                source,
                age,
                glyph_c,
            );
        }
    }

    /// The newspaper, then "Harbour Gazette · 12 min" on the baseline
    /// `base`, from `x`. The age stays whole: the source is cut first, and
    /// left out before it would be cut to fewer than four letters.
    #[allow(clippy::too_many_arguments)]
    fn news_from(
        &mut self,
        x: f32,
        right: f32,
        base: f32,
        live: bool,
        icon: char,
        source: &str,
        age: &str,
        glyph_c: Rgb,
    ) {
        let icy = base - LABEL.size * 0.35;
        self.news_glyph(live, icon, ICON_SMALL, x + ICON_SMALL / 2.0, icy, glyph_c);
        let lx = x + ICON_SMALL + ICON_GAP;
        let room = right - lx;
        // The age is whole or left out, never "12…".
        let whole_age = |pen: &mut Self| {
            let aw = pen.measure(Face::Word, &LABEL, age);
            if aw <= room {
                age.to_string()
            } else {
                String::new()
            }
        };
        let words = if age.is_empty() {
            self.fit(Face::Word, &LABEL, source, room)
        } else if source.is_empty() {
            whole_age(self)
        } else {
            let tail = self.measure(Face::Word, &LABEL, &format!(" · {age}"));
            let fitted = self.fit(Face::Word, &LABEL, source, room - tail);
            if fitted.chars().count() < 4 {
                whole_age(self)
            } else {
                format!("{fitted} · {age}")
            }
        };
        let c = if live { TEXT2 } else { TEXT3 };
        self.text(Face::Word, &LABEL, &words, lx, base, c);
    }

    /// The newspaper on a news card: in outline, as on a key; in the
    /// accent while live, TEXT3 with the broken link once lost.
    fn news_glyph(&mut self, live: bool, ch: char, size: f32, cx: f32, cy: f32, c: Rgb) {
        if live {
            self.icon(true, ch, size, cx, cy, c);
            return;
        }
        let bs = ICON_BADGE + 1.0;
        let (bx, by) = (cx + size * 0.42, cy + size * 0.32);
        let under = self.under(bx, by);
        self.icon(true, ch, size, cx, cy, TEXT3);
        self.circle(bx, by, bs * 0.62 + 1.0, under);
        self.icon(true, icons::LINK_BREAK, bs, bx, by, TEXT2);
    }

    /// A page with no widgets: two quiet lines centred on the strip, in
    /// the secondary text colour, on the bare ground. No card, outline,
    /// icon or accent, so it reads as neither a fault nor a control.
    fn empty_page(&mut self) {
        let cx = WIDTH as f32 / 2.0;
        self.text_c(
            Face::Word,
            &LABEL,
            tr!("Empty page"),
            cx,
            EMPTY_BASE1,
            TEXT2,
        );
        let hint = tr!("Add widgets in Settings");
        self.text_c(Face::Word, &BODY, hint, cx, EMPTY_BASE2, TEXT2);
    }

    /// "Not set up": a dashed accent outline and plain words.
    #[allow(clippy::too_many_arguments)]
    fn setup_prompt(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        icon: char,
        title: &str,
        hint: &str,
        short: &str,
    ) {
        self.setup_card(x, w);
        let hint_c = if self.lit { TEXT } else { self.a.text };
        let cy = CARD_Y + CARD_H / 2.0 + 0.5;
        // Too narrow for "Set up" beside the icon: the icon alone, in its
        // dashed outline, never words running into the next card.
        // Translators: under a widget's name on a narrow card that is
        // not set up yet: "Sensor" over "Set up".
        let set_up_words = tr!("Set up");
        let set_up = self.measure(Face::Word, &BODY, set_up_words);
        if cls == Class::Compact && w < ICON_COMPACT + 7.0 + set_up + PAD * 1.5 {
            self.icon(false, icon, ICON_COMPACT, x + w / 2.0, cy, self.a.base);
            return;
        }
        if cls == Class::Compact {
            // Two short lines: what it is, and what to do.
            let lw = self.measure(Face::Word, &BODY, short).max(set_up);
            let total = ICON_COMPACT + 7.0 + lw;
            let x0 = x + ((w - total) / 2.0).max(PAD - 2.0);
            self.icon(
                false,
                icon,
                ICON_COMPACT,
                x0 + ICON_COMPACT / 2.0,
                cy,
                self.a.base,
            );
            let tx = x0 + ICON_COMPACT + 7.0;
            let room = x + w - PAD / 2.0 - tx;
            let short = self.fit(Face::Word, &BODY, short, room);
            self.text(Face::Word, &BODY, &short, tx, BASE_LINE1 - 1.0, TEXT);
            self.text(
                Face::Word,
                &BODY,
                set_up_words,
                tx,
                BASE_LINE2 - 2.0,
                hint_c,
            );
        } else {
            let x0 = x + PAD + 2.0;
            self.icon(
                false,
                icon,
                ICON_MEDIUM,
                x0 + ICON_MEDIUM / 2.0,
                cy,
                self.a.base,
            );
            let tx = x0 + ICON_MEDIUM + 9.0;
            let room = x + w - PAD - tx;
            let t = self.fit(Face::Word, &TITLE, title, room);
            self.text(Face::Word, &TITLE, &t, tx, BASE_LINE1, TEXT);
            let h = self.fit(Face::Word, &BODY, hint, room);
            self.text(Face::Word, &BODY, &h, tx, BASE_LINE2 - 1.0, hint_c);
        }
    }

    /// What every alarm has: the warning sign, and OK, a white key on the
    /// red, the one thing to press.
    fn alarm_frame(&mut self, ok_pressed: bool, red: Rgb) {
        self.icon(
            false,
            icons::WARNING,
            ICON_HERO,
            ALARM_X - ALARM_SIGN_GAP - ICON_HERO / 2.0,
            24.0,
            CRIT_INK,
        );
        let (kx, kw, kh) = (alarm_ok_span().start as f32, ALARM_OK_W, ALARM_OK_H);
        let ky = (HEIGHT as f32 - kh) / 2.0;
        if ok_pressed {
            self.rrect(
                kx,
                ky + 1.0,
                kw,
                kh - 1.0,
                KEY_R + 1.0,
                CRIT_INK.mix(red, 0.3),
            );
        } else {
            self.rrect(kx, ky, kw, kh, KEY_R + 1.0, CRIT_INK.mix(red, 0.35));
            self.rrect(kx, ky + 1.0, kw, kh - 1.0, KEY_R + 1.0, CRIT_INK);
        }
        let dy = if ok_pressed { 1.0 } else { 0.0 };
        self.text_c(
            Face::Word,
            &OK_LABEL,
            // Translators: the key that acknowledges an alarm on the
            // strip; it has room for about two letters.
            tr!("OK"),
            kx + kw / 2.0,
            ky + kh / 2.0 + 8.0 + dy,
            red,
        );
    }

    /// The alarm for one reading: its sentence, what to do, and its number
    /// large beside OK.
    fn alarm_one(&mut self, al: &AlarmView) {
        let tx = ALARM_X;
        let vw = self.measure(Face::Num, &NUM_HERO, &al.value);
        let vx = alarm_ok_span().start as f32 - 22.0 - vw;
        let room = vx - 16.0 - tx;
        self.icon(false, al.icon, ICON_SMALL + 1.0, tx + 9.0, 15.0, CRIT_INK);
        let head = self.fit(Face::Word, &TITLE, &al.headline, room - 24.0);
        let base = ALARM_BASE1;
        self.text(Face::Word, &TITLE, &head, tx + 24.0, base, CRIT_INK);
        // The line that says what to do, in CRIT_INK at full strength
        // (4.7:1 on CRIT; more while the red breathes down): mixed toward
        // the red it was 3.6:1, the lowest contrast on the alarm for the
        // words that matter most. The headline outranks it by size and
        // weight, not by tone.
        let detail = self.fit(Face::Word, &BODY, &al.detail, room);
        self.text(Face::Word, &BODY, &detail, tx, ALARM_BASE2, ALARM_DETAIL);
        self.text(Face::Num, &NUM_HERO, &al.value, vx, BASE_HERO, CRIT_INK);
    }

    /// The room a number takes on an alarm with several: at least three
    /// figures' ("100%", "212°"), so its neighbours stand still as it
    /// changes.
    fn alarm_slot(&mut self, num: &TextStyle, value: &str) -> f32 {
        let unit = value.trim_start_matches(|c: char| !c.is_alphabetic() && !"°%".contains(c));
        let widest = self.measure(Face::Num, num, &format!("000{unit}"));
        self.measure(Face::Num, num, value).max(widest)
    }

    /// The widest a reading's state can be, whichever it is in now.
    fn alarm_state_w(&mut self, al: &AlarmView) -> f32 {
        [tr!("was too hot"), tr!("was too high"), &al.state]
            .into_iter()
            .map(|t| self.measure(Face::Word, &BODY, t))
            .fold(0.0, f32::max)
    }

    /// A rule between two readings on the alarm, its middle at `x`.
    fn alarm_rule(&mut self, x: f32, red: Rgb) {
        let (w, h) = (ALARM_RULE_W, ALARM_RULE_H);
        let y = (HEIGHT as f32 - h) / 2.0;
        self.rrect(
            (x - w / 2.0).round(),
            y,
            w,
            h,
            w / 2.0,
            CRIT_INK.mix(red, 0.5),
        );
    }

    /// The alarm for two readings: each half a strip as one has the whole,
    /// its name over what is the matter, and its number large after them.
    fn alarm_two(&mut self, a: &AlarmView, b: &AlarmView, red: Rgb) {
        let half = ((ALARM_ROOM - ALARM_GAP) / 2.0).floor();
        let num = &NUM_BANDED;
        let both = [(a, ALARM_X), (b, ALARM_X + half + ALARM_GAP)];
        let rooms = both.map(|(al, _)| half - ALARM_NUM_GAP - self.alarm_slot(num, &al.value));
        // The names one size, the larger where both fit whole at it.
        let big = (both.iter().zip(rooms))
            .all(|((al, _), room)| self.measure(Face::Word, &TITLE_BIG, &al.name) <= room);
        let style = if big { &TITLE_BIG } else { &TITLE };
        for ((al, x), room) in both.into_iter().zip(rooms) {
            let name = self.fit(Face::Word, style, &al.name, room);
            let state = self.fit(Face::Word, &BODY, &al.state, room);
            self.text(Face::Word, style, &name, x, ALARM_BASE1, CRIT_INK);
            self.text(Face::Word, &BODY, &state, x, ALARM_BASE2, ALARM_DETAIL);
            // Clear of the longest state, so it stands still as the
            // reading comes back under.
            let words = self
                .measure(Face::Word, style, &name)
                .max(self.alarm_state_w(al).min(room));
            let vx = x + words + ALARM_NUM_GAP;
            self.text(Face::Num, num, &al.value, vx, ALARM_BASE_TWO, CRIT_INK);
        }
        self.alarm_rule(ALARM_X + half + ALARM_GAP / 2.0, red);
    }

    /// The alarm for three readings or more: each one's name and number on
    /// a line, and under them what is the matter. As many as fit, two at
    /// least, and then how many more there are; returns how many it named.
    fn alarm_several(&mut self, readings: &[AlarmView], red: Rgb) -> usize {
        // A name longer than two readings leave room for is cut; a number
        // never is.
        let count = |n: usize| format!("+{n}");
        // Translators: the alarm's last column, under "+2": two more
        // readings are critical than it has room to name.
        let more = tr!("more");
        let more_w = self.measure(Face::Word, &BODY, more).max(self.measure(
            Face::Num,
            &NUM_SECOND,
            &count(readings.len()),
        ));
        let widest = (ALARM_ROOM - more_w - 2.0 * ALARM_GAP) / 2.0;
        let cells = |p: &mut Self, num: &TextStyle| -> Vec<(String, f32)> {
            let cell = |al: &AlarmView| {
                let slot = ALARM_NUM_GAP + p.alarm_slot(num, &al.value);
                let name = p.fit(Face::Word, &TITLE, &al.name, widest - slot);
                let line = p.measure(Face::Word, &TITLE, &name) + slot;
                (name, line.max(p.alarm_state_w(al)).min(widest))
            };
            readings.iter().map(cell).collect()
        };
        let width = |cells: &[(String, f32)]| {
            let gaps = ALARM_GAP * cells.len().saturating_sub(1) as f32;
            cells.iter().map(|(_, w)| w).sum::<f32>() + gaps
        };
        let mut num = &NUM_COMPACT_TIGHT;
        let mut row = cells(self, num);
        if width(&row) > ALARM_ROOM {
            num = &NUM_SECOND;
            row = cells(self, num);
        }
        let all = width(&row) <= ALARM_ROOM;
        let room = if all {
            ALARM_ROOM
        } else {
            ALARM_ROOM - more_w - ALARM_GAP
        };
        while width(&row) > room {
            row.pop();
        }
        let left = readings.len() - row.len();
        // What is left over goes between them, evenly.
        let gaps = (row.len() - usize::from(all)) as f32;
        let gap = ALARM_GAP + ((room - width(&row)) / gaps).floor();
        let mut x = ALARM_X;
        for (i, ((name, w), al)) in row.iter().zip(readings).enumerate() {
            if i > 0 {
                self.alarm_rule(x - gap / 2.0, red);
            }
            let nw = self.text(Face::Word, &TITLE, name, x, ALARM_BASE_ROW, CRIT_INK);
            let vx = x + nw + ALARM_NUM_GAP;
            self.text(Face::Num, num, &al.value, vx, ALARM_BASE_ROW, CRIT_INK);
            let state = self.fit(Face::Word, &BODY, &al.state, *w);
            self.text(Face::Word, &BODY, &state, x, ALARM_BASE2, ALARM_DETAIL);
            x += w + gap;
        }
        if left > 0 {
            self.alarm_rule(x - gap / 2.0, red);
            let n = count(left);
            self.text(Face::Num, &NUM_SECOND, &n, x, ALARM_BASE_ROW, CRIT_INK);
            self.text(Face::Word, &BODY, more, x, ALARM_BASE2, ALARM_DETAIL);
        }
        row.len()
    }
}

// ------------------------------------------------------- layout picker

/// The middle of the picker's lane, where a row that fits is centred.
const PICKER_LANE_C: f32 = (PICKER_LANE_L + PICKER_LANE_R) / 2.0;

/// Where the layout picker's cards sit: each card's left edge, in the
/// layouts' order. `position` is the layout at the middle of the lane, in
/// cards (`Picker::position`): the row slides with the finger, as pages
/// do, and a fractional position puts the middle between two cards.
pub fn picker_lefts(count: usize, position: f32) -> Vec<f32> {
    let pitch = PICKER_CARD_W + PICKER_GAP;
    let origin = PICKER_LANE_C - PICKER_CARD_W / 2.0 - position * pitch;
    (0..count)
        .map(|i| (origin + i as f32 * pitch).round())
        .collect()
}

/// Where the picker's row stands at rest, in cards (`Picker::position`).
/// When the whole row fits in the lane (three layouts or fewer) it is
/// centred there, whichever layout is on, so each layout's card is in the
/// same place every time the picker opens: it is a menu, aimed at from
/// memory. When it does not fit, it scrolls just far enough to show
/// `selected`, flush with the lane's ends, so three whole cards show and
/// none is cut.
pub fn picker_home(count: usize, selected: usize) -> f32 {
    let pitch = PICKER_CARD_W + PICKER_GAP;
    let last = count.saturating_sub(1) as f32;
    let lane = PICKER_LANE_R - PICKER_LANE_L;
    if count as f32 * pitch - PICKER_GAP <= lane + 0.5 {
        return last / 2.0;
    }
    // At `end`, the first card's left edge is the lane's.
    let end = (lane - PICKER_CARD_W) / 2.0 / pitch;
    (selected as f32).clamp(end, last - end)
}

/// The layout picker's card under panel x `x`, with the row standing at
/// `position`: each card with half the gap on either side, so a tap
/// between two cards goes to the nearer, and only inside the lane, where
/// cards are drawn whole. `None` anywhere else: the title, the bare ground
/// beyond the row, the slots at the lane's ends, and the close key.
pub fn picker_card_at(count: usize, position: f32, x: f32) -> Option<usize> {
    if !(PICKER_LANE_L..PICKER_LANE_R).contains(&x) {
        return None;
    }
    let half_gap = PICKER_GAP / 2.0;
    picker_lefts(count, position)
        .iter()
        .position(|&left| (left - half_gap..left + PICKER_CARD_W + half_gap).contains(&x))
}

/// Which ends of the picker's lane have more layouts beyond them (left,
/// right) with the row standing at `position`.
pub fn picker_more(count: usize, position: f32) -> (bool, bool) {
    let lefts = picker_lefts(count, position);
    let first = lefts.first().is_some_and(|&l| l < PICKER_LANE_L - 0.5);
    let last = lefts
        .last()
        .is_some_and(|&l| l + PICKER_CARD_W > PICKER_LANE_R + 0.5);
    (first, last)
}

/// Which way a tap at `x` scrolls the picker's row, if it does: at an end
/// with more layouts beyond it, on the chevron that says so. The left
/// one's touch area is all the room before the lane, the title included;
/// the right one's is from the lane to the close key. `Some(true)`: right.
pub fn picker_scroll_at(count: usize, position: f32, x: f32) -> Option<bool> {
    let (left, right) = picker_more(count, position);
    if left && x < PICKER_LANE_L {
        Some(false)
    } else if right && (PICKER_LANE_R..PICKER_CLOSE_X).contains(&x) {
        Some(true)
    } else {
        None
    }
}

/// Where a tap closes the picker by its close key: the key and the slot
/// before it (unless that slot scrolls: `picker_scroll_at`), to the
/// strip's end, so a hurried tap at the edge still lands (as the alarm's
/// OK does).
pub fn picker_close_span() -> Range<f32> {
    PICKER_LANE_R..WIDTH as f32
}

/// How much of a picker card shows at panel column `x`: all of it in the
/// lane, fading out over `PICKER_GAP` beyond either end, none further on.
fn picker_alpha(x: u32) -> f32 {
    let x = x as f32 + 0.5;
    let out = (PICKER_LANE_L - x).max(x - PICKER_LANE_R).max(0.0);
    1.0 - out / PICKER_GAP
}

impl Renderer {
    /// The layout picker, over the whole strip and without page markers:
    /// its title at the left, a row of key-coloured cards, one per layout,
    /// standing at `position` (`picker_lefts`) in the lane, and the close
    /// key at the right end. The card `lit` (the one under a finger, or a
    /// tapped one confirming: `Engine::picker_lit`) is filled with the
    /// accent, since a finger is acting on it; with no finger, none is.
    /// The layout in use has a bar under its name. The title is
    /// "Layouts", and under it the layout in use, by name, where the whole
    /// name fits: so never a title that tells the owner to do something,
    /// which would read as doing it to the layout named under it.
    pub fn render_picker(
        &mut self,
        names: &[String],
        current: usize,
        lit: Option<usize>,
        position: f32,
    ) -> Canvas {
        let mut canvas = Canvas::new(WIDTH, HEIGHT, GROUND);
        self.alerts.clear();
        self.moving = false;
        // The row is drawn on its own and laid into the lane, so a card
        // sliding past either end fades out into the slot, never cut
        // through a letter, and never reaches the title or the key.
        let mut row = Canvas::new(WIDTH, HEIGHT, GROUND);
        self.pen(&mut row).picker_row(names, current, lit, position);
        let (from, to) = (PICKER_LANE_L - PICKER_GAP, PICKER_LANE_R + PICKER_GAP);
        canvas.blend_columns(&row, from as u32, to.ceil() as u32, picker_alpha);
        // A chevron says more layouts lie that way while the row stands
        // with none showing in the slot; while a card slides through it,
        // the card says so itself.
        let lefts = picker_lefts(names.len(), position);
        let right = |l: f32| l + PICKER_CARD_W;
        let in_left_slot =
            |l: f32| l < PICKER_LANE_L - 0.5 && right(l) > PICKER_LANE_L - PICKER_GAP + 0.5;
        let in_right_slot =
            |l: f32| right(l) > PICKER_LANE_R + 0.5 && l < PICKER_LANE_R + PICKER_GAP - 0.5;
        let (more_left, more_right) = picker_more(names.len(), position);
        let more_left = more_left && !lefts.iter().any(|&l| in_left_slot(l));
        let more_right = more_right && !lefts.iter().any(|&l| in_right_slot(l));
        let now_on = names.get(current).map(String::as_str);
        self.pen(&mut canvas)
            .picker_frame(more_left, more_right, now_on);
        canvas
    }

    /// A name shown for a moment over the page: the new layout's after a
    /// switch from the strip ("Layout" and the name), or the page's after
    /// a swipe ("Page" and the name), or the one-time layout hint (no
    /// `lead`, the sentence as the name). One card across `lane` (the strip,
    /// less any critical band's columns: `Bands::lane`), the `lead` word
    /// and the name. Information, so no accent. Drawn over the page with
    /// the page markers on top, as a takeover is.
    pub fn render_name(&mut self, lead: &str, name: &str, lane: Range<u32>) -> Canvas {
        let mut canvas = Canvas::new(WIDTH, HEIGHT, GROUND);
        self.alerts.clear();
        self.moving = false;
        self.pen(&mut canvas).name_card(lead, name, lane);
        canvas
    }

    /// What could not be done, in the name card's place, and beside it a
    /// key to the settings window at the card that asked (`lit` under a
    /// finger): the same key as Launch's own, at the lane's right end.
    pub fn render_failed(&mut self, words: &str, lane: Range<u32>, lit: bool) -> Canvas {
        let mut canvas = Canvas::new(WIDTH, HEIGHT, GROUND);
        self.alerts.clear();
        self.moving = false;
        let split = lane.end - FAILED_KEY_W;
        let mut pen = self.pen(&mut canvas);
        pen.name_card("", words, lane.start..split);
        let press = Press {
            on: lit,
            part: None,
            hold: None,
            at: 0.0,
        };
        pen.card_w = FAILED_KEY_W as f32 - 2.0 * CARD_INSET;
        pen.key(
            split as f32 + CARD_INSET,
            pen.card_w,
            FAILED_KEY_W,
            icons::by_name("gear"),
            // Translators: a key on the strip, beside "Browser did not
            // start": opens the settings window at that key.
            tr!("Settings"),
            "",
            press,
        );
        canvas
    }

    /// The readings critical bands stand for, named on the name card's
    /// place across `lane` (the strip less the bands' columns): one
    /// reading on one card, or with a band at each end, each on its own
    /// half, on its band's side.
    pub fn render_crit_names(&mut self, names: &BandNames, lane: Range<u32>) -> Canvas {
        let mut canvas = Canvas::new(WIDTH, HEIGHT, GROUND);
        self.alerts.clear();
        self.moving = false;
        self.pen(&mut canvas).crit_names(names, lane);
        canvas
    }
}

impl Pen<'_> {
    /// The picker's cards, wherever they stand; `render_picker` lays the
    /// lane's part of them onto the strip.
    fn picker_row(&mut self, names: &[String], current: usize, lit: Option<usize>, position: f32) {
        let w = PICKER_CARD_W;
        let (lo, hi) = (PICKER_LANE_L - PICKER_GAP, PICKER_LANE_R + PICKER_GAP);
        for (i, (name, &x)) in names
            .iter()
            .zip(&picker_lefts(names.len(), position))
            .enumerate()
        {
            if x + w <= lo || x >= hi {
                continue;
            }
            let on = lit == Some(i);
            self.key_face(x, CARD_Y, w, CARD_H, CARD_R, false, on);
            let ink = if on { self.a.ink } else { TEXT };
            let label = self.fit(Face::Word, &TITLE, name, w - 2.0 * PAD);
            self.text_c(Face::Word, &TITLE, &label, x + w / 2.0, PICKER_BASE, ink);
            // The layout in use: a bar under its name, as wide as the
            // name's room, in the name's colour, so it shows whether a
            // finger is on it or not. Information, not a control, so
            // never the accent.
            if i == current {
                let (bw, r) = (w - 2.0 * PAD, PICKER_NOW_H / 2.0);
                self.rrect(x + PAD, PICKER_NOW_Y, bw, PICKER_NOW_H, r, ink);
            }
        }
    }

    /// What stands still around the row: the title and under it the
    /// layout in use (`now_on`) where its whole name fits, a chevron in a
    /// slot while more layouts lie that way, and the close key.
    fn picker_frame(&mut self, more_left: bool, more_right: bool, now_on: Option<&str>) {
        // Translators: the title of the layout picker on the strip, over
        // the name of the layout in use ("Gaming"). A noun, never an
        // instruction: "Tap one" there read as "tap Gaming". About 74 px
        // of room at 18 px (English "Layouts" is 71).
        let lead = tr!("Layouts");
        let lead = self.fit(Face::Word, &LABEL, lead, PICKER_TITLE_ROOM);
        // The layout in use, named under the title (cream, as its card's
        // name), so the strip says where the owner is and not only by the
        // bar under a card. Whole or not at all: a cut name is no answer,
        // and its card still carries the bar.
        let now_on = now_on
            .map(str::trim)
            .filter(|n| !n.is_empty() && self.measure(Face::Word, &LABEL, n) <= PICKER_TITLE_ROOM);
        match now_on {
            Some(name) => {
                let x = PICKER_LEAD_X;
                self.text(Face::Word, &LABEL, &lead, x, PICKER_TITLE_BASE1, TEXT2);
                self.text(Face::Word, &LABEL, name, x, PICKER_TITLE_BASE2, TEXT);
            }
            None => {
                self.text(Face::Word, &LABEL, &lead, PICKER_LEAD_X, PICKER_BASE, TEXT2);
            }
        }
        let cy = CARD_Y + CARD_H / 2.0;
        let slots = [
            (more_left, PICKER_LANE_L - PICKER_MORE_W / 2.0, true),
            (more_right, PICKER_LANE_R + PICKER_MORE_W / 2.0, false),
        ];
        for (more, cx, left) in slots {
            if more {
                let (h, sw) = (PICKER_MORE_H, PICKER_MORE_STROKE);
                draw::chevron(self.c, cx, cy, h, sw, left, TEXT2);
            }
        }
        // A key like any other: a raised face with its glyph in the accent.
        let (kx, kw) = (PICKER_CLOSE_X, PICKER_CLOSE_W);
        self.key_face(kx, CARD_Y, kw, CARD_H, CARD_R, false, false);
        let ic = self.a.text;
        self.icon(true, icons::X, ICON_KEY, kx + kw / 2.0, cy + 0.5, ic);
    }

    fn name_card(&mut self, lead: &str, name: &str, lane: Range<u32>) {
        let x = lane.start as f32 + CARD_INSET;
        let w = (lane.end - lane.start) as f32 - 2.0 * CARD_INSET;
        self.rrect(x, CARD_Y, w, CARD_H, CARD_R, CARD);
        // No lead word (the hint): no gap before the name either.
        let (lead_w, gap) = if lead.is_empty() {
            (0.0, 0.0)
        } else {
            (self.measure(Face::Word, &LABEL, lead), LAYOUT_NAME_GAP)
        };
        let room = w - 2.0 * PAD - lead_w - gap;
        let name = self.fit(Face::Word, &TITLE_BIG, name, room);
        let name_w = self.measure(Face::Word, &TITLE_BIG, &name);
        let x0 = (x + (w - lead_w - gap - name_w) / 2.0).round();
        self.text(Face::Word, &LABEL, lead, x0, LAYOUT_NAME_BASE, TEXT2);
        let nx = x0 + lead_w + gap;
        self.text(Face::Word, &TITLE_BIG, &name, nx, LAYOUT_NAME_BASE, TEXT);
    }

    /// The name card's place, naming what the bands stand for: a card
    /// across the lane for one reading; for two (a band at each end), two
    /// cards a `GUTTER` apart, each reading on its band's side.
    fn crit_names(&mut self, names: &BandNames, lane: Range<u32>) {
        let x = lane.start as f32 + CARD_INSET;
        let w = (lane.end - lane.start) as f32 - 2.0 * CARD_INSET;
        match (&names.left, &names.right) {
            (Some(left), Some(right)) => {
                let half = ((w - GUTTER) / 2.0).floor();
                let rx = x + w - half;
                self.rrect(x, CARD_Y, half, CARD_H, CARD_R, CARD);
                self.rrect(rx, CARD_Y, half, CARD_H, CARD_R, CARD);
                self.crit_name(left, x, half);
                self.crit_name(right, rx, half);
            }
            (Some(one), None) | (None, Some(one)) => {
                self.rrect(x, CARD_Y, w, CARD_H, CARD_R, CARD);
                self.crit_name(one, x, w);
            }
            (None, None) => {}
        }
    }

    /// One reading on a card from `x`, `w` wide, centred: the band's chip
    /// (CRIT, its "!" in CRIT_INK), the reading's name in `TITLE_BIG` and
    /// its number in `NUM_SECOND` (26 px both, TEXT), then "on System" in
    /// `LABEL` TEXT2 where all of it fits; else the page is left out, and
    /// then the name ends in an ellipsis. The number is never cut.
    ///
    /// A reading back under its limit, its band still held, says that
    /// instead, with no chip: "RAM back to 80%". Red is for trouble now.
    fn crit_name(&mut self, r: &BandReading, x: f32, w: f32) {
        let room = w - 2.0 * PAD;
        let value = format!("{}{}", r.value, r.unit);
        let back = |name: &str| {
            // Translators: named on the strip for a moment after a reading
            // was critical and has come back under its limit: "RAM back to
            // 80%". About 280 px of room at 26 px, with the longest names
            // cut.
            tr!("{name} back to {value}", name = name, value = value)
        };
        // What stands beside the name: the chip before it and the number
        // after it, or the rest of the sentence.
        let own = self.measure(Face::Word, &TITLE_BIG, &r.name);
        let value_w = self.measure(Face::Num, &NUM_SECOND, &value);
        let (lead, beside) = if r.critical {
            let lead = CRIT_BAND_W + CRIT_NAME_GAP;
            (lead, lead + CRIT_NAME_VALUE_GAP + value_w)
        } else {
            (
                0.0,
                self.measure(Face::Word, &TITLE_BIG, &back(&r.name)) - own,
            )
        };
        let page = (!r.page.trim().is_empty()).then(|| {
            // Translators: after a critical reading named on the strip
            // for a moment, the page it is on: "GPU 199°  on System".
            // About 100 px of room at 18 px.
            tr!("on {page}", page = r.page.trim())
        });
        let page = page.map(|p| (LAYOUT_NAME_GAP + self.measure(Face::Word, &LABEL, &p), p));
        let page = page.filter(|(pw, _)| own + beside + pw <= room);
        let name = self.fit(Face::Word, &TITLE_BIG, &r.name, room - beside);
        let name_w = self.measure(Face::Word, &TITLE_BIG, &name);
        let page_w = page.as_ref().map_or(0.0, |(pw, _)| *pw);
        let x0 = (x + (w - name_w - beside - page_w) / 2.0).round();
        if r.critical {
            self.crit_chip(x0);
            let nx = x0 + lead;
            self.text(Face::Word, &TITLE_BIG, &name, nx, LAYOUT_NAME_BASE, TEXT);
            let vx = nx + name_w + CRIT_NAME_VALUE_GAP;
            self.text(Face::Num, &NUM_SECOND, &value, vx, LAYOUT_NAME_BASE, TEXT);
        } else {
            let said = back(&name);
            self.text(Face::Word, &TITLE_BIG, &said, x0, LAYOUT_NAME_BASE, TEXT);
        }
        if let Some((_, page)) = page {
            let px = x0 + name_w + beside + LAYOUT_NAME_GAP;
            self.text(Face::Word, &LABEL, &page, px, LAYOUT_NAME_BASE, TEXT2);
        }
    }

    /// The critical band in small, from `x` on the name card's middle: a
    /// chip of CRIT with the warning flag's "!" in CRIT_INK.
    fn crit_chip(&mut self, x: f32) {
        let y = (CARD_Y + (CARD_H - CRIT_NAME_CHIP_H) / 2.0).round();
        let (w, h) = (CRIT_BAND_W, CRIT_NAME_CHIP_H);
        self.rrect(x, y, w, h, CRIT_NAME_CHIP_R, CRIT);
        let bx = x + (CRIT_BAND_W - EDGE_FLAG_W) / 2.0;
        bang(
            self.c,
            bx,
            y + EDGE_FLAG_RING,
            EDGE_FLAG_STEM_WARN,
            CRIT_INK,
        );
    }
}

/// What a slider is drawn from.
struct SliderLook<'a> {
    icon: char,
    value: &'a str,
    unit: &'a str,
    fraction: Option<f32>,
    held: bool,
    muted: bool,
}

// ---------------------------------------------------------------- forecast

/// One column of a forecast: an hour, or a day.
#[derive(Clone, Debug, PartialEq)]
pub struct ForecastColumn {
    /// "15:00", "3 PM", "Mon".
    pub label: String,
    pub icon: char,
    /// The temperature at the hour, or the day's high: "48°".
    pub temp: String,
    /// The day's low: "39°".
    pub low: Option<String>,
    /// The chance of rain, 0–1, when it is at least `forecast::RAIN_SHOWN`.
    pub rain: Option<f32>,
}

/// The next change in the weather, worded (`forecast::Change::words`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForecastNext {
    pub icon: char,
    /// "Rain from", "Snow", "Clearing by".
    pub head: String,
    /// "15:00", "tonight", "all day".
    pub tail: String,
    /// What a compact card says, over two lines: the weather to come
    /// and when ("Rain", "15:00"), or for how long ("Dry", "all day").
    pub compact: (String, String),
}

/// What a forecast widget shows. Columns are laid out for the widest
/// label and temperature they can have (`label_widest`, `temp_widest`),
/// never the ones now, so nothing moves as the forecast changes.
#[derive(Clone, Debug, PartialEq)]
pub struct ForecastView {
    pub show: crate::config::ForecastShow,
    /// The hours, the days or the three parts of the day, as `show`
    /// says; empty for `Next`, and for `NextParts` without all three.
    pub columns: Vec<ForecastColumn>,
    /// Also the compact card of every kind.
    pub next: Option<ForecastNext>,
    /// Every label a column can have at its widest: "88:00", the day
    /// names, or the parts' words.
    pub label_widest: Vec<String>,
    /// The widest temperature in the unit shown: "888°", "-88°".
    pub temp_widest: String,
    /// The widest times a compact card's second line is laid out for
    /// (`forecast::hour_widest`), with the one shown.
    pub compact_widest: Vec<String>,
    /// Every sentence the next change can be, in two parts, at the
    /// widest hour (`forecast::sentence_widest`): what `NextParts` lays
    /// its columns out beside.
    pub sentence_widest: Vec<(String, String)>,
    pub avail: Avail,
}

impl Pen<'_> {
    /// The forecast widget: columns of hours or days, or the next change
    /// in words; at compact width always the next change's icon and time.
    fn forecast(&mut self, x: f32, w: f32, cls: Class, f: &ForecastView, press: Press) {
        use crate::config::ForecastShow;
        let at = match &f.avail {
            Avail::NotSetUp => {
                let pin = icons::MAP_PIN_PLUS;
                self.setup_prompt(
                    x,
                    w,
                    cls,
                    pin,
                    tr!("Forecast"),
                    tr!("Add your town"),
                    tr!("Forecast"),
                );
                return;
            }
            Avail::Lost(at) => Some(at.as_str()),
            _ => None,
        };
        self.card(x, w, CARD, press);
        if at.is_some() {
            // As the weather card: the cloud with a slash, its name, and
            // why, in the words every card uses ("Lost 10:52"). An old
            // forecast's hours are past, so they are not shown.
            self.forecast_lost(x, w, cls, &f.avail);
            return;
        }
        let drawn = f.avail == Avail::Live
            && match (cls, f.show, &f.next) {
                (Class::Compact, _, Some(n)) => {
                    self.forecast_compact(x, w, n, &f.compact_widest);
                    true
                }
                (Class::Compact, _, None) => false,
                (_, ForecastShow::Next, Some(n)) => {
                    self.forecast_next(x, w, cls, n);
                    true
                }
                (_, ForecastShow::Next, None) => false,
                // The sentence and the parts where all of it fits, else
                // the sentence alone, as `Next` draws it.
                (_, ForecastShow::NextParts, Some(n)) => {
                    if !self.forecast_parts(x, w, f, n) {
                        self.forecast_next(x, w, cls, n);
                    }
                    true
                }
                (_, ForecastShow::NextParts, None) => false,
                _ if f.columns.is_empty() => false,
                (_, show, next) => {
                    let days = show == ForecastShow::Days;
                    // Not even one column fits: the compact form.
                    self.forecast_columns(x, w, f, days)
                        || next.as_ref().is_some_and(|n| {
                            self.forecast_compact(x, w, n, &f.compact_widest);
                            true
                        })
                }
            };
        if !drawn {
            let words = tr!("No forecast yet");
            self.forecast_quiet(x, w, cls, (words, words, ""), DASHES);
        }
    }

    /// An old forecast: the cloud with a slash, "Forecast" (its name, in
    /// TEXT3, as a lost reading keeps its name) over why, "Lost 10:52" or
    /// "Lost", in TEXT2; compact, the icon and the word alone. No old
    /// number is kept: its hours are past.
    fn forecast_lost(&mut self, x: f32, w: f32, cls: Class, avail: &Avail) {
        let glyph = icons::CLOUD_SLASH;
        let mid = CARD_Y + CARD_H / 2.0;
        let why: Vec<_> = self
            .why(avail)
            .into_iter()
            .map(|t| (t.clone(), t, LABEL))
            .collect();
        let (isz, x0, gap) = match cls {
            Class::Compact => (ICON_SMALL, 0.0, ICON_GAP),
            Class::Medium => (ICON_MEDIUM, x + PAD, 8.0),
            Class::Hero => (ICON_HERO, x + PAD + 4.0, 10.0),
        };
        if cls == Class::Compact {
            let room = w - PAD - isz - gap;
            match self.first_fit(Face::Word, &why, room) {
                Some((t, _, tw)) => {
                    let x0 = (x + (w - (isz + gap + tw)) / 2.0).floor();
                    let base = (mid + LABEL.size * 0.35).round();
                    self.icon(false, glyph, isz, x0 + isz / 2.0, mid, TEXT3);
                    self.text(Face::Word, &LABEL, &t, x0 + isz + gap, base, TEXT2);
                }
                None => {
                    self.icon(false, glyph, isz, x + w / 2.0, mid, TEXT3);
                }
            }
            return;
        }
        self.icon(false, glyph, isz, x0 + isz / 2.0, mid, TEXT3);
        let dx = x0 + isz + gap;
        let room = x + w - PAD - dx;
        let name_st = if cls == Class::Hero { TITLE } else { BODY };
        let name = self.fit(Face::Word, &name_st, tr!("Forecast"), room);
        self.text(Face::Word, &name_st, &name, dx, BASE_LINE1, TEXT3);
        if let Some((t, _, _)) = self.first_fit(Face::Word, &why, room) {
            self.text(Face::Word, &LABEL, &t, dx, BASE_LINE2 - 1.0, TEXT2);
        }
    }

    /// No forecast to show: the cloud with a slash and plain words, as the
    /// weather card says it. `words` is the hero line and the medium's two
    /// lines; `short` is what a compact card shows beside the icon.
    fn forecast_quiet(
        &mut self,
        x: f32,
        w: f32,
        cls: Class,
        words: (&str, &str, &str),
        short: &str,
    ) {
        let glyph = icons::CLOUD_SLASH;
        let mid = CARD_Y + CARD_H / 2.0;
        match cls {
            Class::Compact => {
                let s = NUM_SECOND_SMALL;
                let tw = self.measure(Face::Num, &s, short);
                let total = ICON_SMALL + ICON_GAP + tw;
                if total <= w - PAD {
                    let x0 = (x + (w - total) / 2.0).floor();
                    let base = (mid + s.size * 0.35).round();
                    self.icon(false, glyph, ICON_SMALL, x0 + ICON_SMALL / 2.0, mid, TEXT3);
                    self.text(
                        Face::Num,
                        &s,
                        short,
                        x0 + ICON_SMALL + ICON_GAP,
                        base,
                        TEXT3,
                    );
                } else {
                    self.icon(false, glyph, ICON_SMALL, x + w / 2.0, mid, TEXT3);
                }
            }
            Class::Medium => {
                let x0 = x + PAD;
                self.icon(
                    false,
                    glyph,
                    ICON_MEDIUM,
                    x0 + ICON_MEDIUM / 2.0,
                    mid,
                    TEXT3,
                );
                let dx = x0 + ICON_MEDIUM + 8.0;
                let room = x + w - PAD - dx;
                let (l1, l2) = (words.1, words.2);
                if l2.is_empty() {
                    let l1 = self.fit(Face::Word, &BODY, l1, room);
                    self.text(Face::Word, &BODY, &l1, dx, 32.0, TEXT2);
                } else {
                    let l1 = self.fit(Face::Word, &BODY, l1, room);
                    self.text(Face::Word, &BODY, &l1, dx, BASE_LINE1, TEXT3);
                    let l2 = self.high_low(l2, room);
                    self.text(Face::Word, &BODY, &l2, dx, BASE_LINE2 - 1.0, TEXT3);
                }
            }
            Class::Hero => {
                let x0 = x + PAD + 4.0;
                self.icon(false, glyph, ICON_HERO, x0 + ICON_HERO / 2.0, mid, TEXT3);
                let dx = x0 + ICON_HERO + 10.0;
                let room = x + w - PAD - dx;
                // "Forecast from 9:30" whole, or "No forecast yet" fitted.
                let line = if self.measure(Face::Word, &TITLE, words.0) <= room {
                    words.0.to_string()
                } else {
                    self.fit(Face::Word, &TITLE, tr!("No forecast"), room)
                };
                let c = if words.2.is_empty() { TEXT2 } else { TEXT3 };
                self.text(Face::Word, &TITLE, &line, dx, 33.0, c);
            }
        }
    }

    /// A compact forecast, over two lines: the weather to come, and under
    /// it the icon and when ("Rain" over "15:00", "Dry" over "18:00"), or
    /// for how long ("Rain" over "all day"). A bare icon and "15:00" said
    /// neither what nor whether it starts or stops (critique round seven).
    /// The second line at the largest step that holds the widest time
    /// (and the one shown) beside the icon; narrower, the two lines
    /// without the icon. Where the word cannot fit (a 72 px zone and
    /// "Storms"), the icon says what over the time, as before; the
    /// narrowest card shows the icon alone. The first line is centred on
    /// its own, so its width moves nothing.
    fn forecast_compact(&mut self, x: f32, w: f32, n: &ForecastNext, widest: &[String]) {
        let room = w - PAD;
        let (head, tail) = (&n.compact.0, &n.compact.1);
        let face_of = |t: &str| {
            if t.chars().any(|c| c.is_ascii_digit()) {
                Face::Num
            } else {
                Face::Word
            }
        };
        let tails: Vec<&String> = widest.iter().chain([tail]).collect();
        let wide = |pen: &mut Self, s: &TextStyle| {
            tails
                .iter()
                .map(|t| pen.measure(face_of(t), s, t))
                .fold(0.0, f32::max)
        };
        let mid = CARD_Y + CARD_H / 2.0;
        let cx = x + w / 2.0;
        let base2 = BASE_LINE2;
        if self.measure(Face::Word, &BODY, head) <= room {
            for s in [NUM_SECOND_TIGHT, NUM_SECOND_SMALL, LABEL] {
                let tw = wide(self, &s);
                let total = ICON_SMALL + ICON_GAP + tw;
                if total <= room {
                    self.text_c(Face::Word, &BODY, head, cx, FORECAST_COMPACT_BASE, TEXT);
                    let x0 = (x + (w - total) / 2.0).floor();
                    let cy = fig_mid(&s, base2);
                    self.icon(false, n.icon, ICON_SMALL, x0 + ICON_SMALL / 2.0, cy, TEXT2);
                    let tx = x0 + ICON_SMALL + ICON_GAP;
                    self.text(face_of(tail), &s, tail, tx, base2, TEXT);
                    return;
                }
            }
            if wide(self, &LABEL) <= room {
                self.text_c(Face::Word, &BODY, head, cx, FORECAST_COMPACT_BASE, TEXT);
                self.text_c(face_of(tail), &LABEL, tail, cx, base2, TEXT);
                return;
            }
        }
        let s = NUM_SECOND_SMALL;
        if wide(self, &s) <= room {
            self.icon(false, n.icon, ICON_SMALL, cx, CARD_Y + 9.5, TEXT2);
            self.text_c(face_of(tail), &s, tail, cx, base2, TEXT);
        } else {
            self.icon(false, n.icon, ICON_SMALL, cx, mid, TEXT2);
        }
    }

    /// The next change in words: on a hero card one line, the icon and the
    /// sentence centred; on a medium card the icon and two lines ("Rain
    /// from" / "15:00"). The time is never cut.
    fn forecast_next(&mut self, x: f32, w: f32, cls: Class, n: &ForecastNext) {
        let mid = CARD_Y + CARD_H / 2.0;
        let tail_face = if n.tail.chars().any(|c| c.is_ascii_digit()) {
            Face::Num
        } else {
            Face::Word
        };
        if cls == Class::Hero {
            let room = w - 2.0 * PAD;
            let gap = 10.0;
            for s in [TITLE_BIG, TITLE] {
                let hw = self.measure(Face::Word, &s, &n.head);
                let space = self.measure(Face::Word, &s, " ");
                let tw = self.measure(tail_face, &s, &n.tail);
                let total = ICON_HERO + gap + hw + space + tw;
                if total <= room || s == TITLE {
                    let x0 = (x + ((w - total) / 2.0).max(PAD)).round();
                    let base = (mid + s.size * 0.35).round();
                    let cy = base - s.size * 0.35;
                    self.icon(false, n.icon, ICON_HERO, x0 + ICON_HERO / 2.0, cy, TEXT2);
                    let tx = x0 + ICON_HERO + gap;
                    let head = self.fit(Face::Word, &s, &n.head, x + w - PAD - tx - space - tw);
                    let hw = self.text(Face::Word, &s, &head, tx, base, TEXT);
                    self.text(tail_face, &s, &n.tail, tx + hw + space, base, TEXT);
                    return;
                }
            }
        }
        // Medium: the sentence on one line at `TITLE` when it fits ("Dry
        // all day"), centred as a news card's single line; else two lines
        // at the strip's smallest size, as the weather card's words ("Rain
        // from" / "15:00"): a larger first line would touch the second.
        let x0 = x + PAD;
        self.icon(
            false,
            n.icon,
            ICON_MEDIUM,
            x0 + ICON_MEDIUM / 2.0,
            mid,
            TEXT2,
        );
        let dx = x0 + ICON_MEDIUM + 8.0;
        let room = x + w - PAD - dx;
        let space = self.measure(Face::Word, &TITLE, " ");
        let hw = self.measure(Face::Word, &TITLE, &n.head);
        if hw + space + self.measure(tail_face, &TITLE, &n.tail) <= room {
            let base = (mid + TITLE.size * 0.35).round();
            self.text(Face::Word, &TITLE, &n.head, dx, base, TEXT);
            self.text(tail_face, &TITLE, &n.tail, dx + hw + space, base, TEXT);
            return;
        }
        let head = self.fit(Face::Word, &BODY, &n.head, room);
        self.text(Face::Word, &BODY, &head, dx, FORECAST_BASE1, TEXT);
        if self.measure(tail_face, &LABEL, &n.tail) <= room {
            self.text(tail_face, &LABEL, &n.tail, dx, BASE_LINE2 - 1.0, TEXT);
        }
    }

    /// Columns of hours or days, each the same width whatever it holds:
    /// as many as fit, spread over the card. False when not even one
    /// fits, so the caller draws the compact form.
    fn forecast_columns(&mut self, x: f32, w: f32, f: &ForecastView, days: bool) -> bool {
        let label_face = if days { Face::Word } else { Face::Num };
        let (num, low_st) = (NUM_SECOND_SMALL, NUM_SECOND_SMALL);
        let widest = |pen: &mut Self, face: Face, s: &TextStyle, texts: &[&str]| {
            texts
                .iter()
                .map(|t| pen.measure(face, s, t))
                .fold(0.0, f32::max)
        };
        let mut labels: Vec<&str> = f.label_widest.iter().map(String::as_str).collect();
        labels.extend(f.columns.iter().map(|c| c.label.as_str()));
        let mut temps: Vec<&str> = vec![f.temp_widest.as_str()];
        temps.extend(f.columns.iter().map(|c| c.temp.as_str()));
        let mut lows: Vec<&str> = vec![f.temp_widest.as_str()];
        lows.extend(f.columns.iter().filter_map(|c| c.low.as_deref()));
        let label_w = widest(self, label_face, &LABEL, &labels);
        let temp_w = widest(self, Face::Num, &num, &temps);
        // The figures' line at its widest: what the rain bar runs under.
        let figures_w = if days {
            temp_w + FORECAST_LOW_GAP + widest(self, Face::Num, &low_st, &lows)
        } else {
            ICON_SMALL + FORECAST_ICON_GAP + temp_w
        };
        let content_w = if days {
            (label_w + ICON_GAP + ICON_SMALL).max(figures_w)
        } else {
            label_w.max(figures_w)
        };
        let block = content_w;
        let left = x + PAD;
        let inner = w - 2.0 * PAD;
        let fit = ((inner + FORECAST_COL_GAP) / (block + FORECAST_COL_GAP)).floor() as usize;
        let n = fit.min(f.columns.len());
        if n == 0 {
            return false;
        }
        let slot = inner / n as f32;
        let base1 = FORECAST_BASE1;
        let row1_mid = base1 - LABEL.size * 0.35;
        let base2 = BASE_LINE2 - 1.0;
        let wet = f.columns.iter().position(|c| c.rain.is_some());
        for (i, col) in f.columns.iter().take(n).enumerate() {
            let cx = (left + i as f32 * slot + (slot - block) / 2.0).round();
            if let Some(rain) = col.rain {
                let figures_end = cx - slot + (content_w + figures_w) / 2.0;
                let from = if i == 0 {
                    x + FORECAST_DROP_EDGE
                } else {
                    figures_end
                };
                let key = (wet == Some(i)).then_some(from);
                self.rain_bar(cx, content_w, figures_w, rain, key);
            }
            // Each line centred in the column's fixed box: the box never
            // moves, and the words in it sit together.
            let centred = |row: f32| (cx + (content_w - row) / 2.0).round();
            if days {
                let lw = self.measure(label_face, &LABEL, &col.label);
                let tw = self.measure(Face::Num, &num, &col.temp);
                let x1 = centred(lw + ICON_GAP + ICON_SMALL);
                self.text(label_face, &LABEL, &col.label, x1, base1, TEXT2);
                let ix = x1 + lw + ICON_GAP + ICON_SMALL / 2.0;
                self.icon(false, col.icon, ICON_SMALL, ix, row1_mid, TEXT2);
                let low = col.low.as_deref().unwrap_or_default();
                let low_w = self.measure(Face::Num, &low_st, low);
                let x2 = centred(tw + FORECAST_LOW_GAP + low_w);
                self.text(Face::Num, &num, &col.temp, x2, base2, TEXT);
                let lx = x2 + tw + FORECAST_LOW_GAP;
                self.text(Face::Num, &low_st, low, lx, base2, TEXT2);
            } else {
                self.forecast_column_body(cx, content_w, col, (label_face, &LABEL), &num);
            }
        }
        true
    }

    /// An hour or a part of the day in its column's fixed box from `cx`,
    /// `content_w` wide: its label (in `label`'s face and style, TEXT2)
    /// over the icon and the temperature (`num`), each line centred in
    /// the box, so the box never moves and the words in it sit together.
    fn forecast_column_body(
        &mut self,
        cx: f32,
        content_w: f32,
        col: &ForecastColumn,
        label: (Face, &TextStyle),
        num: &TextStyle,
    ) {
        let (label_face, label_st) = label;
        let centred = |row: f32| (cx + (content_w - row) / 2.0).round();
        let text = self.fit(label_face, label_st, &col.label, content_w);
        let lw = self.measure(label_face, label_st, &text);
        self.text(
            label_face,
            label_st,
            &text,
            centred(lw),
            FORECAST_BASE1,
            TEXT2,
        );
        let base2 = BASE_LINE2 - 1.0;
        let tw = self.measure(Face::Num, num, &col.temp);
        let x2 = centred(ICON_SMALL + FORECAST_ICON_GAP + tw);
        let cy = fig_mid(num, base2);
        self.icon(
            false,
            col.icon,
            ICON_SMALL,
            x2 + ICON_SMALL / 2.0,
            cy,
            TEXT2,
        );
        let tx = x2 + ICON_SMALL + FORECAST_ICON_GAP;
        self.text(Face::Num, num, &col.temp, tx, base2, TEXT);
    }

    /// The next change in words at the left and three columns for the
    /// parts of the day beside it, like the hours' columns: the part's
    /// name over its icon and temperature, the rain bar under them. Laid
    /// out for the widest sentence, part name and temperature there can
    /// be, never the ones now, so nothing moves as they change. The
    /// largest step that fits: the sentence on one line at `TITLE`, names
    /// at `LABEL` and temperatures at `NUM_SECOND_SMALL`; the sentence on
    /// one line at `LABEL`, temperatures at `NUM_SECOND_NAMED`; then the
    /// sentence over two lines as the `next` card's medium form ("Rain
    /// from" / "15:00"), from `forecast::PARTS_LEAST_WIDTH`. Every word
    /// at `TEXT_FLOOR` or over it. False when even that does not fit, or
    /// the parts are not all there: the caller draws the sentence alone.
    fn forecast_parts(&mut self, x: f32, w: f32, f: &ForecastView, n: &ForecastNext) -> bool {
        if f.columns.len() != crate::forecast::PART_SLOTS {
            return false;
        }
        let face_of = |t: &str| {
            if t.chars().any(|c| c.is_ascii_digit()) {
                Face::Num
            } else {
                Face::Word
            }
        };
        // (the sentence's style, over two lines, the temperatures' style)
        let steps = [
            (TITLE, false, NUM_SECOND_SMALL),
            (LABEL, false, NUM_SECOND_NAMED),
            (LABEL, true, NUM_SECOND_NAMED),
        ];
        let label = LABEL;
        let inner = w - 2.0 * PAD;
        let sentences: Vec<(&str, &str)> = f
            .sentence_widest
            .iter()
            .map(|(h, t)| (h.as_str(), t.as_str()))
            .chain([(n.head.as_str(), n.tail.as_str())])
            .collect();
        let labels: Vec<&str> = f
            .label_widest
            .iter()
            .chain(f.columns.iter().map(|c| &c.label))
            .map(String::as_str)
            .collect();
        let temps: Vec<&str> = std::iter::once(&f.temp_widest)
            .chain(f.columns.iter().map(|c| &c.temp))
            .map(String::as_str)
            .collect();
        for (sent, two_lines, num) in steps {
            let space = self.measure(Face::Word, &sent, " ");
            let sentence_w = sentences
                .iter()
                .map(|(h, t)| {
                    let tw = self.measure(face_of(t), &sent, t);
                    if two_lines {
                        self.measure(Face::Word, &BODY, h).max(tw)
                    } else {
                        self.measure(Face::Word, &sent, h) + space + tw
                    }
                })
                .fold(0.0, f32::max);
            let label_w = labels
                .iter()
                .map(|l| self.measure(Face::Word, &label, l))
                .fold(0.0, f32::max);
            let temp_w = temps
                .iter()
                .map(|t| self.measure(Face::Num, &num, t))
                .fold(0.0, f32::max);
            let figures_w = ICON_SMALL + FORECAST_ICON_GAP + temp_w;
            let content_w = label_w.max(figures_w);
            let block = content_w;
            let slots = crate::forecast::PART_SLOTS as f32;
            let columns = slots * block + (slots - 1.0) * FORECAST_COL_GAP;
            if sentence_w + FORECAST_PARTS_GAP + columns > inner {
                continue;
            }
            let x0 = x + PAD;
            if two_lines {
                self.text(Face::Word, &BODY, &n.head, x0, FORECAST_BASE1, TEXT);
                let base2 = BASE_LINE2 - 1.0;
                self.text(face_of(&n.tail), &sent, &n.tail, x0, base2, TEXT);
            } else {
                let mid = CARD_Y + CARD_H / 2.0;
                let base = (mid + sent.size * 0.35).round();
                let hw = self.text(Face::Word, &sent, &n.head, x0, base, TEXT);
                let tx = x0 + hw + space;
                self.text(face_of(&n.tail), &sent, &n.tail, tx, base, TEXT);
            }
            // The columns spread over the room right of the widest
            // sentence, each centred in its share.
            let left = x0 + sentence_w + FORECAST_PARTS_GAP;
            let slot = (x + w - PAD - left) / slots;
            let wet = f.columns.iter().position(|c| c.rain.is_some());
            for (i, col) in f.columns.iter().enumerate() {
                let cx = (left + i as f32 * slot + (slot - block) / 2.0).round();
                if let Some(rain) = col.rain {
                    let figures_end = cx - slot + (content_w + figures_w) / 2.0;
                    let from = if i == 0 { x0 + sentence_w } else { figures_end };
                    let key = (wet == Some(i)).then_some(from);
                    self.rain_bar(cx, content_w, figures_w, rain, key);
                }
                self.forecast_column_body(cx, content_w, col, (Face::Word, &label), &num);
            }
            return true;
        }
        false
    }

    /// A column's chance of rain: a bar under its figures (`figures_w`
    /// wide, centred in the column's box from `cx`, `content_w` wide),
    /// filled from the left on a fixed 0–100 % scale. The first bar on a
    /// card has the bars' key before it, a drop, its foot on the bars'
    /// last row: it stands in the gap before the column, from `key` on
    /// (where the dry column before it, or the card's edge, ends), and
    /// where the gap is too narrow the bar starts after it.
    fn rain_bar(&mut self, cx: f32, content_w: f32, figures_w: f32, rain: f32, key: Option<f32>) {
        let (y, h) = (FORECAST_RAIN_Y, FORECAST_RAIN_H);
        let mut bx = (cx + (content_w - figures_w) / 2.0).round();
        let end = bx + figures_w;
        if let Some(from) = key {
            let half = FORECAST_DROP_INK / 2.0;
            let dx = (bx - FORECAST_DROP_INSET).max((from + half).ceil());
            self.icon(false, icons::DROP, FORECAST_DROP, dx, y + h - 5.0, TEXT2);
            bx = bx.max(dx + half + 2.0);
        }
        let (w, r) = (end - bx, h / 2.0);
        self.rrect(bx, y, w, h, r, TRACK);
        let fw = (w * rain.clamp(0.0, 1.0)).max(h);
        self.rrect(bx, y, fw, h, r, FILL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind of card a mark can be on, with readings, lost and before
    /// the first, in both clocks: with a reading, at widths from 61 px,
    /// nothing the card shows comes within a clear pixel of the tap's
    /// corner or the hold's bar, and (at the common widths) what it shows
    /// is drawn as without them. But for a clock that fills its card or
    /// runs over it (up to 97 px, and at 150 and 311 to 315 with AM or PM),
    /// its words over the marks. Lost or with no reading, at the common
    /// widths.
    #[test]
    fn nothing_on_a_card_touches_its_marks() {
        use crate::layout::{Bind, bind_page};
        use crate::signal::{Signals, Unit, Value};
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let num = |v: f64, u| Value::Number(v, u);
        let text = |t: &str| Value::Text(t.into());
        let readings = [
            ("cpu.temp", num(46.1, Unit::Celsius)),
            ("cpu.load", num(6.0, Unit::Percent)),
            ("mem.used", num(38.0, Unit::Percent)),
            ("net.down", num(888e3, Unit::BytesPerSecond)),
            ("net.up", num(888e3, Unit::BytesPerSecond)),
            ("weather.temp", num(14.4, Unit::Celsius)),
            ("weather.condition", text("Cloudy")),
            ("weather.high", num(16.0, Unit::Celsius)),
            ("weather.low", num(9.0, Unit::Celsius)),
            ("news.title", text("Harbour ferry returns to the island")),
            ("news.link", text("https://example.org")),
            ("news.source", text("Harbour Gazette")),
            ("news.age", num(720.0, Unit::None)),
            ("media.title", text("Weird Fishes / Arpeggi")),
            ("media.artist", text("Radiohead")),
            ("media.status", text("playing")),
            ("media.position", num(97.0, Unit::None)),
            ("media.length", num(318.0, Unit::None)),
        ];
        let (mut live, mut lost) = (Signals::new(), Signals::new());
        for (name, v) in readings {
            live.set_at(name, v.clone(), 1000.0);
            lost.set_at(name, v, 1000.0);
            if !name.starts_with("media") {
                lost.forget(name, 280.0);
            }
        }
        let none = Signals::new();
        let temp = "type = \"value\"\nlabel = \"CPU\"\nsignal = \"cpu.temp\"\nwarn = 75\n";
        let two = format!("{temp}second = \"cpu.load\"\nsecond_label = \"load\"\n");
        let cards = [
            "type = \"clock\"\n",
            temp,
            &two,
            "type = \"value\"\nlabel = \"Memory\"\nsignal = \"mem.used\"\n",
            "type = \"rate\"\nlabel = \"Net\"\ndown = \"net.down\"\nup = \"net.up\"\n",
            "type = \"value\"\nlabel = \"Weather\"\nsignal = \"weather.temp\"\n",
            "type = \"forecast\"\n",
            "type = \"media\"\n",
            "type = \"news\"\n",
            "type = \"key\"\nicon = \"globe-simple\"\nlabel = \"Browser\"\nsub = \"Console\"\n",
        ];
        let own = "tap = { open = \"~\" }\nhold = { open = \"~\" }\n";
        let blank = |raised: bool| {
            if raised {
                WidgetView::Key {
                    icon: None,
                    label: None,
                    sub: None,
                    set_up: true,
                }
            } else {
                WidgetView::Clock {
                    time: String::new(),
                    meridiem: None,
                    weekday: String::new(),
                    weekday_short: String::new(),
                    date: String::new(),
                    date_short: String::new(),
                }
            }
        };
        const COMMON: [u32; 12] = [106, 107, 110, 124, 128, 138, 192, 196, 200, 332, 428, 640];
        let mut touched = Vec::new();
        for (state, signals) in [("live", &live), ("lost", &lost), ("none", &none)] {
            for card in cards {
                let stepped = (320..=640).step_by(8).chain([332, 428]);
                for width in (61..320u32).chain(stepped) {
                    for (clock, at) in [
                        ("24h", "2026-11-25T10:53[UTC]"),
                        ("12h", "2026-05-06T22:58[UTC]"),
                    ] {
                        // Only a clock is much wider on a 12-hour clock.
                        if clock == "24h" && !card.contains("clock") {
                            continue;
                        }
                        let config = crate::config::Config::parse(&format!(
                            "[settings]\nclock = \"{clock}\"\ntemperature = \"fahrenheit\"\n\
                             [[page]]\nname = \"P\"\n[[page.widget]]\n{card}width = {width}\n{own}"
                        ))
                        .unwrap();
                        let now: jiff::Zoned = at.parse().unwrap();
                        let ctx = Bind {
                            signals,
                            settings: &config.settings,
                            weather: true,
                            news: true,
                            now: &now,
                            mono: 1000.0,
                            marquee: None,
                            music: None,
                            art: &[],
                        };
                        let zone = bind_page(&config.pages[0].widgets, &ctx).remove(0);
                        assert!(has_hold_mark(&zone), "{state} {card} at {width}");
                        let tapped = has_tap_mark(&zone);
                        let raised = matches!(
                            zone.view,
                            WidgetView::Key { .. }
                                | WidgetView::OpenMusic
                                | WidgetView::News {
                                    avail: Avail::Live,
                                    ..
                                }
                        );
                        // The same card with nothing on it but its marks.
                        let empty = Zone {
                            view: blank(raised),
                            ..zone.clone()
                        };
                        let bare = Zone {
                            taps: false,
                            holds: None,
                            ..zone.clone()
                        };
                        let got = r.render_row(&[zone], None, width, false);
                        let bare = r.render_row(&[bare], None, width, false);
                        let want = r.render_row(&[empty], None, width, false);
                        let same = |x: u32, y: u32| got.pixel(x, y) == want.pixel(x, y);
                        let (left, right) = (CARD_INSET as u32, width - CARD_INSET as u32);
                        let (top, leg) = (CARD_Y as u32, TAP_MARK as u32);
                        let corner =
                            (0..=leg).all(|i| (0..=leg - i).all(|j| same(right - 1 - i, top + j)));
                        let bar = (left..=left + HOLD_MARK_W as u32)
                            .all(|x| (top..top + CARD_H as u32).all(|y| same(x, y)));
                        if (tapped && !corner) || !bar {
                            touched.push((state, card, width));
                        }
                        // Outside the marks, the card as without them.
                        let marked = |x: u32, y: u32| {
                            x <= left + HOLD_MARK_W as u32
                                || (right - 1).saturating_sub(x) + y.saturating_sub(top) <= leg
                        };
                        if state == "live" && COMMON.contains(&width) {
                            for (x, y) in (0..width).flat_map(|x| (0..HEIGHT).map(move |y| (x, y)))
                            {
                                assert!(
                                    marked(x, y) || got.pixel(x, y) == bare.pixel(x, y),
                                    "{card} at {width}: {x}, {y}"
                                );
                            }
                        }
                    }
                }
            }
        }
        for (state, card, width) in touched {
            let full = card.contains("clock") && (width <= 97 || matches!(width, 150 | 311..=315));
            let quiet = state != "live" && !COMMON.contains(&width);
            assert!(full || quiet, "{state} {card} at {width}");
        }
    }

    /// A key's second line is the owner's own words: only where they say
    /// what a hold does is the mark left out, and only where the line is
    /// drawn (a hero key with a label).
    #[test]
    fn words_that_name_the_hold_stand_for_its_mark() {
        let key = |width, label: &str, sub: &str| Zone {
            width,
            view: WidgetView::Key {
                icon: None,
                label: Some(label.into()),
                sub: Some(sub.into()),
                set_up: true,
            },
            opens_settings: false,
            taps: true,
            holds: Some("Next track".into()),
        };
        let says = "Hold for a new window";
        assert!(!has_hold_mark(&key(312, "Browser", says)));
        assert!(!has_hold_mark(&key(312, "Browser", "New window: hold")));
        assert!(has_hold_mark(&key(200, "Browser", says)), "not drawn");
        assert!(has_hold_mark(&key(312, "", says)), "not drawn");
        assert!(has_hold_mark(&key(312, "Steam", "Console")));
        assert!(has_hold_mark(&key(312, "Tent", "Threshold")));
        let quiet = Zone {
            holds: None,
            ..key(312, "Steam", "Console")
        };
        assert!(!has_hold_mark(&quiet));
    }

    /// "Tap to open music" fills under a hold as every key does: with a
    /// hold of its own (default Home's skips a track) it was the one card
    /// that showed nothing on the way.
    #[test]
    fn an_idle_music_card_fills_under_a_hold() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let zone = Zone {
            width: 196,
            view: WidgetView::OpenMusic,
            opens_settings: false,
            taps: true,
            holds: Some("Next track".into()),
        };
        let mut at = |hold| {
            let touch = Touch {
                zone: 0,
                part: None,
                hold,
                at: 100.0,
            };
            let c = r.render_row(std::slice::from_ref(&zone), Some(touch), 196, false);
            (c.pixel(12, 40), c.pixel(180, 40))
        };
        let (pressed, held) = (at(None), at(Some(0.6)));
        assert_ne!(pressed.0, held.0, "filled at the left");
        assert_eq!(pressed.1, held.1, "not yet at the right");
    }

    /// The words for a hold, as drawn, on an armed card at every severity
    /// and for every accent preset: 4.5:1 or better on the fill.
    #[test]
    fn a_holds_words_read_on_the_fill_as_drawn() {
        use crate::theme::contrast;
        for (_, accent) in crate::theme::ACCENT_PRESETS {
            let mut r = Renderer::new(
                Theme::new(Some(accent)),
                crate::fonts::FontChoice::default().load(),
            );
            for severity in [Severity::Ok, Severity::Warn, Severity::Crit] {
                let zone = Zone {
                    width: 200,
                    view: WidgetView::Value {
                        icon: icons::CPU,
                        reading: Reading {
                            name: "CPU".into(),
                            value: "199°".into(),
                            unit: String::new(),
                            severity,
                            avail: Avail::Live,
                            bar: None,
                            widest: ("199°".into(), String::new()),
                        },
                        limit: None,
                        second: None,
                        second_icon: icons::GAUGE,
                    },
                    opens_settings: false,
                    taps: false,
                    holds: Some("Next track".into()),
                };
                let touch = Touch {
                    zone: 0,
                    part: None,
                    hold: Some(1.0),
                    at: 30.0,
                };
                let c = r.render_row(&[zone], Some(touch), 200, false);
                // Inside the card's outline: the fill at a bare spot, and
                // the words, whose cores are the furthest from it.
                let fill = c.pixel(30, 26);
                let best = (12..188)
                    .flat_map(|x| (12..42).map(move |y| (x, y)))
                    .map(|(x, y)| contrast(c.pixel(x, y), fill))
                    .fold(0.0, f32::max);
                assert!(best >= 4.5, "{accent:?} {severity:?}: {best}");
            }
        }
    }

    /// The words for a hold: none until it is no tap, there to the end,
    /// whole, at the floor or over, on the card, and on the side away from
    /// the finger (clear of it on the wider cards).
    #[test]
    fn a_filling_card_says_what_its_hold_does() {
        use crate::text::drawn;
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let key = WidgetView::Key {
            icon: Some(icons::PAUSE),
            label: Some("Browser".into()),
            sub: None,
            set_up: true,
        };
        let mut said = |view: &WidgetView, width: u32, at: f32, hold, says: &str| {
            let zone = Zone {
                width,
                view: view.clone(),
                opens_settings: false,
                taps: true,
                holds: Some(says.into()),
            };
            let touch = Touch {
                zone: 0,
                part: None,
                hold: Some(hold),
                at,
            };
            drawn::take();
            r.render_row(&[zone], Some(touch), width, false);
            drawn::take()
        };
        let joined = |d: &[drawn::Drawn]| {
            let words: Vec<&str> = d.iter().map(|d| d.text.as_str()).collect();
            words.join(" ")
        };
        for view in [&key, &WidgetView::OpenMusic] {
            for says in ["Next track", "Play or pause", "Next headline", "Stop music"] {
                for width in [107, 128, 200, 312, 640] {
                    let before = said(view, width, 20.0, HOLD_WORDS_AT - 0.02, says);
                    assert_ne!(joined(&before), says, "{width}: too soon");
                    for at in [6.0, width as f32 / 3.0, width as f32 - 6.0] {
                        let d = said(view, width, at, HOLD_WORDS_AT, says);
                        assert_eq!(joined(&d), says, "{width} at {at}");
                        assert_eq!(d, said(view, width, at, 1.0, says), "to the end");
                        for w in &d {
                            assert!(w.size >= LABEL.size, "{w:?}");
                            assert!(w.x >= CARD_INSET + PAD - 1.0, "{width}: {w:?}");
                            let right = width as f32 - CARD_INSET - PAD + 1.0;
                            assert!(w.x + w.w <= right, "{width}: {w:?}");
                            if width >= 200 {
                                let clear =
                                    w.x >= at + FINGER_HALF - 1.0 || w.x + w.w <= at - FINGER_HALF;
                                assert!(clear, "{width} at {at}: {w:?}");
                            }
                        }
                    }
                }
            }
        }
        // Long names are cut, never run off; a key with no room for a word
        // keeps its glyph.
        let d = said(&key, 128, 20.0, 1.0, "Open documentation.example.org");
        assert!(joined(&d).starts_with("Open docu"), "{d:?}");
        assert!(d.iter().all(|w| w.x + w.w <= 118.0), "{d:?}");
        assert!(said(&key, 40, 20.0, 1.0, "Next track").is_empty());
        // Its own second line says it: that stays.
        let says_it = WidgetView::Key {
            icon: None,
            label: Some("Browser".into()),
            sub: Some("Hold for a new window".into()),
            set_up: true,
        };
        let d = said(&says_it, 312, 20.0, 1.0, "Run firefox");
        assert_eq!(joined(&d), "Browser Hold for a new window");
    }

    /// A `next-parts` forecast in the clock format and unit, its values
    /// short: the layout must not depend on them.
    fn parts_view(clock: crate::config::ClockFormat, fahrenheit: bool) -> ForecastView {
        use crate::forecast::{self, Part};
        let col = |p: Part| ForecastColumn {
            label: p.word().into(),
            icon: icons::CLOUD,
            temp: "9°".into(),
            low: None,
            rain: None,
        };
        ForecastView {
            show: crate::config::ForecastShow::NextParts,
            columns: forecast::parts(13).map(col).to_vec(),
            next: None,
            label_widest: Part::words().map(String::from).collect(),
            temp_widest: if fahrenheit { "888°" } else { "-88°" }.into(),
            compact_widest: forecast::hour_widest(clock),
            sentence_widest: forecast::sentence_widest(clock),
            avail: Avail::Live,
        }
    }

    /// The least zone the parts show in, for the widest clock and unit,
    /// and the label size each step uses: 444 px on Home holds them.
    #[test]
    fn the_parts_show_from_their_least_width() {
        use crate::config::ClockFormat;
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        let next = ForecastNext {
            icon: icons::CLOUD,
            head: "Dry".into(),
            tail: "all day".into(),
            compact: ("Dry".into(), "all day".into()),
        };
        let least = |p: &mut Pen, clock, f| {
            let view = parts_view(clock, f);
            (300..=640)
                .find(|zone| p.forecast_parts(0.0, *zone as f32 - 2.0 * CARD_INSET, &view, &next))
                .expect("fits on the strip")
        };
        let widest = [ClockFormat::H12, ClockFormat::H24]
            .into_iter()
            .flat_map(|clock| [true, false].map(|f| (clock, f)))
            .map(|(clock, f)| least(&mut p, clock, f))
            .max()
            .unwrap();
        assert_eq!(
            widest,
            crate::forecast::PARTS_LEAST_WIDTH,
            "the least zone, as DESIGN.md says"
        );
        assert!(widest <= 444, "Home's 444 px zone holds them");
        // Two parts are not shown as parts.
        let mut two = parts_view(ClockFormat::H24, false);
        two.columns.pop();
        assert!(!p.forecast_parts(0.0, 636.0, &two, &next));
    }

    /// A compact forecast says what comes over when: "Rain" over "15:00",
    /// never a bare time, from a 106 px zone in either clock (critique
    /// round seven), the time under the word and neither cut.
    #[test]
    fn a_compact_forecast_says_what_comes_over_when() {
        use crate::config::ClockFormat;
        use crate::forecast::{Change, Wet, hour_widest};
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        for clock in [ClockFormat::H24, ClockFormat::H12] {
            for change in [
                Change::Starts {
                    wet: Wet::Drizzle,
                    at: 22,
                },
                Change::Starts {
                    wet: Wet::Storms,
                    at: 15,
                },
                Change::Clears { at: 18 },
                Change::Lasts {
                    wet: Wet::Rain,
                    night: true,
                },
            ] {
                let (head, tail) = change.compact(clock);
                let next = ForecastNext {
                    icon: icons::CLOUD_RAIN,
                    head: String::new(),
                    tail: String::new(),
                    compact: (head.clone(), tail.clone()),
                };
                for zone in 106..=148 {
                    let w = zone as f32 - 2.0 * CARD_INSET;
                    crate::text::drawn::take();
                    p.forecast_compact(0.0, w, &next, &hour_widest(clock));
                    let texts = crate::text::drawn::take();
                    let at = |t: &str| texts.iter().find(|d| d.text == *t);
                    let h = at(&head).unwrap_or_else(|| panic!("{zone} {head}: {texts:?}"));
                    let t = at(&tail).unwrap_or_else(|| panic!("{zone} {tail}: {texts:?}"));
                    assert!(h.base < t.base - BODY.size * 0.7, "{zone}: over it");
                    assert_eq!(texts.len(), 2, "{zone}: nothing else, {texts:?}");
                }
            }
        }
    }

    /// Nothing drawn is under `TEXT_FLOOR`: every piece of text in every
    /// golden frame and the forecast sheets (each show at 200 to 640 px,
    /// the parts at every time of day), as drawn, not a list of styles.
    /// The part names are among them, at 18 px on Home.
    #[test]
    fn no_drawn_text_is_below_the_floor() {
        crate::text::drawn::take();
        let frames = crate::scenes::frames(&[]);
        let (sheets, more) = crate::scenes::forecast_sheets();
        let parts = crate::scenes::forecast_part_sheet();
        assert!(!frames.is_empty() && !sheets.is_empty() && !more.is_empty() && !parts.is_empty());
        let drawn = crate::text::drawn::take();
        let under: Vec<_> = drawn.iter().filter(|d| d.size < TEXT_FLOOR).collect();
        assert!(under.is_empty(), "under the floor: {under:?}");
        for part in crate::forecast::Part::words() {
            assert!(
                drawn.iter().any(|d| d.text == part),
                "{part} is drawn and checked"
            );
        }
    }

    /// Rubik is the widest of the word faces a user can choose, so every
    /// one holds the parts in Home's 444 px zone.
    #[test]
    fn every_word_face_holds_the_parts_on_home() {
        use crate::config::ClockFormat;
        let next = ForecastNext {
            icon: icons::CLOUD,
            head: "Dry".into(),
            tail: "all day".into(),
            compact: ("Dry".into(), "all day".into()),
        };
        for font in crate::fonts::FontChoice::ALL {
            let mut r = Renderer::new(Theme::default(), font.load());
            let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
            let mut p = r.pen(&mut c);
            for clock in [ClockFormat::H12, ClockFormat::H24] {
                let view = parts_view(clock, true);
                let card = 444.0 - 2.0 * CARD_INSET;
                assert!(p.forecast_parts(0.0, card, &view, &next), "{font}");
            }
        }
    }

    /// A value card, its first reading `name` at `value` and, with
    /// `second`, a second one at the value beside its label.
    fn value_card(name: &str, value: &str, unit: &str, second: Option<(&str, &str)>) -> WidgetView {
        let bar = Some(Bar {
            value: Some(0.2),
            warn: Some(0.64),
            crit: Some(0.86),
        });
        let widest = |unit: &str| {
            if unit.is_empty() {
                ("212°".into(), String::new())
            } else {
                ("100".into(), unit.to_string())
            }
        };
        let reading = |name: &str, value: &str, unit: &str| Reading {
            name: name.into(),
            value: value.into(),
            unit: unit.into(),
            severity: Severity::Ok,
            avail: Avail::Live,
            bar,
            widest: widest(unit),
        };
        WidgetView::Value {
            icon: icons::CPU,
            reading: reading(name, value, unit),
            limit: Some("limit 194°".into()),
            second: second.map(|(name, value)| reading(name, value, "%")),
            second_icon: icons::GAUGE,
        }
    }

    fn rate_card(down: &str, up: &str, unit: &str) -> WidgetView {
        let reading = |name: &str, value: &str| Reading {
            name: name.into(),
            value: value.into(),
            unit: unit.into(),
            widest: ("100".into(), "B/s".into()),
            ..temp(value)
        };
        WidgetView::Rate {
            down: reading("Down", down),
            up: reading("Up", up),
        }
    }

    /// The text a card `width` wide draws.
    fn drawn_in(
        r: &mut Renderer,
        view: &WidgetView,
        width: u32,
        opens: bool,
    ) -> Vec<crate::text::drawn::Drawn> {
        crate::text::drawn::take();
        let zone = Zone {
            width,
            view: view.clone(),
            opens_settings: opens,
            taps: false,
            holds: None,
        };
        r.render_row(&[zone], None, width, false);
        crate::text::drawn::take()
    }

    /// A small card gives half its padding to its number, but not on the
    /// side at the strip's end: the edge flag stands there, and it covered
    /// the "R" of "RAM". Whatever the card and its reading, at either end,
    /// its words stay clear of the flag's patch of ground.
    #[test]
    fn a_small_card_at_the_strips_end_keeps_clear_of_the_flag() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let patch = SAFE + EDGE_FLAG_W + EDGE_FLAG_RING;
        let weather = |temp: &str, avail: Avail| WidgetView::Weather {
            icon: icons::CLOUD,
            temp: temp.into(),
            condition: "Cloudy".into(),
            high_low: None,
            avail,
        };
        let lost = |v: &WidgetView| {
            let mut v = v.clone();
            if let WidgetView::Value { reading, .. } = &mut v {
                reading.avail = Avail::Lost("10:41".into());
            }
            v
        };
        let ram = value_card("RAM", "100", "%", None);
        let cpu = value_card("CPU", "212°", "", None);
        let views = [
            lost(&ram),
            lost(&cpu),
            ram,
            cpu,
            value_card("CPU load", "100", "%", None),
            rate_card("888", "888", "MB/s"),
            weather("108°", Avail::Live),
            weather("108°", Avail::Lost("10:41".into())),
            weather("108°", Avail::NoData),
        ];
        let zone = |width, view: &WidgetView| Zone {
            width,
            view: view.clone(),
            opens_settings: false,
            taps: false,
            holds: None,
        };
        // The rest of the page: a key, whose word is looked past.
        let rest = WidgetView::Key {
            icon: None,
            label: Some("rest".into()),
            sub: None,
            set_up: true,
        };
        for view in &views {
            for width in 72..=COMPACT_MAX {
                for right in [false, true] {
                    let rest = zone(WIDTH - width, &rest);
                    let row = if right {
                        [rest, zone(width, view)]
                    } else {
                        [zone(width, view), rest]
                    };
                    crate::text::drawn::take();
                    r.render_page(&row, None);
                    let mut drawn = crate::text::drawn::take();
                    drawn.retain(|t| t.text != "rest");
                    assert!(!drawn.is_empty() || width < 90, "{width}: {view:?}");
                    for t in drawn {
                        let clear = t.x >= patch - 0.5 && t.x + t.w <= WIDTH as f32 - patch + 0.5;
                        assert!(clear, "{width}, right {right}: {t:?} {view:?}");
                    }
                }
            }
        }
    }

    /// One grammar for every reading card (`DESIGN.md`, Reading cards), at
    /// every width: the number on `BASE_COMPACT`; its name before it on
    /// that line, or, where the card is too narrow, over it, both from the
    /// same column; never a number without its name; nothing past the
    /// card; and the same places and sizes whatever the reading, laid out
    /// for the widest.
    #[test]
    fn every_reading_card_has_one_grammar_at_every_width() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        // Each card at a low and at its widest reading, with the names its
        // numbers may stand beside and the width its number shows from.
        let load = |v| Some(("load", v));
        let cards = [
            (
                value_card("CPU", "46°", "", None),
                value_card("CPU", "212°", "", None),
                vec!["CPU"],
            ),
            (
                value_card("CPU load", "6", "%", None),
                value_card("CPU load", "100", "%", None),
                vec!["CPU", "CPU load"],
            ),
            (
                value_card("RAM", "31", "%", None),
                value_card("RAM", "100", "%", None),
                vec!["RAM"],
            ),
            (
                value_card("GPU", "46°", "", load("2")),
                value_card("GPU", "212°", "", load("100")),
                vec!["GPU"],
            ),
        ];
        for (low, high, names) in &cards {
            // The least width with the name before the number: at every
            // wider one it is there too, but for a second reading joining
            // from the medium class up, which takes its room first.
            let mut left_from = None;
            for width in 64..=640 {
                let a = drawn_in(&mut r, low, width, false);
                let b = drawn_in(&mut r, high, width, false);
                let what = format!("at {width}: {a:?} / {b:?}");
                assert_eq!(a.len(), b.len(), "the same words: {what}");
                for (a, b) in a.iter().zip(&b) {
                    assert_eq!((a.size, a.base), (b.size, b.base), "{what}");
                    let unit = a.text == "%";
                    assert!(unit || a.x == b.x, "nothing moves: {what}");
                    assert!(a.size >= TEXT_FLOOR, "{what}");
                }
                if width == COMPACT_MAX + 1 {
                    left_from = None;
                }
                let edge = width as f32 - CARD_INSET - PAD / 2.0;
                for (i, t) in b.iter().enumerate() {
                    assert!(t.x >= CARD_INSET + PAD / 2.0, "{what}");
                    assert!(t.x + t.w <= edge + 0.5, "{:?} {what}", t.text);
                    for u in &b[i + 1..] {
                        let apart = t.x + t.w <= u.x || u.x + u.w <= t.x;
                        assert!(apart || t.base != u.base, "overlap: {what}");
                    }
                }
                let number = |v: &str| b.iter().find(|t| t.text == v);
                let num = number("212°").or_else(|| number("100")).expect("a number");
                let name = b
                    .iter()
                    .find(|t| names.contains(&t.text.as_str()))
                    .unwrap_or_else(|| panic!("a number without its name: {what}"));
                assert_eq!(num.base, BASE_COMPACT, "{what}");
                if name.base == BASE_COMPACT {
                    assert!(name.x + name.w <= num.x, "the name first: {what}");
                    assert!(num.size >= NUM_SECOND_SMALL.size, "{what}");
                    left_from = left_from.or(Some(width));
                } else {
                    assert_eq!((name.base, name.x), (BASE_NAME_ABOVE, num.x), "{what}");
                    assert!(left_from.is_none(), "{what}");
                }
                // The second reading: from the medium class up, "load"
                // before or over its own number, never unnamed.
                if class(width) != Class::Compact
                    && let WidgetView::Value {
                        second: Some(_), ..
                    } = high
                {
                    let second = b.iter().rev().find(|t| t.text == "100").expect("second");
                    let load = b.iter().find(|t| t.text == "load").expect("its name");
                    assert_eq!(second.base, BASE_COMPACT, "{what}");
                    if load.base == BASE_COMPACT {
                        assert!(load.x + load.w <= second.x, "{what}");
                    } else {
                        assert_eq!((load.base, load.x), (BASE_NAME_ABOVE, second.x), "{what}");
                    }
                }
            }
            assert!(left_from.is_some());
        }
    }

    /// Where the grammar holds for the names and values a page has, with
    /// the numeral each common width leaves.
    #[test]
    fn the_name_stands_before_the_number_at_the_common_widths() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        for (view, value, width, size) in [
            // Home's CPU, the owner's six-widget page, System's memory.
            (value_card("CPU", "212°", "", None), "212°", 110, 22.0),
            (value_card("GPU", "212°", "", None), "212°", 106, 22.0),
            (value_card("RAM", "100", "%", None), "100", 128, 28.0),
            (value_card("CPU load", "100", "%", None), "100", 128, 28.0),
            (value_card("CPU", "212°", "", None), "212°", 200, 36.0),
            (value_card("CPU", "212°", "", None), "212°", 312, 40.0),
        ] {
            let t = drawn_in(&mut r, &view, width, false);
            let num = t.iter().find(|t| t.text == value).expect("number");
            let name = t.iter().find(|t| t.x < num.x).expect("name before it");
            assert_eq!((name.base, num.size), (num.base, size), "{width}: {t:?}");
        }
    }

    /// A second reading with no label of its own is named by its icon,
    /// over its number, at its widest too.
    #[test]
    fn a_second_reading_without_a_label_has_its_icon() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        for width in [150, 192, 200, 204, 312] {
            let card = |second| value_card("CPU", "212°", "", second);
            let with = drawn_in(&mut r, &card(Some(("", "100"))), width, false);
            let num = with.iter().find(|t| t.text == "100").expect("the second");
            assert!(num.size >= TEXT_FLOOR);
            // Its icon's ink over the number, where a label would stand.
            let zone = Zone {
                width,
                view: card(Some(("", "100"))),
                opens_settings: false,
                taps: false,
                holds: None,
            };
            let c = r.render_row(&[zone], None, width, false);
            let ink = (num.x as u32..num.x as u32 + 17)
                .flat_map(|x| (CARD_Y as u32 + 1..21).map(move |y| (x, y)))
                .filter(|&(x, y)| c.pixel(x, y) == TEXT2)
                .count();
            assert!(num.base == BASE_COMPACT && ink > 20, "{width}: {ink}");
        }
    }

    /// Open question 16: a medium card with a second reading names itself,
    /// laid out for the widest values and the name, whatever the values
    /// now. Each name stands by its own number (the 2026-12-06 critique
    /// read "CPU" over "6%" as one item): "CPU" before the first numeral,
    /// "load" over the second.
    #[test]
    fn a_medium_second_reading_card_names_itself() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        for (width, size) in [
            (192, NUM_COMPACT_TIGHT),
            (200, NUM_COMPACT),
            (204, NUM_COMPACT),
        ] {
            for name in ["CPU", "GPU"] {
                let view = value_card(name, "212°", "", Some(("load", "100")));
                let t = drawn_in(&mut r, &view, width, false);
                let at = |s: &str| t.iter().find(|t| t.text == s).expect("drawn");
                let (n, first, load, second) = (at(name), at("212°"), at("load"), at("100"));
                assert_eq!(first.size, size.size, "{width}");
                assert_eq!(second.size, NUM_SECOND_NAMED.size, "{width}");
                assert_eq!((n.base, first.base), (BASE_COMPACT, BASE_COMPACT));
                assert!(n.x + n.w < first.x);
                assert_eq!((load.x, load.base), (second.x, BASE_NAME_ABOVE));
                assert!(first.x + first.w < load.x);
            }
        }
    }

    /// Open question 17: the default layout's zones are wide enough for
    /// the numbers to grow back (Matt chose wider zones over shorter
    /// units). Only the bundled layout: a stored one is never changed.
    #[test]
    fn the_default_layout_gives_its_numbers_room() {
        use crate::config::{Config, Widget};
        let config = Config::default_layout();
        let zone = |page: &str, label: &str| -> f32 {
            let p = &config.pages[config.page_index(page).expect("page")];
            let w = p.widgets.iter().find(|w| match w {
                Widget::Value { label: l, .. } | Widget::Rate { label: l, .. } => l == label,
                _ => false,
            });
            w.expect("widget").width() as f32
        };
        for p in &config.pages {
            let sum: u32 = p.widgets.iter().map(Widget::width).sum();
            assert_eq!(sum, 640, "page {}", p.name);
        }
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        let card = |label_zone: f32| label_zone - 2.0 * CARD_INSET;
        // Weather on Home: 40 px, not 32.
        let (num, _, _) = p
            .weather_line(card(zone("Home", "Weather")), "58°")
            .expect("a line");
        assert_eq!(num, NUM_MEDIUM);
        // Every other reading, at the widest it can be: its name before
        // it, and the size its zone leaves. Home's CPU is the smallest,
        // 22 px, since its name came down beside it (28 before).
        let load = Some(("load", "100"));
        for (page, label, view, value, size) in [
            (
                "Home",
                "CPU",
                value_card("CPU", "212°", "", None),
                "212°",
                22.0,
            ),
            (
                "System",
                "Memory",
                value_card("RAM", "100", "%", None),
                "100",
                28.0,
            ),
            (
                "System",
                "CPU",
                value_card("CPU", "212°", "", load),
                "212°",
                28.0,
            ),
            (
                "System",
                "GPU",
                value_card("GPU", "212°", "", load),
                "212°",
                28.0,
            ),
            (
                "System",
                "Network",
                rate_card("888", "888", "MB/s"),
                "888",
                22.0,
            ),
        ] {
            let t = drawn_in(&mut r, &view, zone(page, label) as u32, false);
            let num = t.iter().find(|t| t.text == value).expect("number");
            assert_eq!((num.size, num.base), (size, BASE_COMPACT), "{label}: {t:?}");
        }
    }

    /// Every card says why it has no number in the same words, longest
    /// first, and a long title over two lines keeps its words whole on the
    /// first.
    #[test]
    fn no_number_says_why_in_one_family_of_words() {
        assert_eq!(
            status_words(&Avail::Lost("10:41".into())),
            ["Lost 10:41", "Lost"]
        );
        assert_eq!(
            status_words(&Avail::NoData),
            ["No reading yet", "No reading"]
        );
        assert!(status_words(&Avail::Live).is_empty());
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        // The compact CPU on Home (110 px zone) has room for "Lost" alone.
        let room = 110.0 - 2.0 * CARD_INSET - 2.0 * PAD;
        let fits: Vec<String> = status_words(&Avail::Lost("10:41".into()))
            .into_iter()
            .filter(|t| p.measure(Face::Word, &LABEL, t) <= room)
            .collect();
        assert_eq!(fits.first().map(String::as_str), Some("Lost"));
        let (l1, l2) = p.two_lines("Weird Fishes / Arpeggi", 130.0);
        assert_eq!(l1, "Weird Fishes /");
        assert_eq!(l2, "Arpeggi");
        let (l1, l2) = p.two_lines("Short", 200.0);
        assert_eq!((l1.as_str(), l2.as_str()), ("Short", ""));
    }

    /// A name too long for its room is shortened to its first word, and
    /// goes over its number before it is cut; the numbers are never cut,
    /// and a cut never falls inside a word with a figure in it.
    #[test]
    fn a_long_card_name_is_cut_never_its_numbers() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        for (name, shown) in [
            ("Graphics card temperature", "Graphics"),
            ("Radeon 7900 XTX sensor", "Radeon"),
            ("Graphicscardtemperature", "…"),
        ] {
            let view = value_card(name, "212°", "", Some(("load", "100")));
            for width in [192, 204, 312] {
                let t = drawn_in(&mut r, &view, width, false);
                let what = format!("{name} at {width}: {t:?}");
                for number in ["212°", "100"] {
                    assert!(t.iter().any(|t| t.text == number), "{what}");
                }
                let named = t.iter().find(|t| t.text.starts_with(&name[..3]));
                let named = named.unwrap_or_else(|| panic!("a name: {what}"));
                let cut = named.text.ends_with(shown) || name.starts_with(&named.text);
                assert!(cut, "{what}");
                for (i, a) in t.iter().enumerate() {
                    for b in &t[i + 1..] {
                        let apart = a.x + a.w <= b.x || b.x + b.w <= a.x;
                        assert!(apart || a.base != b.base, "overlap: {what}");
                    }
                }
            }
        }
    }

    fn temp(value: &str) -> Reading {
        Reading {
            name: "CPU".into(),
            value: value.into(),
            unit: String::new(),
            severity: Severity::Ok,
            avail: Avail::Live,
            bar: None,
            widest: ("212°".into(), String::new()),
        }
    }

    #[test]
    fn a_compact_rate_fits_its_widest_or_stacks() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        for zone in [96.0, 106.0, 112.0, 124.0, 128.0] {
            let w = zone - 2.0 * CARD_INSET;
            // The same plan whatever the rate now.
            let a = p.rate_plan(w, "12", "kB/s");
            let b = p.rate_plan(w, "999", "MB/s");
            match (a, b) {
                (
                    RatePlan::Line { num, icon, width },
                    RatePlan::Line {
                        num: n2, icon: i2, ..
                    },
                ) => {
                    assert_eq!((num, icon), (n2, i2), "at {zone}");
                    assert!(rate_arrow_w(icon) + width <= w - 2.0 * PAD);
                    assert!(num.size >= TEXT_FLOOR);
                }
                (RatePlan::Stacked { .. }, RatePlan::Stacked { .. }) => assert!(zone < 124.0),
                _ => panic!("the plan changed with the rate at {zone}"),
            }
        }
    }

    /// A name's tail ("g", "y", "p") never touches what is under its line:
    /// measured in the ink drawn, on every word face, from the narrowest
    /// card to the widest. Live, the two rows over the bar are the card's
    /// own colour; lost, the row over the word is.
    #[test]
    fn a_names_tail_stands_clear_of_the_bar() {
        use crate::fonts::FontChoice;
        let mut measured = [0; 2];
        for face in FontChoice::ALL {
            let mut r = Renderer::new(Theme::default(), face.load());
            for name in ["Living", "Storage", "Đặng", "CPU"] {
                for lost in [false, true] {
                    let mut view = value_card(name, "188", "%", Some((name, "88")));
                    let WidgetView::Value {
                        reading,
                        second: Some(second),
                        limit,
                        ..
                    } = &mut view
                    else {
                        unreachable!()
                    };
                    *limit = Some("gyp 194°".into());
                    for reading in [reading, second] {
                        if lost {
                            reading.avail = Avail::Lost("10:41".into());
                        }
                        // Its notches stick out of the bar; only the words
                        // are measured here.
                        if let Some(bar) = &mut reading.bar {
                            (bar.warn, bar.crit) = (None, None);
                        }
                    }
                    for width in (41..=640).step_by(11) {
                        crate::text::drawn::take();
                        let zone = Zone {
                            width,
                            view: view.clone(),
                            opens_settings: lost,
                            taps: false,
                            holds: None,
                        };
                        let c = r.render_row(&[zone], None, width, false);
                        let words = crate::text::drawn::take();
                        for t in words.iter().filter(|t| t.size == LABEL.size) {
                            let rows = match t.base {
                                b if b <= BASE_KEPT && b > BASE_NAME_ABOVE && lost => 29..30,
                                b if b <= BASE_COMPACT && !lost => 38..40,
                                _ => continue,
                            };
                            measured[lost as usize] += 1;
                            for y in rows {
                                for x in t.x as u32..(t.x + t.w).min(width as f32) as u32 {
                                    let what = format!("{face:?} {name} {width} lost {lost}");
                                    assert_eq!(c.pixel(x, y), CARD, "{what}: {x},{y} {t:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(measured.iter().all(|n| *n > 500), "{measured:?}");
    }

    /// The limit's words read on every card: 4.5:1 at least, as any text.
    #[test]
    fn the_limit_reads_on_every_card() {
        for sev in [Severity::Ok, Severity::Warn, Severity::Crit] {
            let k = ink(sev);
            for c in [k.num, k.label, k.quiet] {
                assert!(contrast(c, k.surface) >= 4.5, "{sev:?} {c:?}");
            }
        }
    }

    #[test]
    fn numbers_and_times_are_never_cut() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        // The fit rule never stops inside a word with a figure in it.
        for room in 20..160 {
            let t = p.fit(Face::Num, &BODY, "Over its 194° limit", room as f32);
            assert!(!t.contains("19…") && !t.contains("1…"), "{t}");
        }
        // A time drops its total, then a step, then goes: never "43…".
        for room in 0..200 {
            if let Some((v, _, w)) = p.slider_words("9:26 / 43:12", &[TITLE, BODY], room as f32) {
                assert!(v == "9:26 / 43:12" || v == "9:26", "{v}");
                assert!(w <= room as f32);
            }
            let hours = p.slider_words("1:02:33 / 2:10:00", &[BODY], room as f32);
            if let Some((v, _, _)) = hours {
                assert!(v == "1:02:33 / 2:10:00" || v == "1:02:33", "{v}");
            }
        }
        // Chosen for the widest elapsed time, so it does not flip as the
        // seconds tick past ten minutes.
        let room = p.measure(Face::Num, &BODY, "9:26 / 43:12") + 2.0;
        let early = p.slider_words("9:26 / 43:12", &[BODY], room);
        assert_eq!(early.map(|e| e.0).as_deref(), Some("9:26"));
    }

    /// Calm at rest: a bar well under its first limit carries no amber or
    /// red, its limits neutral; near or past it they light, and a critical
    /// card keeps its notches visible under the white fill.
    #[test]
    fn limits_light_only_near_or_past_them() {
        let bar = |v: f32| Bar {
            value: Some(v),
            warn: Some(0.64),
            crit: Some(0.86),
        };
        assert!(!limits_lit(&bar(0.2)));
        assert!(!limits_lit(&bar(0.64 - LIMIT_NEAR - 0.01)));
        assert!(limits_lit(&bar(0.64 - LIMIT_NEAR)));
        assert!(limits_lit(&bar(0.9)));
        assert!(
            !limits_lit(&Bar {
                value: None,
                ..bar(0.0)
            }),
            "no reading"
        );
        let crit_only = Bar {
            value: Some(0.8),
            warn: None,
            crit: Some(0.86),
        };
        assert!(limits_lit(&crit_only));
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let trouble = |c: Rgb| {
            [WARN, CRIT, WARN_ZONE, CRIT_ZONE].iter().any(|t| {
                let d = |a: u8, b: u8| a.abs_diff(b) as u32;
                d(c.r, t.r) + d(c.g, t.g) + d(c.b, t.b) < 30
            })
        };
        let drawn = |r: &mut Renderer, b: Bar, sev: Severity| {
            let mut c = Canvas::new(200, HEIGHT, CARD);
            r.pen(&mut c).bar(10.0, 20.0, 180.0, 5.0, &b, &ink(sev));
            (0..200)
                .flat_map(|x| (15..30).map(move |y| (x, y)))
                .map(|(x, y)| c.pixel(x, y))
                .collect::<Vec<_>>()
        };
        let calm = drawn(&mut r, bar(0.25), Severity::Ok);
        assert!(!calm.iter().any(|c| trouble(*c)), "calm at rest");
        assert!(calm.contains(&NOTCH_REST) && calm.contains(&ZONE_REST));
        let near = drawn(&mut r, bar(0.6), Severity::Ok);
        assert!(near.iter().any(|c| trouble(*c)), "lit near its limit");
        let crit = drawn(&mut r, bar(0.95), Severity::Crit);
        assert!(crit.contains(&CRIT_DEEP), "notches under the white fill");
        // A notch at rest reads against the bar it stands on (3:1), and
        // against the card it sticks out onto.
        for under in [ZONE_REST, TRACK, CARD] {
            assert!(contrast(NOTCH_REST, under) >= 3.0, "{under:?}");
        }
    }

    /// A low reading is a short bar, never a dot: its fill is at least
    /// `BAR_MIN_FILL` long (the whole bar if that is shorter), and a
    /// reading past that is drawn to scale. On a bar too short for that
    /// under its first limit, a calm reading's fill stops clear of the
    /// limit's notch.
    #[test]
    fn a_low_reading_is_a_short_bar_never_a_dot() {
        const { assert!(BAR_MIN_FILL >= 2.0 * BAR_H_BANDED) };
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let bar = |v: f32, warn: Option<f32>| Bar {
            value: Some(v),
            warn,
            crit: None,
        };
        // The fill's length down the bar's middle row, from its start: the
        // pixels nearer the fill than the track (its rounded ends are
        // smoothed), up to the first that is not.
        let fill_len = |r: &mut Renderer, w: f32, b: Bar| {
            let mut c = Canvas::new(200, HEIGHT, CARD);
            r.pen(&mut c)
                .bar(10.0, 20.0, w, BAR_H_BANDED, &b, &ink(Severity::Ok));
            let d = |a: Rgb, b: Rgb| {
                a.r.abs_diff(b.r) as u32 + a.g.abs_diff(b.g) as u32 + a.b.abs_diff(b.b) as u32
            };
            (10..200)
                .map(|x| c.pixel(x, 22))
                .take_while(|&p| d(p, FILL) < d(p, TRACK))
                .count() as f32
        };
        let near = |got: f32, want: f32| (got - want).abs() <= 1.0;
        for v in [0.0, 0.02, 0.05] {
            let got = fill_len(&mut r, 100.0, bar(v, Some(0.64)));
            assert!(near(got, BAR_MIN_FILL), "{v}: {got}");
        }
        let half = fill_len(&mut r, 100.0, bar(0.5, None));
        assert!(near(half, 50.0), "to scale: {half}");
        let short = fill_len(&mut r, 8.0, bar(0.02, None));
        assert!(near(short, 8.0), "a bar shorter than it: {short}");
        // The narrowest card's bar (19 px) with a limit at 64 %: 20 % is
        // drawn longer than to scale but ends a notch's width before it.
        let w = 19.0;
        let got = fill_len(&mut r, w, bar(0.2, Some(0.64)));
        let notch = (w * 0.64 - NOTCH_W / 2.0).round();
        assert!(got >= BAR_H_BANDED && got <= notch - NOTCH_W + 1.0, "{got}");
    }

    /// Whether a text says why there is no number: the one family of words
    /// every card uses.
    fn is_status(t: &str) -> bool {
        ["Lost", "No reading", "No forecast", "No weather", "No news"]
            .iter()
            .any(|w| t.starts_with(w))
    }

    /// Several readings on the alarm, in every typeface: two at least are
    /// named, their numbers and what is the matter whole, in their own
    /// room and clear of OK; what is left is counted; nothing under the
    /// floor. A reading coming back under, or its number changing, moves
    /// nothing.
    #[test]
    fn the_alarm_names_what_fits_and_counts_the_rest() {
        use crate::text::drawn;
        let view = |name: &str, state: &str, value: &str| AlarmView {
            icon: icons::GPU,
            headline: String::new(),
            detail: String::new(),
            name: name.into(),
            state: state.into(),
            value: value.into(),
        };
        let ok = alarm_ok_span().start as f32;
        for face in crate::fonts::FontChoice::ALL {
            let mut r = Renderer::new(Theme::default(), face.load());
            let mut draw = |views: &[AlarmView]| {
                drawn::take();
                let (_, named) = r.render_alarm(views, false, 0.0);
                (named, drawn::take())
            };
            for names in [
                ["GPU", "CPU", "Memory", "GPU load", "CPU load"],
                ["Living room server", "Scratch storage", "Disk", "SSD", "W"],
            ] {
                for count in 2..=5 {
                    let views = |state: &str, value: &str| -> Vec<AlarmView> {
                        let all = names.iter().take(count);
                        all.map(|n| view(n, state, value)).collect()
                    };
                    let (named, texts) = draw(&views("too high", "100%"));
                    let what = format!("{face:?} {names:?} {count}: {texts:?}");
                    assert!(named >= 2 && named <= count, "{what}");
                    let of = |t: &str| texts.iter().filter(|d| d.text == t).count();
                    assert_eq!((of("100%"), of("too high")), (named, named), "{what}");
                    let left = format!("+{}", count - named);
                    assert_eq!(of(&left), usize::from(named < count), "{what}");
                    for (i, t) in texts.iter().enumerate() {
                        assert!(t.size >= TEXT_FLOOR, "{what}");
                        assert!(t.text == "OK" || t.x + t.w <= ok - 8.0, "{t:?} in {what}");
                        let row = |d: &drawn::Drawn| d.base == ALARM_BASE2;
                        for o in texts[i + 1..].iter().filter(|o| row(o) == row(t)) {
                            let apart = t.x + t.w <= o.x || o.x + o.w <= t.x;
                            assert!(apart, "{t:?} on {o:?} in {what}");
                        }
                    }
                    // Back under, and at two figures: all where it was.
                    let at = |texts: &[drawn::Drawn]| -> Vec<(f32, f32)> {
                        texts.iter().map(|t| (t.x, t.base)).collect()
                    };
                    let (again, back) = draw(&views("was too high", "87%"));
                    assert_eq!((again, at(&back)), (named, at(&texts)), "{what}");
                }
            }
        }
    }

    /// "A hero card names the critical limit, as the alarm does": with a
    /// second reading too, where the second's room had come first and
    /// left the limit none (critique round seven), at every hero width.
    /// The words of the limit that only warns too, short enough to leave the
    /// number its size ("warns at 167°" took it from 36 px to 22).
    #[test]
    fn a_hero_card_names_its_limit_with_a_second_reading_too() {
        use crate::text::drawn;
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let reading = |name: &str, value: &str, unit: &str, widest: (&str, &str)| Reading {
            name: name.into(),
            value: value.into(),
            unit: unit.into(),
            severity: Severity::Crit,
            avail: Avail::Live,
            bar: Some(Bar {
                value: Some(0.97),
                warn: Some(0.8),
                crit: Some(0.9),
            }),
            widest: (widest.0.into(), widest.1.into()),
        };
        let mut checked = 0;
        let mut sizes = std::collections::HashMap::new();
        for (words, second) in [
            ("limit 194°", false),
            ("limit 194°", true),
            ("warn 167°", false),
            ("warn 167°", true),
        ] {
            for (temp, widest) in [("199°", "212°"), ("93°", "100°")] {
                let view = WidgetView::Value {
                    icon: icons::GPU,
                    reading: reading("GPU", temp, "", (widest, "")),
                    limit: Some(words.into()),
                    second: second.then(|| reading("load", "97", "%", ("100", "%"))),
                    second_icon: icons::GAUGE,
                };
                for width in [300, 312, 360, 444, 640] {
                    drawn::take();
                    let zone = Zone {
                        width,
                        view: view.clone(),
                        opens_settings: true,
                        taps: false,
                        holds: None,
                    };
                    r.render_row(&[zone], None, width, false);
                    let texts = drawn::take();
                    let what = format!("{words} {second} {temp} at {width}: {texts:?}");
                    assert!(texts.iter().any(|t| t.text == "GPU"), "{what}");
                    let lim = texts.iter().find(|t| t.text == words);
                    let lim = lim.unwrap_or_else(|| panic!("names its limit: {what}"));
                    // The number is the size it is beside "limit", but for
                    // the narrowest hero, where it gives a step.
                    let num = texts.iter().find(|t| t.text == temp).expect("its number");
                    let was = sizes.entry((second, temp, width)).or_insert(num.size);
                    assert!(*was == num.size || width == 300, "{what}");
                    // Under the name, and clear of the second's number.
                    for n in texts.iter().filter(|t| t.text.starts_with("97")) {
                        assert!(lim.x + lim.w + 8.0 <= n.x, "{what}");
                    }
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 40);
    }

    /// The 2026-12-06 critiques read "Lost" over "2%" as "lost 2%": a status
    /// word never stands over a number or just before it on its line, and a
    /// card that has no number now keeps the reading's name and says why
    /// in the same words, at every size, for every widget that can be old.
    /// The same holds on a card that opens the settings window, whose words
    /// say nothing of the tap (its mark does) and stay clear of the mark.
    #[test]
    fn a_status_word_never_labels_a_number_nor_takes_a_name() {
        use crate::text::drawn;
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let bar = Some(Bar {
            value: Some(0.2),
            warn: Some(0.64),
            crit: Some(0.86),
        });
        let reading = |name: &str, value: &str, unit: &str, avail: &Avail| Reading {
            name: name.into(),
            value: value.into(),
            unit: unit.into(),
            severity: Severity::Ok,
            avail: avail.clone(),
            bar,
            widest: if unit.is_empty() {
                ("212°".into(), String::new())
            } else {
                ("100".into(), "%".into())
            },
        };
        let states = [
            Avail::Lost("10:41".into()),
            Avail::Lost(String::new()),
            Avail::NoData,
        ];
        let mut checked = 0;
        let mut beside_mark = 0;
        for avail in &states {
            let value = |second: bool| WidgetView::Value {
                icon: icons::CPU,
                reading: reading("GPU", "106°", "", avail),
                limit: Some("limit 176°".into()),
                second: second.then(|| reading("load", "2", "%", avail)),
                second_icon: icons::GAUGE,
            };
            let weather = WidgetView::Weather {
                icon: icons::CLOUD,
                temp: "58°".into(),
                condition: "Cloudy".into(),
                high_low: Some("61° / 49°".into()),
                avail: avail.clone(),
            };
            let news = WidgetView::News {
                icon: icons::NEWSPAPER,
                headline: "Harbour ferry returns to the island".into(),
                source: "Harbour Gazette".into(),
                age: "2 d".into(),
                avail: avail.clone(),
            };
            let mut forecast = parts_view(crate::config::ClockFormat::H24, false);
            forecast.avail = avail.clone();
            let rate = WidgetView::Rate {
                down: reading("Down", "512", "kB/s", avail),
                up: reading("Up", "38", "kB/s", avail),
            };
            let views = [
                ("value", value(false)),
                ("value2", value(true)),
                ("rate", rate),
                ("weather", weather),
                ("news", news),
                ("forecast", WidgetView::Forecast(Box::new(forecast))),
            ];
            for ((kind, view), width, opens) in views.iter().flat_map(|v| {
                [110, 128, 192, 200, 312, 444]
                    .into_iter()
                    .flat_map(move |w| [(v, w, false), (v, w, true)])
            }) {
                {
                    drawn::take();
                    let zone = Zone {
                        width,
                        view: view.clone(),
                        opens_settings: opens,
                        taps: false,
                        holds: None,
                    };
                    r.render_row(&[zone], None, width, false);
                    let texts = drawn::take();
                    let what = format!("{kind} at {width}, {avail:?}, {opens}: {texts:?}");
                    assert!(
                        !texts.iter().any(|t| t.text.contains("Tap")),
                        "the mark says it, not words: {what}"
                    );
                    if opens {
                        // Every word ends 6 px or more before the mark's ink.
                        let card_w = width as f32 - 2.0 * CARD_INSET;
                        let (cx, _) = open_mark_centre(CARD_INSET, card_w);
                        let ink = cx - OPEN_MARK_H / 4.0 - OPEN_MARK_STROKE / 2.0;
                        for t in &texts {
                            assert!(
                                t.x + t.w <= ink - 6.0,
                                "{:?} clear of the mark: {what}",
                                t.text
                            );
                            beside_mark += 1;
                        }
                    }
                    let lost = matches!(avail, Avail::Lost(_));
                    let says = texts.iter().any(|t| is_status(&t.text));
                    // Old cards always say so, at every size; with no
                    // reading yet, every size but compact (where the
                    // dashes say it). The hero card with a second reading
                    // said nothing (critique round seven).
                    if lost || class(width) != Class::Compact {
                        assert!(says, "says why: {what}");
                    }
                    if kind.starts_with("value") && class(width) != Class::Compact {
                        assert!(
                            texts.iter().any(|t| t.text == "GPU"),
                            "keeps its name: {what}"
                        );
                    }
                    // A number, or the name a number has beside it ("load"):
                    // a status word before either on its line labels the
                    // number. The hero card with a second reading had
                    // "Lost" 20 px before "load 2%" and read "Lost load 2%":
                    // a word, not a figure, came next, and further than the
                    // 14 px this looked within (critique round seven).
                    let labels_a_number =
                        |t: &str| t.chars().any(|c| c.is_ascii_digit()) || t == "load";
                    for s in texts.iter().filter(|t| is_status(&t.text)) {
                        for n in texts.iter().filter(|t| *t != s) {
                            let numeric = n.text.chars().any(|c| c.is_ascii_digit());
                            let overlap = s.x < n.x + n.w && n.x < s.x + s.w;
                            let below = n.base > s.base + 2.0 && n.base - s.base < 30.0;
                            assert!(
                                !(numeric && overlap && below),
                                "{:?} over {:?}: {what}",
                                s.text,
                                n.text
                            );
                            let after = n.x >= s.x + s.w;
                            let beside = (n.base - s.base).abs() < 3.0 && after;
                            assert!(
                                !(beside && labels_a_number(&n.text)),
                                "{:?} before {:?}: {what}",
                                s.text,
                                n.text
                            );
                        }
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 80, "{checked}");
        assert!(beside_mark > 80, "{beside_mark}");
    }

    /// Critique L (2026-12-06): a card that opens the settings window said
    /// so in grey words on some cards only. Every widget that can be lost
    /// or have no reading yet carries one accent mark when its tap opens
    /// the window: the same pixels, in the same place from the card's
    /// right edge, at every size class. A card whose tap is the owner's
    /// (`opens_settings` false) carries none, nor does a card not set up,
    /// whose outline, glyph and words are in the accent already.
    #[test]
    fn every_card_with_nothing_to_show_has_the_same_mark() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let accent = Theme::default().roles.text;
        let reading = |name: &str, value: &str, unit: &str, avail: &Avail| Reading {
            name: name.into(),
            value: value.into(),
            unit: unit.into(),
            severity: Severity::Ok,
            avail: avail.clone(),
            bar: Some(Bar {
                value: Some(0.2),
                warn: Some(0.64),
                crit: Some(0.86),
            }),
            widest: ("212°".into(), String::new()),
        };
        let views = |avail: &Avail| {
            let mut forecast = parts_view(crate::config::ClockFormat::H24, false);
            forecast.avail = avail.clone();
            vec![
                WidgetView::Value {
                    icon: icons::CPU,
                    reading: reading("CPU", "115°", "", avail),
                    limit: Some("warn 167°".into()),
                    second: None,
                    second_icon: icons::GAUGE,
                },
                WidgetView::Value {
                    icon: icons::CPU,
                    reading: reading("GPU", "106°", "", avail),
                    limit: None,
                    second: Some(reading("load", "2", "%", avail)),
                    second_icon: icons::GAUGE,
                },
                WidgetView::Rate {
                    down: reading("Down", "12", "kB/s", avail),
                    up: reading("Up", "3", "kB/s", avail),
                },
                WidgetView::Weather {
                    icon: icons::CLOUD,
                    temp: "58°".into(),
                    condition: "Cloudy".into(),
                    high_low: Some("61° / 49°".into()),
                    avail: avail.clone(),
                },
                WidgetView::News {
                    icon: icons::NEWSPAPER,
                    headline: "Harbour ferry returns to the island".into(),
                    source: "Harbour Gazette".into(),
                    age: "2 d".into(),
                    avail: avail.clone(),
                },
                WidgetView::Forecast(Box::new(forecast)),
            ]
        };
        let key = WidgetView::Key {
            icon: None,
            label: None,
            sub: None,
            set_up: false,
        };
        // The mark's box, from the card's right edge, and the pixels in it
        // that are wholly the accent.
        let ink = |c: &Canvas, width: u32| {
            let right = width - CARD_INSET as u32;
            (right - 16..right)
                .flat_map(|x| (CARD_Y as u32..(CARD_Y + CARD_H) as u32).map(move |y| (x, y)))
                .filter(|&(x, y)| c.pixel(x, y) == accent)
                .map(|(x, y)| (right - x, y))
                .collect::<Vec<_>>()
        };
        let mut want: Option<Vec<(u32, u32)>> = None;
        let mut marked = 0;
        for avail in [Avail::Lost("10:41".into()), Avail::NoData, Avail::NotSetUp] {
            let mut all = views(&avail);
            if avail == Avail::NotSetUp {
                all.push(key.clone());
            }
            for view in &all {
                assert!(view.unavailable().is_some(), "{view:?}");
                for width in [106, 110, 128, 192, 200, 312, 444] {
                    let what = format!("{view:?} at {width}");
                    let draw = |r: &mut Renderer, opens| {
                        let zone = Zone {
                            width,
                            view: view.clone(),
                            opens_settings: opens,
                            taps: false,
                            holds: None,
                        };
                        r.render_row(&[zone], None, width, false)
                    };
                    let got = ink(&draw(&mut r, true), width);
                    let own = ink(&draw(&mut r, false), width);
                    if avail == Avail::NotSetUp {
                        // No chevron, either way: the outline says it.
                        assert!(!has_open_mark(true, view), "{what}");
                        assert_eq!(got, own, "{what}");
                        continue;
                    }
                    assert!(has_open_mark(true, view) && !has_open_mark(false, view));
                    assert!(got.len() >= 8, "a mark: {what}");
                    match &want {
                        Some(w) => assert_eq!(&got, w, "the same mark: {what}"),
                        None => want = Some(got),
                    }
                    // Nothing in the accent at all: the words say why.
                    assert!(own.is_empty(), "no mark on the owner's: {own:?}: {what}");
                    marked += 1;
                }
            }
        }
        assert_eq!(marked, 2 * 6 * 7);
    }

    #[test]
    fn classes_by_width() {
        assert_eq!(class(128), Class::Compact);
        assert_eq!(class(149), Class::Compact);
        assert_eq!(class(150), Class::Medium);
        assert_eq!(class(299), Class::Medium);
        assert_eq!(class(300), Class::Hero);
    }

    /// A compact media card says how far in it is beside its key, in the
    /// owner's 107 px zone too: "1:37" for a song, whole minutes ("9" over
    /// "min") for a track whose "9:26" is laid out for "43:12" and does not fit.
    /// The words stay inside the card's padding as the key does.
    #[test]
    fn a_compact_media_card_shows_its_time_in_a_107_px_zone() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let track = |position: Option<f64>, length: f64| Track {
            title: "Weird Fishes / Arpeggi".into(),
            artist: "Radiohead".into(),
            position,
            length: Some(length),
            playing: true,
            marquee: None,
            art: None,
        };
        let draw = |r: &mut Renderer, t: Track| {
            let zone = Zone {
                width: 107,
                view: WidgetView::Media(Some(t)),
                opens_settings: false,
                taps: false,
                holds: None,
            };
            r.render_row(&[zone], None, 107, false)
        };
        // Where the time goes: right of the key, above the progress line.
        let key_end = (media_keys(107)[0].span.end) as u32;
        let words = |c: &Canvas| {
            (key_end..107)
                .flat_map(|x| (CARD_Y as u32 + 2..30).map(move |y| (x, y)))
                .filter(|&(x, y)| c.pixel(x, y) == TEXT)
                .count()
        };
        let edge = 107 - CARD_INSET as u32 - (PAD as u32 - 3);
        for (position, length) in [(97.0, 318.0), (566.0, 2592.0)] {
            let none = draw(&mut r, track(None, length));
            let shown = draw(&mut r, track(Some(position), length));
            assert_eq!(words(&none), 0);
            assert!(words(&shown) > 10, "{position} of {length}");
            for y in 0..HEIGHT {
                for x in edge..107 {
                    assert_ne!(shown.pixel(x, y), TEXT, "{x}, {y}: past the padding");
                }
            }
        }
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        let room = (edge - key_end) as f32 - ICON_GAP;
        assert!(
            p.measure(Face::Num, &BODY, "8:88") <= room,
            "a song's time fits"
        );
        assert!(
            p.measure(Face::Num, &BODY, "88:88") > room,
            "a long one's does not"
        );
        assert!(p.measure(Face::Num, &BODY, "888") <= room);
        assert!(p.measure(Face::Word, &LABEL, "min") <= room);
    }

    #[test]
    fn media_keys_are_wide_enough_to_hit_and_inside_the_card() {
        for width in [120, 200, 320, 428, 640] {
            for k in media_keys(width) {
                assert!(k.span.end - k.span.start >= TARGET_MIN, "{width}: {k:?}");
                assert!(k.span.start >= CARD_INSET, "{width}: {k:?}");
                assert!(k.span.end <= width as f32 - CARD_INSET, "{width}: {k:?}");
            }
        }
        assert_eq!(media_keys(320).len(), 1);
        assert_eq!(media_keys(428).len(), 3);
        assert!(!media_keys(200)[0].key, "medium: the whole card");
    }

    fn pages(current: usize, trouble: &[(usize, Severity)]) -> Vec<Marker> {
        (0..5)
            .map(|i| Marker {
                current: i == current,
                severity: trouble
                    .iter()
                    .find(|(p, _)| *p == i)
                    .map_or(Severity::Ok, |t| t.1),
            })
            .collect()
    }

    /// One marker per page, never a segment more, at least 3 px tall
    /// outside the safe rows (its top row may be one of them) with a clear
    /// row under it before the cards, the inactive ones at 3:1 on the
    /// ground; another page in trouble
    /// changes its own marker, warning and critical by length as well as
    /// hue; the current page's stays cream, its trouble is in view.
    #[test]
    fn page_markers_are_one_per_page_and_readable() {
        const { assert!(MARKER_Y >= SAFE - 1.0 && MARKER_Y + MARKER_H - SAFE >= 3.0) };
        const { assert!(MARKER_Y + MARKER_H < CARD_Y) };
        assert!(contrast(MARKER_INACTIVE, GROUND) >= 3.0);
        let cases: [&[(usize, Severity)]; 4] = [
            &[],
            &[(0, Severity::Warn)],
            &[
                (0, Severity::Warn),
                (2, Severity::Warn),
                (3, Severity::Crit),
            ],
            &[(2, Severity::Crit)],
        ];
        for trouble in cases {
            let ms = pages(2, trouble);
            let pills = marker_pills(&ms);
            assert_eq!(pills.len(), 5, "{trouble:?}");
            for (m, p) in ms.iter().zip(&pills) {
                let want = match (m.current, m.severity) {
                    (true, _) => (MARKER_W_CURRENT, TEXT),
                    (false, Severity::Ok) => (MARKER_W, MARKER_INACTIVE),
                    (false, Severity::Warn) => (MARKER_W_WARN, WARN),
                    (false, Severity::Crit) => (MARKER_W_CRIT, CRIT),
                };
                assert_eq!((p.w, p.colour), want, "{trouble:?}");
            }
            // In a row, apart, centred.
            for w in pills.windows(2) {
                assert_eq!(w[1].x, w[0].x + w[0].w + MARKER_GAP);
            }
            let (l, r) = (pills[0].x, pills[4].x + pills[4].w);
            assert!((l - (WIDTH as f32 - r)).abs() <= 1.0, "{l}, {r}");
        }
        const { assert!(MARKER_W_CRIT > MARKER_W_WARN && MARKER_W_WARN > MARKER_W_CURRENT) };
        assert!(marker_pills(&pages(0, &[])[..1]).is_empty(), "one page");
    }

    /// Trouble on another page flags the strip's end on its side, inside
    /// the safe columns and clear of the end card's content, a warning
    /// and a critical reading told apart by length. A critical reading's
    /// flag shows only while its band waits for a finger to lift; with
    /// the band up, that side has no flag, and the other keeps its own.
    #[test]
    fn edge_flags_point_the_way_inside_the_safe_area() {
        let waiting = Bands::default();
        assert!(
            edge_flags(&pages(2, &[(2, Severity::Crit)]), waiting).is_empty(),
            "here"
        );
        let crit_left = pages(2, &[(0, Severity::Warn), (1, Severity::Crit)]);
        let left = edge_flags(&crit_left, waiting);
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].x, left[0].severity), (SAFE, Severity::Crit));
        assert!(edge_flags(&crit_left, Bands::of(&crit_left)).is_empty());
        let mixed = pages(2, &[(0, Severity::Crit), (4, Severity::Warn)]);
        let flags = edge_flags(&mixed, Bands::of(&mixed));
        assert_eq!(flags.len(), 1, "the warning keeps its flag");
        assert_eq!(
            (flags[0].x, flags[0].severity),
            (WIDTH as f32 - SAFE - EDGE_FLAG_W, Severity::Warn)
        );
        let both = edge_flags(
            &pages(2, &[(0, Severity::Warn), (4, Severity::Warn)]),
            waiting,
        );
        assert_eq!(both.len(), 2);
        let right = both[1];
        assert_eq!(right.x + EDGE_FLAG_W, WIDTH as f32 - SAFE);
        assert_ne!(EDGE_FLAG_H_WARN, EDGE_FLAG_H_CRIT, "shape, not hue alone");
        for f in [left[0], both[0], right] {
            assert!(f.x >= SAFE && f.x + EDGE_FLAG_W <= WIDTH as f32 - SAFE);
            assert!(f.y >= CARD_Y && f.y + f.h <= CARD_Y + CARD_H);
        }
        // The flag and its ring stay in the end card's padding (content
        // starts `PAD` in from the card's edge), and the ring of ground
        // reaches that edge: a key or a word is at least 4 px of ground
        // from the flag.
        const { assert!(SAFE + EDGE_FLAG_W + EDGE_FLAG_RING <= CARD_INSET + PAD) };
        const { assert!(CARD_INSET + PAD - (SAFE + EDGE_FLAG_W) >= 4.0) };
        // Drawn on a warning card: ground beside the flag, and the mark
        // itself in the severity's colour, every stroke whole. Down the
        // flag's middle column each is one "!", two marks (stem, dot); a
        // critical one's stem is the longer by far: they differ by shape,
        // not by hue alone.
        let marks = |f: EdgeFlag, colour: Rgb| {
            let mut c = Canvas::new(WIDTH, HEIGHT, WARN_SURFACE);
            edge_flag(&mut c, &f, 1.0);
            let mid = (f.y + f.h / 2.0) as u32;
            assert_eq!(c.pixel((SAFE + EDGE_FLAG_W) as u32, mid), GROUND);
            let col = (f.x + EDGE_FLAG_W / 2.0) as u32;
            let lit: Vec<bool> = (0..HEIGHT).map(|y| c.pixel(col, y) == colour).collect();
            let marks = lit.windows(2).filter(|p| !p[0] && p[1]).count();
            (marks, lit.iter().filter(|l| **l).count())
        };
        let (warn, crit) = (marks(both[0], WARN), marks(left[0], CRIT));
        assert_eq!((warn.0, crit.0), (2, 2), "one \"!\" each");
        assert!(crit.1 as f32 >= 1.5 * warn.1 as f32, "{warn:?}, {crit:?}");
    }

    /// A reading critical on another page stands a red band at that end
    /// (never for a warning, never for the page shown): `CRIT_BAND_W`
    /// inside the safe columns, flush with the strip's end, the whole
    /// height, with one "!" in CRIT_INK on it (two "!!" read as a kebab
    /// menu), two marks down its middle column inside the safe rows, red
    /// either side of it, and a
    /// `CRIT_BAND_GAP` of ground before the lane the zones may use. Both
    /// ends at once when pages either way are critical.
    #[test]
    fn a_critical_band_stands_at_its_end_inside_the_safe_area() {
        use Severity::{Crit, Warn};
        let on = |left, right| Bands { left, right };
        assert_eq!(
            Bands::of(&pages(2, &[(0, Warn), (4, Warn)])),
            on(false, false)
        );
        assert_eq!(Bands::of(&pages(2, &[(2, Crit)])), on(false, false), "here");
        assert_eq!(
            Bands::of(&pages(2, &[(0, Crit), (4, Warn)])),
            on(true, false)
        );
        assert_eq!(Bands::of(&pages(2, &[(3, Crit)])), on(false, true));
        assert_eq!(
            Bands::of(&pages(2, &[(1, Crit), (4, Crit)])),
            on(true, true)
        );
        assert_eq!(Bands::of(&pages(0, &[(0, Crit)])[..1]), on(false, false));

        const { assert!(CRIT_BAND_W >= 12.0 && CRIT_BAND_W <= 16.0) };
        // The mark on whole pixels, with as much red either side as its
        // stroke.
        const { assert!((CRIT_BAND_W - EDGE_FLAG_W) / 2.0 == EDGE_FLAG_W) };
        const { assert!(CRIT_BAND_GAP == GUTTER) };
        assert_eq!(on(false, false).lane(), 0..WIDTH);
        assert_eq!(on(true, true).lane(), 19..WIDTH - 19);
        assert_eq!(
            CRIT_BAND_TAKE as f32,
            SAFE + CRIT_BAND_W + CRIT_BAND_GAP - CARD_INSET
        );

        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        draw_crit_bands(&mut c, on(true, true), 1.0, |_, _, _, _| false);
        let mid = HEIGHT / 2;
        for right in [false, true] {
            let band = crit_band_span(right);
            assert!(band.start >= SAFE && band.end <= WIDTH as f32 - SAFE);
            assert_eq!(band.end - band.start, CRIT_BAND_W);
            // Flush with the strip's end, every row of it.
            let (end, outer) = if right {
                (WIDTH - 1, band.end as u32 - 1)
            } else {
                (0, band.start as u32)
            };
            for y in 0..HEIGHT {
                assert_eq!(c.pixel(outer, y), CRIT, "row {y}");
            }
            assert_eq!(c.pixel(end, mid), CRIT);
            // Ground, a gutter wide, between it and the lane.
            let gap = if right {
                band.start as u32 - CRIT_BAND_GAP as u32..band.start as u32
            } else {
                band.end as u32..band.end as u32 + CRIT_BAND_GAP as u32
            };
            for x in gap {
                for y in 0..HEIGHT {
                    assert_eq!(c.pixel(x, y), GROUND, "{x}, {y}");
                }
            }
            // One "!" down its middle: two marks, stem and dot, whole,
            // inside the safe rows; red beside it.
            let x = band.start + (CRIT_BAND_W - EDGE_FLAG_W) / 2.0;
            let col = (x + EDGE_FLAG_W / 2.0) as u32;
            let lit: Vec<bool> = (0..HEIGHT).map(|y| c.pixel(col, y) == CRIT_INK).collect();
            assert_eq!(lit.windows(2).filter(|p| !p[0] && p[1]).count(), 2);
            let rows: Vec<u32> = (0..HEIGHT).filter(|&y| lit[y as usize]).collect();
            assert!(rows[0] >= SAFE as u32 && *rows.last().unwrap() < HEIGHT - SAFE as u32);
            assert_eq!(c.pixel(x as u32 - 1, mid), CRIT);
            assert_eq!(c.pixel((x + EDGE_FLAG_W) as u32, mid), CRIT);
        }
        // A name too long to spell: its icon over a short "!", inside the
        // safe rows, clear of each other, at either end.
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        for icon in [
            icons::CPU,
            icons::GPU,
            icons::MEMORY,
            icons::GAUGE,
            icons::THERMOMETER,
        ] {
            let one = Some(BandReading {
                icon,
                name: "GPU load".into(),
                ..BandReading::default()
            });
            let names = BandNames {
                left: one.clone(),
                right: one,
            };
            let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
            r.draw_bands(&mut c, on(true, true), &names, 1.0);
            for right in [false, true] {
                let band = crit_band_span(right);
                let lit: Vec<bool> = (0..HEIGHT)
                    .map(|y| {
                        (band.start as u32..band.end as u32).any(|x| c.pixel(x, y).g > CRIT.g + 40)
                    })
                    .collect();
                let first = lit.iter().position(|l| *l).unwrap() as f32;
                let last = lit.iter().rposition(|l| *l).unwrap() as f32;
                assert!(
                    first > SAFE && last < HEIGHT as f32 - SAFE - 1.0,
                    "{icon:?}"
                );
                assert!(
                    !lit[CRIT_BAND_BANG_Y as usize - 1],
                    "{icon:?} meets the mark"
                );
            }
        }
        // Dimmed by the brightness setting alone.
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        draw_crit_bands(&mut c, on(false, true), 0.6, |_, _, _, _| false);
        assert_eq!(c.pixel(WIDTH - 1, mid), dimmed(CRIT, 0.6));
        assert_eq!(c.pixel(0, mid), CARD, "no band that side");
    }

    /// A band spells a short name down itself: in every typeface, each
    /// letter whole inside the band, clear of the next and of the rows the
    /// bezel may hide. A longer name is not spelled, nor cut to fit.
    #[test]
    fn a_critical_band_spells_a_short_name() {
        let band_letters = |name| super::band_letters("gpu.temp", name);
        assert_eq!(band_letters("gpu"), band_letters(" GPU "));
        assert_eq!(band_letters("GPU").map(|l| l.len()), Some(3));
        assert_eq!(super::band_letters("gpu.load", "GPU"), None, "its gauge");
        for long in ["", "NVME", "GPU load", "Living", "A B", "1 %"] {
            assert_eq!(band_letters(long), None, "{long:?}");
        }
        for font in crate::fonts::FontChoice::ALL {
            let mut r = Renderer::new(Theme::default(), font.load());
            for name in ["CPU", "GPU", "RAM", "MMM", "WWW"] {
                let one = Some(BandReading {
                    icon: icons::CPU,
                    name: name.into(),
                    ..BandReading::default()
                });
                let names = BandNames {
                    left: one.clone(),
                    right: one,
                };
                let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
                let both = Bands {
                    left: true,
                    right: true,
                };
                r.draw_bands(&mut c, both, &names, 1.0);
                for right in [false, true] {
                    let band = crit_band_span(right);
                    let ink = |x: u32, y: u32| c.pixel(x, y).g > CRIT.g + 60;
                    let cols = band.start as u32..band.end as u32;
                    let rows: Vec<bool> = (0..HEIGHT)
                        .map(|y| cols.clone().any(|x| ink(x, y)))
                        .collect();
                    let runs = rows.windows(2).filter(|p| !p[0] && p[1]).count();
                    let what = format!("{font} {name} right={right}");
                    assert_eq!(runs, 3, "three letters: {what}");
                    let first = rows.iter().position(|l| *l).unwrap() as f32;
                    let last = rows.iter().rposition(|l| *l).unwrap() as f32;
                    assert!(first >= SAFE && last < HEIGHT as f32 - SAFE, "{what}");
                    // None of them past the band's own edge.
                    let past = if right {
                        band.start as u32 - 1
                    } else {
                        band.end as u32
                    };
                    assert!((0..HEIGHT).all(|y| c.pixel(past, y) == GROUND), "{what}");
                }
            }
        }
    }

    /// The picker's title names the layout in use under it, in cream as
    /// its card's name is, where the whole name fits; a longer name is
    /// left to its card's bar, and the title stands alone in TEXT2.
    #[test]
    fn the_picker_title_names_the_layout_in_use_where_it_fits() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let names: Vec<String> = ["Desk", "Late-night streaming with chat", "Night"]
            .map(String::from)
            .to_vec();
        let cream_in_title = |c: &Canvas| {
            let right = (PICKER_LANE_L - PICKER_MORE_W) as u32;
            (0..right)
                .flat_map(|x| (CARD_Y as u32..HEIGHT).map(move |y| (x, y)))
                .filter(|&(x, y)| c.pixel(x, y) == TEXT)
                .count()
        };
        let desk = r.render_picker(&names, 0, None, picker_home(3, 0));
        assert!(cream_in_title(&desk) > 20, "Desk named");
        let long = r.render_picker(&names, 1, None, picker_home(3, 1));
        assert_eq!(cream_in_title(&long), 0, "too long: the title alone");
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        assert!(p.measure(Face::Word, &LABEL, &names[1]) > PICKER_TITLE_ROOM);
        assert!(p.measure(Face::Word, &LABEL, "Default") <= PICKER_TITLE_ROOM);
    }

    /// The picker says what it is, shows a way out, and never shows a card
    /// cut by an end at rest: its lane holds three whole cards, the title
    /// and the close key stand outside it.
    #[test]
    fn the_picker_is_titled_closable_and_never_cut_at_rest() {
        let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
        let mut c = Canvas::new(WIDTH, HEIGHT, CARD);
        let mut p = r.pen(&mut c);
        let lane = PICKER_LANE_R - PICKER_LANE_L;
        assert_eq!(lane, 3.0 * PICKER_CARD_W + 2.0 * PICKER_GAP);
        let title = p.measure(Face::Word, &LABEL, "Layouts");
        assert!(title <= PICKER_TITLE_ROOM, "{title}");
        const { assert!(PICKER_CLOSE_W >= TARGET_MIN) };
        assert!(PICKER_CLOSE_X + PICKER_CLOSE_W <= WIDTH as f32 - SAFE);
        // Matt's own layout name, whole.
        let name_room = PICKER_CARD_W - 2.0 * PAD;
        assert!(p.measure(Face::Word, &TITLE, "Forecast test") <= name_room);

        let names: Vec<String> = ["Coding", "Desk", "Focus", "Gaming", "Home", "Movies"]
            .map(String::from)
            .to_vec();
        for count in [2, 3, 6] {
            for selected in 0..count {
                let home = picker_home(count, selected);
                // At rest every card that shows is whole, in the lane.
                for &l in &picker_lefts(count, home) {
                    let whole =
                        l >= PICKER_LANE_L - 0.5 && l + PICKER_CARD_W <= PICKER_LANE_R + 0.5;
                    let gone = l + PICKER_CARD_W <= PICKER_LANE_L - PICKER_GAP + 0.5
                        || l >= PICKER_LANE_R + PICKER_GAP - 0.5;
                    assert!(whole || gone, "{count}, {selected}: a card at {l}");
                }
                let canvas = r.render_picker(&names[..count], 0, Some(selected), home);
                // The slots show ground, or a chevron's TEXT2, never a key.
                for x in [PICKER_LANE_L - 2.0, PICKER_LANE_R + 1.0] {
                    for y in [CARD_Y as u32 + 4, 40] {
                        assert_ne!(canvas.pixel(x as u32, y), KEY, "{count}: {x}, {y}");
                    }
                }
                // The close key: a raised face at the right end.
                let kx = (PICKER_CLOSE_X + 4.0) as u32;
                assert_eq!(canvas.pixel(kx, 30), KEY, "{count}");
            }
        }
        // The layout in use: a bar under its name, as wide as the name's
        // room, cream on a key face.
        let canvas = r.render_picker(&names[..2], 0, Some(1), picker_home(2, 1));
        let l = picker_lefts(2, picker_home(2, 1))[0];
        let y = (PICKER_NOW_Y + 1.0) as u32;
        for x in [
            l + PAD + 2.0,
            l + PICKER_CARD_W / 2.0,
            l + PICKER_CARD_W - PAD - 2.0,
        ] {
            assert_eq!(canvas.pixel(x as u32, y), TEXT, "{x}");
        }
    }
}
