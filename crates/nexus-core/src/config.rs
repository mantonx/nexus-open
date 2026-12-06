//! The config file: settings plus the pages shown on the strip.
//!
//! One human-editable TOML file. Loading is two steps: parse (syntax and
//! types, with the line and column of any mistake) and validate (rules the
//! types cannot express, such as widths that must fit the strip). A config
//! that fails either step is rejected whole; the caller keeps the last good
//! one, so a typo never blanks the strip.

use std::collections::HashSet;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::WIDTH;
use crate::fonts::FontChoice;
use crate::theme::Rgb;

/// The layout used when there is no config file yet.
pub const DEFAULT: &str = include_str!("../assets/default.toml");

/// Layouts to start from, by name: their pages and takeovers. Any
/// settings in them are ignored when one is added.
pub const STARTERS: [(&str, &str); 4] = [
    ("Everything", DEFAULT),
    ("Monitor", include_str!("../assets/starters/monitor.toml")),
    ("Music", include_str!("../assets/starters/music.toml")),
    ("Minimal", include_str!("../assets/starters/minimal.toml")),
];

/// Narrowest widget that still fits a label and a value.
pub const MIN_WIDGET_WIDTH: u32 = 40;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub settings: Settings,
    // Defaulted so an empty file reaches `validate`, whose message says
    // what to add, instead of serde's "missing field `page`".
    #[serde(rename = "page", default)]
    pub pages: Vec<Page>,
    /// Where the weather is for. Without it there is no weather reading.
    pub weather: Option<Weather>,
    /// The news feeds. Without it, or with no feeds, nothing is fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news: Option<NewsConfig>,
    /// What the media widget may show of the player's: its artwork.
    #[serde(default, skip_serializing_if = "MediaConfig::is_default")]
    pub media: MediaConfig,
    /// Rows that briefly cover the strip when a signal changes.
    #[serde(rename = "takeover", default)]
    pub takeovers: Vec<Takeover>,
    /// Programs that publish signals.
    #[serde(rename = "source", default)]
    pub sources: Vec<Source>,
}

/// A program the daemon runs that publishes signals: one JSON object per
/// line on its standard output. See docs/EXTERNAL_SOURCES.md.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Letters, digits, `-` and `_`: it names the program in logs and, on
    /// Linux, its systemd unit.
    pub name: String,
    /// The program and its arguments. No shell, as for a `run` action.
    pub run: Vec<String>,
    /// Off keeps the source in the config without running it.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// A row of widgets that covers the strip, or one end of it, for a few
/// seconds when one of its signals changes: the new track, the new volume.
/// A touch on it keeps it up; a swipe or the timer puts the page back.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Takeover {
    pub name: String,
    /// Signals whose change shows it. Not when a signal first appears, and
    /// not while the page on the strip already shows that signal.
    pub on_change: Vec<String>,
    /// How long it stays after the change or the last touch on it.
    pub seconds: f64,
    /// Which part of the strip it covers. Beside a partial one the page
    /// stays on the strip and works as usual.
    #[serde(default, skip_serializing_if = "Align::is_full")]
    pub align: Align,
    /// Its width in pixels, for `left` and `right`; a full one has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(rename = "widget", default)]
    pub widgets: Vec<Widget>,
}

/// Where a takeover sits on the strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Full,
    Left,
    Right,
}

impl Align {
    pub fn is_full(&self) -> bool {
        *self == Align::Full
    }

    /// How a layout writes it: `full`, `left` or `right`.
    pub fn id(self) -> &'static str {
        match self {
            Align::Full => "full",
            Align::Left => "left",
            Align::Right => "right",
        }
    }
}

impl Takeover {
    /// The pixels it covers: its first column and its width. A partial one
    /// without a width that fits (which `validate` refuses) counts as full.
    pub fn span(&self) -> (u32, u32) {
        match (self.align, self.width) {
            (Align::Left, Some(w)) if w <= WIDTH => (0, w),
            (Align::Right, Some(w)) if w <= WIDTH => (WIDTH - w, w),
            _ => (0, WIDTH),
        }
    }
}

/// Bounds for a takeover's `seconds`.
pub const TAKEOVER_SECONDS: std::ops::RangeInclusive<f64> = 0.5..=60.0;

/// The `[weather]` section: a place name to look up, or coordinates.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weather {
    /// "City" or "City, region, country". Looked up once per change.
    pub location: Option<String>,
    /// Coordinates in degrees. When given, the location is not looked up.
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

/// The `[media]` section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaConfig {
    pub album_art: AlbumArt,
}

impl MediaConfig {
    pub fn is_default(&self) -> bool {
        *self == MediaConfig::default()
    }
}

/// Where the media widget's artwork may come from. It is the address the
/// player gives (MPRIS `mpris:artUrl`), so a web address is one the
/// player itself has already fetched from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AlbumArt {
    /// Files on this computer and images inside the address (`file://`,
    /// `data:`); nothing is fetched from the network.
    Local,
    /// Also `https://` and `http://`: fetched from the player's image
    /// host with a plain GET.
    #[default]
    All,
    /// Never; the generated placeholder always.
    Off,
}

impl AlbumArt {
    /// As written in a layout and stored: "local", "all" or "off".
    pub fn name(self) -> &'static str {
        match self {
            AlbumArt::Local => "local",
            AlbumArt::All => "all",
            AlbumArt::Off => "off",
        }
    }

    pub fn from_name(name: &str) -> Option<AlbumArt> {
        [AlbumArt::Local, AlbumArt::All, AlbumArt::Off]
            .into_iter()
            .find(|a| a.name() == name)
    }
}

/// How long each headline shows by default.
pub const NEWS_ROTATE: Duration = Duration::from_secs(12);
/// How old a headline may be by default before it is dropped.
pub const NEWS_MAX_AGE: Duration = Duration::from_secs(48 * 3600);
/// The shortest `rotate` honoured. Faster than this a headline cannot be
/// read before it changes, and the strip would never be at rest.
pub const NEWS_MIN_ROTATE: Duration = Duration::from_secs(2);

/// The `[news]` section: which feeds, and how headlines are shown.
///
/// Durations are a number of seconds (`rotate = 12`) or a number with a
/// unit: `"30s"`, `"15m"`, `"48h"`, `"2d"`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewsConfig {
    /// Feed addresses (RSS, Atom or JSON Feed), in the order the user added
    /// them; on a tie the earlier feed's copy of a story is the one shown.
    /// Only `https://` and `http://` addresses are fetched; others are
    /// reported in the log and skipped. Empty means no news at all.
    pub feeds: Vec<String>,
    /// How long each headline shows before the next. At least
    /// [`NEWS_MIN_ROTATE`]; shorter values are treated as that.
    #[serde(with = "duration")]
    pub rotate: Duration,
    /// Headlines published longer ago than this are not shown, so a feed
    /// that stops updating does not leave week-old news on the strip.
    #[serde(with = "duration")]
    pub max_age: Duration,
}

impl Default for NewsConfig {
    fn default() -> Self {
        NewsConfig {
            feeds: Vec::new(),
            rotate: NEWS_ROTATE,
            max_age: NEWS_MAX_AGE,
        }
    }
}

impl NewsConfig {
    /// Whether it names any feed at all: without one the news widget is
    /// "not set up".
    pub fn has_feeds(&self) -> bool {
        self.feeds.iter().any(|f| !f.trim().is_empty())
    }
}

/// Durations in the config: seconds as a number, or a number with a unit.
pub mod duration {
    use std::fmt;
    use std::time::Duration;

    use serde::de::{self, Visitor};
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format(*d))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        d.deserialize_any(DurationVisitor)
    }

    struct DurationVisitor;

    impl Visitor<'_> for DurationVisitor {
        type Value = Duration;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str(r#"seconds, or a time such as "30s", "15m", "48h" or "2d""#)
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Duration, E> {
            Ok(Duration::from_secs(v))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Duration, E> {
            u64::try_from(v)
                .map(Duration::from_secs)
                .map_err(|_| E::invalid_value(de::Unexpected::Signed(v), &self))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Duration, E> {
            Duration::try_from_secs_f64(v)
                .map_err(|_| E::invalid_value(de::Unexpected::Float(v), &self))
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Duration, E> {
            parse(v).ok_or_else(|| E::invalid_value(de::Unexpected::Str(v), &self))
        }
    }

    /// "90s", "15m", "48h", "2d", or a bare number of seconds.
    pub fn parse(text: &str) -> Option<Duration> {
        let text = text.trim();
        let split = text
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(text.len());
        let (number, unit) = text.split_at(split);
        let number: f64 = number.parse().ok()?;
        let scale = match unit.trim() {
            "" | "s" => 1.0,
            "m" | "min" => 60.0,
            "h" => 3600.0,
            "d" => 86400.0,
            _ => return None,
        };
        Duration::try_from_secs_f64(number * scale).ok()
    }

    /// The largest of h, m and s that writes it as a whole number, so
    /// 48 hours stays "48h" rather than "2d" or "172800s".
    pub fn format(d: Duration) -> String {
        let secs = d.as_secs();
        if d.subsec_nanos() != 0 {
            format!("{}s", d.as_secs_f64())
        } else if secs != 0 && secs.is_multiple_of(3600) {
            format!("{}h", secs / 3600)
        } else if secs != 0 && secs.is_multiple_of(60) {
            format!("{}m", secs / 60)
        } else {
            format!("{secs}s")
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// The face for words on the strip. Numerals are always Rubik.
    #[serde(deserialize_with = "font_from_id", serialize_with = "font_to_id")]
    pub font: FontChoice,
    pub temperature: Temperature,
    pub clock: ClockFormat,
    /// The user's accent colour, written `"#rrggbb"` or as a preset's name
    /// (`theme::ACCENT_PRESETS`). `None`: the default, lilac.
    #[serde(
        deserialize_with = "accent_from_text",
        serialize_with = "accent_to_text",
        skip_serializing_if = "Option::is_none"
    )]
    pub accent: Option<Rgb>,
    /// Hours when the strip dims to `NIGHT_DIM`; none by default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub night: Option<Night>,
    /// Dim after a while with no touch and nothing at warning.
    #[serde(skip_serializing_if = "is_yes")]
    pub idle_dim: bool,
    /// How bright the strip is drawn, in percent of full, `BRIGHTNESS`:
    /// idle and night dim below it (DESIGN.md, Idle and night).
    #[serde(skip_serializing_if = "is_full")]
    pub brightness: u8,
}

/// The brightness setting's range, in percent. At its foot and at night
/// a lost reading's grey still stands at the smallest contrast Matt read
/// on the strip (`theme::DIM_FLOOR`).
pub const BRIGHTNESS: std::ops::RangeInclusive<u8> = 40..=100;

fn is_full(b: &u8) -> bool {
    *b == *BRIGHTNESS.end()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font: FontChoice::default(),
            temperature: Temperature::default(),
            clock: ClockFormat::default(),
            accent: None,
            night: None,
            idle_dim: true,
            brightness: *BRIGHTNESS.end(),
        }
    }
}

/// Night hours, written `{ from = "22:30", to = "07:00" }`: from the first
/// time up to the second, across midnight when the second is earlier.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Night {
    pub from: String,
    pub to: String,
}

impl Night {
    /// Both times as minutes after midnight, if both are written "HH:MM".
    pub fn minutes(&self) -> Option<(u32, u32)> {
        Some((clock_minutes(&self.from)?, clock_minutes(&self.to)?))
    }

    /// Whether `minute` (after midnight) is in the night.
    pub fn contains(&self, minute: u32) -> bool {
        match self.minutes() {
            Some((from, to)) if from <= to => (from..to).contains(&minute),
            Some((from, to)) => minute >= from || minute < to,
            None => false,
        }
    }
}

/// "07:30" as 450; `None` unless it is a time of day written "HH:MM".
pub fn clock_minutes(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    let ok = |s: &str| s.len() == 2 && s.chars().all(|c| c.is_ascii_digit());
    if !ok(h) || !ok(m) {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Temperature {
    #[default]
    Celsius,
    Fahrenheit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum ClockFormat {
    #[default]
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub name: String,
    #[serde(rename = "widget", default)]
    pub widgets: Vec<Widget>,
}

/// One zone on a page. `type` picks the variant.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Widget {
    /// Date, time and AM/PM from the system clock.
    Clock {
        width: u32,
        /// Not drawn: the clock has no icon. Kept, like on any widget.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// One reading, such as a temperature, with its fixed-scale bar and
    /// thresholds. The `weather.temp` signal draws as the weather.
    Value {
        width: u32,
        label: String,
        signal: String,
        /// Accepted for layouts written before the strip's redesign; the
        /// reading is drawn with its fixed-scale bar either way.
        #[serde(default)]
        graph: Option<GraphStyle>,
        /// A Phosphor icon's name, instead of the one the signal gives.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        /// The bar's scale `[min, max]` in the signal's base unit, instead
        /// of the fixed one for its kind of reading.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scale: Option<[f64; 2]>,
        /// The second reading's name on hero cards.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        second_label: Option<String>,
        /// Thresholds in the signal's base unit (°C for temperatures), so
        /// they mean the same thing whichever display unit is chosen.
        #[serde(default)]
        warn: Option<f64>,
        #[serde(default)]
        crit: Option<f64>,
        /// A second signal, shown beside the first, with its own
        /// thresholds in its own base unit.
        #[serde(default)]
        second: Option<String>,
        #[serde(default)]
        second_warn: Option<f64>,
        #[serde(default)]
        second_crit: Option<f64>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// Download and upload rates, each over its fixed-scale bar.
    Rate {
        width: u32,
        label: String,
        down: String,
        up: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// A bar to drag along: volume, position in the track, or anything a
    /// command can set. A touch that lands on it belongs to it, so pages
    /// cannot be swiped from a slider.
    Slider {
        width: u32,
        label: String,
        controls: SliderControl,
        /// For `controls = { run = … }`: a 0–100 signal for the bar to
        /// show. Without one, it shows the last value set.
        #[serde(default)]
        signal: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// What is playing: title, artist and progress, from the `media.*`
    /// signals.
    Media {
        width: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// One news headline at a time, from the `news.*` signals, with its
    /// source and age. A tap opens the article and a hold shows the next
    /// headline, unless `tap` or `hold` say otherwise.
    News {
        width: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// The weather to come, from the `weather.h*`, `weather.d*` and
    /// `weather.next` signals: the next hours, the next days, or the next
    /// change in words. It is information: a tap does nothing unless
    /// `tap` says.
    Forecast {
        width: u32,
        #[serde(default)]
        show: ForecastShow,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
    /// A control to press: an icon and a label. It shows nothing live.
    Key {
        width: u32,
        /// A Phosphor icon's name (`icons::NAMES`). A name the bundled set
        /// lacks draws no icon.
        #[serde(default)]
        icon: Option<String>,
        #[serde(default)]
        label: Option<String>,
        /// A second line under the label, on hero keys.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<String>,
        #[serde(default)]
        tap: Option<Action>,
        #[serde(default)]
        hold: Option<Action>,
    },
}

impl Widget {
    pub fn width(&self) -> u32 {
        match self {
            Widget::Clock { width, .. }
            | Widget::Slider { width, .. }
            | Widget::Media { width, .. }
            | Widget::Value { width, .. }
            | Widget::Rate { width, .. }
            | Widget::News { width, .. }
            | Widget::Forecast { width, .. }
            | Widget::Key { width, .. } => *width,
        }
    }

    /// The same widget at another width.
    pub fn with_width(mut self, new: u32) -> Widget {
        match &mut self {
            Widget::Clock { width, .. }
            | Widget::Slider { width, .. }
            | Widget::Media { width, .. }
            | Widget::Value { width, .. }
            | Widget::Rate { width, .. }
            | Widget::News { width, .. }
            | Widget::Forecast { width, .. }
            | Widget::Key { width, .. } => *width = new,
        }
        self
    }

    /// What a tap does, if anything.
    pub fn tap(&self) -> Option<&Action> {
        match self {
            Widget::Clock { tap, .. }
            | Widget::Slider { tap, .. }
            | Widget::Media { tap, .. }
            | Widget::Value { tap, .. }
            | Widget::Rate { tap, .. }
            | Widget::News { tap, .. }
            | Widget::Forecast { tap, .. }
            | Widget::Key { tap, .. } => tap.as_ref(),
        }
    }

    /// The icon the layout names for it, if any.
    pub fn icon(&self) -> Option<&str> {
        match self {
            Widget::Clock { icon, .. }
            | Widget::Slider { icon, .. }
            | Widget::Media { icon, .. }
            | Widget::Value { icon, .. }
            | Widget::Rate { icon, .. }
            | Widget::News { icon, .. }
            | Widget::Forecast { icon, .. }
            | Widget::Key { icon, .. } => icon.as_deref(),
        }
    }

    /// What a long press does, if anything.
    pub fn hold(&self) -> Option<&Action> {
        match self {
            Widget::Clock { hold, .. }
            | Widget::Slider { hold, .. }
            | Widget::Media { hold, .. }
            | Widget::Value { hold, .. }
            | Widget::Rate { hold, .. }
            | Widget::News { hold, .. }
            | Widget::Forecast { hold, .. }
            | Widget::Key { hold, .. } => hold.as_ref(),
        }
    }
}

/// What a forecast widget shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ForecastShow {
    /// The next hours, one column every three hours.
    Hours,
    /// The days after today, one column each.
    Days,
    /// The next change in the weather, in words: "Rain from 15:00".
    Next,
    /// The next change in words and three small columns for the parts
    /// of the day to come ("Morning", "Evening", "Tomorrow"), where they
    /// fit; narrower, the sentence alone. The default (Matt, 2026-12-05;
    /// `DESIGN.md`, Forecast): a layout that names no `show` gets it.
    #[default]
    #[serde(rename = "next-parts")]
    NextParts,
}

/// What a tap or a long press on a widget does. Written as a one-key table:
/// `tap = { page = "Clock" }`, `hold = { media = "next" }`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    /// Show a page: "next", "prev", or a page's name.
    Page(String),
    /// Start a program: the program, then its arguments. There is no shell,
    /// so nothing in it is expanded or interpreted; write
    /// `["sh", "-c", "…"]` to get one.
    Run(Vec<String>),
    /// Open a URL or a file in the desktop's default app.
    Open(String),
    /// Control the player the media widget shows.
    Media(MediaCommand),
    /// Set a signal to a value: a number if it reads as one, else text.
    Publish { signal: String, value: String },
    /// The news headline: open it, or show the next one.
    News(NewsCommand),
    /// Open the desktop's default music player: the app `xdg-mime` names
    /// for `audio/mpeg`, started with `gtk-launch`. When none can be found
    /// (no `xdg-mime`, no `gtk-launch`, or no default set), show the page
    /// `fallback` instead, if given: `{ player = { fallback = "Music" } }`.
    Player {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback: Option<String>,
    },
}

/// What a `news` action does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NewsCommand {
    /// Open the article showing (`news.link`) in the default browser: the
    /// one showing when the finger landed, so a headline that changes
    /// under the finger does not open a different story.
    Open,
    /// Show the next headline now.
    Next,
}

/// What a slider sets.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum SliderControl {
    /// The default audio output's volume, 0–100%, set as the finger moves.
    Volume,
    /// The position in the track the media widget shows, set on release.
    Seek,
    /// A program and its arguments, run as the finger moves with `{value}`
    /// replaced by 0–100. Runs are never queued: a slow command is next run
    /// with the latest value only.
    Run(Vec<String>),
}

/// Stands for the slider's value, 0–100, in a `run` slider's arguments.
pub const SLIDER_VALUE: &str = "{value}";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphStyle {
    Area,
    Line,
}

fn font_to_id<S: Serializer>(font: &FontChoice, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(font.id())
}

fn font_from_id<'de, D: Deserializer<'de>>(d: D) -> Result<FontChoice, D::Error> {
    let id = String::deserialize(d)?;
    id.parse().map_err(serde::de::Error::custom)
}

/// Reads an accent colour written `"#rrggbb"`, in either case, or a
/// preset's name (`theme::ACCENT_PRESETS`). The error names the key and
/// shows the forms.
pub fn parse_colour(text: &str) -> Result<Rgb, String> {
    if let Some(c) = crate::theme::accent_preset(text) {
        return Ok(c);
    }
    let hex = text
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()));
    match hex.and_then(|h| u32::from_str_radix(h, 16).ok()) {
        Some(v) => Ok(Rgb::hex(v)),
        None => {
            let names: Vec<&str> = crate::theme::ACCENT_PRESETS
                .iter()
                .map(|(n, _)| *n)
                .collect();
            Err(tr!(
                "accent must be a colour written \"#rrggbb\", as in accent = \"#5aa0e0\", or one of {names}; \"{text}\" is neither",
                names = names.join(", "),
                text = text
            ))
        }
    }
}

/// A colour as a layout writes it: `#5aa0e0`.
pub fn colour_text(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// An accent as a layout writes it: a preset's name if it is one exactly,
/// else `#5aa0e0`.
pub fn accent_text(c: Rgb) -> String {
    crate::theme::accent_preset_name(c).map_or_else(|| colour_text(c), str::to_string)
}

fn accent_to_text<S: Serializer>(accent: &Option<Rgb>, s: S) -> Result<S::Ok, S::Error> {
    match accent {
        Some(c) => s.serialize_str(&accent_text(*c)),
        None => s.serialize_none(),
    }
}

fn accent_from_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Rgb>, D::Error> {
    match Option::<String>::deserialize(d)? {
        Some(text) => parse_colour(&text)
            .map(Some)
            .map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}

/// Why a config was rejected. The message names the place and the fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Parses and validates a config file's text.
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        let config: Config = toml::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// The built-in layout.
    pub fn default_layout() -> Config {
        Config::parse(DEFAULT).expect("bundled default.toml must be valid")
    }

    /// Index of the page with this name.
    pub fn page_index(&self, name: &str) -> Option<usize> {
        self.pages.iter().position(|p| p.name == name)
    }

    /// What opens the user's music player: the tap of the layout's Music
    /// key (a key with the `music-notes` icon or labelled "Music"), when
    /// it opens the default player, starts a program or opens something.
    /// A media widget with nothing playing and no `tap` of its own does
    /// this on a tap. A key that only shows a page opens no player, so it
    /// does not count.
    pub fn music_action(&self) -> Option<&Action> {
        self.pages
            .iter()
            .flat_map(|p| &p.widgets)
            .filter_map(|w| match w {
                Widget::Key {
                    icon, label, tap, ..
                } if icon.as_deref() == Some("music-notes")
                    || label.as_deref() == Some("Music") =>
                {
                    tap.as_ref()
                }
                _ => None,
            })
            .find(|a| matches!(a, Action::Player { .. } | Action::Run(_) | Action::Open(_)))
    }

    /// Checks the rules the types cannot express. `parse` runs it; a
    /// config built another way (from the store) runs it itself.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !BRIGHTNESS.contains(&self.settings.brightness) {
            return Err(ConfigError(tr!(
                "brightness is {value}; it must be {min} to {max} (percent)",
                value = self.settings.brightness,
                min = BRIGHTNESS.start(),
                max = BRIGHTNESS.end()
            )));
        }
        if self.pages.is_empty() {
            return Err(ConfigError(
                tr!("no pages; add at least one [[page]] with a name").into(),
            ));
        }
        let mut names = HashSet::new();
        for page in &self.pages {
            // Translators: where in a layout a problem is: a page by its
            // name. The layout file's own words (page, takeover, widget,
            // tap, hold, and every key) stay in English.
            let at = tr!("page \"{name}\"", name = page.name);
            if page.name.trim().is_empty() {
                return Err(ConfigError(tr!("a page has an empty name").into()));
            }
            if !names.insert(page.name.as_str()) {
                return Err(ConfigError(tr!(
                    "{page} appears twice; page names must be unique",
                    page = at
                )));
            }
            self.check_widgets(&at, &page.widgets, WIDTH)?;
            let sliders = page
                .widgets
                .iter()
                .filter(|w| matches!(w, Widget::Slider { .. }));
            let only_sliders = !page.widgets.is_empty() && sliders.count() == page.widgets.len();
            if self.pages.len() > 1 && only_sliders {
                return Err(ConfigError(tr!(
                    "{page} has only sliders, so it could not be swiped away; add another widget",
                    page = at
                )));
            }
        }
        let mut names = HashSet::new();
        for t in &self.takeovers {
            // Translators: where in a layout a problem is: a takeover by
            // its name.
            let at = tr!("takeover \"{name}\"", name = t.name);
            let err = |m: String| Err(ConfigError(m));
            if t.name.trim().is_empty() {
                return Err(ConfigError(tr!("a takeover has an empty name").into()));
            }
            if !names.insert(t.name.as_str()) {
                return err(tr!(
                    "{takeover}: appears twice; takeover names must be unique",
                    takeover = at
                ));
            }
            if t.on_change.is_empty() || t.on_change.iter().any(|s| s.trim().is_empty()) {
                return err(tr!(
                    "{takeover}: on_change needs signal names, as in on_change = [\"media.title\"]",
                    takeover = at
                ));
            }
            if t.on_change.iter().any(|s| s.starts_with("news.")) {
                return err(tr!(
                    "{takeover}: news never takes over the strip: a headline is not certain enough to interrupt; put a news widget on a page instead",
                    takeover = at
                ));
            }
            if !TAKEOVER_SECONDS.contains(&t.seconds) {
                return err(tr!(
                    "{takeover}: seconds is {seconds}; it must be {min} to {max}",
                    takeover = at,
                    seconds = t.seconds,
                    min = TAKEOVER_SECONDS.start(),
                    max = TAKEOVER_SECONDS.end()
                ));
            }
            if t.widgets.is_empty() {
                return err(tr!(
                    "{takeover}: it has no widgets; add a [[takeover.widget]]",
                    takeover = at
                ));
            }
            let room = match (t.align, t.width) {
                (Align::Full, None) => WIDTH,
                (Align::Full, Some(_)) => {
                    return err(tr!(
                        "{takeover}: width is only for a takeover with align = \"left\" or \"right\"; a full one is as wide as the strip",
                        takeover = at
                    ));
                }
                (align, None) => {
                    return err(tr!(
                        "{takeover}: align = \"{align}\" needs a width in pixels, as in width = 320",
                        takeover = at,
                        align = align.id()
                    ));
                }
                (_, Some(w)) if !(MIN_WIDGET_WIDTH..=WIDTH).contains(&w) => {
                    return err(tr!(
                        "{takeover}: width is {width}; it must be {min} to {max} px",
                        takeover = at,
                        width = w,
                        min = MIN_WIDGET_WIDTH,
                        max = WIDTH
                    ));
                }
                (_, Some(w)) => w,
            };
            self.check_widgets(&at, &t.widgets, room)?;
        }
        let mut names = HashSet::new();
        for source in &self.sources {
            // Translators: where in a layout a problem is: a source by its
            // name.
            let at = tr!("source \"{name}\"", name = source.name);
            let fits = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            if source.name.is_empty() || !source.name.chars().all(fits) {
                return Err(ConfigError(tr!(
                    "{source}: a source name is letters, digits, - and _ only",
                    source = at
                )));
            }
            if !names.insert(source.name.as_str()) {
                return Err(ConfigError(tr!(
                    "{source} appears twice; source names must be unique",
                    source = at
                )));
            }
            if source.run.first().is_none_or(|p| p.trim().is_empty()) {
                return Err(ConfigError(tr!(
                    "{source}: run needs a program, as in run = [\"python3\", \"stars.py\"]",
                    source = at
                )));
            }
        }
        if let Some(w) = &self.weather {
            w.validate()?;
        }
        if let Some(night) = &self.settings.night
            && night.minutes().is_none()
        {
            return Err(ConfigError(tr!(
                "[settings] night: times are written \"HH:MM\", as in night = {{ from = \"22:30\", to = \"07:00\" }}; got from = \"{from}\", to = \"{to}\"",
                from = night.from,
                to = night.to
            )));
        }
        Ok(())
    }
}

impl Config {
    /// The rules every row of widgets follows, page or takeover. `at` names
    /// the row in messages; `room` is how wide the row is.
    fn check_widgets(&self, at: &str, widgets: &[Widget], room: u32) -> Result<(), ConfigError> {
        // Translators: where in a layout a problem is: a widget by its
        // place in a row ("page \"Home\", widget 2").
        let at_widget = |i: usize| tr!("{row}, widget {n}", row = at, n = i + 1);
        for (i, w) in widgets.iter().enumerate() {
            if w.width() < MIN_WIDGET_WIDTH {
                return Err(ConfigError(tr!(
                    "{widget}: width {width} is too narrow; the minimum is {min}",
                    widget = at_widget(i),
                    width = w.width(),
                    min = MIN_WIDGET_WIDTH
                )));
            }
        }
        let total: u32 = widgets.iter().map(Widget::width).sum();
        if total > room {
            return Err(ConfigError(if room == WIDTH {
                tr!(
                    "{row}: widget widths add up to {total} px, but the strip is {room} px wide",
                    row = at,
                    total = total,
                    room = room
                )
            } else {
                tr!(
                    "{row}: widget widths add up to {total} px, but it is {room} px wide",
                    row = at,
                    total = total,
                    room = room
                )
            }));
        }
        for (i, w) in widgets.iter().enumerate() {
            if let Widget::Slider {
                controls,
                tap,
                hold,
                ..
            } = w
            {
                if tap.is_some() || hold.is_some() {
                    return Err(ConfigError(tr!(
                        "{widget}: a slider uses touches itself, so it cannot have tap or hold",
                        widget = at_widget(i)
                    )));
                }
                if let SliderControl::Run(argv) = controls
                    && (argv.is_empty() || !argv.iter().any(|a| a.contains(SLIDER_VALUE)))
                {
                    return Err(ConfigError(tr!(
                        "{widget}: a run slider needs a program and {value} in its arguments",
                        widget = at_widget(i),
                        value = SLIDER_VALUE
                    )));
                }
            }
            if let Widget::Value {
                second,
                second_warn,
                second_crit,
                scale,
                ..
            } = w
            {
                if let Some([lo, hi]) = scale
                    && !(lo.is_finite() && hi.is_finite() && lo < hi)
                {
                    return Err(ConfigError(tr!(
                        "{widget}: scale is [min, max] with min below max, as in scale = [0, 100]",
                        widget = at_widget(i)
                    )));
                }
                match second {
                    Some(s) if s.trim().is_empty() => {
                        return Err(ConfigError(tr!(
                            "{widget}: second is empty; name a signal, or leave second out",
                            widget = at_widget(i)
                        )));
                    }
                    None if second_warn.is_some() || second_crit.is_some() => {
                        return Err(ConfigError(tr!(
                            "{widget}: second_warn and second_crit need a second signal",
                            widget = at_widget(i)
                        )));
                    }
                    _ => {}
                }
            }
            for (gesture, action) in [("tap", w.tap()), ("hold", w.hold())] {
                if let Some(action) = action {
                    self.check_action(action).map_err(|m| {
                        ConfigError(tr!(
                            // Translators: a problem with a widget's tap or
                            // hold action: "page \"Home\", widget 2, tap: …".
                            // {gesture} is the layout file's key, tap or hold.
                            "{widget}, {gesture}: {problem}",
                            widget = at_widget(i),
                            gesture = gesture,
                            problem = m
                        ))
                    })?;
                }
            }
        }
        Ok(())
    }

    fn check_action(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Page(target) => {
                let known =
                    matches!(target.as_str(), "next" | "prev") || self.page_index(target).is_some();
                if !known {
                    return Err(tr!(
                        "no page called \"{target}\"; use a page name, \"next\" or \"prev\"",
                        target = target
                    ));
                }
            }
            Action::Player {
                fallback: Some(target),
            } if self.page_index(target).is_none() => {
                return Err(tr!(
                    "no page called \"{target}\" to show when no music player is found",
                    target = target
                ));
            }
            Action::Run(argv) if argv.first().is_none_or(|p| p.trim().is_empty()) => {
                return Err(tr!("run needs a program, as in run = [\"pavucontrol\"]").into());
            }
            Action::Open(target) if target.trim().is_empty() => {
                return Err(tr!("open needs a URL or a file").into());
            }
            Action::Publish { signal, .. } if signal.trim().is_empty() => {
                return Err(tr!("publish needs a signal name").into());
            }
            _ => {}
        }
        Ok(())
    }
}

impl Weather {
    fn validate(&self) -> Result<(), ConfigError> {
        let err = |m: &str| Err(ConfigError(m.into()));
        match (self.latitude, self.longitude) {
            (Some(lat), Some(lon)) => {
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                    return err(tr!(
                        "[weather]: latitude must be -90 to 90 and longitude -180 to 180"
                    ));
                }
            }
            (None, None) => {
                if self.location.as_deref().is_none_or(|l| l.trim().is_empty()) {
                    return err(tr!(
                        "[weather]: give a location, or a latitude and a longitude"
                    ));
                }
            }
            _ => {
                return err(tr!(
                    "[weather]: give both latitude and longitude, or neither"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_music_player_is_what_a_music_key_runs_never_a_page() {
        // The default Music key opens the default player, and shows the
        // Music page when there is none.
        assert_eq!(
            Config::default_layout().music_action(),
            Some(&Action::Player {
                fallback: Some("Music".into())
            })
        );
        let c = Config::parse(
            "[[page]]\nname = \"A\"\n\
             [[page.widget]]\ntype = \"media\"\nwidth = 320\n\
             [[page.widget]]\ntype = \"key\"\nwidth = 160\nicon = \"music-notes\"\n\
             tap = { page = \"A\" }\n\
             [[page.widget]]\ntype = \"key\"\nwidth = 160\nlabel = \"Music\"\n\
             tap = { run = [\"rhythmbox\"] }\n",
        )
        .unwrap();
        assert_eq!(
            c.music_action(),
            Some(&Action::Run(vec!["rhythmbox".into()]))
        );
    }

    #[test]
    fn every_starter_is_valid_and_fills_its_pages() {
        for (name, text) in super::STARTERS {
            let c = Config::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            for p in &c.pages {
                let width: u32 = p.widgets.iter().map(|w| w.width()).sum();
                assert_eq!(width, 640, "{name}, page {}", p.name);
            }
        }
    }

    use super::*;

    #[test]
    fn actions_parse_and_are_checked() {
        let page = |tap: &str| {
            Config::parse(&format!(
                "[[page]]\nname = \"Main\"\n[[page.widget]]\ntype = \"clock\"\nwidth = 100\n{tap}\n"
            ))
        };
        let tap = |src: &str| page(src).unwrap().pages[0].widgets[0].tap().cloned();
        assert_eq!(
            tap("tap = { page = \"next\" }"),
            Some(Action::Page("next".into()))
        );
        assert_eq!(
            tap("tap = { run = [\"pavucontrol\", \"-t\", \"3\"] }"),
            Some(Action::Run(vec![
                "pavucontrol".into(),
                "-t".into(),
                "3".into()
            ]))
        );
        assert_eq!(
            tap("tap = { media = \"play-pause\" }"),
            Some(Action::Media(MediaCommand::PlayPause))
        );
        assert_eq!(
            tap("tap = { player = { fallback = \"Main\" } }"),
            Some(Action::Player {
                fallback: Some("Main".into())
            })
        );
        assert_eq!(
            tap("tap = { player = {} }"),
            Some(Action::Player { fallback: None })
        );
        let held = page("hold = { open = \"https://example.org\" }").unwrap();
        assert_eq!(
            held.pages[0].widgets[0].hold(),
            Some(&Action::Open("https://example.org".into()))
        );
        for (bad, says) in [
            ("tap = { page = \"Nope\" }", "no page called \"Nope\""),
            ("tap = { run = [] }", "run needs a program"),
            (
                "tap = { player = { fallback = \"Nope\" } }",
                "no page called \"Nope\" to show",
            ),
            ("tap = { player = { page = \"Main\" } }", "unknown field"),
            ("tap = { media = \"louder\" }", "unknown variant"),
            ("tap = { page = \"next\", run = [\"x\"] }", ""),
        ] {
            let e = page(bad).unwrap_err().0;
            assert!(e.contains(says), "{bad}: {e}");
        }
    }

    #[test]
    fn sliders_parse_and_are_checked() {
        let parse = |widget: &str, more: &str| {
            Config::parse(&format!(
                "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"slider\"\nwidth = 200\nlabel = \"S\"\n{widget}\n{more}\n[[page]]\nname = \"B\"\n"
            ))
        };
        let clock = "[[page.widget]]\ntype = \"clock\"\nwidth = 100\n";
        let controls = |src: &str| match &parse(src, clock).unwrap().pages[0].widgets[0] {
            Widget::Slider { controls, .. } => controls.clone(),
            _ => unreachable!(),
        };
        assert_eq!(controls("controls = \"volume\""), SliderControl::Volume);
        assert_eq!(controls("controls = \"seek\""), SliderControl::Seek);
        assert_eq!(
            controls("controls = { run = [\"ddcutil\", \"setvcp\", \"10\", \"{value}\"] }"),
            SliderControl::Run(vec![
                "ddcutil".into(),
                "setvcp".into(),
                "10".into(),
                "{value}".into()
            ])
        );
        for (widget, more, says) in [
            ("controls = \"volume\"", "", "only sliders"),
            (
                "controls = \"volume\"\ntap = { page = \"B\" }",
                clock,
                "cannot have tap",
            ),
            ("controls = { run = [\"ddcutil\"] }", clock, "{value}"),
        ] {
            let e = parse(widget, more).unwrap_err().0;
            assert!(e.contains(says), "{widget}: {e}");
        }
    }

    #[test]
    fn weather_needs_a_place() {
        let page = "\n[[page]]\nname = \"P\"\n";
        let ok = |w: &str| Config::parse(&format!("[weather]\n{w}{page}"));
        assert_eq!(
            ok("location = \"Jersey City\"\n")
                .unwrap()
                .weather
                .unwrap()
                .location
                .as_deref(),
            Some("Jersey City")
        );
        assert!(ok("latitude = 40.7\nlongitude = -74.0\n").is_ok());
        for bad in ["", "latitude = 40.7\n", "latitude = 91\nlongitude = 0\n"] {
            let e = ok(bad).unwrap_err().0;
            assert!(e.starts_with("[weather]"), "{bad:?} gave {e}");
        }
        assert_eq!(Config::parse(page).unwrap().weather, None);
    }

    #[test]
    fn default_layout_is_valid() {
        let c = Config::default_layout();
        assert!(!c.pages.is_empty());
        let names: Vec<&str> = c.pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Home", "Music", "System", "Launch", "Desk"]);
    }

    #[test]
    fn settings_parse() {
        let c = Config::parse(
            r#"
            [settings]
            font = "lato"
            temperature = "fahrenheit"
            clock = "12h"
            [[page]]
            name = "A"
            "#,
        )
        .unwrap();
        assert_eq!(c.settings.font, FontChoice::Lato);
        assert_eq!(c.settings.temperature, Temperature::Fahrenheit);
        assert_eq!(c.settings.clock, ClockFormat::H12);
    }

    #[test]
    fn brightness_is_a_percent_from_forty_and_full_unless_set() {
        let with = |b: &str| Config::parse(&format!("[settings]\n{b}\n[[page]]\nname = \"A\"\n"));
        assert_eq!(with("").unwrap().settings.brightness, 100);
        assert_eq!(with("brightness = 60").unwrap().settings.brightness, 60);
        for bad in ["brightness = 30", "brightness = 101", "brightness = 0"] {
            let e = with(bad).unwrap_err().to_string();
            assert!(e.contains("40 to 100"), "{bad}: {e}");
        }
    }

    #[test]
    fn the_accent_is_a_hex_colour_or_absent() {
        let with = |accent: &str| {
            Config::parse(&format!(
                "[settings]\naccent = {accent}\n[[page]]\nname = \"A\"\n"
            ))
        };
        assert_eq!(
            with("\"#5AA0e0\"").unwrap().settings.accent,
            Some(Rgb::hex(0x5aa0e0))
        );
        assert_eq!(Config::parse(PAGE).unwrap().settings.accent, None);
        for bad in [
            "\"blue\"",
            "\"#12345\"",
            "\"#1234567\"",
            "\"#gggggg\"",
            "\"5aa0e0\"",
            "3",
        ] {
            let e = with(bad).unwrap_err().0;
            assert!(e.contains("accent"), "{bad}: names the key: {e}");
        }
        let e = with("\"blue\"").unwrap_err().0;
        assert!(e.contains("#rrggbb") && e.contains("\"blue\""), "{e}");
        assert_eq!(colour_text(Rgb::hex(0x0a0b0c)), "#0a0b0c");
    }

    const PAGE: &str = "[[page]]\nname = \"A\"\n";

    #[test]
    fn keys_parse_with_their_actions() {
        let c = Config::parse(&format!(
            "{PAGE}[[page.widget]]\ntype = \"key\"\nwidth = 60\nicon = \"play\"\nlabel = \"Play\"\n\
             tap = {{ media = \"play-pause\" }}\nhold = {{ media = \"next\" }}\n\
             [[page.widget]]\ntype = \"key\"\nwidth = 40\n"
        ))
        .unwrap();
        let Widget::Key { icon, label, .. } = &c.pages[0].widgets[0] else {
            panic!("{:?}", c.pages[0].widgets[0])
        };
        assert_eq!(
            (icon.as_deref(), label.as_deref()),
            (Some("play"), Some("Play"))
        );
        assert_eq!(
            c.pages[0].widgets[0].tap(),
            Some(&Action::Media(MediaCommand::PlayPause))
        );
        assert_eq!(
            c.pages[0].widgets[0].hold(),
            Some(&Action::Media(MediaCommand::Next))
        );
        assert_eq!(c.pages[0].widgets[1].tap(), None, "both optional");
        let narrow = err(&format!(
            "{PAGE}[[page.widget]]\ntype = \"key\"\nwidth = 30\n"
        ));
        assert!(narrow.contains("too narrow"), "{narrow}");
        let typo = err(&format!(
            "{PAGE}[[page.widget]]\ntype = \"key\"\nwidth = 60\nicn = \"x\"\n"
        ));
        assert!(typo.contains("icn"), "{typo}");
    }

    #[test]
    fn a_value_may_have_a_second_reading() {
        let value = |more: &str| {
            Config::parse(&format!(
                "{PAGE}[[page.widget]]\ntype = \"value\"\nwidth = 160\nlabel = \"Load\"\nsignal = \"cpu.load\"\n{more}"
            ))
        };
        let c = value("second = \"mem.used\"\nsecond_warn = 80\nsecond_crit = 95\n").unwrap();
        let Widget::Value {
            second,
            second_warn,
            second_crit,
            ..
        } = &c.pages[0].widgets[0]
        else {
            unreachable!()
        };
        assert_eq!(
            (second.as_deref(), *second_warn, *second_crit),
            (Some("mem.used"), Some(80.0), Some(95.0))
        );
        for (more, says) in [
            ("second_crit = 95\n", "need a second signal"),
            ("second = \" \"\n", "second is empty"),
        ] {
            let e = value(more).unwrap_err().0;
            assert!(e.contains(says), "{more}: {e}");
        }
    }

    #[test]
    fn a_takeover_may_cover_one_end_of_the_strip() {
        let t = |keys: &str, width: u32| {
            Config::parse(&format!(
                "{PAGE}[[takeover]]\nname = \"T\"\non_change = [\"x\"]\nseconds = 2\n{keys}\
                 [[takeover.widget]]\ntype = \"clock\"\nwidth = {width}\n"
            ))
        };
        let full = t("", 640).unwrap();
        assert_eq!(
            (full.takeovers[0].align, full.takeovers[0].width),
            (Align::Full, None),
            "full by default"
        );
        assert_eq!(full.takeovers[0].span(), (0, 640));
        let right = t("align = \"right\"\nwidth = 200\n", 200).unwrap();
        assert_eq!(right.takeovers[0].span(), (440, 200));
        let left = t("align = \"left\"\nwidth = 120\n", 100).unwrap();
        assert_eq!(left.takeovers[0].span(), (0, 120));
        for (keys, width, says) in [
            ("align = \"left\"\n", 100, "needs a width"),
            ("width = 200\n", 200, "width is only for"),
            ("align = \"right\"\nwidth = 30\n", 30, "must be 40 to 640"),
            (
                "align = \"right\"\nwidth = 200\n",
                300,
                "300 px, but it is 200 px wide",
            ),
            ("align = \"middle\"\nwidth = 200\n", 200, "unknown variant"),
        ] {
            let e = t(keys, width).unwrap_err().0;
            assert!(e.contains(says), "{keys}: {e}");
        }
    }

    fn err(text: &str) -> String {
        Config::parse(text).unwrap_err().0
    }

    #[test]
    fn mistakes_are_named() {
        let e = err("[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"clok\"\nwidth = 100\n");
        assert!(e.contains("clok"), "{e}");
        assert!(e.contains("line 4"), "location given: {e}");

        let e = err("[settings]\nfont = \"comic-sans\"\n[[page]]\nname = \"A\"\n");
        assert!(e.contains("ibm-plex-sans"), "lists the choices: {e}");

        let e = err("[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"clock\"\nwidht = 100\n");
        assert!(e.contains("widht"), "typos are not ignored: {e}");
    }

    #[test]
    fn rules_the_types_cannot_express() {
        assert!(err("").contains("no pages"));
        assert!(err("[[page]]\nname = \"A\"\n[[page]]\nname = \"A\"\n").contains("twice"));
        let wide = "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"clock\"\nwidth = 400\n\
                    [[page.widget]]\ntype = \"clock\"\nwidth = 400\n";
        assert!(err(wide).contains("800 px"));
        let narrow = "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"clock\"\nwidth = 10\n";
        assert!(err(narrow).contains("too narrow"));
    }

    #[test]
    fn takeovers_are_checked() {
        let t = |body: &str| {
            Config::parse(&format!(
                "[[page]]\nname = \"A\"\n[[takeover]]\nname = \"T\"\n{body}"
            ))
        };
        let slider = "[[takeover.widget]]\ntype = \"slider\"\nwidth = 640\nlabel = \"V\"\ncontrols = \"volume\"\n";
        let ok = t(&format!(
            "on_change = [\"volume.level\"]\nseconds = 2\n{slider}"
        ))
        .unwrap();
        assert_eq!(ok.takeovers[0].on_change, ["volume.level"]);
        for (body, says) in [
            (
                format!("on_change = []\nseconds = 2\n{slider}"),
                "on_change needs",
            ),
            (
                format!("on_change = [\"x\"]\nseconds = 0\n{slider}"),
                "seconds is 0",
            ),
            ("on_change = [\"x\"]\nseconds = 2\n".into(), "no widgets"),
            (
                format!("on_change = [\"x\"]\nseconds = 2\n{slider}{slider}"),
                "takeover \"T\": widget widths add up to 1280",
            ),
            (
                format!(
                    "on_change = [\"x\"]\nseconds = 2\n{slider}[[takeover]]\nname = \"T\"\non_change = [\"y\"]\nseconds = 2\n{slider}"
                ),
                "appears twice",
            ),
        ] {
            let e = t(&body).unwrap_err().0;
            assert!(e.contains(says), "{body}: {e}");
        }
    }

    #[test]
    fn sources_are_checked() {
        let src = |body: &str| Config::parse(&format!("[[page]]\nname = \"A\"\n{body}"));
        let ok = src("[[source]]\nname = \"disk\"\nrun = [\"sh\", \"disk.sh\"]\n").unwrap();
        assert_eq!(ok.sources[0].run, ["sh", "disk.sh"]);
        for (body, says) in [
            (
                "[[source]]\nname = \"my disk\"\nrun = [\"x\"]\n",
                "letters, digits",
            ),
            (
                "[[source]]\nname = \"d\"\nrun = []\n",
                "run needs a program",
            ),
            (
                "[[source]]\nname = \"d\"\nrun = [\"x\"]\n[[source]]\nname = \"d\"\nrun = [\"y\"]\n",
                "appears twice",
            ),
        ] {
            let e = src(body).unwrap_err().0;
            assert!(e.contains(says), "{body}: {e}");
        }
    }

    #[test]
    fn news_has_feeds_a_widget_and_actions() {
        let c = Config::parse(&format!(
            "[news]\nfeeds = [\"https://news.example/rss.xml\"]\nrotate = \"20s\"\n{PAGE}\
             [[page.widget]]\ntype = \"news\"\nwidth = 320\nhold = {{ news = \"open\" }}\n\
             tap = {{ news = \"next\" }}\n"
        ))
        .unwrap();
        let news = c.news.as_ref().unwrap();
        assert!(news.has_feeds());
        assert_eq!(news.rotate, Duration::from_secs(20));
        assert_eq!(news.max_age, NEWS_MAX_AGE, "the default");
        let w = &c.pages[0].widgets[0];
        assert_eq!(w.tap(), Some(&Action::News(NewsCommand::Next)));
        assert_eq!(w.hold(), Some(&Action::News(NewsCommand::Open)));
        // Written back in the same shape (the store's text round trip
        // checks the whole section).
        assert_eq!(duration::format(news.rotate), "20s");
        // No section, or no feeds: nothing to fetch.
        assert_eq!(Config::parse(PAGE).unwrap().news, None);
        assert!(!NewsConfig::default().has_feeds());
        let blank = NewsConfig {
            feeds: vec![" ".into()],
            ..NewsConfig::default()
        };
        assert!(!blank.has_feeds());
        for (bad, says) in [
            ("[news]\nfeed = []\n", "feed"),
            ("[news]\nrotate = \"soon\"\n", "soon"),
            ("[news]\nmax_age = -1\n", "max_age"),
        ] {
            let e = err(&format!("{bad}{PAGE}"));
            assert!(e.contains(says), "{bad}: {e}");
        }
        let e = err(&format!(
            "{PAGE}[[page.widget]]\ntype = \"news\"\nwidth = 320\ntap = {{ news = \"later\" }}\n"
        ));
        assert!(e.contains("later"), "{e}");
    }

    #[test]
    fn durations_are_written_in_the_largest_whole_unit() {
        let d = |s| Duration::from_secs(s);
        assert_eq!(duration::format(d(48 * 3600)), "48h");
        assert_eq!(duration::format(d(90)), "90s");
        assert_eq!(duration::format(d(900)), "15m");
        assert_eq!(duration::format(Duration::from_millis(7500)), "7.5s");
        assert_eq!(duration::parse("2d"), Some(d(172_800)));
        assert_eq!(duration::parse(" 15 min "), Some(d(900)));
        assert_eq!(duration::parse("5 weeks"), None);
    }

    #[test]
    fn album_art_is_all_unless_the_layout_says() {
        let page = "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"clock\"\nwidth = 640\n";
        assert_eq!(Config::parse(page).unwrap().media.album_art, AlbumArt::All);
        for (name, want) in [
            ("local", AlbumArt::Local),
            ("all", AlbumArt::All),
            ("off", AlbumArt::Off),
        ] {
            let c = Config::parse(&format!("[media]\nalbum_art = \"{name}\"\n{page}")).unwrap();
            assert_eq!(c.media.album_art, want);
            assert_eq!(AlbumArt::from_name(name), Some(want));
        }
        let err = Config::parse(&format!("[media]\nalbum_art = \"web\"\n{page}")).unwrap_err();
        assert!(err.0.contains("local"), "{err}");
        assert!(Config::parse(&format!("[media]\nart = \"off\"\n{page}")).is_err());
    }

    /// The News page docs/LAYOUT.md offers is the one the frames draw.
    #[test]
    fn the_layout_reference_offers_the_news_page() {
        let page = include_str!("../../../docs/LAYOUT.md").replace("\r\n", "\n");
        assert!(
            page.contains(&format!("```toml\n{}```", crate::scenes::NEWS_PAGE)),
            "docs/LAYOUT.md has the News page of scenes::NEWS_PAGE"
        );
    }

    /// The forecast page docs/LAYOUT.md offers is the one the frames draw.
    #[test]
    fn the_layout_reference_offers_the_forecast_page() {
        let page = include_str!("../../../docs/LAYOUT.md").replace("\r\n", "\n");
        assert!(
            page.contains(&format!("```toml\n{}```", crate::scenes::FORECAST_PAGE)),
            "docs/LAYOUT.md has the page of scenes::FORECAST_PAGE"
        );
    }

    /// A forecast shows the next change and the parts of the day unless
    /// told otherwise; a layout that says `"next"` keeps the sentence
    /// alone.
    #[test]
    fn a_forecast_shows_the_next_change_and_parts_by_default() {
        let shows = |extra: &str| {
            let text = format!(
                "[[page]]\nname = \"W\"\n[[page.widget]]\ntype = \"forecast\"\nwidth = 320\n{extra}"
            );
            match &Config::parse(&text).expect("valid").pages[0].widgets[0] {
                Widget::Forecast { show, .. } => *show,
                other => panic!("not a forecast: {other:?}"),
            }
        };
        assert_eq!(shows(""), ForecastShow::NextParts);
        assert_eq!(shows("show = \"next-parts\""), ForecastShow::NextParts);
        assert_eq!(shows("show = \"next\""), ForecastShow::Next);
        assert_eq!(shows("show = \"hours\""), ForecastShow::Hours);
        assert_eq!(shows("show = \"days\""), ForecastShow::Days);
        assert!(Config::parse(
            "[[page]]\nname = \"W\"\n[[page.widget]]\ntype = \"forecast\"\nwidth = 320\nshow = \"weeks\"\n"
        )
        .is_err());
    }

    /// docs/LAYOUT.md's examples are real: each complete one parses.
    #[test]
    fn the_layout_reference_examples_parse() {
        // A Windows checkout may have CRLF line endings.
        let page = include_str!("../../../docs/LAYOUT.md").replace("\r\n", "\n");
        let mut checked = 0;
        for block in page.split("```toml\n").skip(1) {
            let text = &block[..block.find("```").expect("closed block")];
            if text.contains("[[page]]") {
                Config::parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
                checked += 1;
            }
        }
        assert!(checked > 0, "the reference has a whole layout");
    }
}
