//! The inspector: the selected widget as a list of fields, and back.
//!
//! A widget is flattened into named values (`label`, `signal`, `tap`,
//! `tap.page`, …) in the words the window shows. The window draws whatever
//! fields `fields` lists, so a new widget type or setting is added here
//! and nowhere else. A change sets one value and rebuilds the widget with
//! `build`. When the widget cannot be built yet (a tap set to "Run a
//! command" with no command), the values that differ are kept as a draft
//! and nothing is sent: the strip never runs a half-written action.

use std::collections::{BTreeMap, HashMap};

use nexus_core::config::{
    Action, Config, ForecastShow, GraphStyle, MIN_WIDGET_WIDTH, MediaCommand, NewsCommand,
    SLIDER_VALUE, SliderControl, Widget,
};
use nexus_core::layout::{Bind, bind_zone};
use nexus_core::signal::Signals;
use nexus_core::widget::Avail;
use nexus_core::{tr, tr_noop, trc};

/// A widget's values by key, in the window's words.
pub type Values = BTreeMap<String, String>;

/// The latest value of a signal, as the daemon reported it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub text: String,
    pub number: Option<f64>,
    pub unit: Option<String>,
    /// Seconds since it came, when the daemon says.
    pub age: Option<f64>,
    /// Seconds since its source went away, while it is away: `text` is
    /// the last value it gave.
    pub lost: Option<f64>,
}

/// What fields and values depend on besides the widget.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// The layout's page names, for "Show a page".
    pub pages: Vec<String>,
    /// Temperatures shown and typed in °F.
    pub fahrenheit: bool,
    pub signals: HashMap<String, Reading>,
    /// The news feeds, for a news widget's "Feeds" line.
    pub feeds: Vec<String>,
    /// Settings has a town for the weather.
    pub town: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text,
    Number,
    Choice(Vec<String>),
    /// Several lines of free text.
    Note,
    /// A signal's name, chosen from the picker.
    Signal,
    /// A few short options side by side.
    Segmented(Vec<String>),
    /// The signals that set off a takeover, as chips.
    Triggers,
    /// An icon's name, chosen from the picker of the strip's icons.
    Icon,
    /// A whole number between two bounds, stepped by the arrow keys.
    Stepper {
        min: u32,
        max: u32,
    },
    /// The news feeds: how many, and a way to Settings, where they are
    /// edited (they are shared by every news widget).
    Feeds,
    /// A heading that opens and closes the fields after it ("Limits and
    /// scale"): its value is "open" or "closed", its help what is set.
    Disclosure,
    /// No town for the weather yet: what that means, and the way to the
    /// town in Settings. Shown first, on a weather widget.
    Town,
    /// The widget's card has nothing to show: its source lost, or no
    /// reading yet (`source_state`). Its value is what the strip says
    /// ("Lost 10:41"), with a way to the log, which says why. Shown first.
    Source,
}

impl Kind {
    /// The option at a position in a list or a segmented row: what the
    /// window sends back when one is chosen.
    pub fn option(&self, index: i32) -> Option<&str> {
        match self {
            Kind::Choice(options) | Kind::Segmented(options) => options
                .get(usize::try_from(index).ok()?)
                .map(String::as_str),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub kind: Kind,
    pub value: String,
    /// Under the field: what it does, or what it currently reads.
    pub help: String,
}

/// Why `build` could not make a widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Missing {
    /// Something still has to be filled in; keep it as a draft.
    Incomplete(String),
    /// A value that can never work, such as letters in a number.
    Invalid(String),
}

/// What a change to one field comes to.
#[derive(Clone, Debug, PartialEq)]
// One per edit, short-lived: not worth boxing the widget.
#[allow(clippy::large_enum_variant)]
pub enum Outcome {
    /// Send this widget.
    Send(Widget),
    /// Keep these values as a draft; the text says what is missing.
    Draft(Values, String),
    Invalid(String),
    /// The widget would come out the same.
    Unchanged,
}

const CLOCK: &str = "Clock";
const READING: &str = "Reading";
const RATE: &str = "Network rate";
const SLIDER: &str = "Slider";
const MEDIA: &str = "Now playing";
const KEY: &str = "Key";
const NEWS: &str = "News";
/// Its name in the window. The strip asks for a town on it as "Weather",
/// so the window says both words.
const FORECAST: &str = "Weather forecast";

/// What a forecast shows, as the form says it, in `ForecastShow`'s order
/// of use: the default first.
const FORECAST_SHOWS: [(&str, ForecastShow); 4] = [
    (tr_noop!("Next change + day"), ForecastShow::NextParts),
    (tr_noop!("Next change"), ForecastShow::Next),
    // The modes, not counts: as many hours or days show as the width
    // holds, so a count would promise what a narrow one cannot show.
    (tr_noop!("Hours"), ForecastShow::Hours),
    (tr_noop!("Days"), ForecastShow::Days),
];

fn forecast_word(show: ForecastShow) -> &'static str {
    FORECAST_SHOWS
        .iter()
        .find(|(_, s)| *s == show)
        .map_or(FORECAST_SHOWS[0].0, |(w, _)| *w)
}

const NO_GRAPH: &str = tr_noop!("None");
const AREA: &str = tr_noop!("Area");
const LINE: &str = tr_noop!("Line");

const VOLUME: &str = tr_noop!("Volume");
const SEEK: &str = tr_noop!("Track position");
const COMMAND: &str = tr_noop!("A command");

const NOTHING: &str = tr_noop!("Nothing");
const SHOW_PAGE: &str = tr_noop!("Show a page");
const NEXT_PAGE: &str = tr_noop!("Next page");
const PREV_PAGE: &str = tr_noop!("Previous page");
const RUN: &str = tr_noop!("Run a command");
const OPEN: &str = tr_noop!("Open a file or URL");
const PLAY_PAUSE: &str = tr_noop!("Play or pause");
const NEXT_TRACK: &str = tr_noop!("Next track");
const PREV_TRACK: &str = tr_noop!("Previous track");
const STOP: &str = tr_noop!("Stop playback");
const OPEN_PLAYER: &str = tr_noop!("Open the music player");
const PUBLISH: &str = tr_noop!("Set a reading");
const OPEN_STORY: &str = tr_noop!("Open the story");
const NEXT_HEADLINE: &str = tr_noop!("Next headline");
/// What a news widget's tap and long press can do besides the others.
const NEWS_ACTIONS: [&str; 2] = [OPEN_STORY, NEXT_HEADLINE];
/// Grouped by what they act on: music, pages, the computer.
const ACTIONS: [&str; 12] = [
    NOTHING,
    PLAY_PAUSE,
    NEXT_TRACK,
    PREV_TRACK,
    STOP,
    OPEN_PLAYER,
    SHOW_PAGE,
    NEXT_PAGE,
    PREV_PAGE,
    OPEN,
    RUN,
    PUBLISH,
];

/// The widget as values.
pub fn flatten(widget: &Widget, ctx: &Context) -> Values {
    let mut v = Values::new();
    let mut put = |k: &str, s: &str| {
        v.insert(k.to_string(), s.to_string());
    };
    put("width", &widget.width().to_string());
    // Any widget may name its icon. Not every type has a field for it yet;
    // the value is carried so that saving the form keeps it.
    put("icon", widget.icon().unwrap_or_default());
    match widget {
        Widget::Clock { .. } => put("type", CLOCK),
        Widget::Media { .. } => put("type", MEDIA),
        Widget::News { .. } => put("type", NEWS),
        Widget::Forecast { show, .. } => {
            put("type", FORECAST);
            put("show", forecast_word(*show));
        }
        Widget::Key { label, sub, .. } => {
            put("type", KEY);
            put("label", label.as_deref().unwrap_or_default());
            put("sub", sub.as_deref().unwrap_or_default());
        }
        Widget::Value {
            label,
            signal,
            graph,
            scale,
            second_label,
            warn,
            crit,
            second,
            second_warn,
            second_crit,
            ..
        } => {
            put("type", READING);
            // The bar's ends, or empty; in the shown unit, like the
            // thresholds.
            let end = |i: usize| {
                scale.map_or(String::new(), |s| number(threshold_out(s[i], signal, ctx)))
            };
            put("scale_from", &end(0));
            put("scale_to", &end(1));
            put("second_label", second_label.as_deref().unwrap_or_default());
            put("label", label);
            put("signal", signal);
            put(
                "graph",
                match graph {
                    None => NO_GRAPH,
                    Some(GraphStyle::Area) => AREA,
                    Some(GraphStyle::Line) => LINE,
                },
            );
            let shown = |t: &Option<f64>| {
                t.map(|c| number(threshold_out(c, signal, ctx)))
                    .unwrap_or_default()
            };
            put("warn", &shown(warn));
            put("crit", &shown(crit));
            let second = second.as_deref().unwrap_or_default();
            let shown = |t: &Option<f64>| {
                t.map(|c| number(threshold_out(c, second, ctx)))
                    .unwrap_or_default()
            };
            put("second", second);
            put("second_warn", &shown(second_warn));
            put("second_crit", &shown(second_crit));
        }
        Widget::Rate {
            label, down, up, ..
        } => {
            put("type", RATE);
            put("label", label);
            put("down", down);
            put("up", up);
        }
        Widget::Slider {
            label,
            controls,
            signal,
            ..
        } => {
            put("type", SLIDER);
            put("label", label);
            match controls {
                SliderControl::Volume => put("controls", VOLUME),
                SliderControl::Seek => put("controls", SEEK),
                SliderControl::Run(argv) => {
                    put("controls", COMMAND);
                    put("command", &join(argv));
                }
            }
            put("signal", signal.as_deref().unwrap_or_default());
        }
    }
    flatten_action(&mut v, "tap", widget.tap());
    flatten_action(&mut v, "hold", widget.hold());
    v
}

fn flatten_action(v: &mut Values, prefix: &str, action: Option<&Action>) {
    let mut put = |k: &str, s: &str| {
        let key = if k.is_empty() {
            prefix.to_string()
        } else {
            format!("{prefix}.{k}")
        };
        v.insert(key, s.to_string());
    };
    match action {
        None => put("", NOTHING),
        Some(Action::News(NewsCommand::Open)) => put("", OPEN_STORY),
        Some(Action::News(NewsCommand::Next)) => put("", NEXT_HEADLINE),
        Some(Action::Page(p)) if p == "next" => put("", NEXT_PAGE),
        Some(Action::Page(p)) if p == "prev" => put("", PREV_PAGE),
        Some(Action::Page(p)) => {
            put("", SHOW_PAGE);
            put("page", p);
        }
        Some(Action::Run(argv)) => {
            put("", RUN);
            put("run", &join(argv));
        }
        Some(Action::Open(target)) => {
            put("", OPEN);
            put("open", target);
        }
        Some(Action::Media(m)) => put(
            "",
            match m {
                MediaCommand::PlayPause => PLAY_PAUSE,
                MediaCommand::Next => NEXT_TRACK,
                MediaCommand::Previous => PREV_TRACK,
                MediaCommand::Stop => STOP,
            },
        ),
        Some(Action::Publish { signal, value }) => {
            put("", PUBLISH);
            put("signal", signal);
            put("value", value);
        }
        Some(Action::Player { fallback }) => {
            put("", OPEN_PLAYER);
            put("page", fallback.as_deref().unwrap_or_default());
        }
    }
}

/// The widget the values describe. A value a type needs but the values
/// lack (after a change of type) takes a working default.
pub fn build(v: &Values, ctx: &Context) -> Result<Widget, Missing> {
    let get = |k: &str| v.get(k).map_or("", String::as_str).trim();
    let or = |k: &str, default: &str| {
        let s = get(k);
        if s.is_empty() {
            default.to_string()
        } else {
            s.to_string()
        }
    };
    let width: u32 = get("width")
        .parse()
        .map_err(|_| Missing::Invalid(tr!("The width must be a whole number of pixels.").into()))?;
    let tap = build_action(v, "tap", ctx)?;
    let hold = build_action(v, "hold", ctx)?;
    let text = |k: &str| Some(get(k).to_string()).filter(|s| !s.is_empty());
    let icon = text("icon");
    Ok(match get("type") {
        CLOCK => Widget::Clock {
            width,
            icon,
            tap,
            hold,
        },
        MEDIA => Widget::Media {
            width,
            icon,
            tap,
            hold,
        },
        NEWS => Widget::News {
            width,
            icon,
            tap,
            hold,
        },
        FORECAST => Widget::Forecast {
            width,
            show: FORECAST_SHOWS
                .iter()
                .find(|(w, _)| *w == get("show"))
                .map_or_else(ForecastShow::default, |(_, s)| *s),
            icon,
            tap,
            hold,
        },
        KEY => Widget::Key {
            width,
            icon,
            label: text("label"),
            sub: text("sub"),
            tap,
            hold,
        },
        READING => {
            let signal = or("signal", "cpu.temp");
            let second = Some(get("second").to_string()).filter(|s| !s.is_empty());
            let threshold = |k: &str, of: &str, name: &str| -> Result<Option<f64>, Missing> {
                match get(k) {
                    "" => Ok(None),
                    s => s
                        .parse::<f64>()
                        .map(|n| Some(threshold_in(n, of, ctx)))
                        .map_err(|_| {
                            Missing::Invalid(tr!("{name} must be a number.", name = name))
                        }),
                }
            };
            let of = second.as_deref().unwrap_or_default();
            let (second_warn, second_crit) = (
                threshold("second_warn", of, tr!("Second warn at"))?,
                threshold("second_crit", of, tr!("Second critical at"))?,
            );
            if second.is_none() && (second_warn.is_some() || second_crit.is_some()) {
                return Err(Missing::Incomplete(
                    tr!("Choose the second reading its thresholds are for.").into(),
                ));
            }
            let scale = match (get("scale_from"), get("scale_to")) {
                ("", "") => None,
                (from, to) => match (from.parse::<f64>(), to.parse::<f64>()) {
                    (Ok(lo), Ok(hi)) if lo < hi => Some([
                        threshold_in(lo, &signal, ctx),
                        threshold_in(hi, &signal, ctx),
                    ]),
                    (Ok(_), Ok(_)) => {
                        return Err(Missing::Invalid(
                            tr!("The bar's end must be above its start.").into(),
                        ));
                    }
                    _ => {
                        return Err(Missing::Incomplete(
                            tr!("Give the bar both ends, or leave both empty.").into(),
                        ));
                    }
                },
            };
            Widget::Value {
                second,
                second_warn,
                second_crit,
                second_label: text("second_label"),
                scale,
                icon,
                width,
                label: or("label", "CPU"),
                graph: match get("graph") {
                    AREA => Some(GraphStyle::Area),
                    LINE => Some(GraphStyle::Line),
                    _ => None,
                },
                warn: threshold("warn", &signal, tr!("Warn at"))?,
                crit: threshold("crit", &signal, tr!("Critical at"))?,
                signal,
                tap,
                hold,
            }
        }
        RATE => Widget::Rate {
            width,
            icon,
            label: or("label", "Net"),
            down: or("down", "net.down"),
            up: or("up", "net.up"),
            tap,
            hold,
        },
        SLIDER => {
            let controls = match get("controls") {
                SEEK => SliderControl::Seek,
                COMMAND => {
                    let argv = split(get("command"))?;
                    if argv.is_empty() {
                        return Err(Missing::Incomplete(tr!(
                            "Write the command the slider runs, with {value} where its 0–100 goes.",
                            value = SLIDER_VALUE
                        )));
                    }
                    if !argv.iter().any(|a| a.contains(SLIDER_VALUE)) {
                        return Err(Missing::Incomplete(tr!(
                            "Put {value} in the command where the slider's 0–100 goes.",
                            value = SLIDER_VALUE
                        )));
                    }
                    SliderControl::Run(argv)
                }
                _ => SliderControl::Volume,
            };
            let signal = matches!(controls, SliderControl::Run(_))
                .then(|| get("signal").to_string())
                .filter(|s| !s.is_empty());
            Widget::Slider {
                width,
                label: or("label", "Volume"),
                controls,
                signal,
                icon,
                tap,
                hold,
            }
        }
        other => {
            return Err(Missing::Invalid(tr!(
                "No widget type \"{kind}\".",
                kind = other
            )));
        }
    })
}

fn build_action(v: &Values, prefix: &str, ctx: &Context) -> Result<Option<Action>, Missing> {
    let get = |k: &str| {
        v.get(&format!("{prefix}.{k}"))
            .map_or("", String::as_str)
            .trim()
            .to_string()
    };
    // One whole sentence for each gesture, never its name put into one.
    let said = |tap: &str, hold: &str| {
        if prefix == "tap" {
            tap.to_string()
        } else {
            hold.to_string()
        }
    };
    Ok(Some(match v.get(prefix).map_or(NOTHING, String::as_str) {
        NEXT_PAGE => Action::Page("next".into()),
        PREV_PAGE => Action::Page("prev".into()),
        SHOW_PAGE => {
            let page = get("page");
            if !ctx.pages.contains(&page) {
                return Err(Missing::Incomplete(said(
                    tr!("Pick the page a tap shows."),
                    tr!("Pick the page a long press shows."),
                )));
            }
            Action::Page(page)
        }
        RUN => {
            let argv = split(&get("run"))?;
            if argv.is_empty() {
                return Err(Missing::Incomplete(said(
                    tr!("Write the command a tap runs."),
                    tr!("Write the command a long press runs."),
                )));
            }
            Action::Run(argv)
        }
        OPEN => {
            let target = get("open");
            if target.is_empty() {
                return Err(Missing::Incomplete(said(
                    tr!("Write the file or URL a tap opens."),
                    tr!("Write the file or URL a long press opens."),
                )));
            }
            Action::Open(target)
        }
        PLAY_PAUSE => Action::Media(MediaCommand::PlayPause),
        NEXT_TRACK => Action::Media(MediaCommand::Next),
        PREV_TRACK => Action::Media(MediaCommand::Previous),
        STOP => Action::Media(MediaCommand::Stop),
        // A page no longer there is no fallback, never an error: the
        // player is what the gesture is for.
        OPEN_PLAYER => {
            let page = get("page");
            Action::Player {
                fallback: ctx.pages.contains(&page).then_some(page),
            }
        }
        OPEN_STORY => Action::News(NewsCommand::Open),
        NEXT_HEADLINE => Action::News(NewsCommand::Next),
        PUBLISH => {
            let signal = get("signal");
            if signal.is_empty() {
                return Err(Missing::Incomplete(said(
                    tr!("Name the reading a tap sets."),
                    tr!("Name the reading a long press sets."),
                )));
            }
            Action::Publish {
                signal,
                value: get("value"),
            }
        }
        _ => return Ok(None),
    }))
}

/// The fields to show for these values.
pub fn fields(v: &Values, ctx: &Context) -> Vec<Field> {
    let get = |k: &str| v.get(k).cloned().unwrap_or_default();
    let mut out = Vec::new();
    let mut add = |key: &str, label: &str, kind: Kind, help: String| {
        out.push(Field {
            key: key.into(),
            label: label.into(),
            kind,
            value: get(key),
            help,
        });
    };
    let choice = |options: &[&str]| Kind::Choice(options.iter().map(|s| s.to_string()).collect());

    let segmented =
        |options: &[&str]| Kind::Segmented(options.iter().map(|s| s.to_string()).collect());
    // What a widget is comes from the gallery it was added from; to have
    // another kind, add that one. So there is no type field here.
    let ty = get("type");
    add(
        "width",
        tr!("Width"),
        Kind::Number,
        tr!(
            "{min} to 640 strip pixels. Dragging the grip on the strip does the same, and the widget on its right gives or takes the difference.",
            min = MIN_WIDGET_WIDTH
        ),
    );
    match ty.as_str() {
        READING => {
            add("label", tr!("Label"), Kind::Text, String::new());
            add(
                "signal",
                tr!("Reading"),
                Kind::Signal,
                reading_help(&get("signal"), ctx),
            );
            // Each help line whole, with its unit or without, never the unit
            // put into it.
            let unit = threshold_unit(&get("signal"), ctx);
            add(
                "scale_from",
                tr!("Bar starts at"),
                Kind::Number,
                with_unit(
                    unit,
                    |u| {
                        tr!(
                            "The empty bar's value, in {unit}. Both empty: the usual scale.",
                            unit = u
                        )
                    },
                    tr!("The empty bar's value. Both empty: the usual scale."),
                ),
            );
            add(
                "scale_to",
                tr!("Bar ends at"),
                Kind::Number,
                with_unit(
                    unit,
                    |u| tr!("The full bar's value, in {unit}.", unit = u),
                    tr!("The full bar's value."),
                ),
            );
            add(
                "warn",
                tr!("Warn at"),
                Kind::Number,
                with_unit(
                    unit,
                    |u| tr!("Amber from this value, in {unit}. Empty: never.", unit = u),
                    tr!("Amber from this value. Empty: never."),
                ),
            );
            add(
                "crit",
                tr!("Critical at"),
                Kind::Number,
                with_unit(
                    unit,
                    |u| tr!("Red from this value, in {unit}. Empty: never.", unit = u),
                    tr!("Red from this value. Empty: never."),
                ),
            );
            add(
                "second",
                tr!("Second reading"),
                Kind::Signal,
                if get("second").trim().is_empty() {
                    tr!("Optional: a second reading shown beside the first.").into()
                } else {
                    reading_help(&get("second"), ctx)
                },
            );
            if !get("second").trim().is_empty() {
                let unit = threshold_unit(&get("second"), ctx);
                let help = || {
                    with_unit(
                        unit,
                        |u| tr!("For the second reading, in {unit}. Empty: never.", unit = u),
                        tr!("For the second reading. Empty: never."),
                    )
                };
                add("second_warn", tr!("Second warn at"), Kind::Number, help());
                add(
                    "second_crit",
                    tr!("Second critical at"),
                    Kind::Number,
                    help(),
                );
                add(
                    "second_label",
                    tr!("Second label"),
                    Kind::Text,
                    tr!("Its name where it is named, as in the alarm: \"load\" makes \"CPU load\". Empty: the reading's last word.").into(),
                );
            }
        }
        KEY => {
            add(
                "icon",
                tr!("Icon"),
                Kind::Icon,
                tr!("Drawn on the key. Its name is how a layout file writes it.").into(),
            );
            add("label", tr!("Label"), Kind::Text, String::new());
            add(
                "sub",
                tr!("Second line"),
                Kind::Text,
                tr!("Under the label, on a key 300 px or wider.").into(),
            );
        }
        RATE => {
            add("label", tr!("Label"), Kind::Text, String::new());
            add(
                "down",
                tr!("Download reading"),
                Kind::Signal,
                reading_help(&get("down"), ctx),
            );
            add(
                "up",
                tr!("Upload reading"),
                Kind::Signal,
                reading_help(&get("up"), ctx),
            );
        }
        FORECAST => add(
            "show",
            tr!("Show"),
            segmented(&FORECAST_SHOWS.map(|(w, _)| w)),
            match get("show").as_str() {
                "Hours" => tr!(
                    "Every {step} hours, as many as fit: wider, it shows more, up to {most}.",
                    step = nexus_core::forecast::HOUR_STEP,
                    most = nexus_core::forecast::HOUR_SLOTS
                ),
                "Days" => tr!(
                    "The days ahead, as many as fit: wider, it shows more, up to {most}.",
                    most = nexus_core::forecast::DAY_SLOTS
                ),
                "Next change" => tr!("The next change in the weather, and when it comes.").into(),
                _ => tr!(
                    "The next change in the weather, and the {parts} parts of the day ahead \
                     (morning, evening, tomorrow) from {width} px wide; narrower, the change alone.",
                    parts = nexus_core::forecast::PART_SLOTS,
                    width = nexus_core::forecast::PARTS_LEAST_WIDTH
                ),
            },
        ),
        SLIDER => {
            add("label", tr!("Label"), Kind::Text, String::new());
            add(
                "controls",
                tr!("Sets"),
                segmented(&[VOLUME, SEEK, COMMAND]),
                String::new(),
            );
            if get("controls") == COMMAND {
                add(
                    "command",
                    tr!("Command"),
                    Kind::Text,
                    tr!(
                        "Run as the finger moves, with {value} as 0–100, as in: brightnessctl set {value}%. No shell: write sh -c '…' for one.",
                        value = SLIDER_VALUE
                    ),
                );
                add(
                    "signal",
                    tr!("Shows reading"),
                    Kind::Signal,
                    tr!("Optional: a 0–100 reading for the bar to follow.").into(),
                );
            }
        }
        _ => {}
    }
    if ty == NEWS {
        // Its value is Settings' feeds, not the widget's: set below.
        add(
            "feeds",
            tr!("Feeds"),
            Kind::Feeds,
            tr!("Every news widget shows headlines from the same feeds, one at a time.").into(),
        );
    }
    // Any widget may draw another icon than its own; a key's is above.
    if ty != KEY {
        add(
            "icon",
            tr!("Icon"),
            Kind::Icon,
            tr!("Optional: another icon than the widget's own.").into(),
        );
    }
    for (prefix, label) in [("tap", tr!("Tap")), ("hold", tr!("Long press"))] {
        let action = get(prefix);
        // The headline's own actions on a news widget, after Nothing; and
        // on any other widget that already has one, so it shows as set.
        let options: Vec<&str> = if ty == NEWS || NEWS_ACTIONS.contains(&action.as_str()) {
            let mut o = vec![NOTHING];
            o.extend(NEWS_ACTIONS);
            o.extend(&ACTIONS[1..]);
            o
        } else {
            ACTIONS.to_vec()
        };
        add(prefix, label, choice(&options), String::new());
        let key = |k: &str| format!("{prefix}.{k}");
        match action.as_str() {
            SHOW_PAGE => {
                let pages: Vec<&str> = ctx.pages.iter().map(String::as_str).collect();
                add(&key("page"), tr!("Page"), choice(&pages), String::new());
            }
            OPEN_PLAYER => {
                let pages: Vec<&str> = ctx.pages.iter().map(String::as_str).collect();
                add(
                    &key("page"),
                    tr!("Without a player"),
                    choice(&pages),
                    tr!("The page shown when no default music player is set.").into(),
                );
            }
            RUN => add(
                &key("run"),
                tr!("Command"),
                Kind::Text,
                tr!("For example: notify-send hello. No shell: write sh -c '…' for one.").into(),
            ),
            OPEN => add(
                &key("open"),
                tr!("File or URL"),
                Kind::Text,
                tr!(
                    "Opened in its usual app, as in: {example}",
                    example = "https://example.com"
                ),
            ),
            PUBLISH => {
                add(
                    &key("signal"),
                    tr!("Reading"),
                    Kind::Signal,
                    tr!("Any name, as in: mode. Widgets reading it change at once.").into(),
                );
                add(&key("value"), tr!("Value"), Kind::Text, String::new());
            }
            _ => {}
        }
    }
    if let Some(f) = out.iter_mut().find(|f| f.kind == Kind::Feeds) {
        f.value = crate::news::count(&ctx.feeds);
    }
    // The weather needs a town first: said at the top, with the way there.
    let weather = ty == FORECAST || (ty == READING && is_weather(&get("signal")));
    if weather && !ctx.town {
        out.insert(
            0,
            Field {
                key: "town".into(),
                label: tr!("Town").into(),
                kind: Kind::Town,
                value: String::new(),
                help: tr!("Every weather widget shows the weather for one town, set in Settings.")
                    .into(),
            },
        );
    }
    out
}

/// A reading of the weather, which comes from the town in Settings.
fn is_weather(signal: &str) -> bool {
    signal.trim().starts_with("weather.")
}

/// The key of the "Limits and scale" heading.
pub const LIMITS: &str = "limits";
/// What "Limits and scale" holds: what most people never change.
const LIMIT_KEYS: [&str; 5] = ["scale_from", "scale_to", "warn", "crit", "note"];

/// A reading's fields with its bar scale, warning limits and note folded
/// under one "Limits and scale" heading, after the signal. `open` is the
/// person's choice; by default it is open only when one of them is set.
/// Fields of other widgets are returned as they are.
pub fn group_limits(fields: Vec<Field>, open: Option<bool>) -> Vec<Field> {
    if !fields.iter().any(|f| f.key == "scale_from") {
        return fields;
    }
    let (limits, mut rest): (Vec<Field>, Vec<Field>) = fields
        .into_iter()
        .partition(|f| LIMIT_KEYS.contains(&f.key.as_str()));
    let set = |k: &str| {
        limits
            .iter()
            .find(|f| f.key == k)
            .map(|f| f.value.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let mut said = Vec::new();
    if let Some(w) = set("warn") {
        said.push(tr!("amber from {value}", value = w));
    }
    if let Some(c) = set("crit") {
        said.push(tr!("red from {value}", value = c));
    }
    match (set("scale_from"), set("scale_to")) {
        (None, None) => {}
        (from, to) => said.push(tr!(
            "bar {from} to {to}",
            from = from.as_deref().unwrap_or(trc!("a bar's end", "usual")),
            to = to.as_deref().unwrap_or(trc!("a bar's end", "usual"))
        )),
    }
    if set("note").is_some() {
        said.push(tr!("a note").into());
    }
    let open = open.unwrap_or(!said.is_empty());
    let mut summary = said.join(", ");
    if let Some(first) = summary.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let header = Field {
        key: LIMITS.into(),
        label: tr!("Limits and scale").into(),
        kind: Kind::Disclosure,
        value: if open { "open" } else { "closed" }.into(),
        help: if summary.is_empty() {
            tr!("None set: the usual scale, and no warning").into()
        } else {
            summary
        },
    };
    let at = rest
        .iter()
        .position(|f| f.key == "signal")
        .map_or(rest.len(), |i| i + 1);
    let mut folded = vec![header];
    if open {
        folded.extend(limits);
    }
    rest.splice(at..at, folded);
    rest
}

/// One field changed: what to do about it. `drafts` are values not yet
/// sent, laid over the widget's own.
pub fn apply(widget: &Widget, drafts: &Values, key: &str, value: &str, ctx: &Context) -> Outcome {
    let saved = flatten(widget, ctx);
    let mut v = saved.clone();
    v.extend(drafts.clone());
    // Thresholds are shown in the signal's unit (°F for a temperature
    // here). A new signal re-shows them in its own unit, so the stored
    // values carry over rather than the numbers on screen.
    let thresholds = match key {
        "signal" => Some(["warn", "crit"]),
        "second" => Some(["second_warn", "second_crit"]),
        _ => None,
    };
    if let Some(thresholds) = thresholds {
        let old = v.get(key).cloned().unwrap_or_default();
        for k in thresholds {
            if let Some(n) = v.get(k).and_then(|t| t.trim().parse::<f64>().ok()) {
                let stored = threshold_in(n, &old, ctx);
                v.insert(k.into(), number(threshold_out(stored, value, ctx)));
            }
        }
    }
    v.insert(key.into(), value.into());
    match build(&v, ctx) {
        Ok(w) if &w == widget => Outcome::Unchanged,
        Ok(w) => Outcome::Send(w),
        Err(Missing::Incomplete(why)) => {
            let draft = v
                .into_iter()
                .filter(|(k, val)| saved.get(k) != Some(val))
                .collect();
            Outcome::Draft(draft, why)
        }
        Err(Missing::Invalid(why)) => Outcome::Invalid(why),
    }
}

/// "Now 52 °C", or that nothing has published it.
fn reading_help(signal: &str, ctx: &Context) -> String {
    if signal.trim().is_empty() {
        return String::new();
    }
    match ctx.signals.get(signal.trim()) {
        // The form's Town row says there is none, once.
        None if is_weather(signal) && !ctx.town => String::new(),
        None if is_weather(signal) => {
            tr!("The weather has not come in yet: it is looked up every 15 minutes.").into()
        }
        None => tr!("Nothing has sent this reading yet.").into(),
        Some(r) if r.lost.is_some() => tr!(
            // Translators: under a reading whose source stopped sending;
            // the strip keeps this value, in grey.
            "Last {reading}, before its source stopped",
            reading = show_reading(r, ctx)
        ),
        Some(r) => tr!("Now {reading}", reading = show_reading(r, ctx)),
    }
}

/// Monotonic seconds the window's own `Signals` are timed on: any moment
/// will do, as long as a reading's age reaches back from it.
const SOURCE_CLOCK: f64 = 1.0e9;

/// Why the card of `widget` has nothing to show, as the strip binds it
/// (`nexus_core::layout::bind_zone`, with the daemon's readings and how
/// long ago each came or went): its source lost ("Lost 10:41"), or no
/// reading yet. `None` when the card shows what it should, and when it is
/// not set up, which its fields already say.
pub fn source_state(widget: &Widget, config: &Config, ctx: &Context) -> Option<Avail> {
    let mut signals = Signals::new();
    for (name, r) in &ctx.signals {
        let value = crate::thumbs::value(&r.text, r.number, r.unit.as_deref());
        signals.set_at(name, value, SOURCE_CLOCK - r.age.unwrap_or(0.0));
        if let Some(lost) = r.lost {
            signals.forget(name, SOURCE_CLOCK - lost);
        }
    }
    let now = jiff::Zoned::now();
    let bind = Bind {
        signals: &signals,
        settings: &config.settings,
        weather: config.weather.is_some(),
        news: config.news.as_ref().is_some_and(|n| n.has_feeds()),
        now: &now,
        mono: SOURCE_CLOCK,
        marquee: None,
        music: config.music_action(),
        art: &[],
    };
    bind_zone(widget, &bind)
        .view
        .unavailable()
        .filter(|a| **a != Avail::NotSetUp)
        .cloned()
}

/// Puts the Source row (`source_field`) first. With no reading yet, the
/// reading's own line under it said the same ("Nothing has sent this
/// reading yet"), so the Source row says it, once; a lost reading's line
/// stays, since it gives the value the strip keeps.
pub fn put_source_first(fields: &mut Vec<Field>, state: &Avail) {
    if *state == Avail::NoData
        && let Some(reading) = fields.iter_mut().find(|f| f.key == "signal")
    {
        reading.help.clear();
    }
    fields.insert(0, source_field(state));
}

/// The first row of a widget whose card has nothing to show: what the
/// strip says, the same words, and what that means. The row's button
/// opens the log, which says why the source stopped or never started.
pub fn source_field(state: &Avail) -> Field {
    let (value, help) = match state {
        Avail::Lost(time) if time.trim().is_empty() => (
            tr!("Lost").to_string(),
            tr!("Nothing has come from its source for a while. The strip keeps the last value, in grey, until it is back; the log says why it stopped.").to_string(),
        ),
        Avail::Lost(time) => (
            tr!("Lost {time}", time = time.trim()),
            tr!("Nothing has come from its source since then. The strip keeps the last value, in grey, until it is back; the log says why it stopped.").to_string(),
        ),
        _ => (
            tr!("No reading yet").to_string(),
            tr!("Its source has sent nothing since nexusd started. If it could not start, the log says why.").to_string(),
        ),
    };
    Field {
        key: "source".into(),
        // Translators: the row that says what a widget's source is doing.
        label: tr!("Source").into(),
        kind: Kind::Source,
        value,
        help,
    }
}

/// A reading in the units the strip shows it in.
pub fn show_reading(r: &Reading, ctx: &Context) -> String {
    let Some(n) = r.number else {
        return tr!("“{text}”", text = r.text);
    };
    match r.unit.as_deref() {
        Some("celsius") if ctx.fahrenheit => tr!("{n} °F", n = number(n * 9.0 / 5.0 + 32.0)),
        Some("celsius") => tr!("{n} °C", n = number(n)),
        Some("percent") => tr!("{n}%", n = number(n)),
        Some("bytes-per-second") => rate(n),
        _ => number(n),
    }
}

fn rate(bytes: f64) -> String {
    let units = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut n = bytes;
    let mut i = 0;
    while n >= 1000.0 && i + 1 < units.len() {
        n /= 1000.0;
        i += 1;
    }
    format!("{} {}", number(n), units[i])
}

fn is_temperature(signal: &str, ctx: &Context) -> bool {
    ctx.signals
        .get(signal.trim())
        .is_some_and(|r| r.unit.as_deref() == Some("celsius"))
}

/// The unit a threshold is typed in, when it has one: "°F", "°C".
fn threshold_unit(signal: &str, ctx: &Context) -> Option<&'static str> {
    match (is_temperature(signal, ctx), ctx.fahrenheit) {
        (true, true) => Some("°F"),
        (true, false) => Some("°C"),
        _ => None,
    }
}

/// A help line that names the unit its value is typed in, when there is
/// one: `named` with the unit, else `plain`.
fn with_unit(unit: Option<&str>, named: impl FnOnce(&str) -> String, plain: &str) -> String {
    unit.map_or_else(|| plain.to_string(), named)
}

/// A stored threshold (°C for temperatures) as shown.
fn threshold_out(stored: f64, signal: &str, ctx: &Context) -> f64 {
    if ctx.fahrenheit && is_temperature(signal, ctx) {
        stored * 9.0 / 5.0 + 32.0
    } else {
        stored
    }
}

/// A typed threshold as stored, rounded to a tenth of a degree so 80 °F
/// does not come back as 79.99999.
fn threshold_in(typed: f64, signal: &str, ctx: &Context) -> f64 {
    if ctx.fahrenheit && is_temperature(signal, ctx) {
        ((typed - 32.0) * 5.0 / 9.0 * 10.0).round() / 10.0
    } else {
        typed
    }
}

/// A number without needless decimals: 52, 52.5.
fn number(n: f64) -> String {
    let tenths = (n * 10.0).round() / 10.0;
    if tenths.fract() == 0.0 {
        format!("{tenths:.0}")
    } else {
        format!("{tenths:.1}")
    }
}

fn join(argv: &[String]) -> String {
    shlex::try_join(argv.iter().map(String::as_str)).unwrap_or_else(|_| argv.join(" "))
}

fn split(command: &str) -> Result<Vec<String>, Missing> {
    shlex::split(command).ok_or_else(|| {
        Missing::Invalid(tr!("The command has an unclosed quote or a stray backslash.").into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::config::Config;

    fn reading(warn: &str) -> Vec<Field> {
        let v = Values::from([
            ("type".into(), READING.into()),
            ("signal".into(), "cpu.temp".into()),
            ("warn".into(), warn.into()),
        ]);
        let mut f = fields(&v, &ctx());
        f.push(Field {
            key: "note".into(),
            label: "Note".into(),
            kind: Kind::Note,
            value: String::new(),
            help: String::new(),
        });
        f
    }

    #[test]
    fn limits_and_scale_fold_away_after_the_signal() {
        let keys = |f: &[Field]| f.iter().map(|f| f.key.clone()).collect::<Vec<_>>();
        // Nothing set: closed, and saying so.
        let closed = group_limits(reading(""), None);
        let k = keys(&closed);
        assert_eq!(&k[..4], ["width", "label", "signal", LIMITS]);
        for hidden in ["scale_from", "scale_to", "warn", "crit", "note"] {
            assert!(!k.iter().any(|x| x == hidden), "{hidden}");
        }
        assert_eq!(closed[3].value, "closed");
        // A limit set: open by default, the fields right under the heading.
        let open = group_limits(reading("167"), None);
        assert_eq!(open[3].value, "open");
        assert_eq!(
            &keys(&open)[3..9],
            [LIMITS, "scale_from", "scale_to", "warn", "crit", "note"]
        );
        assert!(open[3].help.contains("167"), "{}", open[3].help);
        // The person's choice wins.
        assert_eq!(group_limits(reading("167"), Some(false))[3].value, "closed");
        // Another widget is left as it is.
        let key = fields(&Values::from([("type".into(), KEY.into())]), &ctx());
        assert_eq!(keys(&group_limits(key.clone(), None)), keys(&key));
    }

    fn ctx() -> Context {
        let mut signals = HashMap::new();
        signals.insert(
            "cpu.temp".into(),
            Reading {
                text: "52".into(),
                number: Some(52.0),
                unit: Some("celsius".into()),
                ..Default::default()
            },
        );
        Context {
            pages: ["System", "Clock", "Home", "Music", "Launch", "Desk"]
                .map(String::from)
                .to_vec(),
            fahrenheit: true,
            signals,
            feeds: Vec::new(),
            town: false,
        }
    }

    #[test]
    fn every_default_widget_round_trips() {
        let ctx = ctx();
        let config = Config::default_layout();
        let rows = config.pages.iter().map(|p| &p.widgets);
        let rows = rows.chain(config.takeovers.iter().map(|t| &t.widgets));
        for widgets in rows {
            for w in widgets {
                assert_eq!(build(&flatten(w, &ctx), &ctx).as_ref(), Ok(w));
            }
        }
    }

    /// The default Music key opens the music player; the form asks only
    /// for the page shown when there is none, and that may be left empty.
    #[test]
    fn a_player_action_asks_only_for_its_fallback() {
        let ctx = ctx();
        for fallback in [Some("Music".to_string()), None] {
            let w = Widget::Key {
                width: 128,
                icon: Some("music-notes".into()),
                label: Some("Music".into()),
                sub: None,
                tap: Some(Action::Player {
                    fallback: fallback.clone(),
                }),
                hold: None,
            };
            let v = flatten(&w, &ctx);
            assert_eq!(build(&v, &ctx).as_ref(), Ok(&w), "{fallback:?}");
            let page = fields(&v, &ctx)
                .into_iter()
                .find(|f| f.key == "tap.page")
                .expect("a page field");
            assert_eq!(page.value, fallback.unwrap_or_default());
        }
    }

    #[test]
    fn thresholds_are_typed_in_the_shown_unit() {
        let ctx = ctx();
        let w = Widget::Value {
            width: 100,
            label: "CPU".into(),
            signal: "cpu.temp".into(),
            graph: None,
            icon: None,
            scale: None,
            second_label: None,
            warn: Some(80.0),
            crit: None,
            second: None,
            second_warn: None,
            second_crit: None,
            tap: None,
            hold: None,
        };
        assert_eq!(flatten(&w, &ctx)["warn"], "176");
        let Outcome::Send(Widget::Value { crit, .. }) =
            apply(&w, &Values::new(), "crit", "194", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(crit, Some(90.0));
        // A signal that is not a temperature is left alone.
        let Outcome::Send(Widget::Value { crit, .. }) =
            apply(&w, &Values::new(), "signal", "gpu.load", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(crit, None);
    }

    #[test]
    fn a_new_signal_keeps_the_stored_thresholds() {
        let ctx = ctx();
        let w = Widget::Value {
            width: 100,
            label: "CPU".into(),
            signal: "cpu.temp".into(),
            graph: None,
            icon: None,
            scale: None,
            second_label: None,
            warn: Some(75.0),
            crit: Some(90.0),
            second: None,
            second_warn: None,
            second_crit: None,
            tap: None,
            hold: None,
        };
        // Shown as 167 and 194 °F; a signal that is not a temperature
        // must not store those numbers.
        let Outcome::Send(Widget::Value { warn, crit, .. }) =
            apply(&w, &Values::new(), "signal", "gpu.load", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!((warn, crit), (Some(75.0), Some(90.0)));
    }

    #[test]
    fn an_unfinished_action_is_a_draft() {
        let ctx = ctx();
        let w = Widget::Clock {
            width: 100,
            icon: None,
            tap: None,
            hold: None,
        };
        let Outcome::Draft(draft, why) = apply(&w, &Values::new(), "tap", RUN, &ctx) else {
            panic!("sent a tap with no command");
        };
        assert!(why.contains("command"), "{why}");
        assert_eq!(draft.get("tap").map(String::as_str), Some(RUN));
        // The draft's fields show the command box.
        let mut shown = flatten(&w, &ctx);
        shown.extend(draft.clone());
        assert!(fields(&shown, &ctx).iter().any(|f| f.key == "tap.run"));
        // Filling it in sends the action, quoted words kept together.
        let Outcome::Send(sent) = apply(&w, &draft, "tap.run", "notify-send 'hi there'", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(
            sent.tap(),
            Some(&Action::Run(vec!["notify-send".into(), "hi there".into()]))
        );
    }

    #[test]
    fn a_new_type_starts_working() {
        let ctx = ctx();
        let w = Widget::Clock {
            width: 120,
            icon: None,
            tap: Some(Action::Page("next".into())),
            hold: None,
        };
        let Outcome::Send(sent) = apply(&w, &Values::new(), "type", READING, &ctx) else {
            panic!("not sent");
        };
        assert!(matches!(&sent, Widget::Value { signal, width: 120, .. } if signal == "cpu.temp"));
        assert_eq!(sent.tap(), w.tap(), "actions survive a change of type");
    }

    /// A news widget edits like any other: its width changes, and its
    /// headline actions survive the edit rather than turning into nothing.
    #[test]
    fn a_news_widget_keeps_its_actions() {
        let ctx = ctx();
        let w = Widget::News {
            width: 200,
            icon: None,
            tap: Some(Action::News(NewsCommand::Next)),
            hold: Some(Action::News(NewsCommand::Open)),
        };
        let v = flatten(&w, &ctx);
        let keys: Vec<String> = fields(&v, &ctx).into_iter().map(|f| f.key).collect();
        assert_eq!(keys, ["width", "feeds", "icon", "tap", "hold"]);
        let feeds = fields(&v, &ctx)
            .into_iter()
            .find(|f| f.key == "feeds")
            .unwrap();
        assert_eq!(
            (feeds.kind, feeds.value.as_str()),
            (Kind::Feeds, "No feeds yet")
        );
        let tap = fields(&v, &ctx)
            .into_iter()
            .find(|f| f.key == "tap")
            .unwrap();
        assert!(matches!(&tap.kind, Kind::Choice(o) if o.iter().any(|s| s == OPEN_STORY)));
        let Outcome::Send(sent) = apply(&w, &Values::new(), "width", "240", &ctx) else {
            panic!("a news widget's width is sent");
        };
        assert_eq!(sent, w.clone().with_width(240));
    }

    /// A forecast saves from the form, keeping every field, and its
    /// "Show" choice is the one thing the form changes.
    #[test]
    fn a_forecast_round_trips_and_changes_what_it_shows() {
        let ctx = ctx();
        for show in [
            ForecastShow::NextParts,
            ForecastShow::Next,
            ForecastShow::Hours,
            ForecastShow::Days,
        ] {
            let w = Widget::Forecast {
                width: 312,
                show,
                icon: Some("cloud-sun".into()),
                tap: Some(Action::Page("Desk".into())),
                hold: Some(Action::Open("https://example.org".into())),
            };
            let v = flatten(&w, &ctx);
            assert_eq!(build(&v, &ctx).unwrap(), w, "{show:?}");
            assert_eq!(
                apply(&w, &Values::new(), "width", "312", &ctx),
                Outcome::Unchanged
            );
        }
        let w = Widget::Forecast {
            width: 200,
            show: ForecastShow::Next,
            icon: None,
            tap: None,
            hold: None,
        };
        let v = flatten(&w, &ctx);
        let show = fields(&v, &ctx)
            .into_iter()
            .find(|f| f.key == "show")
            .unwrap();
        assert_eq!(show.value, "Next change");
        assert!(matches!(
            &show.kind,
            Kind::Segmented(o) if o == &["Next change + day", "Next change", "Hours", "Days"]
        ));
        assert_eq!(show.kind.option(0), Some("Next change + day"));
        assert_eq!(show.kind.option(3), Some("Days"));
        assert_eq!(show.kind.option(4), None);
        assert_eq!(show.kind.option(-1), None);
        let Outcome::Send(sent) = apply(&w, &Values::new(), "show", "Days", &ctx) else {
            panic!("a new choice is sent");
        };
        let Widget::Forecast { show, width, .. } = sent else {
            panic!("still a forecast");
        };
        assert_eq!((show, width), (ForecastShow::Days, 200));
    }

    /// Without a town, a weather widget's form says so first, with the way
    /// to it, and says it only there.
    #[test]
    fn the_weather_asks_for_a_town_first() {
        let mut ctx = ctx();
        let forecast = Widget::Forecast {
            width: 200,
            show: ForecastShow::Next,
            icon: None,
            tap: None,
            hold: None,
        };
        let preset = |name: &str| {
            crate::gallery::presets()
                .into_iter()
                .find(|p| p.name == name)
                .unwrap()
                .widget
        };
        let weather = preset("Weather");
        for w in [&forecast, &weather] {
            let f = fields(&flatten(w, &ctx), &ctx);
            assert_eq!(f[0].kind, Kind::Town, "{w:?}");
        }
        let help = &fields(&flatten(&weather, &ctx), &ctx)
            .into_iter()
            .find(|f| f.key == "signal")
            .unwrap()
            .help;
        assert!(help.is_empty(), "the Town row says it, once: {help}");
        ctx.town = true;
        for w in [&forecast, &weather] {
            let f = fields(&flatten(w, &ctx), &ctx);
            assert!(f.iter().all(|f| f.kind != Kind::Town), "{w:?}");
        }
        let cpu = fields(
            &flatten(&preset("CPU temperature"), &ctx),
            &Context::default(),
        );
        assert!(cpu.iter().all(|f| f.kind != Kind::Town));
    }

    /// A card with nothing to show says so first, in the strip's words,
    /// whatever its source did: lost, or never sent.
    #[test]
    fn a_card_with_nothing_to_show_says_so_first() {
        let config = Config::default_layout();
        let cpu = crate::gallery::presets()
            .into_iter()
            .find(|p| p.name == "CPU temperature")
            .unwrap()
            .widget;
        let mut ctx = ctx();
        assert_eq!(source_state(&cpu, &config, &ctx), None, "live");

        ctx.signals.get_mut("cpu.temp").unwrap().lost = Some(120.0);
        let lost = source_state(&cpu, &config, &ctx);
        assert!(matches!(lost, Some(Avail::Lost(_))), "{lost:?}");
        let row = source_field(lost.as_ref().unwrap());
        assert_eq!(row.kind, Kind::Source);
        assert!(row.value.starts_with("Lost"), "{}", row.value);
        assert!(row.help.contains("log"), "{}", row.help);
        let help = reading_help("cpu.temp", &ctx);
        assert!(help.starts_with("Last "), "{help}");

        let mut f = fields(&flatten(&cpu, &ctx), &ctx);
        put_source_first(&mut f, lost.as_ref().unwrap());
        assert_eq!(f[0].kind, Kind::Source);
        let reading = f.iter().find(|f| f.key == "signal").unwrap();
        assert!(reading.help.starts_with("Last "), "the kept value stays");

        ctx.signals.clear();
        assert_eq!(source_state(&cpu, &config, &ctx), Some(Avail::NoData));
        assert_eq!(source_field(&Avail::NoData).value, "No reading yet");
        let mut f = fields(&flatten(&cpu, &ctx), &ctx);
        put_source_first(&mut f, &Avail::NoData);
        let reading = f.iter().find(|f| f.key == "signal").unwrap();
        assert!(reading.help.is_empty(), "the Source row says it, once");
    }

    #[test]
    fn bad_values_say_why() {
        let ctx = ctx();
        let w = Widget::Media {
            width: 100,
            icon: None,
            tap: None,
            hold: None,
        };
        assert!(matches!(
            apply(&w, &Values::new(), "width", "wide", &ctx),
            Outcome::Invalid(_)
        ));
        assert!(matches!(
            apply(&w, &Values::new(), "tap.run", "x", &ctx),
            Outcome::Unchanged
        ));
        let mut draft = Values::new();
        draft.insert("tap".into(), RUN.into());
        assert!(matches!(
            apply(&w, &draft, "tap.run", "echo 'oops", &ctx),
            Outcome::Invalid(_)
        ));
        assert_eq!(
            apply(&w, &Values::new(), "type", MEDIA, &ctx),
            Outcome::Unchanged
        );
    }

    #[test]
    fn keys_and_second_readings_are_edited_like_any_field() {
        let ctx = ctx();
        let key = Widget::Key {
            width: 80,
            icon: Some("play".into()),
            label: None,
            sub: None,
            tap: Some(Action::Media(MediaCommand::PlayPause)),
            hold: None,
        };
        assert_eq!(build(&flatten(&key, &ctx), &ctx).as_ref(), Ok(&key));
        let keys: Vec<String> = fields(&flatten(&key, &ctx), &ctx)
            .into_iter()
            .map(|f| f.key)
            .collect();
        assert!(keys.contains(&"icon".into()) && keys.contains(&"label".into()));
        assert!(keys.contains(&"sub".into()));
        let Outcome::Send(Widget::Key { sub, .. }) =
            apply(&key, &Values::new(), "sub", "Spotify", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(sub.as_deref(), Some("Spotify"));
        // Every widget offers its icon; a reading its bar's scale.
        let media = Widget::Media {
            width: 120,
            icon: None,
            tap: None,
            hold: None,
        };
        let media_keys: Vec<String> = fields(&flatten(&media, &ctx), &ctx)
            .into_iter()
            .map(|f| f.key)
            .collect();
        assert!(media_keys.contains(&"icon".into()));
        let Outcome::Send(Widget::Key { label, .. }) =
            apply(&key, &Values::new(), "label", "Play", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(label.as_deref(), Some("Play"));

        let w = Widget::Media {
            width: 120,
            icon: None,
            tap: None,
            hold: None,
        };
        let Outcome::Send(value) = apply(&w, &Values::new(), "type", READING, &ctx) else {
            panic!("not sent");
        };
        let Outcome::Send(with) = apply(&value, &Values::new(), "second", "cpu.temp", &ctx) else {
            panic!("not sent");
        };
        // The second reading is a temperature: typed in °F, stored in °C.
        let Outcome::Send(Widget::Value {
            second,
            second_crit,
            ..
        }) = apply(&with, &Values::new(), "second_crit", "194", &ctx)
        else {
            panic!("not sent");
        };
        assert_eq!(
            (second.as_deref(), second_crit),
            (Some("cpu.temp"), Some(90.0))
        );
        // A bar's scale is typed in the shown unit too, and named where
        // the second reading is named.
        // One end alone is a draft; the other end sends it.
        let Outcome::Draft(draft, _) = apply(&with, &Values::new(), "scale_from", "86", &ctx)
        else {
            panic!("not a draft");
        };
        let Outcome::Send(scaled) = apply(&with, &draft, "scale_to", "212", &ctx) else {
            panic!("not sent");
        };
        let Widget::Value { scale, .. } = &scaled else {
            panic!("not a value");
        };
        assert_eq!(*scale, Some([30.0, 100.0]));
        let v = flatten(&scaled, &ctx);
        assert_eq!(
            (v["scale_from"].as_str(), v["scale_to"].as_str()),
            ("86", "212")
        );
        let shown: Vec<String> = fields(&flatten(&scaled, &ctx), &ctx)
            .into_iter()
            .map(|f| f.key)
            .collect();
        assert!(shown.contains(&"second_label".into()) && shown.contains(&"icon".into()));
        assert!(matches!(
            apply(&scaled, &Values::new(), "scale_to", "20", &ctx),
            Outcome::Invalid(_)
        ));
    }

    #[test]
    fn readings_show_in_the_strips_units() {
        let ctx = ctx();
        assert_eq!(show_reading(&ctx.signals["cpu.temp"], &ctx), "125.6 °F");
        let r = Reading {
            text: String::new(),
            number: Some(2_500_000.0),
            unit: Some("bytes-per-second".into()),
            ..Default::default()
        };
        assert_eq!(show_reading(&r, &ctx), "2.5 MB/s");
    }
}
