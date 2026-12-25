//! Binds a configured page to live signals, producing the formatted zones
//! the renderer draws.
//!
//! All presentation decisions live here: units, number formatting,
//! thresholds, the fixed scale each kind of reading is drawn on, and which
//! of "no data", "not set up" and "lost" a reading is. The input is plain
//! data (config, signals, the current time), so every decision is
//! unit-tested without a clock or a device.

use std::sync::Arc;

use jiff::{SignedDuration, Zoned};

use crate::art::Art;
use crate::config::{
    Action, ClockFormat, ForecastShow, MediaCommand, NewsCommand, Settings, SliderControl,
    Temperature, Widget,
};
use crate::forecast::{self, Change, Part};
use crate::icons;
use crate::signal::{Signals, Unit, Value};
use crate::theme::{NET_HI, NET_LO, TEMP_HI, TEMP_LO};
use crate::widget::{
    Avail, Bar, ForecastColumn, ForecastNext, ForecastView, Reading, Severity, Track, WidgetView,
    Zone,
};

/// Shown where a number has not arrived yet. Calm, not an error.
pub const NO_DATA: &str = "––";

/// The signals a volume source publishes: `volume.level` (percent) and
/// `volume.muted` (1 or 0).
pub const VOLUME_SIGNALS: [&str; 2] = ["volume.level", "volume.muted"];

/// The signals a media source publishes and the media widget reads.
/// `media.status` is "playing", "paused" or "stopped"; position and length
/// are in seconds, length 0 when unknown (a live stream). `media.art`
/// names the track's artwork once it is ready (the engine is handed the
/// pixels with `Input::Art`); empty while there is none.
pub const MEDIA_SIGNALS: [&str; 6] = [
    "media.title",
    "media.artist",
    "media.status",
    "media.position",
    "media.length",
    "media.art",
];

/// The signals the weather source publishes. A value widget showing
/// `weather.temp` draws as the weather and reads them all: the WMO
/// condition code, its words, today's high and low (°C), and 1 by day.
pub const WEATHER_SIGNALS: [&str; 6] = [
    "weather.temp",
    "weather.code",
    "weather.condition",
    "weather.high",
    "weather.low",
    "weather.day",
];

/// The signals the news source publishes and the news widget reads: the
/// headline showing, its feed's name, the article's address, its age in
/// seconds, how many headlines are kept, and 1 while every feed is
/// failing and the headline kept is older than `max_age`.
pub const NEWS_SIGNALS: [&str; 6] = [
    "news.title",
    "news.source",
    "news.link",
    "news.age",
    "news.count",
    "news.lost",
];

/// After this long with no new reading, the weather counts as lost: the
/// source polls every 15 minutes, so three missed polls.
pub const WEATHER_STALE: f64 = 45.0 * 60.0;

/// Everything binding reads besides the widgets.
#[derive(Clone, Copy)]
pub struct Bind<'a> {
    pub signals: &'a Signals,
    pub settings: &'a Settings,
    /// The layout says where the weather is for (`[weather]`).
    pub weather: bool,
    /// The layout names at least one news feed (`[news]`).
    pub news: bool,
    /// Wall time, for the clock and for when a source was lost.
    pub now: &'a Zoned,
    /// Monotonic seconds on the clock `Signals` times readings with.
    pub mono: f64,
    /// Seconds since the track's title last started scrolling, while it
    /// may still be.
    pub marquee: Option<f32>,
    /// What opens the music player (`Config::music_action`): an idle
    /// media widget with it, or a `tap` of its own, is drawn as a key.
    pub music: Option<&'a Action>,
    /// Artwork the engine has been given; the one `media.art` names is
    /// drawn.
    pub art: &'a [Arc<Art>],
}

/// Builds the zones for a row of widgets: a page, or a takeover.
pub fn bind_page(widgets: &[Widget], ctx: &Bind) -> Vec<Zone> {
    widgets.iter().map(|w| bind_zone(w, ctx)).collect()
}

/// One widget's zone, as `bind_page` builds it.
pub fn bind_zone(widget: &Widget, ctx: &Bind) -> Zone {
    let view = bind_widget(widget, ctx);
    let opens_settings = opens_settings(widget, &view);
    Zone {
        width: widget.width(),
        opens_settings,
        taps: !opens_settings && taps(widget, &view, ctx),
        holds: hold_of(widget, ctx.signals).map(action_words),
        view,
    }
}

/// What a tap on `widget` does: its own `tap`; or, on a media widget
/// without one, what opens the music player (`Config::music_action`), and
/// on a news widget showing a headline, the article. The transport keys
/// come before it, and so does the settings window where the card is a key
/// to it (`opens_settings`). What a finger does and what the card's mark
/// says are both read from here.
pub fn tap_of<'a>(
    widget: &'a Widget,
    signals: &Signals,
    music: Option<&'a Action>,
) -> Option<&'a Action> {
    const OPEN: Action = Action::News(NewsCommand::Open);
    match widget {
        Widget::Media { tap: None, .. } => music,
        Widget::News { tap: None, .. } => news_live(signals).then_some(&OPEN),
        w => w.tap(),
    }
}

/// What a long press on `widget` does: its own `hold`, or, on a news
/// widget showing a headline, the next headline. `None` opens the layout
/// picker, as anywhere on the strip.
pub fn hold_of<'a>(widget: &'a Widget, signals: &Signals) -> Option<&'a Action> {
    const NEXT: Action = Action::News(NewsCommand::Next);
    match widget {
        Widget::News { hold: None, .. } => news_live(signals).then_some(&NEXT),
        w => w.hold(),
    }
}

/// Programs that run another, named further on in the command: their own
/// name says nothing of what will happen.
const RUNNERS: [&str; 16] = [
    "sh",
    "bash",
    "dash",
    "zsh",
    "fish",
    "env",
    "nohup",
    "setsid",
    "sudo",
    "pkexec",
    "flatpak",
    "snap",
    "python",
    "python3",
    "cmd",
    "powershell",
];

/// Programs that open what they are given: said as an `Open` action is.
const OPENERS: [&str; 3] = ["xdg-open", "open", "gtk-launch"];

/// What an action does, in a few plain words, for the card a hold is
/// filling: "Next track", "Go to System". A program is named by its file,
/// a web address by its site: never a command line or a path, and nothing
/// is claimed that the action does not say.
pub fn action_words(action: &Action) -> String {
    let last = |path: &str| {
        let name = path.rsplit(['/', '\\']).find(|p| !p.is_empty());
        name.unwrap_or_default().to_string()
    };
    match action {
        Action::Media(MediaCommand::Next) => tr!("Next track").into(),
        Action::Media(MediaCommand::Previous) => tr!("Previous track").into(),
        Action::Media(MediaCommand::PlayPause) => tr!("Play or pause").into(),
        Action::Media(MediaCommand::Stop) => tr!("Stop music").into(),
        Action::News(NewsCommand::Next) => tr!("Next headline").into(),
        Action::News(NewsCommand::Open) => tr!("Open article").into(),
        Action::Player { .. } => tr!("Open music").into(),
        Action::Page(to) => match to.as_str() {
            "next" => tr!("Next page").into(),
            "prev" => tr!("Previous page").into(),
            // Translators: what holding a card does, shown on it while it is
            // held: the strip turns to the page with this name.
            name => tr!("Go to {page}", page = name),
        },
        // Translators: what holding a card does, shown on it while it is
        // held: something on the owner's computer is set to a value they
        // chose: "Set to on".
        Action::Publish { value, .. } => tr!("Set to {value}", value = value.trim()),
        Action::Run(argv) => {
            let program = argv.first().map(|p| last(p)).unwrap_or_default();
            if let ([_, target], true) = (&argv[..], OPENERS.contains(&program.as_str())) {
                return action_words(&Action::Open(target.clone()));
            }
            if program.is_empty() || RUNNERS.contains(&program.as_str()) {
                tr!("Run a command").into()
            } else {
                // Translators: what holding a card does, shown on it while
                // it is held: starts this program.
                tr!("Run {program}", program = program)
            }
        }
        Action::Open(target) => {
            let name = match target.split_once(':') {
                Some(("http" | "https", rest)) => {
                    let host = rest.trim_start_matches('/').split(['/', '?', '#']).next();
                    let host = host.unwrap_or_default();
                    let host = host.rsplit('@').next().unwrap_or_default();
                    host.trim_start_matches("www.").to_string()
                }
                // "steam://…", "mailto:…": the app it is for. One letter is
                // a drive.
                Some((app, _)) if app != "file" && app.len() > 1 && !app.contains('/') => {
                    app.to_string()
                }
                _ => last(target),
            };
            if name.is_empty() || name == "~" {
                tr!("Open home folder").into()
            } else {
                // Translators: what holding a card does, shown on it while
                // it is held: opens this site, file or app: "Open
                // example.org".
                tr!("Open {name}", name = name)
            }
        }
    }
}

/// Whether the card takes a tap it may need to say (`Zone::taps`). Not a
/// tap that plays and pauses the track showing: its play key says that.
fn taps(widget: &Widget, view: &WidgetView, ctx: &Bind) -> bool {
    tap_of(widget, ctx.signals, ctx.music).is_some_and(|a| {
        !matches!(
            (view, a),
            (
                WidgetView::Media(Some(_)),
                Action::Media(MediaCommand::PlayPause)
            )
        )
    })
}

/// A tap on this card opens the settings window at its widget: the card
/// has nothing live to show (lost, no reading yet, not set up) and the
/// widget has no tap action of its own. A tap of the owner's that does
/// something (runs, opens, plays, publishes) always wins; one that only
/// shows a page gives way while the reading is lost, so the card can say
/// why, and is back with the reading. Not before the first reading: every
/// card is there for a moment after a start.
fn opens_settings(widget: &Widget, view: &WidgetView) -> bool {
    match (view.unavailable(), widget.tap()) {
        (Some(_), None) | (Some(Avail::Lost(_)), Some(Action::Page(_))) => true,
        (Some(_), Some(_)) | (None, _) => false,
    }
}

/// Whether the row shows the time, so it must redraw each minute.
pub fn shows_clock(widgets: &[Widget]) -> bool {
    widgets.iter().any(|w| matches!(w, Widget::Clock { .. }))
}

/// Signals a row reads; a change to any other signal needs no redraw.
pub fn signals_used(widgets: &[Widget]) -> impl Iterator<Item = &str> {
    widgets.iter().flat_map(|w| match w {
        Widget::Clock { .. } => vec![],
        Widget::Media { .. } => MEDIA_SIGNALS.to_vec(),
        Widget::Slider {
            controls, signal, ..
        } => match controls {
            SliderControl::Volume => VOLUME_SIGNALS.to_vec(),
            SliderControl::Seek => MEDIA_SIGNALS.to_vec(),
            SliderControl::Run(_) => signal.iter().map(String::as_str).collect(),
        },
        Widget::Value { signal, .. } if signal == "weather.temp" => WEATHER_SIGNALS.to_vec(),
        Widget::Value { signal, second, .. } => {
            let mut used = vec![signal.as_str()];
            used.extend(second.as_deref());
            used
        }
        Widget::Rate { down, up, .. } => vec![down.as_str(), up.as_str()],
        Widget::News { .. } => NEWS_SIGNALS.to_vec(),
        Widget::Forecast { .. } => forecast_signals(),
        Widget::Key { .. } => vec![],
    })
}

/// A headline is showing and can be opened: the source is not lost, and
/// it gave a title and a link. Only then does a news widget's own tap
/// and hold do anything, and only then is it drawn as a key.
pub fn news_live(signals: &Signals) -> bool {
    let text = |name| matches!(signals.live(name), Some(Value::Text(t)) if !t.trim().is_empty());
    let lost = matches!(signals.live("news.lost"), Some(Value::Number(n, _)) if *n != 0.0);
    !lost && text("news.title") && text("news.link")
}

/// A headline's age as the news widget says it: "now" under a minute,
/// then "12 min", "3 h", "2 d", rounded down.
pub fn news_age(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s {
        // Translators: a headline's age, under a minute.
        0..60 => trc!("news age", "now").into(),
        // Translators: a headline's age in minutes, hours and days, as
        // short as can be: "12 min", "3 h", "2 d".
        60..3600 => trn!("{n} min", "{n} min", s / 60, n = s / 60),
        3600..86_400 => trn!("{n} h", "{n} h", s / 3600, n = s / 3600),
        _ => trn!("{n} d", "{n} d", s / 86_400, n = s / 86_400),
    }
}

/// The readings a row's value widgets judge against thresholds: each
/// signal with its warn and crit, the second reading included.
pub fn thresholds(
    widgets: &[Widget],
) -> impl Iterator<Item = (&Widget, &str, Option<f64>, Option<f64>)> {
    widgets.iter().flat_map(|w| match w {
        Widget::Value {
            signal,
            warn,
            crit,
            second,
            second_warn,
            second_crit,
            ..
        } => {
            let mut out = vec![(w, signal.as_str(), *warn, *crit)];
            if let Some(second) = second {
                out.push((w, second.as_str(), *second_warn, *second_crit));
            }
            out
        }
        _ => vec![],
    })
}

/// How a signal's reading stands against thresholds: `Ok` without a
/// number, and for a source that is gone (its number is old news).
pub fn judge(signals: &Signals, signal: &str, warn: Option<f64>, crit: Option<f64>) -> Severity {
    match signals.live(signal) {
        Some(Value::Number(n, _)) => severity(*n, warn, crit),
        _ => Severity::Ok,
    }
}

/// A signal's value and unit text, as a value widget shows it: "––" with
/// no reading yet.
pub fn reading_text(signals: &Signals, signal: &str, settings: &Settings) -> (String, String) {
    match signals.get(signal) {
        Some(Value::Number(n, u)) => format_number(*n, *u, settings.temperature),
        Some(Value::Text(t)) => (t.clone(), String::new()),
        None => (NO_DATA.to_string(), String::new()),
    }
}

/// A number in a signal's base unit, as its widget shows it: "92°",
/// ("62", "%").
pub fn format_number(n: f64, unit: Unit, temperature: Temperature) -> (String, String) {
    match unit {
        Unit::Celsius => (format!("{:.0}°", to_display(n, temperature)), String::new()),
        Unit::Percent => (format!("{n:.0}"), "%".into()),
        Unit::BytesPerSecond => format_rate(n),
        Unit::None => (format!("{n:.0}"), String::new()),
    }
}

fn to_display(celsius: f64, temperature: Temperature) -> f64 {
    match temperature {
        Temperature::Celsius => celsius,
        Temperature::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
    }
}

/// A byte rate in at most three figures and its unit: ("512", "B/s"),
/// ("12", "kB/s"), ("1.3", "MB/s"), ("48", "MB/s"), ("1.1", "GB/s").
/// Decimal (SI) multiples, as network tools use.
pub fn format_rate(bytes_per_second: f64) -> (String, String) {
    const UNITS: [&str; 5] = ["B/s", "kB/s", "MB/s", "GB/s", "TB/s"];
    let mut v = bytes_per_second.max(0.0);
    let mut i = 0;
    while v >= 999.5 && i < UNITS.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    // Whole kilobytes; a decimal only for a few MB or more.
    let text = if i > 1 && v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    (text, UNITS[i].to_string())
}

/// The wall-clock time of monotonic moment `at`, as the clock shows it.
fn wall_time(ctx: &Bind, at: f64) -> String {
    let ago = SignedDuration::from_secs_f64((ctx.mono - at).max(0.0));
    let then = ctx.now.checked_sub(ago).unwrap_or_else(|_| ctx.now.clone());
    match ctx.settings.clock {
        ClockFormat::H24 => then.strftime("%H:%M").to_string(),
        ClockFormat::H12 => then.strftime("%-I:%M").to_string(),
    }
}

/// Whether `signal` is there to show: live, lost (with the time it was
/// last heard from), or nothing yet.
fn avail(ctx: &Bind, signal: &str) -> Avail {
    if signal.trim().is_empty() {
        return Avail::NotSetUp;
    }
    match (ctx.signals.get(signal), ctx.signals.lost_at(signal)) {
        (None, _) => Avail::NoData,
        (Some(_), Some(at)) => Avail::Lost(wall_time(ctx, at)),
        (Some(_), None) => Avail::Live,
    }
}

/// The fixed scale a reading is drawn on, in its base unit, and whether it
/// is logarithmic: temperatures share one, percentages are 0–100, rates
/// are logarithmic. A reading of any other kind has a bar only when the
/// layout gives it a `scale`.
fn scale_for(unit: Unit, custom: Option<[f64; 2]>) -> Option<(f64, f64, bool)> {
    let log = unit == Unit::BytesPerSecond;
    if let Some([lo, hi]) = custom {
        return Some((lo, hi, log && lo > 0.0));
    }
    match unit {
        Unit::Celsius => Some((TEMP_LO, TEMP_HI, false)),
        Unit::Percent => Some((0.0, 100.0, false)),
        Unit::BytesPerSecond => Some((NET_LO, NET_HI, true)),
        Unit::None => None,
    }
}

fn fraction((lo, hi, log): (f64, f64, bool), v: f64) -> f32 {
    let f = if log {
        (v.max(lo).ln() - lo.ln()) / (hi.ln() - lo.ln())
    } else {
        (v - lo) / (hi - lo)
    };
    f.clamp(0.0, 1.0) as f32
}

/// One reading, formatted, with its bar on its fixed scale.
#[allow(clippy::too_many_arguments)]
fn reading(
    ctx: &Bind,
    name: &str,
    signal: &str,
    warn: Option<f64>,
    crit: Option<f64>,
    scale: Option<[f64; 2]>,
    default_unit: Unit,
) -> Reading {
    let avail = avail(ctx, signal);
    let (value, unit) = reading_text(ctx.signals, signal, ctx.settings);
    let base_unit = match ctx.signals.get(signal) {
        Some(Value::Number(_, u)) => *u,
        Some(Value::Text(_)) => Unit::None,
        None => default_unit,
    };
    let number = match ctx.signals.get(signal) {
        Some(Value::Number(n, _)) => Some(*n),
        _ => None,
    };
    let text = matches!(ctx.signals.get(signal), Some(Value::Text(_)));
    let bar = scale_for(base_unit, scale).filter(|_| !text).map(|s| Bar {
        value: number.map(|n| fraction(s, n)),
        warn: warn.map(|w| fraction(s, w)),
        crit: crit.map(|c| fraction(s, c)),
    });
    // A hundred is three digits in every unit a value card shows (and
    // 100 °C is 212 °F): the card is laid out for that many.
    let widest = format_number(100.0, base_unit, ctx.settings.temperature);
    Reading {
        name: name.to_string(),
        value,
        unit,
        severity: judge(ctx.signals, signal, warn, crit),
        avail,
        bar,
        widest,
    }
}

/// A short name for what a signal reads, for a value card the layout
/// gives no label: "CPU" for `cpu.temp`, "GPU load", "RAM". A card
/// always says what it reads.
pub fn short_name(signal: &str) -> String {
    let (part, what) = signal.split_once('.').unwrap_or((signal, ""));
    let part = part.trim();
    let named = match part {
        // Translators: memory's name on a card, before its number: "RAM
        // 31%". At most about four letters fit.
        "mem" | "memory" => tr!("RAM").to_string(),
        "net" => tr!("Network").to_string(),
        "weather" => tr!("Weather").to_string(),
        "volume" => tr!("Volume").to_string(),
        "media" => tr!("Music").to_string(),
        "news" => tr!("News").to_string(),
        // An acronym of up to four letters ("cpu", "nvme") in capitals,
        // a longer word with a capital.
        p if p.chars().count() <= 4 => p.to_uppercase(),
        p => {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        }
    };
    match what {
        // Translators: a card's name for a part's load, as in "CPU
        // load"; {name} is the part.
        "load" => tr!("{name} load", name = named),
        _ => named,
    }
}

/// The name a value card gives itself, the same at every width: its
/// label, else its signal's short name, since the card must say what it
/// reads. "Memory", the label the bundled layouts give memory, is its
/// signal's own name and not the owner's, so it is "RAM" too. What the
/// card shows, and what the name card calls a reading a critical band
/// stands for (`Engine::band_names`).
pub fn card_name(label: &str, signal: &str) -> String {
    let own = short_name(signal);
    let label = label.trim();
    let memory = own == tr!("RAM") && label == "Memory";
    if label.is_empty() || memory {
        own
    } else {
        label.to_string()
    }
}

/// What a card calls itself in a sentence about it ("Hold Weather for
/// layouts"): its label, else what it shows. `None` for a card with no
/// name to say: a key with only an icon, a slider (it takes no tap or hold
/// to speak of), and the clock, which a sentence words itself.
pub fn own_name(widget: &Widget) -> Option<String> {
    let name = match widget {
        Widget::Value { label, signal, .. } => card_name(label, signal),
        Widget::Rate { label, down, .. } => card_name(label, down),
        Widget::Key { label, .. } => label.clone()?,
        Widget::Media { .. } => tr!("Music").into(),
        Widget::News { .. } => tr!("News").into(),
        Widget::Forecast { .. } => tr!("Forecast").into(),
        Widget::Clock { .. } | Widget::Slider { .. } => return None,
    };
    (!name.trim().is_empty()).then_some(name)
}

/// The base unit a signal is expected in before its first reading, so a
/// card waiting for data already has the right bar.
fn expected_unit(signal: &str) -> Unit {
    match signal.split_once('.').map(|(_, w)| w) {
        Some("temp") => Unit::Celsius,
        Some("load") => Unit::Percent,
        _ if signal.starts_with("mem") => Unit::Percent,
        _ if signal.starts_with("net.") => Unit::BytesPerSecond,
        _ => Unit::None,
    }
}

/// A widget's icon: the one the layout names, if the bundled set has it,
/// else `fallback`.
fn icon_of(widget: &Widget, fallback: char) -> char {
    widget.icon().and_then(icons::by_name).unwrap_or(fallback)
}

fn bind_widget(widget: &Widget, ctx: &Bind) -> WidgetView {
    match widget {
        Widget::Clock { .. } => clock(ctx.settings.clock, ctx.now),
        Widget::Media { tap, .. } => match media(ctx.signals, ctx.art, ctx.marquee) {
            WidgetView::Media(None) if tap.is_some() || ctx.music.is_some() => {
                WidgetView::OpenMusic
            }
            view => view,
        },
        Widget::Slider { .. } => slider(widget, ctx.signals, None, None, None),
        Widget::Value { signal, .. } if signal == "weather.temp" => weather(widget, ctx),
        Widget::Value {
            label,
            signal,
            scale,
            warn,
            crit,
            second,
            second_label,
            second_warn,
            second_crit,
            ..
        } => {
            let name = card_name(label, signal);
            let first = reading(
                ctx,
                &name,
                signal,
                *warn,
                *crit,
                *scale,
                expected_unit(signal),
            );
            // The limit that matters now: the critical one on a critical
            // reading, as the alarm names it; otherwise the first to come.
            // Each has its own words, so the number is never taken for one
            // limit that moves as the reading rises.
            let near = match (first.severity, warn, crit) {
                (Severity::Crit, _, Some(c)) | (_, None, Some(c)) => Some((*c, true)),
                (_, Some(w), _) => Some((*w, false)),
                (_, None, None) => None,
            };
            let limit = near.filter(|_| first.bar.is_some()).map(|(l, is_crit)| {
                let unit = match ctx.signals.get(signal) {
                    Some(Value::Number(_, u)) => *u,
                    _ => expected_unit(signal),
                };
                let (v, u) = format_number(l, unit, ctx.settings.temperature);
                let limit = format!("{v}{u}");
                if is_crit {
                    // Translators: beside a reading, the critical limit it
                    // is judged against, the one the alarm calls "its 90°
                    // limit": "limit 90°", "limit 95%". Not the lower one
                    // that only warns ("warn 75°").
                    tr!("limit {limit}", limit = limit)
                } else {
                    // Translators: beside a reading, the lower of its two
                    // limits, the one it warns at (its card turns amber):
                    // "warn 75°", "warn 85%". Best at about 95 px at
                    // 18 px; longer words make the number smaller.
                    tr!("warn {limit}", limit = limit)
                }
            });
            let second_signal = second.as_deref();
            let second = second.as_deref().map(|s| {
                let name = second_label.clone().unwrap_or_default();
                reading(
                    ctx,
                    &name,
                    s,
                    *second_warn,
                    *second_crit,
                    None,
                    expected_unit(s),
                )
            });
            WidgetView::Value {
                icon: icon_of(widget, icons::for_signal(signal)),
                reading: first,
                limit,
                second_icon: second_signal.map_or(icons::GAUGE, icons::for_signal),
                second,
            }
        }
        Widget::Key {
            icon,
            label,
            sub,
            tap,
            hold,
            ..
        } => WidgetView::Key {
            icon: icon.as_deref().and_then(icons::by_name),
            label: label.clone(),
            sub: sub.clone(),
            set_up: tap.is_some() || hold.is_some(),
        },
        Widget::News { .. } => news(widget, ctx),
        Widget::Forecast { show, .. } => forecast(widget, *show, ctx),
        Widget::Rate { down, up, .. } => {
            let r = |name: &str, signal: &str| {
                reading(ctx, name, signal, None, None, None, Unit::BytesPerSecond)
            };
            WidgetView::Rate {
                down: r(trc!("network rate", "Down"), down),
                up: r(trc!("network rate", "Up"), up),
            }
        }
    }
}

fn weather(widget: &Widget, ctx: &Bind) -> WidgetView {
    let s = ctx.signals;
    let number = |name| match s.get(name) {
        Some(Value::Number(n, _)) => Some(*n),
        _ => None,
    };
    let degrees = |c: f64| format!("{:.0}°", to_display(c, ctx.settings.temperature));
    let temp = number("weather.temp");
    let avail = weather_avail(ctx);
    let condition = match s.get("weather.condition") {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let high_low = number("weather.high")
        .zip(number("weather.low"))
        .map(|(h, l)| format!("{} / {}", degrees(h), degrees(l)));
    let day = number("weather.day").is_none_or(|d| d != 0.0);
    WidgetView::Weather {
        icon: icon_of(widget, icons::for_weather(number("weather.code"), day)),
        temp: temp.map_or(NO_DATA.to_string(), degrees),
        condition,
        high_low,
        avail,
    }
}

/// Whether the weather is there to show, for the weather and forecast
/// widgets alike: not set up, no reading yet, lost (or older than
/// `WEATHER_STALE`, with the time it is from), or live. The source sends
/// `weather.temp` with every answer, so it stands for the whole forecast.
fn weather_avail(ctx: &Bind) -> Avail {
    let s = ctx.signals;
    let temp = matches!(s.get("weather.temp"), Some(Value::Number(..)));
    let stale = s
        .heard_at("weather.temp")
        .filter(|at| ctx.mono - at > WEATHER_STALE);
    match (temp, s.lost_at("weather.temp").or(stale)) {
        (false, _) if !ctx.weather => Avail::NotSetUp,
        (false, _) => Avail::NoData,
        (true, Some(at)) => Avail::Lost(wall_time(ctx, at)),
        (true, None) => Avail::Live,
    }
}

/// The signals a forecast widget reads: `weather.temp`, for whether the
/// weather is there at all, and the forecast's.
fn forecast_signals() -> Vec<&'static str> {
    let mut used = vec!["weather.temp"];
    used.extend(forecast::signals());
    used
}

/// The forecast widget's view: the hours, days or parts of the day `show`
/// asks for, as many as there are in order (the parts all three or
/// none), and the next change in words. Times follow
/// the clock setting and temperatures the unit; each column is laid out
/// for the widest it can hold.
fn forecast(widget: &Widget, show: ForecastShow, ctx: &Bind) -> WidgetView {
    let s = ctx.signals;
    let number = |name: &str| match s.get(name) {
        Some(Value::Number(n, _)) => Some(*n),
        _ => None,
    };
    let text = |name: &str| match s.get(name) {
        Some(Value::Text(t)) => Some(t.trim().to_string()),
        _ => None,
    };
    let unit = ctx.settings.temperature;
    let clock = ctx.settings.clock;
    let degrees = |c: f64| format!("{:.0}°", to_display(c, unit));
    let rain = |name: &str| {
        number(name)
            .filter(|r| *r >= forecast::RAIN_SHOWN)
            .map(|r| (r / 100.0) as f32)
    };
    let hour = |n: f64| (n.round().clamp(0.0, 23.0)) as u8;
    let columns: Vec<ForecastColumn> = match show {
        ForecastShow::Hours => forecast::HOURS
            .iter()
            .map_while(|h| {
                let day = number(h.day).is_none_or(|d| d != 0.0);
                Some(ForecastColumn {
                    label: forecast::hour_text(hour(number(h.hour)?), clock),
                    icon: icons::for_weather(number(h.code), day),
                    temp: degrees(number(h.temp)?),
                    low: None,
                    rain: rain(h.rain),
                })
            })
            .collect(),
        ForecastShow::Days => forecast::DAYS
            .iter()
            .map_while(|d| {
                Some(ForecastColumn {
                    label: forecast::day_name(&text(d.day)?)?.to_string(),
                    icon: icons::for_weather(number(d.code), true),
                    temp: degrees(number(d.high)?),
                    low: Some(degrees(number(d.low)?)),
                    rain: rain(d.rain),
                })
            })
            .collect(),
        // All three parts or none: two columns would read as the hours.
        ForecastShow::NextParts => forecast::PARTS
            .iter()
            .map(|p| {
                let part = Part::from_key(&text(p.part)?)?;
                Some(ForecastColumn {
                    label: part.word().to_string(),
                    icon: icons::for_weather(number(p.code), !part.night()),
                    temp: degrees(number(p.temp)?),
                    low: None,
                    rain: rain(p.rain),
                })
            })
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default(),
        ForecastShow::Next => Vec::new(),
    };
    let next = text(forecast::NEXT).and_then(|key| {
        let change = Change::from_key(&key, number(forecast::NEXT_AT).map(hour))?;
        let day = number(forecast::NEXT_DAY).is_none_or(|d| d != 0.0);
        let (head, tail) = change.words(clock);
        Some(ForecastNext {
            icon: icon_of(widget, icons::for_weather(number(forecast::NEXT_CODE), day)),
            head,
            tail,
            compact: change.compact(clock),
        })
    });
    let label_widest = match show {
        ForecastShow::Hours => forecast::hour_widest(clock),
        ForecastShow::Days => forecast::day_names().map(String::from).collect(),
        ForecastShow::NextParts => Part::words().map(String::from).collect(),
        ForecastShow::Next => Vec::new(),
    };
    // A hot day in °F, or a hard frost in °C.
    let temp_widest = match unit {
        Temperature::Fahrenheit => "888°",
        Temperature::Celsius => "-88°",
    };
    WidgetView::Forecast(Box::new(ForecastView {
        show,
        columns,
        next,
        label_widest,
        temp_widest: temp_widest.into(),
        compact_widest: forecast::hour_widest(clock),
        sentence_widest: forecast::sentence_widest(clock),
        avail: weather_avail(ctx),
    }))
}

fn news(widget: &Widget, ctx: &Bind) -> WidgetView {
    let s = ctx.signals;
    let text = |name| match s.get(name) {
        Some(Value::Text(t)) => t.trim().to_string(),
        _ => String::new(),
    };
    let headline = text("news.title");
    let lost = matches!(s.get("news.lost"), Some(Value::Number(n, _)) if *n != 0.0)
        || s.lost_at("news.title").is_some();
    let avail = match () {
        _ if !ctx.news => Avail::NotSetUp,
        _ if headline.is_empty() => Avail::NoData,
        _ if lost => {
            let at = s.lost_at("news.title").or(s.heard_at("news.lost"));
            Avail::Lost(at.map(|at| wall_time(ctx, at)).unwrap_or_default())
        }
        _ => Avail::Live,
    };
    // The age as of when it was published, plus the time since: a lost
    // headline is not published again, and it keeps getting older.
    let age = match (s.get("news.age"), s.heard_at("news.age")) {
        (Some(Value::Number(n, _)), Some(at)) => news_age(n + (ctx.mono - at).max(0.0)),
        (Some(Value::Number(n, _)), None) => news_age(*n),
        _ => String::new(),
    };
    WidgetView::News {
        icon: icon_of(widget, icons::NEWSPAPER),
        headline,
        source: text("news.source"),
        age: if avail == Avail::NoData {
            String::new()
        } else {
            age
        },
        avail,
    }
}

/// A slider's view. `held` is the finger's position (0–1) while sliding:
/// shown instead of the live value, so the bar follows the finger at once.
/// `last_set` is what a `run` slider without a signal shows at rest.
/// `from` is the level before the change that brought a takeover up.
pub fn slider(
    widget: &Widget,
    signals: &Signals,
    held: Option<f32>,
    last_set: Option<f32>,
    from: Option<f32>,
) -> WidgetView {
    let Widget::Slider {
        label,
        controls,
        signal,
        ..
    } = widget
    else {
        unreachable!("slider() is only called for sliders")
    };
    let number = |name: &str| match signals.get(name) {
        Some(Value::Number(n, _)) => Some(*n),
        _ => None,
    };
    let percent = |f: f32| format!("{:.0}", f * 100.0);
    let none = || (NO_DATA.to_string(), String::new());
    let (fraction, (value, unit), muted, icon) = match controls {
        SliderControl::Volume => {
            let muted = held.is_none() && number("volume.muted").is_some_and(|m| m != 0.0);
            let f = held.or(number("volume.level").map(|v| (v / 100.0) as f32));
            let shown = match f {
                _ if muted => (tr!("Muted").to_string(), String::new()),
                Some(f) => (percent(f), "%".to_string()),
                None => none(),
            };
            let icon = match f {
                _ if muted => icons::SPEAKER_X,
                Some(f) if f < 0.34 => icons::SPEAKER_LOW,
                _ => icons::SPEAKER_HIGH,
            };
            (f, shown, muted, icon)
        }
        SliderControl::Seek => {
            let length = number("media.length").filter(|l| *l > 0.0);
            let active =
                matches!(signals.get("media.status"), Some(Value::Text(s)) if s != "stopped");
            match length.filter(|_| active) {
                Some(length) => {
                    let f = held.or(number("media.position").map(|p| (p / length) as f32));
                    // The position itself at rest: through the f32 fraction
                    // 9:26 came back as 9:25, a second behind the media card.
                    let at = match (held, number("media.position")) {
                        (None, Some(p)) => p.clamp(0.0, length),
                        _ => f.map_or(0.0, |f| f64::from(f.clamp(0.0, 1.0)) * length),
                    };
                    let value = format!("{} / {}", track_time(at), track_time(length));
                    (f, (value, String::new()), false, icons::MUSIC)
                }
                None => (None, none(), false, icons::MUSIC),
            }
        }
        SliderControl::Run(_) => {
            let shown = signal
                .as_deref()
                .and_then(number)
                .map(|v| (v / 100.0) as f32);
            let f = held.or(shown).or(last_set);
            let text = f.map_or_else(none, |f| (percent(f), "%".to_string()));
            let icon = signal.as_deref().map_or(icons::ACTIVITY, icons::for_signal);
            (f, text, false, icon)
        }
    };
    WidgetView::Slider {
        icon: icon_of(widget, icon),
        label: label.clone(),
        value,
        unit,
        fraction: fraction.map(|f| f.clamp(0.0, 1.0)),
        active: held.is_some(),
        muted,
        from,
    }
}

/// "3:07", or "1:02:09" past an hour.
fn track_time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// What is playing, or `None`: no title, stopped, or the player gone.
/// With the artwork among `art` that `media.art` names, if any.
pub fn media(signals: &Signals, art: &[Arc<Art>], marquee: Option<f32>) -> WidgetView {
    let text = |name| match signals.live(name) {
        Some(Value::Text(t)) => t.trim().to_string(),
        _ => String::new(),
    };
    let number = |name| match signals.get(name) {
        Some(Value::Number(n, _)) => Some(*n),
        _ => None,
    };
    let status = text("media.status");
    let title = text("media.title");
    if title.is_empty() || status.is_empty() || status == "stopped" {
        return WidgetView::Media(None);
    }
    WidgetView::Media(Some(Track {
        title,
        artist: text("media.artist"),
        position: number("media.position"),
        length: number("media.length").filter(|l| *l > 0.0),
        playing: status == "playing",
        marquee,
        art: {
            let key = text("media.art");
            art.iter()
                .find(|a| !key.is_empty() && a.key() == key)
                .cloned()
        },
    }))
}

fn clock(format: ClockFormat, now: &Zoned) -> WidgetView {
    let f = |s: &str| now.strftime(s).to_string();
    // Names come from `calendar`, marked for translation: `strftime`
    // writes them in English only.
    let (time, meridiem) = match format {
        ClockFormat::H24 => (f("%H:%M"), None),
        ClockFormat::H12 => (
            f("%-I:%M"),
            Some(crate::calendar::meridiem(now.hour()).to_string()),
        ),
    };
    WidgetView::Clock {
        time,
        meridiem,
        weekday: crate::calendar::weekday(now.weekday()).to_string(),
        weekday_short: crate::calendar::weekday_short(now.weekday()).to_string(),
        date: crate::calendar::date(now),
        date_short: crate::calendar::date_short(now),
    }
}

fn severity(n: f64, warn: Option<f64>, crit: Option<f64>) -> Severity {
    if crit.is_some_and(|c| n >= c) {
        Severity::Crit
    } else if warn.is_some_and(|w| n >= w) {
        Severity::Warn
    } else {
        Severity::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn now() -> Zoned {
        "2026-06-09T16:17:05-04:00[America/New_York]"
            .parse()
            .unwrap()
    }

    fn ctx<'a>(s: &'a Signals, settings: &'a Settings, now: &'a Zoned) -> Bind<'a> {
        Bind {
            signals: s,
            settings,
            weather: true,
            news: true,
            now,
            mono: 0.0,
            marquee: None,
            music: None,
            art: &[],
        }
    }

    #[test]
    fn clock_formats() {
        assert_eq!(
            clock(ClockFormat::H12, &now()),
            WidgetView::Clock {
                time: "4:17".into(),
                meridiem: Some("PM".into()),
                weekday: "Tuesday".into(),
                weekday_short: "Tue".into(),
                date: "June 9".into(),
                date_short: "Jun 9".into(),
            }
        );
        let WidgetView::Clock { time, meridiem, .. } = clock(ClockFormat::H24, &now()) else {
            unreachable!()
        };
        assert_eq!((time.as_str(), meridiem), ("16:17", None));
    }

    /// A hold's words are plain and claim no more than the action says:
    /// never a path, an argument or a command line.
    #[test]
    fn an_action_says_itself_in_a_few_words() {
        let run = |argv: &[&str]| Action::Run(argv.iter().map(|a| a.to_string()).collect());
        let open = |target: &str| Action::Open(target.into());
        for (action, words) in [
            (Action::Media(MediaCommand::Next), "Next track"),
            (Action::Media(MediaCommand::PlayPause), "Play or pause"),
            (Action::News(NewsCommand::Next), "Next headline"),
            (Action::Page("System".into()), "Go to System"),
            (Action::Page("prev".into()), "Previous page"),
            (Action::Player { fallback: None }, "Open music"),
            (run(&["pavucontrol", "-t", "3"]), "Run pavucontrol"),
            (run(&["/opt/games/bin/lutris"]), "Run lutris"),
            (run(&["sh", "-c", "rm -r /tmp/x"]), "Run a command"),
            (run(&["/usr/bin/env", "A=1", "x"]), "Run a command"),
            (run(&[]), "Run a command"),
            (run(&["xdg-open", "https://a.example/x"]), "Open a.example"),
            (run(&["xdg-open"]), "Run xdg-open"),
            (open("https://www.example.org/a?b=c#d"), "Open example.org"),
            (open("https://me:pw@example.org/"), "Open example.org"),
            (open("steam://rungameid/440"), "Open steam"),
            (open("~/Documents/Plans.odt"), "Open Plans.odt"),
            (open("file:///home/x/Music/"), "Open Music"),
            (open("~"), "Open home folder"),
            (
                Action::Publish {
                    signal: "mode".into(),
                    value: "focus".into(),
                },
                "Set to focus",
            ),
        ] {
            assert_eq!(action_words(&action), words, "{action:?}");
        }
    }

    #[test]
    fn temperatures_convert_but_thresholds_stay_in_celsius() {
        assert_eq!(
            format_number(26.0, Unit::Celsius, Temperature::Fahrenheit),
            ("79°".into(), String::new())
        );
        assert_eq!(
            format_number(26.4, Unit::Celsius, Temperature::Celsius),
            ("26°".into(), String::new())
        );
        assert_eq!(severity(80.0, Some(75.0), Some(90.0)), Severity::Warn);
        assert_eq!(severity(90.0, Some(75.0), Some(90.0)), Severity::Crit);
        assert_eq!(severity(10.0, Some(75.0), None), Severity::Ok);
    }

    #[test]
    fn media_shows_track_times_and_pause() {
        let mut s = Signals::new();
        assert_eq!(
            media(&s, &[], None),
            WidgetView::Media(None),
            "no player yet"
        );
        s.set("media.title", Value::Text("Teardrop".into()));
        s.set("media.artist", Value::Text("Massive Attack".into()));
        s.set("media.status", Value::Text("playing".into()));
        s.set("media.position", Value::Number(75.0, Unit::None));
        s.set("media.length", Value::Number(300.0, Unit::None));
        let WidgetView::Media(Some(t)) = media(&s, &[], None) else {
            unreachable!()
        };
        assert_eq!((t.progress(), t.playing), (Some(0.25), true));
        assert_eq!(t.artist, "Massive Attack");
        // A live stream has no length: no bar, rather than a wrong one.
        s.set("media.status", Value::Text("paused".into()));
        s.set("media.length", Value::Number(0.0, Unit::None));
        let WidgetView::Media(Some(t)) = media(&s, &[], None) else {
            unreachable!()
        };
        assert_eq!((t.progress(), t.playing), (None, false));
        s.set("media.status", Value::Text("stopped".into()));
        assert_eq!(media(&s, &[], None), WidgetView::Media(None));
    }

    #[test]
    fn sliders_show_live_values_or_the_finger() {
        let w = |controls: &str| {
            let c = Config::parse(&format!(
                "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"slider\"\nwidth = 200\nlabel = \"S\"\ncontrols = {controls}\n[[page.widget]]\ntype = \"clock\"\nwidth = 440\n"
            ))
            .unwrap();
            c.pages[0].widgets[0].clone()
        };
        let view = |w: &Widget, s: &Signals, held| match slider(w, s, held, None, None) {
            WidgetView::Slider {
                value,
                fraction,
                muted,
                ..
            } => (value, fraction, muted),
            _ => unreachable!(),
        };
        let mut s = Signals::new();
        let volume = w("\"volume\"");
        assert_eq!(view(&volume, &s, None), (NO_DATA.into(), None, false));
        s.set("volume.level", Value::Number(40.0, Unit::Percent));
        assert_eq!(view(&volume, &s, None), ("40".into(), Some(0.4), false));
        assert_eq!(
            view(&volume, &s, Some(0.75)),
            ("75".into(), Some(0.75), false)
        );
        s.set("volume.muted", Value::Number(1.0, Unit::None));
        assert_eq!(view(&volume, &s, None), ("Muted".into(), Some(0.4), true));
        assert!(matches!(
            slider(&volume, &s, None, None, None),
            WidgetView::Slider {
                icon: icons::SPEAKER_X,
                ..
            }
        ));

        let seek = w("\"seek\"");
        assert_eq!(view(&seek, &s, None).0, NO_DATA, "nothing playing");
        s.set("media.status", Value::Text("playing".into()));
        s.set("media.position", Value::Number(65.0, Unit::None));
        s.set("media.length", Value::Number(260.0, Unit::None));
        assert_eq!(
            view(&seek, &s, None),
            ("1:05 / 4:20".into(), Some(0.25), false)
        );
        assert_eq!(view(&seek, &s, Some(0.5)).0, "2:10 / 4:20");

        let run = w("{ run = [\"x\", \"{value}\"] }");
        assert_eq!(view(&run, &s, None).0, NO_DATA);
        assert!(matches!(
            slider(&run, &s, None, Some(0.3), None),
            WidgetView::Slider { fraction: Some(f), .. } if (f - 0.3).abs() < 1e-6
        ));
    }

    /// The two limits have different words, so the number never reads as
    /// one limit that moves: "warn" until the reading is critical,
    /// then "limit", the alarm's own word for that number. A card with
    /// only a critical limit says "limit" throughout.
    #[test]
    fn a_hero_card_says_which_limit_it_names() {
        let words = |warn: &str, n: f64| {
            let c = Config::parse(&format!(
                "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"value\"\nwidth = 640\n\
                 label = \"CPU\"\nsignal = \"cpu.temp\"\n{warn}crit = 90\n"
            ))
            .unwrap();
            let mut s = Signals::new();
            s.set("cpu.temp", Value::Number(n, Unit::Celsius));
            let n = now();
            let zones = bind_page(&c.pages[0].widgets, &ctx(&s, &c.settings, &n));
            let WidgetView::Value { limit, .. } = &zones[0].view else {
                unreachable!()
            };
            limit.clone().unwrap()
        };
        assert_eq!(words("warn = 75\n", 50.0), "warn 75°");
        assert_eq!(words("warn = 75\n", 80.0), "warn 75°", "amber");
        assert_eq!(words("warn = 75\n", 95.0), "limit 90°", "as the alarm");
        assert_eq!(words("", 50.0), "limit 90°", "it never warns");
    }

    #[test]
    fn a_second_reading_is_bound_with_its_own_thresholds() {
        let c = Config::parse(
            "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"value\"\nwidth = 160\nlabel = \"GPU\"\n\
             signal = \"gpu.temp\"\ncrit = 90\nsecond = \"gpu.load\"\nsecond_warn = 70\n\
             second_label = \"load\"\n\
             [[page.widget]]\ntype = \"key\"\nwidth = 480\nicon = \"play\"\n",
        )
        .unwrap();
        let mut s = Signals::new();
        s.set("gpu.temp", Value::Number(50.0, Unit::Celsius));
        let n = now();
        let zones = bind_page(&c.pages[0].widgets, &ctx(&s, &c.settings, &n));
        let WidgetView::Value { second, .. } = &zones[0].view else {
            unreachable!()
        };
        let second = second.as_ref().unwrap();
        assert_eq!(
            (second.value.as_str(), &second.avail),
            (NO_DATA, &Avail::NoData)
        );
        assert_eq!(second.bar.unwrap().value, None, "a load bar, empty");
        s.set("gpu.load", Value::Number(75.0, Unit::Percent));
        let zones = bind_page(&c.pages[0].widgets, &ctx(&s, &c.settings, &n));
        let WidgetView::Value {
            reading,
            second,
            icon,
            limit,
            second_icon,
        } = &zones[0].view
        else {
            unreachable!()
        };
        assert_eq!(*icon, icons::GPU);
        assert_eq!(*second_icon, icons::GAUGE, "named by its own icon");
        assert_eq!(reading.severity, Severity::Ok);
        assert_eq!(reading.value, "50°");
        assert_eq!(limit.as_deref(), Some("limit 90°"));
        let second = second.as_ref().unwrap();
        assert_eq!(
            (
                second.name.as_str(),
                second.value.as_str(),
                second.unit.as_str()
            ),
            ("load", "75", "%")
        );
        assert_eq!(second.severity, Severity::Warn);
        assert_eq!(zones[0].view.severity(), Severity::Warn);
        let used: Vec<&str> = signals_used(&c.pages[0].widgets).collect();
        assert_eq!(used, ["gpu.temp", "gpu.load"]);
        assert_eq!(
            zones[1].view,
            WidgetView::Key {
                icon: Some(icons::PLAY),
                label: None,
                sub: None,
                set_up: false,
            }
        );
    }

    #[test]
    fn readings_sit_on_a_fixed_scale_per_kind() {
        let s = (TEMP_LO, TEMP_HI, false);
        assert_eq!(fraction(s, 30.0), 0.0);
        assert_eq!(fraction(s, 100.0), 1.0);
        assert!((fraction(s, 65.0) - 0.5).abs() < 1e-6);
        let net = scale_for(Unit::BytesPerSecond, None).unwrap();
        assert!(net.2, "rates are logarithmic");
        assert!((fraction(net, 1e6) - 0.5).abs() < 1e-6);
        assert_eq!(scale_for(Unit::None, None), None, "no scale, no bar");
        assert_eq!(
            scale_for(Unit::None, Some([0.0, 5000.0])),
            Some((0.0, 5000.0, false))
        );
    }

    #[test]
    fn rates_stay_short() {
        let r = |n| {
            let (v, u) = format_rate(n);
            format!("{v} {u}")
        };
        assert_eq!(r(0.0), "0 B/s");
        assert_eq!(r(999.0), "999 B/s");
        assert_eq!(r(12_000.0), "12 kB/s");
        assert_eq!(r(1_300_000.0), "1.3 MB/s");
        assert_eq!(r(48_000_000.0), "48 MB/s");
        assert_eq!(r(999_700.0), "1.0 MB/s");
        assert_eq!(r(1_100_000_000.0), "1.1 GB/s");
    }

    #[test]
    fn nothing_lost_and_not_set_up_are_told_apart() {
        let c = Config::parse(
            "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"value\"\nwidth = 320\nlabel = \"CPU\"\n\
             signal = \"cpu.temp\"\n[[page.widget]]\ntype = \"value\"\nwidth = 160\nlabel = \"X\"\n\
             signal = \"\"\n[[page.widget]]\ntype = \"value\"\nwidth = 160\nlabel = \"Weather\"\n\
             signal = \"weather.temp\"\n",
        )
        .unwrap();
        let n = now();
        let mut s = Signals::new();
        let avail = |s: &Signals, weather: bool, mono: f64| {
            let b = Bind {
                weather,
                mono,
                ..ctx(s, &c.settings, &n)
            };
            bind_page(&c.pages[0].widgets, &b)
                .into_iter()
                .map(|z| match z.view {
                    WidgetView::Value { reading, .. } => reading.avail,
                    WidgetView::Weather { avail, .. } => avail,
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            avail(&s, false, 0.0),
            [Avail::NoData, Avail::NotSetUp, Avail::NotSetUp]
        );
        assert_eq!(avail(&s, true, 0.0)[2], Avail::NoData);
        s.set_at("cpu.temp", Value::Number(95.0, Unit::Celsius), 100.0);
        s.set_at("weather.temp", Value::Number(12.0, Unit::Celsius), 100.0);
        s.forget("cpu.temp", 400.0);
        // Lost 600 s before now (16:17:05): at 16:07.
        let got = avail(&s, true, 1000.0);
        assert_eq!(got[0], Avail::Lost("16:07".into()));
        assert_eq!(got[2], Avail::Live);
        assert_eq!(
            judge(&s, "cpu.temp", None, Some(90.0)),
            Severity::Ok,
            "a lost reading raises nothing"
        );
        // Over 45 minutes without a forecast: stale.
        let got = avail(&s, true, 100.0 + WEATHER_STALE + 60.0);
        assert!(matches!(&got[2], Avail::Lost(_)), "{got:?}");
    }

    #[test]
    fn an_unlabelled_reading_is_named_for_its_signal() {
        assert_eq!(short_name("cpu.temp"), "CPU");
        assert_eq!(short_name("gpu.temp"), "GPU");
        assert_eq!(short_name("gpu.load"), "GPU load");
        assert_eq!(short_name("mem.used"), "RAM");
        // One word at every width, also for the bundled layouts' label;
        // a label the owner wrote is never changed.
        assert_eq!(card_name("Memory", "mem.used"), "RAM");
        assert_eq!(card_name("Workstation", "mem.used"), "Workstation");
        assert_eq!(card_name("Memory", "gpu.memory"), "Memory");
        assert_eq!(short_name("nvme.temp"), "NVME");
        assert_eq!(short_name("chipset.temp"), "Chipset");
    }

    #[test]
    fn page_signal_list() {
        let config = Config::default_layout();
        let used: Vec<&str> = signals_used(&config.pages[0].widgets).collect();
        assert!(used.contains(&"weather.code"), "{used:?}");
        assert!(shows_clock(&config.pages[0].widgets));
    }

    #[test]
    fn a_headlines_age_is_said_in_words() {
        assert_eq!(news_age(0.0), "now");
        assert_eq!(news_age(59.9), "now");
        assert_eq!(news_age(60.0), "1 min");
        assert_eq!(news_age(12.0 * 60.0 + 30.0), "12 min");
        assert_eq!(news_age(3599.0), "59 min");
        assert_eq!(news_age(3600.0), "1 h");
        assert_eq!(news_age(23.0 * 3600.0), "23 h");
        assert_eq!(news_age(2.0 * 86_400.0 + 5.0), "2 d");
        assert_eq!(news_age(-5.0), "now", "a clock behind the feed's");
    }

    #[test]
    fn news_is_not_set_up_waiting_live_or_lost() {
        let c = Config::parse(
            "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"news\"\nwidth = 320\n",
        )
        .unwrap();
        let n = now();
        let view = |s: &Signals, news: bool, mono: f64| {
            let b = Bind {
                news,
                mono,
                ..ctx(s, &c.settings, &n)
            };
            bind_page(&c.pages[0].widgets, &b).remove(0).view
        };
        let avail = |v: &WidgetView| match v {
            WidgetView::News { avail, .. } => avail.clone(),
            _ => unreachable!(),
        };
        let mut s = Signals::new();
        assert_eq!(avail(&view(&s, false, 0.0)), Avail::NotSetUp);
        assert_eq!(avail(&view(&s, true, 0.0)), Avail::NoData);
        assert!(!news_live(&s));
        let publish = |s: &mut Signals, title: &str, lost: f64| {
            for (name, v) in [
                ("news.title", Value::Text(title.into())),
                ("news.source", Value::Text("Gazette".into())),
                ("news.link", Value::Text("https://news.example/1".into())),
                ("news.age", Value::Number(90.0, Unit::None)),
                ("news.lost", Value::Number(lost, Unit::None)),
            ] {
                s.set_at(name, v, 100.0);
            }
        };
        publish(&mut s, "Ferry back", 0.0);
        assert_eq!(
            view(&s, true, 100.0),
            WidgetView::News {
                icon: icons::NEWSPAPER,
                headline: "Ferry back".into(),
                source: "Gazette".into(),
                age: "1 min".into(),
                avail: Avail::Live,
            }
        );
        assert!(news_live(&s));
        // Not published again for a while: it keeps getting older.
        let WidgetView::News { age, .. } = view(&s, true, 100.0 + 3600.0) else {
            unreachable!()
        };
        assert_eq!(age, "1 h");
        // Blanked: the headlines went, and the feeds work.
        publish(&mut s, "", 0.0);
        assert_eq!(avail(&view(&s, true, 100.0)), Avail::NoData);
        assert!(!news_live(&s));
        publish(&mut s, "Ferry back", 1.0);
        assert!(matches!(avail(&view(&s, true, 100.0)), Avail::Lost(_)));
        assert!(!news_live(&s), "a lost headline is not opened");
        let used: Vec<&str> = signals_used(&c.pages[0].widgets).collect();
        assert_eq!(used, NEWS_SIGNALS);
    }
}
