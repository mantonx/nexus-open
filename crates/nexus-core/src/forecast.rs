//! The weather forecast: the signals the weather source publishes for the
//! coming hours and days, the rule that names the next change in the
//! weather, and the words the forecast widget says it in.
//!
//! The source publishes numbers and keys only ("rain-from", "mon", an
//! hour of the day); the words and the time's format are decided here, on
//! the strip's side, from the settings (`signal`'s rule: a source never
//! decides how a value looks).
//!
//! Hours come every [`HOUR_STEP`] hours, at the hours of the clock that
//! divide by it (12:00, 15:00, 18:00 …), [`HOUR_SLOTS`] of them: a day
//! ahead in eight columns, where hourly columns would end before the
//! evening. The next change is found hour by hour, over the next
//! [`NEXT_WINDOW`] hours, so rain at 13:00 is not missed between columns.
//!
//! The parts of the day (`Part`: "Morning", "Evening", "Tomorrow" …) are
//! chosen here by the hour (`parts`) and summed up from the hourly
//! forecast (`Part::summarise`), for the `next-parts` forecast's three
//! columns.

use jiff::civil::{Date, Weekday};

use crate::config::ClockFormat;

/// The signals of one hour ahead: its hour of the day (0–23, local to the
/// place), the temperature (°C), the WMO weather code, the chance of rain
/// (percent) and 1 by day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HourSignals {
    pub hour: &'static str,
    pub temp: &'static str,
    pub code: &'static str,
    pub rain: &'static str,
    pub day: &'static str,
}

/// The signals of one day ahead: its name as a key (`"mon"` … `"sun"`),
/// its high and low (°C), WMO weather code and highest chance of rain
/// (percent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaySignals {
    pub day: &'static str,
    pub high: &'static str,
    pub low: &'static str,
    pub code: &'static str,
    pub rain: &'static str,
}

macro_rules! hour {
    ($n:literal) => {
        HourSignals {
            hour: concat!("weather.h", $n, ".hour"),
            temp: concat!("weather.h", $n, ".temp"),
            code: concat!("weather.h", $n, ".code"),
            rain: concat!("weather.h", $n, ".rain"),
            day: concat!("weather.h", $n, ".day"),
        }
    };
}

macro_rules! day {
    ($n:literal) => {
        DaySignals {
            day: concat!("weather.d", $n, ".day"),
            high: concat!("weather.d", $n, ".high"),
            low: concat!("weather.d", $n, ".low"),
            code: concat!("weather.d", $n, ".code"),
            rain: concat!("weather.d", $n, ".rain"),
        }
    };
}

/// Hours between two hour columns.
pub const HOUR_STEP: u8 = 3;
/// Hour columns published: `weather.h1` … `weather.h8`.
pub const HOUR_SLOTS: usize = 8;
/// Days published after today: `weather.d1` (tomorrow) … `weather.d5`.
pub const DAY_SLOTS: usize = 5;
/// The hours ahead the next change is looked for in.
pub const NEXT_WINDOW: usize = 12;
/// A chance of rain under this (percent) is not shown, and an hour whose
/// code says rain at a lower chance does not count as wet.
pub const RAIN_SHOWN: f64 = 30.0;

pub const HOURS: [HourSignals; HOUR_SLOTS] = [
    hour!(1),
    hour!(2),
    hour!(3),
    hour!(4),
    hour!(5),
    hour!(6),
    hour!(7),
    hour!(8),
];

pub const DAYS: [DaySignals; DAY_SLOTS] = [day!(1), day!(2), day!(3), day!(4), day!(5)];

/// The next change, as a key (`Change::key`).
pub const NEXT: &str = "weather.next";
/// The hour of the day (0–23) the next change comes at, when it has one.
pub const NEXT_AT: &str = "weather.next.at";
/// The WMO code and day flag of the hour that decides the change: its
/// icon.
pub const NEXT_CODE: &str = "weather.next.code";
pub const NEXT_DAY: &str = "weather.next.day";

/// The signals of one part of the day (`Part`): which part, as a key
/// (`Part::key`), its temperature (°C: the high by day, the low by
/// night), its most significant WMO code and its highest chance of rain
/// (percent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartSignals {
    pub part: &'static str,
    pub temp: &'static str,
    pub code: &'static str,
    pub rain: &'static str,
}

macro_rules! part {
    ($n:literal) => {
        PartSignals {
            part: concat!("weather.p", $n, ".part"),
            temp: concat!("weather.p", $n, ".temp"),
            code: concat!("weather.p", $n, ".code"),
            rain: concat!("weather.p", $n, ".rain"),
        }
    };
}

/// Parts of the day published: `weather.p1` … `weather.p3`, in order.
pub const PART_SLOTS: usize = 3;
/// The least zone (px) a `next-parts` forecast shows its parts in, for
/// the widest sentence, part name and temperature (12 h, °F, in Rubik,
/// the widest word face); narrower, the sentence alone. Measured, not
/// chosen: widget.rs's tests keep it equal to what the renderer finds.
pub const PARTS_LEAST_WIDTH: u32 = 439;

pub const PARTS: [PartSignals; PART_SLOTS] = [part!(1), part!(2), part!(3)];

/// Every forecast signal, for the widget's redraws.
pub fn signals() -> Vec<&'static str> {
    let mut out = vec![NEXT, NEXT_AT, NEXT_CODE, NEXT_DAY];
    for h in &HOURS {
        out.extend([h.hour, h.temp, h.code, h.rain, h.day]);
    }
    for d in &DAYS {
        out.extend([d.day, d.high, d.low, d.code, d.rain]);
    }
    for p in &PARTS {
        out.extend([p.part, p.temp, p.code, p.rain]);
    }
    out
}

/// One hour of the forecast, as the rule reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hour {
    /// 0–23, local to the place.
    pub hour: u8,
    /// WMO weather code.
    pub code: Option<f64>,
    /// Chance of rain, percent.
    pub rain: Option<f64>,
    pub day: bool,
}

/// What falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wet {
    Drizzle,
    Rain,
    Snow,
    Storms,
}

impl Wet {
    /// What a WMO code says falls, if anything.
    pub fn of_code(code: f64) -> Option<Wet> {
        match code.round() as i64 {
            51..=57 => Some(Wet::Drizzle),
            61..=67 | 80..=82 => Some(Wet::Rain),
            71..=77 | 85 | 86 => Some(Wet::Snow),
            95..=99 => Some(Wet::Storms),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Wet::Drizzle => "drizzle",
            Wet::Rain => "rain",
            Wet::Snow => "snow",
            Wet::Storms => "storms",
        }
    }

    fn from_key(key: &str) -> Option<Wet> {
        [Wet::Drizzle, Wet::Rain, Wet::Snow, Wet::Storms]
            .into_iter()
            .find(|w| w.key() == key)
    }

    /// The word the strip says.
    fn word(self) -> &'static str {
        match self {
            // Translators: what falls, on a narrow forecast card over the
            // hour it starts: "Rain" over "15:00".
            Wet::Drizzle => trc!("forecast", "Drizzle"),
            Wet::Rain => trc!("forecast", "Rain"),
            Wet::Snow => trc!("forecast", "Snow"),
            Wet::Storms => trc!("forecast", "Storms"),
        }
    }
}

impl Hour {
    /// What falls in this hour: its code says something falls, at a
    /// chance of at least [`RAIN_SHOWN`] (or no chance given).
    pub fn wet(&self) -> Option<Wet> {
        let likely = self.rain.is_none_or(|r| r >= RAIN_SHOWN);
        self.code.and_then(Wet::of_code).filter(|_| likely)
    }
}

/// From 18:00 to 06:00.
fn is_night(hour: u8) -> bool {
    !(6..18).contains(&hour)
}

/// The next notable change in the weather, in the next [`NEXT_WINDOW`]
/// hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Dry now, wet from `at`: "Rain from 15:00".
    Starts { wet: Wet, at: u8 },
    /// Dry now, in the day, and wet from `at` in the night: "Snow
    /// tonight".
    Tonight { wet: Wet, at: u8 },
    /// Wet now, dry from `at` for two hours or more: "Clearing by 18:00".
    Clears { at: u8 },
    /// Wet now and all through the window: "Rain all day".
    Lasts { wet: Wet, night: bool },
    /// Dry now and all through the window: "Dry all day", "Dry tonight".
    Dry { night: bool },
}

/// The rule (`DESIGN.md`, Forecast), hour by hour over `ahead` (the hours
/// after `now`, in order; only the first [`NEXT_WINDOW`] are read). An
/// hour is wet as `Hour::wet` says.
///
/// - Dry now: the first wet hour is the change. It is "tonight" when now
///   is day (06:00–18:00) and that hour is night; else "from" its hour.
///   None: dry, "all day" by day and "tonight" by night.
/// - Wet now: the first dry hour that the next is dry too (or that ends
///   the window) is when it clears, so one dry hour between showers is
///   not called clearing. None: it lasts, "all day" or "all night".
///
/// Also returns the hour that decides it (`now` or one of `ahead`), whose
/// weather is the change's icon.
pub fn next_change(now: &Hour, ahead: &[Hour]) -> (Change, Hour) {
    let ahead = &ahead[..ahead.len().min(NEXT_WINDOW)];
    let night = is_night(now.hour);
    match now.wet() {
        None => match ahead.iter().find_map(|h| h.wet().map(|w| (w, h))) {
            Some((wet, h)) if !night && is_night(h.hour) => {
                (Change::Tonight { wet, at: h.hour }, *h)
            }
            Some((wet, h)) => (Change::Starts { wet, at: h.hour }, *h),
            None => (Change::Dry { night }, *now),
        },
        Some(wet) => {
            let clears = (0..ahead.len()).find(|&i| {
                ahead[i].wet().is_none() && ahead.get(i + 1).is_none_or(|n| n.wet().is_none())
            });
            match clears {
                Some(i) => (Change::Clears { at: ahead[i].hour }, ahead[i]),
                None => (Change::Lasts { wet, night }, *now),
            }
        }
    }
}

impl Change {
    /// How the source publishes it, in `weather.next`.
    pub fn key(&self) -> String {
        match self {
            Change::Starts { wet, .. } => format!("{}-from", wet.key()),
            Change::Tonight { wet, .. } => format!("{}-tonight", wet.key()),
            Change::Clears { .. } => "clearing".into(),
            Change::Lasts { wet, night: false } => format!("{}-all-day", wet.key()),
            Change::Lasts { wet, night: true } => format!("{}-all-night", wet.key()),
            Change::Dry { night: false } => "dry-all-day".into(),
            Change::Dry { night: true } => "dry-tonight".into(),
        }
    }

    /// The hour it comes at, published in `weather.next.at`.
    pub fn at(&self) -> Option<u8> {
        match self {
            Change::Starts { at, .. } | Change::Tonight { at, .. } | Change::Clears { at } => {
                Some(*at)
            }
            _ => None,
        }
    }

    /// The change a key and hour name; `None` for a key it does not know
    /// or one that needs an hour without it.
    pub fn from_key(key: &str, at: Option<u8>) -> Option<Change> {
        match key {
            "clearing" => return at.map(|at| Change::Clears { at }),
            "dry-all-day" => return Some(Change::Dry { night: false }),
            "dry-tonight" => return Some(Change::Dry { night: true }),
            _ => {}
        }
        let (wet, rest) = key.split_once('-')?;
        let wet = Wet::from_key(wet)?;
        match rest {
            "from" => at.map(|at| Change::Starts { wet, at }),
            "tonight" => Some(Change::Tonight {
                wet,
                at: at.unwrap_or(21),
            }),
            "all-day" => Some(Change::Lasts { wet, night: false }),
            "all-night" => Some(Change::Lasts { wet, night: true }),
            _ => None,
        }
    }

    /// Its sentence in two parts, the words and what they are about:
    /// ("Rain from", "15:00"), ("Snow", "tonight"), ("Dry", "all day").
    /// The strip draws a time in numerals, and on a narrow card puts the
    /// parts on two lines. The sentence is translated whole and split
    /// here: before its time when it has one, else at its first space.
    pub fn words(&self, clock: ClockFormat) -> (String, String) {
        let sentence = self.sentence(clock);
        let time = match self {
            Change::Starts { at, .. } | Change::Clears { at } => Some(hour_text(*at, clock)),
            _ => None,
        };
        let split = match time {
            Some(time) => sentence.find(&time).map(|i| (i, 0)),
            None => sentence.find(' ').map(|i| (i, 1)),
        };
        match split {
            Some((i, gap)) => (
                sentence[..i].trim_end().to_string(),
                sentence[i + gap..].to_string(),
            ),
            None => (sentence, String::new()),
        }
    }

    /// The sentence: "Rain from 15:00", "Clearing by 6 PM". Every
    /// sentence the strip says about the forecast is here, each whole, in
    /// one place to translate.
    pub fn sentence(&self, clock: ClockFormat) -> String {
        match *self {
            Change::Starts { wet, at } => {
                let time = hour_text(at, clock);
                match wet {
                    // Translators: like every forecast sentence, the strip
                    // may show it on two lines, breaking before the time or
                    // else at the first space. {time} is an hour, "15:00"
                    // or "3 PM".
                    Wet::Drizzle => trc!("forecast", "Drizzle from {time}", time = time),
                    Wet::Rain => trc!("forecast", "Rain from {time}", time = time),
                    Wet::Snow => trc!("forecast", "Snow from {time}", time = time),
                    Wet::Storms => trc!("forecast", "Storms from {time}", time = time),
                }
            }
            Change::Tonight { wet, .. } => match wet {
                Wet::Drizzle => trc!("forecast", "Drizzle tonight"),
                Wet::Rain => trc!("forecast", "Rain tonight"),
                Wet::Snow => trc!("forecast", "Snow tonight"),
                Wet::Storms => trc!("forecast", "Storms tonight"),
            }
            .to_string(),
            Change::Clears { at } => trc!(
                "forecast",
                "Clearing by {time}",
                time = hour_text(at, clock)
            ),
            Change::Lasts { wet, night: false } => match wet {
                Wet::Drizzle => trc!("forecast", "Drizzle all day"),
                Wet::Rain => trc!("forecast", "Rain all day"),
                Wet::Snow => trc!("forecast", "Snow all day"),
                Wet::Storms => trc!("forecast", "Storms all day"),
            }
            .to_string(),
            Change::Lasts { wet, night: true } => match wet {
                Wet::Drizzle => trc!("forecast", "Drizzle all night"),
                Wet::Rain => trc!("forecast", "Rain all night"),
                Wet::Snow => trc!("forecast", "Snow all night"),
                Wet::Storms => trc!("forecast", "Storms all night"),
            }
            .to_string(),
            Change::Dry { night: false } => trc!("forecast", "Dry all day").to_string(),
            Change::Dry { night: true } => trc!("forecast", "Dry tonight").to_string(),
        }
    }

    /// What a compact card says, in two parts: the weather to come over
    /// when it comes ("Rain" over "15:00"; "Dry" over "18:00" as it
    /// clears), or the weather over how long ("Rain" over "all day", "Snow"
    /// over "tonight", "Dry" over "all day"). A bare "15:00" said neither
    /// whether rain starts or stops then (critique round seven). The words
    /// are the forecast's own: the kind of weather, "Dry", and the tail of
    /// the sentence (`words`).
    pub fn compact(&self, clock: ClockFormat) -> (String, String) {
        match self {
            Change::Starts { wet, at } => (wet.word().into(), hour_text(*at, clock)),
            Change::Clears { at } => (dry().into(), hour_text(*at, clock)),
            _ => self.words(clock),
        }
    }
}

/// An hour of the day as the clock setting writes it: "15:00", "3 PM".
pub fn hour_text(hour: u8, clock: ClockFormat) -> String {
    let hour = hour % 24;
    match clock {
        ClockFormat::H24 => format!("{hour:02}:00"),
        ClockFormat::H12 => {
            let h = match hour % 12 {
                0 => 12,
                h => h,
            };
            let m = if hour < 12 { "AM" } else { "PM" };
            format!("{h} {m}")
        }
    }
}

/// The widest an hour can be written in a clock format: what an hour
/// column is laid out for, whatever the hours are.
pub fn hour_widest(clock: ClockFormat) -> Vec<String> {
    match clock {
        ClockFormat::H24 => vec!["88:00".into()],
        ClockFormat::H12 => vec!["88 AM".into(), "88 PM".into()],
    }
}

/// "Dry", on a narrow forecast card over the hour it clears.
fn dry() -> &'static str {
    // Translators: no rain or snow, on a narrow forecast card over the
    // hour it clears: "Dry" over "18:00".
    trc!("forecast", "Dry")
}

/// The day name keys `weather.d1.day` carries, Monday first, with their
/// weekdays: the names come from `calendar`, marked for translation.
const DAY_KEYS: [(&str, Weekday); 7] = [
    ("mon", Weekday::Monday),
    ("tue", Weekday::Tuesday),
    ("wed", Weekday::Wednesday),
    ("thu", Weekday::Thursday),
    ("fri", Weekday::Friday),
    ("sat", Weekday::Saturday),
    ("sun", Weekday::Sunday),
];

/// A date's day name key, as `weather.d1.day` carries it: "2026-11-23"
/// is `"mon"`.
pub fn day_key(date: &str) -> Option<&'static str> {
    let d: Date = date.trim().parse().ok()?;
    let i = match d.weekday() {
        Weekday::Monday => 0,
        Weekday::Tuesday => 1,
        Weekday::Wednesday => 2,
        Weekday::Thursday => 3,
        Weekday::Friday => 4,
        Weekday::Saturday => 5,
        Weekday::Sunday => 6,
    };
    Some(DAY_KEYS[i].0)
}

/// A day name key's short name on the strip: `"mon"` is "Mon".
pub fn day_name(key: &str) -> Option<&'static str> {
    DAY_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, w)| crate::calendar::weekday_short(*w))
}

/// Every short day name, for laying day columns out for the widest.
pub fn day_names() -> impl Iterator<Item = &'static str> {
    DAY_KEYS
        .iter()
        .map(|(_, w)| crate::calendar::weekday_short(*w))
}

/// Every sentence the next change can be, in two parts as
/// `Change::words` gives them, with the widest hour the clock can write
/// in place of a real one: what a card that must not move as the
/// sentence changes is laid out for.
pub fn sentence_widest(clock: ClockFormat) -> Vec<(String, String)> {
    let mut changes = vec![
        Change::Clears { at: 0 },
        Change::Dry { night: false },
        Change::Dry { night: true },
    ];
    for wet in [Wet::Drizzle, Wet::Rain, Wet::Snow, Wet::Storms] {
        changes.extend([
            Change::Starts { wet, at: 0 },
            Change::Tonight { wet, at: 21 },
            Change::Lasts { wet, night: false },
            Change::Lasts { wet, night: true },
        ]);
    }
    let mut out = Vec::new();
    for c in changes {
        let (head, tail) = c.words(clock);
        if c.at().is_some() && tail.chars().any(|ch| ch.is_ascii_digit()) {
            out.extend(hour_widest(clock).into_iter().map(|h| (head.clone(), h)));
        } else {
            out.push((head, tail));
        }
    }
    out
}

// ---------------------------------------------------------------- parts

/// The hour the morning starts, and the night ends.
pub const MORNING: u8 = 6;
/// The hour the afternoon starts.
pub const NOON: u8 = 12;
/// The hour the evening starts.
pub const EVENING: u8 = 18;

/// A part of the day, as a column of the `next-parts` forecast shows it
/// (`DESIGN.md`, Forecast). The periods: morning 06–12, afternoon 12–18,
/// evening 18–24, night 00–06. Which three show follows the time of day
/// (`parts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 06:00–12:00, today or the next day.
    Morning { tomorrow: bool },
    /// 12:00–18:00, today or the next day.
    Afternoon { tomorrow: bool },
    /// 18:00–24:00 today.
    Evening,
    /// The evening's rest and the night after it, to 06:00.
    Tonight,
    /// The whole of the next day, from the daily forecast.
    Tomorrow,
}

/// The three parts of the day a `next-parts` forecast shows at `hour`
/// (0–23, the place's local time), each still to come or under way:
///
/// - before 12:00: the morning, the afternoon, the evening, so the
///   sentence beside them ("Rain from 15:00") is never about a part left
///   out;
/// - 12:00 to 17:59: the afternoon, the evening, tomorrow;
/// - from 18:00: tonight, tomorrow morning, tomorrow afternoon.
///
/// Before 06:00 the morning is the one about to start, and the night
/// under way is not shown: it is nearly over.
pub fn parts(hour: u8) -> [Part; PART_SLOTS] {
    match hour % 24 {
        h if h < NOON => [
            Part::Morning { tomorrow: false },
            Part::Afternoon { tomorrow: false },
            Part::Evening,
        ],
        h if h < EVENING => [
            Part::Afternoon { tomorrow: false },
            Part::Evening,
            Part::Tomorrow,
        ],
        _ => [
            Part::Tonight,
            Part::Morning { tomorrow: true },
            Part::Afternoon { tomorrow: true },
        ],
    }
}

/// One hour of the hourly forecast, as a part is summed up from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartHour {
    /// Hours from midnight today, local to the place: 25 is 01:00
    /// tomorrow.
    pub at: u16,
    /// °C.
    pub temp: Option<f64>,
    /// WMO weather code.
    pub code: Option<f64>,
    /// Chance of rain, percent.
    pub rain: Option<f64>,
}

/// A part of the day summed up: what its column shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartWeather {
    /// °C: the high by day, the low by night (`Part::night`).
    pub temp: Option<f64>,
    /// The most significant WMO code of its hours.
    pub code: Option<f64>,
    /// The highest chance of rain of its hours, percent.
    pub rain: Option<f64>,
}

/// What a code with rain in it counts as when the rain is unlikely
/// (under [`RAIN_SHOWN`]): cloud.
const CLOUDY: f64 = 3.0;

impl Part {
    /// Its hours, from midnight today (`PartHour::at`); `None` for
    /// tomorrow, which comes from the daily forecast.
    pub fn span(self) -> Option<std::ops::Range<u16>> {
        let (m, n, e) = (u16::from(MORNING), u16::from(NOON), u16::from(EVENING));
        let next = |tomorrow: bool| if tomorrow { 24 } else { 0 };
        Some(match self {
            Part::Morning { tomorrow } => next(tomorrow) + m..next(tomorrow) + n,
            Part::Afternoon { tomorrow } => next(tomorrow) + n..next(tomorrow) + e,
            Part::Evening => e..24,
            Part::Tonight => e..24 + m,
            Part::Tomorrow => return None,
        })
    }

    /// The evening and the night: their column shows the low and a night
    /// icon. The rest show the high.
    pub fn night(self) -> bool {
        matches!(self, Part::Evening | Part::Tonight)
    }

    /// How the source publishes it, in `weather.p1.part` ….
    pub fn key(self) -> &'static str {
        match self {
            Part::Morning { tomorrow: false } => "morning",
            Part::Afternoon { tomorrow: false } => "afternoon",
            Part::Evening => "evening",
            Part::Tonight => "tonight",
            Part::Tomorrow => "tomorrow",
            Part::Morning { tomorrow: true } => "tomorrow-morning",
            Part::Afternoon { tomorrow: true } => "tomorrow-afternoon",
        }
    }

    /// The part a key names, if any.
    pub fn from_key(key: &str) -> Option<Part> {
        Self::ALL.into_iter().find(|p| p.key() == key.trim())
    }

    const ALL: [Part; 7] = [
        Part::Morning { tomorrow: false },
        Part::Afternoon { tomorrow: false },
        Part::Evening,
        Part::Tonight,
        Part::Tomorrow,
        Part::Morning { tomorrow: true },
        Part::Afternoon { tomorrow: true },
    ];

    /// The word its column says. Tomorrow's morning and afternoon are
    /// "Morning" and "Afternoon": they show only after "Tonight", which
    /// says whose they are, and "Tomorrow AM" would not leave three
    /// columns room beside the sentence in a 444 px zone.
    pub fn word(self) -> &'static str {
        match self {
            // Translators: a forecast column's name, over its icon
            // and temperature.
            Part::Morning { .. } => trc!("forecast", "Morning"),
            Part::Afternoon { .. } => trc!("forecast", "Afternoon"),
            Part::Evening => trc!("forecast", "Evening"),
            Part::Tonight => trc!("forecast", "Tonight"),
            Part::Tomorrow => trc!("forecast", "Tomorrow"),
        }
    }

    /// Every word a column can say, for laying columns out for the
    /// widest.
    pub fn words() -> impl Iterator<Item = &'static str> {
        Self::ALL.into_iter().map(Part::word)
    }

    /// The part summed up from the hours of `hours` in its span, from
    /// the hour `now` is in (hours from midnight today) on: the most
    /// significant code (the highest, as an hour column's; a code with
    /// rain at under [`RAIN_SHOWN`] counts as cloud), the high, or the
    /// low by night, and the highest chance of rain. `None` for tomorrow
    /// and for a part with no hours left in the answer.
    pub fn summarise(self, now: u16, hours: &[PartHour]) -> Option<PartWeather> {
        let span = self.span()?;
        let inside: Vec<&PartHour> = hours
            .iter()
            .filter(|h| span.contains(&h.at) && h.at >= now)
            .collect();
        if inside.is_empty() {
            return None;
        }
        let best = |f: fn(f64, f64) -> f64, of: fn(&PartHour) -> Option<f64>| {
            inside.iter().filter_map(|h| of(h)).reduce(f)
        };
        let temp = if self.night() {
            best(f64::min, |h| h.temp)
        } else {
            best(f64::max, |h| h.temp)
        };
        let code = best(f64::max, |h| {
            let code = h.code?;
            let hour = Hour {
                hour: 0,
                code: Some(code),
                rain: h.rain,
                day: true,
            };
            let unlikely = Wet::of_code(code).is_some() && hour.wet().is_none();
            Some(if unlikely { CLOUDY } else { code })
        });
        Some(PartWeather {
            temp,
            code,
            rain: best(f64::max, |h| h.rain),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hours from `start`, one per character: `.` dry and clear, `c`
    /// cloudy, `r` rain, `d` drizzle, `s` snow, `t` thunder, `l` rain at a
    /// low chance (20 %).
    fn hours(start: u8, pattern: &str) -> Vec<Hour> {
        pattern
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let hour = (start as usize + i) as u8 % 24;
                let (code, rain) = match c {
                    '.' => (0.0, 0.0),
                    'c' => (3.0, 10.0),
                    'r' => (63.0, 80.0),
                    'd' => (53.0, 50.0),
                    's' => (73.0, 70.0),
                    't' => (95.0, 90.0),
                    'l' => (61.0, 20.0),
                    _ => unreachable!(),
                };
                Hour {
                    hour,
                    code: Some(code),
                    rain: Some(rain),
                    day: (6..18).contains(&hour),
                }
            })
            .collect()
    }

    /// The sentence for weather now at `start` and the pattern after it.
    fn next(start: u8, pattern: &str, clock: ClockFormat) -> String {
        let all = hours(start, pattern);
        next_change(&all[0], &all[1..]).0.sentence(clock)
    }

    const H24: ClockFormat = ClockFormat::H24;

    #[test]
    fn a_sentence_splits_before_its_time_or_at_its_first_space() {
        let words = |c: Change, clock| c.words(clock);
        let rain = Wet::Rain;
        assert_eq!(
            words(Change::Starts { wet: rain, at: 15 }, H24),
            ("Rain from".into(), "15:00".into())
        );
        assert_eq!(
            words(Change::Clears { at: 18 }, ClockFormat::H12),
            ("Clearing by".into(), "6 PM".into())
        );
        assert_eq!(
            words(
                Change::Tonight {
                    wet: Wet::Snow,
                    at: 21
                },
                H24
            ),
            ("Snow".into(), "tonight".into())
        );
        assert_eq!(
            words(
                Change::Lasts {
                    wet: rain,
                    night: true
                },
                H24
            ),
            ("Rain".into(), "all night".into())
        );
        assert_eq!(
            words(Change::Dry { night: false }, H24),
            ("Dry".into(), "all day".into())
        );
        // No sentence leaves a part empty.
        for clock in [H24, ClockFormat::H12] {
            for (head, tail) in sentence_widest(clock) {
                assert!(!head.is_empty() && !tail.is_empty(), "{head:?} {tail:?}");
            }
        }
    }

    #[test]
    fn dry_then_rain_says_when_it_starts() {
        assert_eq!(next(10, "..cccrrrr....", H24), "Rain from 15:00");
        assert_eq!(
            next(10, "..cccrrrr....", ClockFormat::H12),
            "Rain from 3 PM"
        );
        assert_eq!(next(10, ".d", H24), "Drizzle from 11:00");
        assert_eq!(next(13, "..t", H24), "Storms from 15:00");
    }

    #[test]
    fn rain_in_the_night_from_the_day_is_tonight() {
        assert_eq!(next(14, "cccccccsss", H24), "Snow tonight");
        // Already night: the hour says more than "tonight".
        assert_eq!(next(20, "...r", H24), "Rain from 23:00");
    }

    #[test]
    fn rain_now_says_when_it_clears() {
        assert_eq!(next(13, "rrrrr..cc", H24), "Clearing by 18:00");
        assert_eq!(next(13, "rrrrr..cc", ClockFormat::H12), "Clearing by 6 PM");
        // One dry hour between showers is not clearing.
        assert_eq!(next(13, "rr.rr..", H24), "Clearing by 18:00");
        // Dry at the very end of the window counts.
        assert_eq!(next(6, "rrrrrrrrrrrr.", H24), "Clearing by 18:00");
    }

    #[test]
    fn no_change_says_so() {
        assert_eq!(next(9, ".............", H24), "Dry all day");
        assert_eq!(next(19, "ccccccccccccc", H24), "Dry tonight");
        assert_eq!(next(9, "rrrrrrrrrrrrr", H24), "Rain all day");
        assert_eq!(next(22, "sssssssssssss", H24), "Snow all night");
    }

    #[test]
    fn a_low_chance_is_not_rain_and_the_window_is_twelve_hours() {
        assert_eq!(next(9, "lllll", H24), "Dry all day");
        // Rain thirteen hours away is outside the window.
        assert_eq!(next(5, ".............r", H24), "Dry tonight");
        assert_eq!(next(5, "............r", H24), "Rain from 17:00");
        // No chance given: the code alone decides.
        let mut h = hours(9, ".r");
        h[1].rain = None;
        assert_eq!(
            next_change(&h[0], &h[1..]).0.sentence(H24),
            "Rain from 10:00"
        );
    }

    #[test]
    fn the_deciding_hour_gives_the_icon() {
        let all = hours(13, "rrrrr..cc");
        let (_, at) = next_change(&all[0], &all[1..]);
        assert_eq!((at.hour, at.code), (18, Some(0.0)));
    }

    #[test]
    fn keys_round_trip() {
        let changes = [
            Change::Starts {
                wet: Wet::Rain,
                at: 15,
            },
            Change::Tonight {
                wet: Wet::Snow,
                at: 21,
            },
            Change::Clears { at: 18 },
            Change::Lasts {
                wet: Wet::Drizzle,
                night: true,
            },
            Change::Lasts {
                wet: Wet::Storms,
                night: false,
            },
            Change::Dry { night: false },
            Change::Dry { night: true },
        ];
        for c in changes {
            assert_eq!(Change::from_key(&c.key(), c.at()), Some(c), "{}", c.key());
        }
        assert_eq!(Change::from_key("rain-from", None), None);
        assert_eq!(Change::from_key("hail-from", Some(3)), None);
    }

    #[test]
    fn hours_and_days_are_written_as_the_clock_is() {
        assert_eq!(hour_text(0, H24), "00:00");
        assert_eq!(hour_text(0, ClockFormat::H12), "12 AM");
        assert_eq!(hour_text(12, ClockFormat::H12), "12 PM");
        assert_eq!(hour_text(21, ClockFormat::H12), "9 PM");
        assert_eq!(day_key("2026-11-23"), Some("mon"));
        assert_eq!(day_key("2026-11-22"), Some("sun"));
        assert_eq!(day_key("soon"), None);
        assert_eq!(day_name("thu"), Some("Thu"));
        assert_eq!(
            signals().len(),
            4 + 5 * HOUR_SLOTS + 5 * DAY_SLOTS + 4 * PART_SLOTS
        );
    }

    /// The words of the parts shown at `hour`.
    fn part_words(hour: u8) -> [&'static str; 3] {
        parts(hour).map(Part::word)
    }

    #[test]
    fn the_parts_follow_the_time_of_day() {
        assert_eq!(part_words(7), ["Morning", "Afternoon", "Evening"]);
        assert_eq!(part_words(13), ["Afternoon", "Evening", "Tomorrow"]);
        assert_eq!(part_words(19), ["Tonight", "Morning", "Afternoon"]);
        assert_eq!(part_words(23), ["Tonight", "Morning", "Afternoon"]);
        assert_eq!(
            parts(19)[1..],
            [
                Part::Morning { tomorrow: true },
                Part::Afternoon { tomorrow: true }
            ]
        );
    }

    #[test]
    fn the_parts_change_on_the_hour_at_noon_and_six() {
        // Midnight to noon: the morning to come or under way.
        for hour in [0, 5, 6, 11] {
            assert_eq!(
                part_words(hour),
                ["Morning", "Afternoon", "Evening"],
                "{hour}"
            );
            assert_eq!(parts(hour)[0], Part::Morning { tomorrow: false });
        }
        for hour in [12, 17] {
            assert_eq!(
                part_words(hour),
                ["Afternoon", "Evening", "Tomorrow"],
                "{hour}"
            );
        }
        for hour in [18, 23] {
            assert_eq!(
                part_words(hour),
                ["Tonight", "Morning", "Afternoon"],
                "{hour}"
            );
        }
        // An hour past the day wraps, as `hour_text` does.
        assert_eq!(parts(24), parts(0));
    }

    #[test]
    fn the_periods_span_their_hours() {
        let span = |p: Part| p.span().map(|r| (r.start, r.end));
        assert_eq!(span(Part::Morning { tomorrow: false }), Some((6, 12)));
        assert_eq!(span(Part::Afternoon { tomorrow: false }), Some((12, 18)));
        assert_eq!(span(Part::Evening), Some((18, 24)));
        // Tonight is the evening and the night after it.
        assert_eq!(span(Part::Tonight), Some((18, 30)));
        assert_eq!(span(Part::Morning { tomorrow: true }), Some((30, 36)));
        assert_eq!(span(Part::Afternoon { tomorrow: true }), Some((36, 42)));
        assert_eq!(span(Part::Tomorrow), None);
        assert!(Part::Evening.night() && Part::Tonight.night());
        assert!(!Part::Tomorrow.night() && !Part::Morning { tomorrow: true }.night());
    }

    #[test]
    fn part_keys_round_trip() {
        for p in Part::ALL {
            assert_eq!(Part::from_key(p.key()), Some(p), "{}", p.key());
        }
        assert_eq!(Part::from_key("brunch"), None);
        assert_eq!(Part::words().count(), 7);
    }

    /// Hours from midnight today at `from`, one per (°C, code, rain).
    fn day(from: u16, hours: &[(f64, f64, f64)]) -> Vec<PartHour> {
        hours
            .iter()
            .enumerate()
            .map(|(i, &(t, code, rain))| PartHour {
                at: from + i as u16,
                temp: Some(t),
                code: Some(code),
                rain: Some(rain),
            })
            .collect()
    }

    #[test]
    fn a_part_is_its_high_by_day_its_low_by_night_and_its_worst_weather() {
        // 06:00 to 24:00: a clear morning, rain at 15:00, a cloudy evening.
        let mut hours = day(6, &[(8.0, 0.0, 0.0); 6]);
        hours[3].temp = Some(12.0);
        hours.extend(day(
            12,
            &[(13.0, 2.0, 10.0), (14.0, 2.0, 10.0), (14.0, 2.0, 10.0)],
        ));
        hours.extend(day(
            15,
            &[(12.0, 63.0, 80.0), (11.0, 61.0, 60.0), (11.0, 3.0, 20.0)],
        ));
        hours.extend(day(
            18,
            &[(9.0, 3.0, 10.0), (7.0, 3.0, 10.0), (8.0, 1.0, 0.0)],
        ));
        let morning = Part::Morning { tomorrow: false }
            .summarise(7, &hours)
            .unwrap();
        assert_eq!(morning.temp, Some(12.0));
        assert_eq!((morning.code, morning.rain), (Some(0.0), Some(0.0)));
        let afternoon = Part::Afternoon { tomorrow: false }
            .summarise(13, &hours)
            .unwrap();
        assert_eq!(afternoon.temp, Some(14.0));
        assert_eq!((afternoon.code, afternoon.rain), (Some(63.0), Some(80.0)));
        let evening = Part::Evening.summarise(13, &hours).unwrap();
        assert_eq!(evening.temp, Some(7.0), "the low by night");
        assert_eq!(evening.code, Some(3.0));
        assert_eq!(Part::Tomorrow.summarise(7, &hours), None);
    }

    #[test]
    fn a_part_counts_only_the_hours_to_come() {
        // 06:00 to 12:00, the warmest and wettest hour at 08:00.
        let mut hours = day(6, &[(8.0, 1.0, 0.0); 6]);
        hours[2] = PartHour {
            at: 8,
            temp: Some(15.0),
            code: Some(63.0),
            rain: Some(90.0),
        };
        let at = |now| Part::Morning { tomorrow: false }.summarise(now, &hours);
        assert_eq!(at(7).unwrap().temp, Some(15.0));
        // From 09:00 on, the rain at 08:00 is past.
        let later = at(9).unwrap();
        assert_eq!((later.temp, later.code), (Some(8.0), Some(1.0)));
        // 11:30 is still the morning: its last hour.
        assert_eq!(at(11).unwrap().temp, Some(8.0));
        // Nothing left of it.
        assert_eq!(at(12), None);
    }

    #[test]
    fn tonight_runs_into_tomorrow_and_unlikely_rain_is_cloud() {
        // 23:00 to 06:00 tomorrow, a 20 % chance of rain at 02:00.
        let mut hours = day(23, &[(5.0, 0.0, 0.0); 8]);
        hours[3] = PartHour {
            at: 26,
            temp: Some(2.0),
            code: Some(61.0),
            rain: Some(20.0),
        };
        let tonight = Part::Tonight.summarise(23, &hours).unwrap();
        assert_eq!(tonight.temp, Some(2.0));
        assert_eq!(tonight.code, Some(CLOUDY), "rain at 20 % is not rain");
        assert_eq!(tonight.rain, Some(20.0));
        // 06:00 tomorrow is the morning's, not the night's.
        let morning = Part::Morning { tomorrow: true }.summarise(23, &hours);
        assert_eq!(morning.unwrap().temp, Some(5.0));
    }

    #[test]
    fn the_widest_sentences_have_the_widest_hours() {
        let all = sentence_widest(H24);
        assert!(all.contains(&("Drizzle from".into(), "88:00".into())));
        assert!(all.contains(&("Clearing by".into(), "88:00".into())));
        assert!(all.contains(&("Storms".into(), "all night".into())));
        assert!(all.contains(&("Dry".into(), "tonight".into())));
        let twelve = sentence_widest(ClockFormat::H12);
        assert!(twelve.contains(&("Rain from".into(), "88 PM".into())));
        assert!(twelve.contains(&("Snow".into(), "tonight".into())));
    }
}
