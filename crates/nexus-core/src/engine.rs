//! The engine: the single owner of everything the strip shows.
//!
//! Inputs arrive one at a time through `handle`: signal readings, touches,
//! page commands, config reloads. The engine only records what changed. The
//! caller then asks for a `frame`, which is `Some` only when the picture
//! would differ from the last one sent, and for `next_wait`, how long until
//! the picture changes on its own (an animation step, the clock's next
//! minute, a long press reaching its threshold, the alarm clearing).
//! Between those the daemon sleeps: there is no frame loop while nothing
//! changes. It calls `tick` whenever it wakes, so timers fire on time.
//!
//! A takeover is a row of widgets that covers the page, or one end of it,
//! for a few seconds when one of its signals changes. Touches are routed by
//! where they land: on the takeover to its widgets, beside a partial one to
//! the page, so drawing, taps and sliders work on either unchanged.
//!
//! The critical alarm covers the whole strip when a reading on any page
//! rises to its `crit`, above every takeover, until it is acknowledged
//! (its OK key, or a swipe) or the reading has been back under for
//! `ALARM_CLEARS` seconds.
//! Several are named side by side, and a finger answers
//! only for those the strip had been naming when it landed (`answer`).
//!
//! A long press arms at its threshold and acts when the finger lifts.
//! Where the spot has no hold action, arming opens the layout picker over
//! the strip at once; where it has one, sliding the armed finger away
//! opens it instead. The picker is the store's layouts (`Input::Layouts`)
//! as a row of cards that stands in the same place whichever layout is on
//! (`picker_home`: centred when it fits), so each card is where it was
//! last time. A slide carries the row with the finger as pages do, the
//! highlight a card per `PICKER_STEP` of travel (a flick moves it one
//! card). Once open it is a menu: lifting leaves it open, the row easing
//! home with the highlight where the slide left it (unlit: a card is
//! filled only under a finger, `picker_lit`); a tap on a card asks
//! the caller to switch to it (`Effect::SwitchLayout`) after a moment's
//! confirmation; a slide scrolls it again; a tap on bare ground, a tap on
//! the current layout or five quiet seconds close it. When the new layout
//! and list come back, its first page is shown with its name over it for
//! a moment. The picker never opens from a slider (sliders take their
//! touches before the recognizer), nor over the alarm, which closes it
//! without switching if it rises.
//!
//! A card with nothing live to show (its source lost, no reading yet, or
//! not set up) and no tap action of its own is a key to the settings
//! window: a tap there asks the caller to open the window at that widget
//! (`Effect::OpenSettings`). The owner's own tap action wins, but for one
//! that only shows a page: it gives way while the reading is lost.
//!
//! What a tap or a hold asked the caller for and could not be done comes
//! back (`Input::Failed`), and the name card says so for a moment, by the
//! key's own label where it has one: "Browser did not start".
//!
//! Trouble on another page (its marker, the edge flag, the critical band
//! at that end) counts only readings the page shown does not draw. A tap
//! on a critical band shows the nearest page that way it stands for; a
//! swipe, or that tap, names the page it turns to for a moment. When a
//! band comes to stand for a reading the strip has not named beside it
//! yet (its alarm just answered, say), the name card names that reading,
//! its number and its page for a moment, once per reading until its band
//! has gone.
//!
//! While the owner is still learning the strip (`Learning`, which the
//! caller keeps across restarts and is told of with `Effect::Learned`),
//! a page's name stays up a second, and once two layouts exist the strip
//! says how to reach them, at a calm moment and ever more rarely, until
//! the owner has opened the picker.
//!
//! Frames are finished here: page markers along the top, takeovers fading
//! in and out, the strip dimmed when idle or at night (never a warning or
//! critical card), and the alarm's slow breathing. `animating` says when
//! frames are due at the display's pace: a page springing, a long press
//! filling, a takeover fading, a title scrolling.
//!
//! The engine never reads a clock or touches a thread. Wall time (for the
//! clock widget) and monotonic time (for touch, animation and the alarm's
//! timers, in seconds from any origin) are passed in, so tests can drive it
//! to any moment.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use jiff::Zoned;

use crate::art::Art;
use crate::canvas::Canvas;
use crate::config::{
    Action, Align, Config, MIN_WIDGET_WIDTH, MediaCommand, NewsCommand, SLIDER_VALUE,
    SliderControl, Widget,
};
use crate::fonts::FontChoice;
use crate::gesture::{FLICK_SPEED, Gesture, LONG_PRESS, MIN_TAP, Recognizer, should_commit};
use crate::icons;
use crate::layout::{
    Bind, WEATHER_STALE, bind_page, bind_zone, card_name, format_number, hold_of, judge, media,
    news_live, own_name, reading_text, shows_clock, signals_used, slider, tap_of, thresholds,
};
use crate::signal::{Signals, Unit, Value};
use crate::theme::{self, Theme};
use crate::widget::{
    AlarmView, BandNames, BandReading, Bands, Marker, Renderer, Severity, Touch, WidgetView, Zone,
    alarm_ok_span, media_keys, picker_card_at, picker_close_span, picker_home, picker_scroll_at,
};

const WIDTH: f32 = crate::WIDTH as f32;

/// Page-snap spring, from the Go app: slightly under-damped (critical
/// damping would be 2·√400 = 40) for a crisp stop with no visible bounce.
const STIFFNESS: f32 = 400.0;
const DAMPING: f32 = 36.0;

/// How far a finger on a slider moves before the value follows it, in
/// pixels: the jitter of a finger resting on it never sets anything.
const SLIDER_SLOP: f32 = 4.0;

/// The layout picker moves its selection one card per this much finger
/// travel, from where it opened: about 14 mm on the panel. Each card
/// gets the same span, centred on it, so the current layout (the cancel)
/// is the 72 px around the opening point, and from a hold in the middle
/// of the strip four cards are in reach each way.
pub const PICKER_STEP: f32 = 72.0;

/// The picker's row follows the finger only once it has moved this far,
/// in pixels, from where the row last stood: a card is 2.6 times as wide
/// as `PICKER_STEP`, so a resting finger's one-pixel wobble would shake
/// the whole row by 2–3 px.
const PICKER_WOBBLE: f32 = 2.0;

/// A partial takeover's width moves to the nearest card edge of the page
/// under it when that is within this share of its width.
const TAKEOVER_SNAP: f32 = 0.4;

/// A snap never leaves a partial takeover narrower than this (or than the
/// width it was given, if that is less): a slider in it keeps a track
/// long enough to set (about 125 px at "100%").
const TAKEOVER_MIN: u32 = 320;

/// The alarm ends by itself once its reading has been back under the
/// threshold this many seconds.
pub const ALARM_CLEARS: f64 = 10.0;
/// After its alarm ends, a reading raises it again only once it has stayed
/// under the threshold this many seconds without a break, so a reading
/// hovering at the threshold does not raise it over and over.
pub const ALARM_REARMS: f64 = 30.0;
/// A finger answers only for readings that had been on the strip this many
/// seconds when it landed: long enough to see that something came up and
/// to hold back a finger already on its way to OK (or to the control that
/// was there before the alarm).
pub const ALARM_SEEN: f64 = 0.5;
/// The alarm's OK key on the strip: the key drawn, and on to the strip's
/// right edge, so a finger that lands just past it still counts.
pub fn alarm_ok() -> Range<u32> {
    alarm_ok_span().start..crate::WIDTH
}

/// How often the alarm's breathing is redrawn, in seconds: slow enough
/// that the strip is not kept busy, smooth enough at a 2.4 s breath.
const BREATHE_STEP: f64 = 0.08;

/// The owner is learning the pages until this many page names have stood
/// their whole (held) time: until then a page's name stays
/// `MS_PAGE_NAME_LEARNING` after a swipe, then only fades in and out. A
/// name a touch ended sooner was not read, and does not count.
pub const LEARN_PAGE_NAMES: u32 = 20;

/// The layout hint waits for a calm moment: `HINT_CALM` seconds after the
/// owner's last touch lifted (whatever it did has happened, and a page's
/// name has gone), and no later than `HINT_LATE` after it, while they are
/// likely still looking at the strip.
const HINT_CALM: f64 = 3.0;
const HINT_LATE: f64 = 10.0;
/// One a touch ended sooner was not read, and is offered again, but not
/// for `HINT_AGAIN` seconds: an owner busy with the strip is left alone.
const HINT_AGAIN: f64 = 3600.0;
/// How closely the hint feels along the page for what a hold does: far
/// under the narrowest card (`MIN_WIDGET_WIDTH`) or key (`TARGET_MIN`).
const HINT_STEP: usize = 8;
/// Each time the hint has stood, it waits longer to come again: a day,
/// then two, four, eight, sixteen, then `HINT_DAYS_MAX` days each time.
const HINT_DAYS_MAX: i64 = 30;
const DAY: i64 = 86_400;

/// What the owner has learned of the strip so far, kept by the caller
/// across restarts: given with `Input::Learning`, and handed back with
/// `Effect::Learned` whenever it grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Learning {
    /// Page names that have stood their whole held time
    /// (`MS_PAGE_NAME_LEARNING`), up to `LEARN_PAGE_NAMES`.
    pub page_names: u32,
    /// How many times the layout hint has stood its whole time.
    pub layout_hints: u32,
    /// When it last did, in seconds of Unix time; `None` if never, or if
    /// nobody wrote it down.
    pub hinted_at: Option<i64>,
    /// The owner has opened the layout picker: they know the gesture, and
    /// the hint never shows again.
    pub picker_opened: bool,
}

impl Learning {
    /// Nothing learned yet: a new owner.
    pub const NEW: Self = Self {
        page_names: 0,
        layout_hints: 0,
        hinted_at: None,
        picker_opened: false,
    };
    /// Everything learned: no held names, no hint. What the engine
    /// assumes until the caller says otherwise, so a preview, a test or a
    /// tool drawing frames shows none of it.
    pub const LEARNED: Self = Self {
        page_names: LEARN_PAGE_NAMES,
        layout_hints: 0,
        hinted_at: None,
        picker_opened: true,
    };

    /// Still learning the pages: a page's name is held.
    pub fn learning_pages(&self) -> bool {
        self.page_names < LEARN_PAGE_NAMES
    }

    /// The layout hint may show at `wall` (seconds of Unix time): the
    /// owner has never opened the picker, and it has been long enough
    /// since it last stood, each wait twice the one before
    /// (`HINT_DAYS_MAX`). A time over a day ahead of the clock is a clock
    /// since set back, not a wait.
    pub fn hint_due(&self, wall: i64) -> bool {
        if self.picker_opened {
            return false;
        }
        let Some(at) = self.hinted_at else {
            return true;
        };
        let doublings = self.layout_hints.saturating_sub(1).min(16);
        let days = (1i64 << doublings).min(HINT_DAYS_MAX);
        let waited = wall.saturating_sub(at);
        waited >= days * DAY || waited < -DAY
    }
}

/// Something that happened.
#[derive(Clone, Debug)]
pub enum Input {
    /// A source published a reading.
    Signal(String, Value),
    /// A signal's source is gone: its widgets show "—" until it is
    /// published again, which then counts as a first reading.
    Forget(String),
    /// A track's artwork, prepared. Drawn while the `media.art` signal
    /// holds its key; signals carry only numbers and text, so the pixels
    /// come this way, once per track, and are never decoded here.
    Art(Arc<Art>),
    /// A touch sample: finger down or not, panel x (0–639), and monotonic
    /// time in seconds.
    Touch { down: bool, x: f32, at: f64 },
    /// Show the page with this index. Out-of-range indexes are ignored.
    ShowPage(usize),
    /// Show the next page, or the previous one with -1. Stops at the ends.
    Step(i32),
    /// A new, already-validated config replaces the current one.
    Config(Box<Config>),
    /// Show the takeover with this name for `seconds` instead of its own
    /// time, as the settings window does while it is being edited. Sent
    /// again before it ends, it starts the time over. Unknown names are
    /// ignored, and so is any request while the alarm is up.
    ShowTakeover { name: String, seconds: f64 },
    /// Put the page back if a takeover covers it.
    EndTakeover,
    /// Acknowledge the alarm, every reading it holds, named on the strip
    /// or not: the caller's word. A finger on OK answers only for the
    /// readings it was shown (`Engine::answer`).
    Acknowledge,
    /// The device came back; it needs the whole picture again.
    Redraw,
    /// The store's layouts by name, in its order, and the index of the one
    /// on the strip: what the layout picker offers. Sent at start and after
    /// every change to the store. Until it comes, the picker never opens.
    Layouts {
        names: Vec<String>,
        current: Option<usize>,
    },
    /// Whether anyone is at the screen, as the platform reports it: the
    /// session locked, the displays asleep. Sent whenever it changes.
    Presence(Presence),
    /// What the owner has learned so far, as the caller kept it: sent at
    /// start. Until it comes, everything counts as learned.
    Learning(Learning),
    /// An effect a touch asked for could not be done: its program could
    /// not be started. Not that a program started and then went wrong. The
    /// strip says so (`Engine::offer_failed`) if it still knows the touch.
    Failed(Effect),
}

/// The desktop around the strip, as the platform reports it (on Linux,
/// logind, the screensaver and the displays' power; `nexus_sources::session`).
/// While either is set the strip shows no page: nothing personal is on
/// it, and a touch does nothing but answer the alarm, which still shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presence {
    /// The session is locked: the strip shows the time alone, dimmed.
    pub locked: bool,
    /// The displays are asleep, or the machine is about to: the strip
    /// goes dark with them.
    pub dark: bool,
}

impl Presence {
    /// The strip shows no page.
    pub fn away(&self) -> bool {
        self.locked || self.dark
    }
}

/// Something for the caller to do. The engine never touches processes,
/// D-Bus or audio itself, which keeps it testable without any of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// A tap or hold action other than a page change or a publish.
    Act(Action),
    /// Set the output volume, 0–100.
    Volume(u8),
    /// Move the shown track to this many seconds in.
    Seek(f64),
    /// Run a slider's command, `{value}` already filled in.
    Run(Vec<String>),
    /// Open a web address a source gave (the news article), in the
    /// default browser. It comes from a feed, so it is untrusted: the
    /// caller opens it only if it is a plain `http(s)` address, and never
    /// through a shell.
    OpenLink(String),
    /// Put the layout with this name on the strip, as the settings window
    /// does: chosen with the layout picker. The engine follows when the
    /// new layout and `Input::Layouts` come back.
    SwitchLayout(String),
    /// The owner has learned more (a held page name read, the layout
    /// hint seen, the picker opened): keep this, and give it back with `Input::Learning`
    /// after a restart.
    Learned(Learning),
    /// Open the settings window at this widget, to say why its card has
    /// nothing to show: a tap on a card that is lost, has no reading yet
    /// or is not set up, and has no tap action of its own.
    OpenSettings(WidgetAt),
}

/// A widget of the layout on the strip, by place: the `zone`th (from 0,
/// left to right) of a page or of a takeover, by index in the config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetAt {
    Page { page: usize, zone: usize },
    Takeover { takeover: usize, zone: usize },
}

/// The critical alarm: every reading it holds, and its OK key. One is
/// named across the strip; several are named side by side, as many as fit
/// (`Renderer::render_alarm`).
#[derive(Clone, Debug, PartialEq)]
pub struct Alarm {
    /// The readings it holds, the first to go critical first, so one that
    /// comes later never takes the place of one the owner is reading.
    pub readings: Vec<AlarmReading>,
    /// The OK key's pixels on the strip: a tap there acknowledges the
    /// readings the strip was naming when the finger landed.
    pub ok: Range<u32>,
}

/// A reading the alarm holds.
#[derive(Clone, Debug, PartialEq)]
pub struct AlarmReading {
    pub signal: String,
    /// The label of the value widget that shows it; beside others, with a
    /// word more where another reading has the same (`reading_names`).
    pub label: String,
    /// The reading now, formatted as its widget shows it: "92°".
    pub value: String,
    /// The critical limit it is over, formatted the same way: "90°".
    pub limit: String,
    /// The widget's icon.
    pub icon: char,
    /// It is a temperature: "too hot", and the fans are worth a look.
    pub hot: bool,
    /// The reading is back under its limit; the alarm keeps it until it
    /// has been for `ALARM_CLEARS` seconds, or OK.
    pub under: bool,
}

impl AlarmReading {
    /// The reading in words, as the strip shows it.
    pub fn view(&self) -> AlarmView {
        let label = if self.label.is_empty() {
            // Translators: an alarm's subject when its card has no label,
            // as in "A reading is too high".
            tr!("A reading")
        } else {
            &self.label
        };
        let limit = &self.limit;
        let (headline, detail) = match (self.hot, self.under) {
            (true, false) => (
                // Translators: the alarm across the strip; {label} names
                // the reading ("CPU").
                tr!("{label} is too hot", label = label),
                // Translators: {limit} is the reading's critical limit,
                // "90°".
                tr!("Over its {limit} limit · check the fans", limit = limit),
            ),
            (false, false) => (
                tr!("{label} is too high", label = label),
                tr!("Over its {limit} limit", limit = limit),
            ),
            // The value shown is the reading now, so the words must not
            // say it is over.
            (true, true) => (
                tr!("{label} was too hot", label = label),
                tr!(
                    "Back under its {limit} limit · check the fans",
                    limit = limit
                ),
            ),
            (false, true) => (
                tr!("{label} was too high", label = label),
                tr!("Back under its {limit} limit", limit = limit),
            ),
        };
        AlarmView {
            icon: self.icon,
            headline,
            detail,
            name: label.to_string(),
            state: alarm_state(self.hot, self.under).to_string(),
            value: self.value.clone(),
        }
    }
}

/// A long press on its way: the zone under the finger, whose hold action
/// is armed when `progress` reaches 1 and fires when the finger lifts
/// there.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    /// The zone's pixels on the strip.
    pub zone: Range<u32>,
    /// Where the finger landed.
    pub x: f32,
    /// 0 when the finger lands, 1 at the threshold and while armed.
    pub progress: f32,
}

/// The layout picker, open from a still finger arming (or a
/// hold-then-slide) until a tap switches or closes it, or it goes quiet:
/// the layouts as they were when it opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    pub names: Vec<String>,
    /// The layout on the strip: a tap on its card closes the picker.
    pub current: usize,
    /// The highlighted layout: the current one when it opens, then the
    /// card a slide or flick has reached, or the card a tap chose while it
    /// confirms.
    pub selected: usize,
    /// Where the row stands, in cards: the layout at the middle of the
    /// picker's lane, between two while the finger is between them. At rest it is
    /// `picker_home`.
    pub position: f32,
    /// Where the row stood, and which card was highlighted, when the
    /// finger now on the strip landed (for the finger that opened it, the
    /// current layout): a slide moves the row from there, a flick one card
    /// from there.
    from: f32,
    from_selected: usize,
    /// The finger's travel the row stands for, from where its slide began.
    dx: f32,
    /// The travel at which a touch on the open row became a swipe: the row
    /// moves from there, with no jump of the swipe threshold.
    swipe_from: Option<f32>,
    /// The finger that opened it has lifted: touches now are the menu's,
    /// a tap choosing and a slide scrolling.
    lifted: bool,
    /// The row easing onto the highlighted card after a lift.
    ease: Option<PickEase>,
    /// When the last finger lifted, while none is down: the picker closes
    /// `MS_PICKER_QUIET` after.
    quiet_since: Option<f64>,
    /// When a card was tapped: the switch to it is `MS_PICKER_CONFIRM`
    /// after.
    confirm_at: Option<f64>,
}

impl Picker {
    fn new(names: Vec<String>, current: usize) -> Self {
        let home = picker_home(names.len(), current);
        Self {
            names,
            current,
            selected: current,
            position: home,
            from: home,
            from_selected: current,
            dx: 0.0,
            swipe_from: None,
            lifted: false,
            ease: None,
            quiet_since: None,
            confirm_at: None,
        }
    }

    /// The finger that opened it has lifted, and it waits for a tap.
    pub fn lifted(&self) -> bool {
        self.lifted
    }

    /// A card was tapped: it is highlighted, and the switch to it comes
    /// next.
    pub fn confirming(&self) -> bool {
        self.confirm_at.is_some()
    }
}

fn seconds(ms: u32) -> f64 {
    f64::from(ms) / 1000.0
}

/// The picker's row after a lift, easing from `from` (in cards) onto the
/// highlighted card from monotonic time `start`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PickEase {
    from: f32,
    start: f64,
}

impl PickEase {
    fn seconds() -> f64 {
        seconds(theme::MS_PICKER_SETTLE)
    }

    /// Where the row stands at `now`, on its way from `from` to `to`:
    /// eased out, as a takeover fades.
    fn position(&self, to: f32, now: f64) -> f32 {
        if !self.moving(now) {
            return to;
        }
        let k = ((now - self.start) / Self::seconds()).clamp(0.0, 1.0) as f32;
        let k = 1.0 - (1.0 - k) * (1.0 - k);
        self.from + (to - self.from) * k
    }

    /// Still moving, rather than standing on the card.
    fn moving(&self, now: f64) -> bool {
        now - self.start < Self::seconds()
    }
}

/// What a name shown over the strip names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameKind {
    /// The new layout, after a switch from the strip: `MS_LAYOUT_NAME`.
    Layout,
    /// The page a swipe or a band's tap turned to: `MS_PAGE_NAME`.
    Page,
    /// The layout hint, once two layouts exist (`Engine::layout_hint`):
    /// `MS_LAYOUT_HINT`. A sentence, with no word before it.
    Hint,
    /// The readings critical bands have come to stand for, named beside
    /// them: `MS_CRIT_NAME`. Drawn from `Named::crit`, not a name.
    Crit,
    /// What a touch asked for could not be done (`Input::Failed`):
    /// `MS_FAILED`. A sentence, with no word before it.
    Failed,
}

impl NameKind {
    /// The word before the name: "Layout  Gaming", "Page  System".
    fn lead(self) -> &'static str {
        match self {
            // Translators: before a layout's name, as the strip switches
            // to it: "Layout  Gaming".
            Self::Layout => tr!("Layout"),
            // Translators: before a page's name, as the strip turns to it
            // with a swipe: "Page  System".
            Self::Page => tr!("Page"),
            Self::Hint | Self::Crit | Self::Failed => "",
        }
    }
}

/// The most letters of a card's own name in a sentence on the name card:
/// with a longer one the sentence's end, which says what it is about,
/// could be cut.
const SENTENCE_NAME: usize = 20;

/// `name` as a sentence on the name card says it, cut to `SENTENCE_NAME`.
fn in_sentence(name: &str) -> String {
    let name = name.trim();
    if name.chars().count() <= SENTENCE_NAME {
        return name.to_string();
    }
    let kept: String = name.chars().take(SENTENCE_NAME - 1).collect();
    format!("{}…", kept.trim_end())
}

/// How long after the touch a failure is still news, in seconds: past
/// the time a missing music player takes to be found missing, and short
/// enough that "Browser did not start" is still about what was just done.
const FAILED_STALE: f64 = 8.0;

/// Something a touch asked the caller for that starts a program, kept for
/// `FAILED_STALE` in case it comes back as `Input::Failed`.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    effect: Effect,
    /// What the strip says if it fails.
    words: String,
    /// The card it was asked from, if its settings could mend it: the
    /// settings window opens there (`Named::mend`).
    mend: Option<WidgetAt>,
    /// When the touch asked.
    at: f64,
}

/// What a touch acted from: the key's own label, and the card.
#[derive(Clone, Debug, Default)]
struct Touched {
    label: Option<String>,
    card: Option<WidgetAt>,
}

/// What the strip says when `effect` could not be done: the key's own
/// label where it has one, otherwise what it was for; never the command,
/// which the log has. `None` for one that starts no program.
fn failed_words(effect: &Effect, key: Option<&str>) -> Option<String> {
    let key = key.map(in_sentence).filter(|k| !k.is_empty());
    Some(match (effect, key) {
        // Translators: a key on the strip was touched and its program could
        // not be started: "Browser did not start". Shown for a moment.
        (Effect::Act(Action::Run(_)), Some(key)) => tr!("{key} did not start", key = key),
        // Translators: as "{key} did not start", for a card with no label.
        (Effect::Act(Action::Run(_)), None) => tr!("The program did not start").into(),
        // Translators: a key on the strip was touched and what it opens
        // could not be opened: "Files did not open". Shown for a moment.
        (Effect::Act(Action::Open(_) | Action::Player { .. }), Some(key)) => {
            tr!("{key} did not open", key = key)
        }
        // Translators: as "{key} did not open", for a card with no label.
        (Effect::Act(Action::Open(_)), None) => tr!("The app did not open").into(),
        (Effect::Act(Action::Player { .. }), None) => tr!("The music player did not open").into(),
        // Translators: a tap on a news headline could not open its article.
        (Effect::OpenLink(_), _) => tr!("The article did not open").into(),
        // Translators: the settings window could not be opened.
        (Effect::OpenSettings(_), _) => tr!("Settings did not open").into(),
        _ => return None,
    })
}

/// A name shown for a moment over the page, from monotonic time `start`:
/// the new layout's after a switch from the strip, the page's after a
/// swipe, the layout hint, the readings critical bands have come to
/// stand for, or what could not be done. It fades in as a takeover does, stays its kind's time (a page's
/// longer while the owner is learning), and fades out over the page.
#[derive(Clone, Debug, PartialEq)]
struct Named {
    name: String,
    kind: NameKind,
    start: f64,
    /// How long it stands at full, in seconds.
    stay: f64,
    /// It counts toward what the owner has learned once it has stood its
    /// whole stay (`Engine::learn`); cleared once counted.
    lesson: bool,
    /// What the bands stand for, for `NameKind::Crit`; empty for the rest.
    crit: BandNames,
    /// For `NameKind::Failed`: a key beside the words opens the settings
    /// window at this card, whose action failed.
    mend: Option<WidgetAt>,
}

impl Named {
    /// Fading in from `start`, for its kind's time.
    fn new(kind: NameKind, name: String, start: f64) -> Self {
        let (_, stay, _) = Self::times(kind);
        Self {
            name,
            kind,
            start,
            stay,
            lesson: false,
            crit: BandNames::default(),
            mend: None,
        }
    }

    /// Already faded in at `now`: standing at full, its stay starting.
    fn standing(kind: NameKind, name: String, now: f64) -> Self {
        let (fade_in, _, _) = Self::times(kind);
        Self::new(kind, name, now - fade_in)
    }

    /// A kind's fade in, stay and fade out, in seconds.
    fn times(kind: NameKind) -> (f64, f64, f64) {
        let stay = match kind {
            NameKind::Layout => theme::MS_LAYOUT_NAME,
            NameKind::Page => theme::MS_PAGE_NAME,
            NameKind::Hint => theme::MS_LAYOUT_HINT,
            NameKind::Crit => theme::MS_CRIT_NAME,
            NameKind::Failed => theme::MS_FAILED,
        };
        (
            seconds(theme::MS_TAKEOVER_IN),
            seconds(stay),
            seconds(theme::MS_TAKEOVER_OUT),
        )
    }

    /// This one's fade in, stay and fade out, in seconds.
    fn fades(&self) -> (f64, f64, f64) {
        let (fade_in, _, fade_out) = Self::times(self.kind);
        (fade_in, self.stay, fade_out)
    }

    /// How opaque it is at `now`, 0–1, and how far below its place it
    /// still is as it rises in; `None` once it is gone.
    fn look(&self, now: f64) -> Option<(f32, f32)> {
        let (fade_in, stay, fade_out) = self.fades();
        let t = now - self.start;
        let ease = |k: f64| {
            let k = k.clamp(0.0, 1.0) as f32;
            1.0 - (1.0 - k) * (1.0 - k)
        };
        if t < fade_in {
            let k = ease(t / fade_in);
            Some((k, (1.0 - k) * theme::TAKEOVER_RISE))
        } else if t < fade_in + stay {
            Some((1.0, 0.0))
        } else if t < fade_in + stay + fade_out {
            Some((1.0 - ease((t - fade_in - stay) / fade_out), 0.0))
        } else {
            None
        }
    }

    /// Fading in or out, rather than standing still or gone.
    fn moving(&self, now: f64) -> bool {
        let (fade_in, stay, _) = self.fades();
        let t = now - self.start;
        self.look(now).is_some() && !(fade_in..fade_in + stay).contains(&t)
    }

    /// When it starts to fade out.
    fn fades_at(&self) -> f64 {
        let (fade_in, stay, _) = self.fades();
        self.start + fade_in + stay
    }
}

/// A row of widgets that can fill the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Row {
    Page(usize),
    Takeover(usize),
}

/// What a finger rests on, drawn lit: a zone whose tap would act (or one
/// of its parts: a media widget's transport key), or the alarm's OK key.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lit {
    Zone(Row, usize, Option<usize>),
    AlarmOk,
    /// The Settings key beside what could not be done.
    Mend,
}

/// A takeover fading in or out, from monotonic time `start`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fade {
    index: usize,
    start: f64,
    out: bool,
    /// The takeover's `Cover::from`, kept while it fades out.
    from: Option<f32>,
}

impl Fade {
    fn seconds(&self) -> f64 {
        let ms = if self.out {
            theme::MS_TAKEOVER_OUT
        } else {
            theme::MS_TAKEOVER_IN
        };
        f64::from(ms) / 1000.0
    }

    /// How far it has come, 0–1, at `now`; eased out.
    fn progress(&self, now: f64) -> f32 {
        let t = ((now - self.start) / self.seconds()).clamp(0.0, 1.0) as f32;
        1.0 - (1.0 - t) * (1.0 - t)
    }

    fn done(&self, now: f64) -> bool {
        now - self.start >= self.seconds()
    }
}

/// A takeover on the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cover {
    index: usize,
    /// Monotonic time it ends. `None` until the next frame, since a signal
    /// arrives without a time.
    until: Option<f64>,
    /// How long it lasts, when not its own `seconds`: shown on request.
    lease: Option<f64>,
    /// The volume before the change that brought it up, 0–1: its slider
    /// shows the change from there.
    from: Option<f32>,
}

/// A finger on a slider. The value moves by the finger's travel from what
/// it was when the finger landed: landing sets nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slide {
    row: Row,
    zone: usize,
    /// When the finger landed: until `MIN_TAP` has passed it might be a
    /// lift bounce, so nothing is set yet.
    start: f64,
    /// Where it landed.
    x0: f32,
    /// The slider's value when it landed, 0–1.
    from: f32,
    /// The value now, 0–1: `from` moved by the travel along the bar.
    fraction: f32,
    /// The finger has travelled past `SLIDER_SLOP`; until then the value
    /// stays where it was.
    moved: bool,
    /// The last whole percent sent, so a drag sends each value once.
    sent: Option<u8>,
}

/// How the page row is moving. `offset` is how far the current page is
/// shifted right in pixels; a neighbour fills the gap it leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Still,
    /// Following the finger.
    Drag {
        offset: f32,
    },
    /// Springing to `target`: 0 (stay), or ±WIDTH (the neighbour).
    Settle {
        offset: f32,
        velocity: f32,
        target: f32,
    },
}

/// A reading with a critical threshold on one of the layout's pages.
#[derive(Clone, Debug, PartialEq)]
struct Watch {
    /// The lowest `crit` any widget gives it.
    crit: f64,
    /// That widget's label and icon, for the alarm.
    label: String,
    icon: char,
    /// The last reading was at or above `crit`.
    critical: bool,
    /// When the reading went under `crit`, or first came in under it.
    /// `None` while critical, and before any reading.
    below_since: Option<f64>,
    /// A rise to `crit` raises the alarm. Off once it has, until the
    /// reading stays under for `ALARM_REARMS`.
    armed: bool,
}

pub struct Engine {
    config: Config,
    signals: Signals,
    page: usize,
    theme: Theme,
    renderer: Renderer,
    font: FontChoice,
    gestures: Recognizer,
    motion: Motion,
    /// Pages rendered once at the start of a swipe and slid around until
    /// it ends, so a swipe never waits on a render.
    snapshots: HashMap<usize, Canvas>,
    /// The page a settle brings in when it is not the neighbour: a tap on
    /// a critical band going to a page further that way (`go_band`).
    landing: Option<usize>,
    /// Monotonic time of the last animation step.
    stepped_at: Option<f64>,
    /// The latest monotonic time seen, from `tick`, a frame or a touch.
    now: f64,
    /// The picture must be redrawn on the next `frame` call.
    dirty: bool,
    /// The minute last drawn, for pages with a clock.
    drawn_minute: Option<i64>,
    /// What a finger rests on, if a tap there would act. Drawn lit.
    pressed: Option<Lit>,
    /// What only the caller can carry out, collected by `take_effects`.
    effects: Vec<Effect>,
    /// A finger on a slider. While set, touches go to the slider and not
    /// to the gesture recognizer, so a slider's drag is never a swipe.
    slide: Option<Slide>,
    /// The last value of each `run` slider with no signal to show, by
    /// (row, zone).
    last_set: HashMap<(Row, usize), f32>,
    /// The takeover covering the page, if any.
    cover: Option<Cover>,
    /// Where the finger on the strip landed, until it lifts.
    touch_start: Option<f32>,
    /// The rest of this touch, up to the lift, does nothing: a swipe
    /// dismissed something, a hold fired, or the strip changed under it.
    ignoring: bool,
    /// Readings with a critical threshold, by signal.
    watches: HashMap<String, Watch>,
    /// The readings the alarm holds, oldest first. Empty while there is
    /// no alarm.
    alarm: Vec<String>,
    /// The readings the alarm names on the strip, as last drawn, and since
    /// when each has been there. Fewer than `alarm` where they do not all
    /// fit, or one has just come.
    alarm_named: Vec<(String, f64)>,
    /// The readings the finger on the strip answers for: those the alarm
    /// had been naming for `ALARM_SEEN` when it landed.
    alarm_seen: Vec<String>,
    /// When the alarm was last drawn, for its breathing.
    breathed_at: Option<f64>,
    /// A takeover fading in or out.
    fade: Option<Fade>,
    /// When the track's title last changed: it scrolls once if it is too
    /// long to fit. Cleared once the scroll is over.
    marquee_at: Option<f64>,
    /// The last touch, or the first frame: idle dimming counts from here.
    active_at: Option<f64>,
    /// The brightness the last frame was drawn at.
    drawn_dim: f32,
    /// The last frame was drawn with the weather stale.
    drawn_stale: bool,
    /// Each page's trouble as the last frame's markers showed it.
    drawn_marks: Vec<Severity>,
    /// The news article showing when the finger on the strip landed: what
    /// a `news = "open"` action opens.
    landing_link: Option<String>,
    /// Artwork handed over with `Input::Art`, newest last: the track's
    /// and at most a few before it, so a key that arrives just after its
    /// pixels, or a track skipped back to, still finds them.
    art: Vec<Arc<Art>>,
    /// The store's layouts and the one on the strip (`Input::Layouts`).
    layouts: Vec<String>,
    layout: Option<usize>,
    /// The layout picker, from the still finger arming (or the slide)
    /// until a tap switches or closes it, or it goes quiet.
    picker: Option<Picker>,
    /// The layout the picker asked for, until `Input::Layouts` says it is
    /// on the strip.
    switching: Option<String>,
    /// The new layout's name after a switch from the strip, or the page's
    /// after a swipe.
    named: Option<Named>,
    /// What touches asked for lately that may yet fail (`ask`).
    asked: Vec<Asked>,
    /// One that did, waiting for a free strip to say so (`offer_failed`).
    failed: Option<Asked>,
    /// The touch began on the key beside what could not be done (`mend`).
    mending: bool,
    /// The session locked or the displays asleep (`Input::Presence`).
    presence: Presence,
    /// The critical bands as laid out, and the page they were laid out
    /// for (`sync_bands`): a change waits for the finger to lift.
    bands: (usize, Bands),
    /// Each reading critical on a page, by page and signal, as last
    /// followed (`follow_crit`): `None` while it is, then when it came
    /// back under. A band stays `ALARM_CLEARS` after its reading came
    /// back, so a reading hovering at its limit does not put the band up
    /// and down; kept per reading, so a hold never counts a reading the
    /// page shown has in view (`bands_of`).
    crit: HashMap<(usize, String), Option<f64>>,
    /// The readings a band has stood for that the strip has named beside
    /// it (`offer_crit_name`), by signal: each is named once while it is
    /// critical or held (kept while it is in `crit`), never again until
    /// its band has gone.
    crit_named: Vec<String>,
    /// What the owner has learned of the strip (`Input::Learning`).
    learning: Learning,
    /// When a finger last lifted off the strip: the layout hint waits for
    /// a calm moment after it.
    lifted_at: Option<f64>,
    /// When the layout hint last came up, read or not (`HINT_AGAIN`).
    hint_shown: Option<f64>,
    /// The wall clock as `frame` was last given it, in seconds of Unix
    /// time, and the monotonic time it was given with (`wall`).
    wall: Option<(i64, f64)>,
}

/// Artwork kept by the engine: what `media.art` names, and a few more.
const ART_KEPT: usize = 3;

impl Engine {
    pub fn new(config: Config) -> Self {
        let font = config.settings.font;
        let theme = Theme::new(config.settings.accent);
        Self {
            renderer: Renderer::new(theme.clone(), font.load()),
            theme,
            font,
            watches: watches(&config, &HashMap::new()),
            config,
            signals: Signals::new(),
            page: 0,
            gestures: Recognizer::new(),
            motion: Motion::Still,
            snapshots: HashMap::new(),
            landing: None,
            stepped_at: None,
            now: 0.0,
            dirty: true,
            drawn_minute: None,
            pressed: None,
            effects: Vec::new(),
            slide: None,
            last_set: HashMap::new(),
            cover: None,
            touch_start: None,
            ignoring: false,
            alarm: Vec::new(),
            alarm_named: Vec::new(),
            alarm_seen: Vec::new(),
            breathed_at: None,
            fade: None,
            marquee_at: None,
            active_at: None,
            drawn_dim: 1.0,
            drawn_stale: false,
            drawn_marks: Vec::new(),
            landing_link: None,
            art: Vec::new(),
            layouts: Vec::new(),
            layout: None,
            picker: None,
            switching: None,
            named: None,
            asked: Vec::new(),
            failed: None,
            mending: false,
            presence: Presence::default(),
            bands: (usize::MAX, Bands::default()),
            crit: HashMap::new(),
            crit_named: Vec::new(),
            learning: Learning::LEARNED,
            lifted_at: None,
            hint_shown: None,
            wall: None,
        }
    }

    /// What the owner has learned of the strip, as the engine holds it.
    pub fn learning(&self) -> Learning {
        self.learning
    }

    /// What taps, holds and slides asked for since the last call, for the
    /// caller to carry out. Page changes and publishes are already done.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn signals(&self) -> &Signals {
        &self.signals
    }

    /// The artwork the `media.art` signal names, if the engine has it:
    /// what the media widget draws for the track.
    pub fn art(&self) -> Option<&Arc<Art>> {
        let Some(Value::Text(key)) = self.signals.live("media.art") else {
            return None;
        };
        self.art.iter().find(|a| !key.is_empty() && a.key() == key)
    }

    /// The theme frames are drawn with: the default one with the user's
    /// accent colour, if they chose one.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Index of the page on the strip.
    pub fn page(&self) -> usize {
        self.page
    }

    /// How many pages the layout has, for the page markers.
    pub fn page_count(&self) -> usize {
        self.config.pages.len()
    }

    /// The worst a reading on page `index` stands against its thresholds,
    /// acknowledged or not: `Crit`, `Warn` or `Ok`. Every reading on the
    /// page counts, wherever else it is drawn: whether the strip is calm
    /// enough to dim (`brightness`). What another page's marker says is
    /// `trouble_beyond`.
    pub fn page_severity(&self, index: usize) -> Severity {
        self.config.pages.get(index).map_or(Severity::Ok, |p| {
            thresholds(&p.widgets)
                .map(|(_, signal, warn, crit)| judge(&self.signals, signal, warn, crit))
                .max()
                .unwrap_or_default()
        })
    }

    /// `page_severity` of every page, in order.
    pub fn page_severities(&self) -> Vec<Severity> {
        (0..self.page_count())
            .map(|i| self.page_severity(i))
            .collect()
    }

    /// The worst a reading on page `index` stands against its thresholds,
    /// leaving out every reading drawn on page `shown` (`signals_used`,
    /// second readings too): the trouble on `index` that the page shown
    /// does not already show. What `index`'s marker, the edge flag and the
    /// critical band say with `shown` on the strip, so they point only at
    /// readings out of view: with the CPU on Home and on System, a hot CPU
    /// seen on System sends nobody to Home for it. `Ok` for `shown`
    /// itself.
    fn trouble_beyond(&self, index: usize, shown: usize) -> Severity {
        let (Some(page), Some(here)) = (self.config.pages.get(index), self.config.pages.get(shown))
        else {
            return Severity::Ok;
        };
        let drawn: Vec<&str> = signals_used(&here.widgets).collect();
        thresholds(&page.widgets)
            .filter(|(_, signal, _, _)| !drawn.contains(signal))
            .map(|(_, signal, warn, crit)| judge(&self.signals, signal, warn, crit))
            .max()
            .unwrap_or_default()
    }

    /// The name of the takeover on the strip, if one is. While the alarm
    /// is up there is none.
    pub fn takeover(&self) -> Option<&str> {
        self.cover
            .map(|c| self.config.takeovers[c.index].name.as_str())
    }

    /// The alarm, while it is up.
    pub fn alarm(&self) -> Option<Alarm> {
        let held: Vec<(&str, &Watch)> = self
            .alarm
            .iter()
            .filter_map(|s| Some((s.as_str(), self.watches.get(s)?)))
            .collect();
        // Beside others, by a name no other reading of the layout has, so
        // it is the same whichever of them are on the alarm.
        let names = (held.len() > 1).then(|| self.reading_names());
        let temperature = self.config.settings.temperature;
        let readings: Vec<AlarmReading> = held
            .iter()
            .map(|&(signal, watch)| {
                let (value, unit) = reading_text(&self.signals, signal, &self.config.settings);
                let base = match self.signals.get(signal) {
                    Some(Value::Number(_, u)) => *u,
                    _ => Unit::None,
                };
                let (limit, limit_unit) = format_number(watch.crit, base, temperature);
                AlarmReading {
                    signal: signal.to_string(),
                    label: names
                        .as_ref()
                        .and_then(|n| n.get(signal).cloned())
                        .unwrap_or_else(|| watch.label.clone()),
                    value: value + &unit,
                    limit: limit + &limit_unit,
                    icon: watch.icon,
                    hot: base == Unit::Celsius,
                    under: !watch.critical,
                }
            })
            .collect();
        (!readings.is_empty()).then(|| Alarm {
            readings,
            ok: alarm_ok(),
        })
    }

    /// The names of the readings that can raise the alarm, by signal, no
    /// two alike (`told_apart`).
    fn reading_names(&self) -> HashMap<&str, String> {
        let readings: Vec<(&str, &str)> = self
            .watches
            .iter()
            .map(|(signal, w)| (signal.as_str(), w.label.trim()))
            .collect();
        let signals = readings.iter().map(|(signal, _)| *signal);
        signals.zip(told_apart(&readings)).collect()
    }

    /// The layout picker, while it is open: under the finger that opened
    /// it, and after the lift until a tap switches or closes it, or it
    /// goes quiet.
    pub fn picker(&self) -> Option<&Picker> {
        self.picker.as_ref()
    }

    /// The long press under the finger, while one is on its way or armed
    /// and waiting for the lift. Measured at the latest time the engine
    /// has seen.
    pub fn hold(&self) -> Option<Hold> {
        if self.ignoring
            || self.presence.away()
            || !self.alarm.is_empty()
            || self.motion != Motion::Still
            || self.picker.is_some()
        {
            return None;
        }
        let (x, start) = self.gestures.holding()?;
        let (row, zone) = self.hit(x)?;
        // A transport key's long press is a slow tap, with nothing to fill.
        if self.part_at(row, zone, x).is_some_and(|(_, key)| key) {
            return None;
        }
        self.hold_of(&self.widgets(row)[zone])?;
        Some(Hold {
            zone: self.zone_span(row, zone),
            x,
            progress: ((self.now - start) / LONG_PRESS).clamp(0.0, 1.0) as f32,
        })
    }

    /// True while frames are due as fast as the device takes them: a page
    /// springing into place, a long press filling (not once it is full), a
    /// takeover or a layout's name fading in or out, a long title
    /// scrolling.
    pub fn animating(&self) -> bool {
        if self.presence.away() {
            return false;
        }
        matches!(self.motion, Motion::Settle { .. })
            || self.hold().is_some_and(|h| h.progress < 1.0)
            || self.fade.is_some()
            || self.named.as_ref().is_some_and(|n| n.moving(self.now))
            || self
                .picker
                .as_ref()
                .and_then(|p| p.ease)
                .is_some_and(|e| e.moving(self.now))
            || (self.marquee_at.is_some() && self.alarm.is_empty())
    }

    /// The page is moving: under a finger, or springing into place.
    pub fn page_moving(&self) -> bool {
        self.motion != Motion::Still || self.slide.is_some()
    }

    /// The page markers as the strip shows them.
    pub fn markers(&self) -> Vec<Marker> {
        self.markers_at(self.page)
    }

    /// The page markers as they are with `page` on the strip: each other
    /// page's trouble out of view (`trouble_beyond`).
    fn markers_at(&self, page: usize) -> Vec<Marker> {
        (0..self.page_count())
            .map(|i| Marker {
                current: i == page,
                severity: self.trouble_beyond(i, page),
            })
            .collect()
    }

    /// The critical bands page `page` would show on the strip now: one at
    /// each end with a page that way holding a critical reading `page`
    /// does not draw, or one that held it less than `ALARM_CLEARS` ago
    /// (the alarm's own time to clear), so a reading hovering at its
    /// limit does not reflow the end card each time it crosses. The hold
    /// is a reading's, so it too leaves out the readings `page` draws:
    /// it never puts up a band for a reading in view.
    fn bands_of(&self, page: usize) -> Bands {
        Bands::of(&self.crit_marks(page))
    }

    /// The page markers with `page` on the strip (`markers_at`), each page
    /// that way holding a critical reading out of view, or holding one
    /// back under for less than `ALARM_CLEARS`, marked `Crit`: what the
    /// critical bands stand for (`bands_of`) and where a tap on one goes
    /// (`band_target`).
    fn crit_marks(&self, page: usize) -> Vec<Marker> {
        let mut marks = self.markers_at(page);
        let drawn: Vec<&str> = self
            .config
            .pages
            .get(page)
            .map(|p| signals_used(&p.widgets).collect())
            .unwrap_or_default();
        for ((p, signal), fell) in &self.crit {
            let held = fell.is_some_and(|t| self.now - t < ALARM_CLEARS);
            if held
                && *p != page
                && !drawn.contains(&signal.as_str())
                && let Some(m) = marks.get_mut(*p)
            {
                m.severity = Severity::Crit;
            }
        }
        marks
    }

    /// The critical band under panel x, as laid out on the strip: `Some`
    /// with whether it is the right one, for the band's columns and the
    /// gap beside it (all of `Bands::lane`'s outside, which no zone
    /// takes), `None` anywhere else.
    fn band_at(&self, x: f32) -> Option<bool> {
        let bands = self.bands();
        let lane = bands.lane();
        if bands.left && x < lane.start as f32 {
            Some(false)
        } else if bands.right && x >= lane.end as f32 {
            Some(true)
        } else {
            None
        }
    }

    /// Where a tap on a band goes: the page it stands for with the page
    /// shown on the strip (`band_page`).
    fn band_target(&self, right: bool) -> Option<usize> {
        self.band_page(self.page, right)
    }

    /// The page a band stands for with `page` on the strip: the nearest
    /// that way (the right one's, or the left) holding a critical reading
    /// `page` does not draw, its hold included (`crit_marks`).
    fn band_page(&self, page: usize, right: bool) -> Option<usize> {
        let marks = self.crit_marks(page);
        let crit = |i: &usize| marks[*i].severity == Severity::Crit;
        if right {
            (page + 1..marks.len()).find(crit)
        } else {
            (0..page.min(marks.len())).rev().find(crit)
        }
    }

    /// The reading each band stands for with `page` on the strip: one on
    /// the page a tap on it shows (`band_page`), so the name says where
    /// the tap leads. On that page, the first critical reading `page` does
    /// not draw, in the page's order (left to right, a card's first
    /// reading before its second), else the first held under
    /// `ALARM_CLEARS` after coming back: one critical now before one on
    /// its way back, and a fixed order, so two readings trading places do
    /// not swap it. Named as its card names it (`card_name`), memory
    /// "RAM" as a narrow card names it unless the owner named the card; a
    /// second reading by its card's name and its `second_label` ("GPU
    /// load"), as the alarm names it. Its number as the card writes it.
    fn band_names(&self, page: usize) -> BandNames {
        let drawn: Vec<&str> = self
            .config
            .pages
            .get(page)
            .map(|p| signals_used(&p.widgets).collect())
            .unwrap_or_default();
        let named = |right: bool| {
            let p = self.band_page(page, right)?;
            let there = self.config.pages.get(p)?;
            let out: Vec<_> = thresholds(&there.widgets)
                .filter(|(_, signal, _, _)| !drawn.contains(signal))
                .collect();
            let now = out.iter().find(|(_, signal, warn, crit)| {
                judge(&self.signals, signal, *warn, *crit) == Severity::Crit
            });
            let held = || {
                out.iter().find(|(_, signal, _, _)| {
                    self.crit
                        .get(&(p, signal.to_string()))
                        .copied()
                        .flatten()
                        .is_some_and(|t| self.now - t < ALARM_CLEARS)
                })
            };
            let (widget, signal, _, _) = now.or_else(held)?;
            let Widget::Value {
                label,
                signal: first,
                second_label,
                ..
            } = widget
            else {
                return None;
            };
            let card = card_name(label, first);
            let name = if signal == first {
                card
            } else {
                match second_label.as_deref().map(str::trim) {
                    Some(second) if !second.is_empty() => format!("{card} {second}"),
                    _ => card,
                }
            };
            let (value, unit) = reading_text(&self.signals, signal, &self.config.settings);
            Some(BandReading {
                signal: signal.to_string(),
                icon: watch_icon(widget, signal, signal == first),
                name,
                value,
                unit,
                page: there.name.trim().to_string(),
                critical: self.critical_now(signal),
            })
        };
        BandNames {
            left: named(false),
            right: named(true),
        }
    }

    /// The reading is critical on a page now, not only held after coming
    /// back under (`follow_crit`).
    fn critical_now(&self, signal: &str) -> bool {
        self.crit
            .iter()
            .any(|((_, s), fell)| s == signal && fell.is_none())
    }

    /// The name card has something true to say of the reading: it is
    /// critical, or back under with a number to say so with. One whose
    /// source has gone has neither: its last number is not one it came
    /// back to.
    fn can_name(&self, signal: &str) -> bool {
        self.critical_now(signal) || matches!(self.signals.live(signal), Some(Value::Number(..)))
    }

    /// What `bands` stand for that the strip has not named beside them yet
    /// (`crit_named`): only a side with a band. A reading two bands stand
    /// for (on pages either way) is named once, on the side of the nearer
    /// page (the right, at a tie).
    fn crit_names_due(&self, bands: Bands) -> BandNames {
        let mut names = self.band_names(self.page);
        let new = |r: &Option<BandReading>, on: bool| {
            on && r
                .as_ref()
                .is_some_and(|r| !self.crit_named.contains(&r.signal) && self.can_name(&r.signal))
        };
        if !new(&names.left, bands.left) {
            names.left = None;
        }
        if !new(&names.right, bands.right) {
            names.right = None;
        }
        if let (Some(l), Some(r)) = (&names.left, &names.right)
            && l.signal == r.signal
        {
            let left = self.band_page(self.page, false).unwrap_or(0);
            let right = self.band_page(self.page, true).unwrap_or(usize::MAX);
            if self.page - left < right - self.page {
                names.right = None;
            } else {
                names.left = None;
            }
        }
        names
    }

    /// Names on the name card, for a moment (`MS_CRIT_NAME`), the
    /// readings bands on the strip have come to stand for and the strip
    /// has not named beside them yet: as a band first stands for a
    /// reading (the alarm answered, a band brought back), or comes to
    /// stand for another. At once, not at a calm moment: right after OK
    /// the owner is looking, and the band should not stand anonymous
    /// meanwhile. Only on a free strip: nothing else on the name card
    /// (a page's name after a swipe goes first, so they follow one
    /// another), no takeover, no picker, no alarm, no finger, the page
    /// still and its bands laid out, someone at an unlocked screen (a
    /// locked strip names nothing: it waits for the unlock). Named once
    /// it shows, read or not: a touch ends it, and it never comes back
    /// for that reading until its band has gone (`crit_named`).
    fn offer_crit_name(&mut self) {
        if !self.free_for_crit_name() || self.bands.0 != self.page {
            return;
        }
        // The bands as laid out on the strip: the one beside the card.
        let names = self.crit_names_due(self.bands());
        if names.is_empty() {
            return;
        }
        self.crit_named.extend(names.signals().map(str::to_string));
        let mut named = Named::new(NameKind::Crit, String::new(), self.now);
        named.crit = names;
        self.named = Some(named);
        self.dirty = true;
    }

    /// Nothing stands in the way of naming a band's reading
    /// (`offer_crit_name`), but perhaps the bands' layout, which the next
    /// frame brings up to date.
    fn free_for_crit_name(&self) -> bool {
        self.free_for_failed() && self.cover.is_none() && self.fade.is_none()
    }

    /// Nothing stands in the way of saying what could not be done: no
    /// other name on the card, no picker, no alarm, no finger, the page
    /// still, someone at an unlocked screen. A takeover does not: the key
    /// may be on it, and the volume's leaves by itself.
    fn free_for_failed(&self) -> bool {
        self.named.is_none()
            && self.picker.is_none()
            && self.switching.is_none()
            && self.alarm.is_empty()
            && !self.ignoring
            && self.touch_start.is_none()
            && !self.gestures.pressed()
            && self.slide.is_none()
            && self.motion == Motion::Still
            && !self.presence.away()
    }

    /// A band's reading is waiting to be named and nothing is in the way:
    /// the next frame lays the bands out (no finger is down) and names it.
    fn crit_name_waiting(&self) -> bool {
        self.free_for_crit_name() && !self.crit_names_due(self.bands_of(self.page)).is_empty()
    }

    /// Asks the caller for what a touch wants, and remembers what to say
    /// if it cannot be done; `from` is what was touched. Only a card's own
    /// action can be mended in its settings: not the settings window
    /// itself, nor an article that does not open.
    fn ask(&mut self, effect: Effect, from: Touched) {
        let now = self.now;
        self.asked.retain(|a| now - a.at <= FAILED_STALE);
        if let Some(words) = failed_words(&effect, from.label.as_deref()) {
            let mend = matches!(effect, Effect::Act(_)).then_some(from.card);
            self.asked.push(Asked {
                effect: effect.clone(),
                words,
                mend: mend.flatten(),
                at: now,
            });
        }
        self.effects.push(effect);
    }

    /// Says on the name card that what a touch asked for could not be done
    /// (`Input::Failed`): at once if the strip is free
    /// (`free_for_failed`), after a critical reading's name, else as soon
    /// as it is; dropped once `FAILED_STALE` has passed since the touch.
    /// The caller has logged it either way.
    fn offer_failed(&mut self) {
        if self
            .failed
            .as_ref()
            .is_some_and(|f| self.now - f.at > FAILED_STALE)
        {
            self.failed = None;
        }
        if self.free_for_failed()
            && let Some(failed) = self.failed.take()
        {
            let mut named = Named::new(NameKind::Failed, failed.words, self.now);
            if failed.mend.is_some() {
                named.mend = failed.mend;
                named.stay = seconds(theme::MS_FAILED_KEY);
            }
            self.named = Some(named);
            self.dirty = true;
        }
    }

    /// The card whose settings the key under x opens, while the name card
    /// says that its action failed (`Named::mend`). The key has the lane's
    /// right end, and all of the strip beyond it but a critical band.
    fn mend_at(&self, x: f32) -> Option<WidgetAt> {
        let named = self.named.as_ref()?;
        named.look(self.now)?;
        let bands = self.bands();
        let lane = bands.lane();
        let end = if bands.right { lane.end } else { crate::WIDTH };
        let key = (lane.end - theme::FAILED_KEY_W) as f32..end as f32;
        named.mend.filter(|_| key.contains(&x))
    }

    /// The readings named on the name card, with their numbers now, and
    /// whether each is still critical. One whose source has gone is left
    /// out (`can_name`).
    fn crit_names_now(&self, names: &BandNames) -> BandNames {
        let now = |r: &Option<BandReading>| {
            r.as_ref().filter(|r| self.can_name(&r.signal)).map(|r| {
                let (value, unit) = reading_text(&self.signals, &r.signal, &self.config.settings);
                BandReading {
                    value,
                    unit,
                    critical: self.critical_now(&r.signal),
                    ..r.clone()
                }
            })
        };
        BandNames {
            left: now(&names.left),
            right: now(&names.right),
        }
    }

    /// The name card names bands' readings, and the source of each has
    /// gone.
    fn nothing_to_name(&self, n: &Named) -> bool {
        n.kind == NameKind::Crit && self.crit_names_now(&n.crit).is_empty()
    }

    /// The bands' readings named on the name card go at once: the strip
    /// shows another page, or a takeover comes up over it.
    fn end_crit_name(&mut self) {
        if self
            .named
            .as_ref()
            .is_some_and(|n| n.kind == NameKind::Crit)
        {
            self.named = None;
            self.dirty = true;
        }
    }

    /// A tap on a critical band: the page it stands for comes in the way
    /// a swipe brings a page, sliding from that side on the page spring,
    /// though it may be further than the next page. Only from a still
    /// strip; a takeover goes, as a swipe puts one away.
    fn go_band(&mut self, right: bool) {
        if self.motion != Motion::Still {
            return;
        }
        let Some(target) = self.band_target(right) else {
            return;
        };
        self.uncover();
        self.pressed = None;
        self.marquee_at = None;
        self.snapshots.clear();
        self.landing = Some(target);
        self.motion = Motion::Settle {
            offset: 0.0,
            velocity: 0.0,
            target: if right { -WIDTH } else { WIDTH },
        };
        self.stepped_at = None;
        self.dirty = true;
    }

    /// Notes each reading that has stopped being critical on a page, and
    /// when, for its band's hold (`bands_of`); a hold that has run out is
    /// forgotten.
    fn follow_crit(&mut self) {
        let crit: Vec<(usize, String)> = self
            .config
            .pages
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                thresholds(&p.widgets)
                    .filter(|(_, signal, warn, crit)| {
                        judge(&self.signals, signal, *warn, *crit) == Severity::Crit
                    })
                    .map(move |(_, signal, _, _)| (i, signal.to_string()))
            })
            .collect();
        let now = self.now;
        for (key, fell) in &mut self.crit {
            if fell.is_none() && !crit.contains(key) {
                *fell = Some(now);
            }
        }
        self.crit
            .retain(|_, fell| fell.is_none_or(|t| now - t < ALARM_CLEARS));
        // A reading no longer critical nor held has had its band go: named
        // again when it next has one. Before the readings critical now go
        // in, so one whose hold ran out unnoticed (no reading since) is
        // forgotten first.
        let held = &self.crit;
        self.crit_named
            .retain(|signal| held.keys().any(|(_, s)| s == signal));
        for key in crit {
            self.crit.insert(key, None);
        }
    }

    /// The critical bands on the strip: as last laid out for the page
    /// shown (`sync_bands`), else as they are now.
    fn bands(&self) -> Bands {
        match self.bands {
            (page, bands) if page == self.page => bands,
            _ => self.bands_of(self.page),
        }
    }

    /// The bands a row is laid out around: the page shown's (and its
    /// takeovers'), or, for another page slid into view, its own.
    fn bands_for(&self, row: Row) -> Bands {
        match row {
            Row::Page(p) if p != self.page => self.bands_of(p),
            _ => self.bands(),
        }
    }

    /// Lays the bands out anew when a reading has gone critical or come
    /// back from it, so the end card narrows or widens. Not while a
    /// finger is on the strip, nor while a page slides: a key or a slider
    /// is never moved under a finger. The lift (or the next frame after
    /// it) does it. A page newly shown takes its own at once.
    fn sync_bands(&mut self) {
        let want = self.bands_of(self.page);
        let (page, shown) = self.bands;
        let busy = self.touch_start.is_some()
            || self.gestures.pressed()
            || self.slide.is_some()
            || self.motion != Motion::Still;
        if page == self.page && (shown == want || busy) {
            return;
        }
        self.bands = (self.page, want);
        if shown != want {
            self.dirty = true;
            self.snapshots.clear();
        }
    }

    /// Whether anyone is at the screen, as last reported.
    pub fn presence(&self) -> Presence {
        self.presence
    }

    /// How bright the strip is drawn, 0–1, as `theme::dimmed` takes it:
    /// the brightness setting, times the night dim (the layout's `night`
    /// hours) or the idle dim (after `IDLE_DIM_AFTER_S` with no touch and
    /// no reading at warning or worse, and always while the session is
    /// locked), whichever is lower, and never under `DIM_FLOOR`. Something
    /// come up over the page is at the brightness setting alone, and the
    /// alarm at full.
    pub fn brightness(&self, now: &Zoned) -> f32 {
        if !self.alarm.is_empty() {
            return 1.0;
        }
        let level = self.level();
        // A page's name is the page's: it dims with it, so a swipe at
        // night does not light the strip up.
        // A band's reading named is trouble: at the brightness setting,
        // as the band is, never dimmed further. What could not be done
        // answers a touch, and must be seen.
        let named = self.named.as_ref().is_some_and(|n| {
            matches!(n.kind, NameKind::Layout | NameKind::Crit | NameKind::Failed)
        });
        if self.cover.is_some() || self.picker.is_some() || named {
            return level;
        }
        let settings = &self.config.settings;
        let mut k: f32 = 1.0;
        if let Some(night) = &settings.night {
            let minute = i32::from(now.hour()) * 60 + i32::from(now.minute());
            if night.contains(minute as u32) {
                k = k.min(theme::NIGHT_DIM);
            }
        }
        let idle = self
            .active_at
            .is_some_and(|t| self.now - t >= f64::from(theme::IDLE_DIM_AFTER_S));
        let calm = self.page_severities().iter().all(|s| *s == Severity::Ok);
        if (settings.idle_dim && idle && calm) || self.presence.locked {
            k = k.min(theme::IDLE_DIM);
        }
        (level * k).max(theme::DIM_FLOOR)
    }

    /// The brightness setting, 0–1: what a warning or critical card, and
    /// anything come up over the page, are drawn at. Idle and night never
    /// dim them further.
    pub fn level(&self) -> f32 {
        if !self.alarm.is_empty() {
            return 1.0;
        }
        f32::from(self.config.settings.brightness) / 100.0
    }

    /// Moves the engine's clock to `mono` (monotonic seconds, the touch
    /// clock) and fires what is due by then: a long press held to its
    /// threshold arms, an alarm whose reading has been back under long
    /// enough goes, a layout's name that has faded out goes, a held page
    /// name that stood its time counts as learned.
    /// `frame` and touches do this too; the daemon calls it on every wake.
    pub fn tick(&mut self, mono: f64) {
        self.now = self.now.max(mono);
        self.expire_alarm();
        self.check_hint();
        self.learn();
        self.offer_hint();
        if self
            .named
            .as_ref()
            .is_some_and(|n| n.look(self.now).is_none() || self.nothing_to_name(n))
        {
            self.named = None;
            self.dirty = true;
        }
        self.run_picker();
        if let Some(gesture) = self.gestures.tick(self.now) {
            self.gesture(gesture);
        }
    }

    pub fn handle(&mut self, input: Input) {
        match input {
            Input::Signal(name, value) => {
                self.expire_alarm();
                let visible = self.visible(&name);
                let on_page =
                    signals_used(&self.config.pages[self.page].widgets).any(|s| s == name);
                // A change, not a first reading: the daemon starting up,
                // or a source coming back, is not news.
                let old = self.signals.get(&name).cloned();
                let back = self.signals.lost_at(&name).is_some();
                let changed = !back && old.as_ref().is_some_and(|old| *old != value);
                let blank = matches!(&value, Value::Text(t) if t.trim().is_empty());
                let new_title = name == "media.title" && !blank && old.as_ref() != Some(&value);
                self.signals.set_at(&name, value, self.now);
                self.dirty |= visible;
                self.watch(&name);
                self.follow_crit();
                if changed && !blank && !on_page {
                    self.take_over(&name, old.as_ref());
                }
                // A new title scrolls once, if it is too long to fit.
                if new_title && self.visible(&name) {
                    self.marquee_at = Some(self.now);
                }
            }
            Input::Forget(name) => {
                let visible = self.visible(&name);
                self.dirty |= visible;
                self.signals.forget(&name, self.now);
                self.follow_crit();
                // No data is not critical; it comes back as a first reading.
                if let Some(w) = self.watches.get_mut(&name) {
                    w.critical = false;
                    w.below_since = None;
                }
                if self.alarm.contains(&name) {
                    self.alarm.retain(|s| *s != name);
                    self.alarm_changed();
                }
            }
            Input::Art(art) => {
                self.art.retain(|a| a.key() != art.key());
                self.art.push(art);
                if self.art.len() > ART_KEPT {
                    // The oldest goes, unless it is the one on show.
                    let shown = self.art().map(|a| a.key().to_string());
                    if let Some(i) = self
                        .art
                        .iter()
                        .position(|a| Some(a.key()) != shown.as_deref())
                    {
                        self.art.remove(i);
                    }
                }
                if self.art().is_some() {
                    self.dirty |= self.visible("media.art");
                }
            }
            Input::Touch { down, x, at } => self.touch(down, x, at),
            Input::ShowPage(i) => self.go_to(i),
            Input::Step(delta) => {
                let last = self.config.pages.len() - 1;
                let target = self.page.saturating_add_signed(delta as isize).min(last);
                self.go_to(target);
            }
            Input::Config(config) => self.reload(*config),
            Input::ShowTakeover { name, seconds } => {
                let Some(index) = self.config.takeovers.iter().position(|t| t.name == name) else {
                    return;
                };
                let busy = self.gestures.pressed()
                    || self.slide.is_some()
                    || self.motion != Motion::Still
                    || self.picker.is_some();
                let same = self.cover.is_some_and(|c| c.index == index);
                if (busy && !same) || !self.alarm.is_empty() || self.presence.away() {
                    return;
                }
                self.cover = Some(Cover {
                    index,
                    until: None,
                    lease: Some(seconds),
                    from: None,
                });
                if !same {
                    self.fade_in(index);
                }
            }
            Input::EndTakeover => self.fade_out(),
            Input::Acknowledge => self.acknowledge(),
            Input::Redraw => self.dirty = true,
            Input::Layouts { names, current } => {
                let now_on = current.and_then(|i| names.get(i));
                let switched = self.switching.take().filter(|n| Some(n) == now_on);
                // The layouts changed under an open picker (the window
                // switched or renamed one): what it offers is out of date,
                // so it closes.
                if self
                    .picker
                    .as_ref()
                    .is_some_and(|p| p.names != names || Some(p.current) != current)
                {
                    self.picker = None;
                    self.dirty = true;
                }
                self.layouts = names;
                self.layout = current;
                // The switch the picker asked for is done: the new layout
                // from its first page, its name shown for a moment. Not
                // under a finger: a touch made while a tapped card
                // confirmed sent the switch at once, and a touch ends the
                // name anyway.
                if let Some(name) = switched {
                    self.go_to(0);
                    if !self.gestures.pressed() && self.slide.is_none() && !self.presence.away() {
                        // Put up as the row closed, it stands on: its time
                        // starts now, so waiting for the switch eats none
                        // of it. Ended by a touch meanwhile, it fades in.
                        let standing = self
                            .named
                            .as_ref()
                            .is_some_and(|n| n.kind == NameKind::Layout && n.name == name);
                        self.named = Some(if standing {
                            Named::standing(NameKind::Layout, name, self.now)
                        } else {
                            Named::new(NameKind::Layout, name, self.now)
                        });
                    }
                    self.dirty = true;
                }
            }
            Input::Presence(presence) => self.presence_changed(presence),
            Input::Learning(learning) => self.learning = learning,
            Input::Failed(effect) => {
                if let Some(i) = self.asked.iter().position(|a| a.effect == effect) {
                    self.failed = Some(self.asked.remove(i));
                }
            }
        }
    }

    /// A name the owner learns from (a held page name) that has stood its
    /// whole time counts: the caller is told, to keep it. One a touch
    /// ended sooner was not read, and does not.
    fn learn(&mut self) {
        let now = self.now;
        let Some(n) = self
            .named
            .as_mut()
            .filter(|n| n.lesson && now >= n.fades_at())
        else {
            return;
        };
        n.lesson = false;
        match n.kind {
            NameKind::Page => {
                self.learning.page_names = self.learning.page_names.saturating_add(1);
            }
            NameKind::Hint => {
                self.learning.layout_hints = self.learning.layout_hints.saturating_add(1);
                self.learning.hinted_at = self.wall();
            }
            NameKind::Layout | NameKind::Crit | NameKind::Failed => return,
        }
        self.effects.push(Effect::Learned(self.learning));
    }

    /// The owner knows how to reach the layouts: they opened the picker,
    /// so the hint never shows again.
    fn learned_layouts(&mut self) {
        if !self.learning.picker_opened {
            self.learning.picker_opened = true;
            self.effects.push(Effect::Learned(self.learning));
        }
    }

    /// The wall clock now, in seconds of Unix time, carried on from the
    /// last `frame`: a tick is given monotonic time alone. `None` until
    /// the first frame.
    fn wall(&self) -> Option<i64> {
        self.wall
            .map(|(wall, mono)| wall + (self.now - mono).max(0.0) as i64)
    }

    /// The layout hint, true of the page on the strip: "Hold anywhere"
    /// where a hold opens the picker all along it, else the first card, by
    /// name, that opens it wherever it is held. A finger is asked for the
    /// same things a hold is (`holds_at`, and `slider_at`, since a slider
    /// takes its touches first), every `HINT_STEP` pixels. `None` on a page
    /// with no such card (Music: a slider, and a card with keys on it): the
    /// hint waits for another page.
    fn layout_hint(&self) -> Option<String> {
        let opens = |span: Range<u32>| {
            span.step_by(HINT_STEP)
                .all(|x| self.slider_at(x as f32).is_none() && !self.holds_at(x as f32))
        };
        if opens(0..crate::WIDTH) {
            // Translators: shown now and then across the strip, when a
            // second layout exists and the owner has never opened the
            // layout picker: holding a finger still anywhere on the page
            // opens it. Keep it short (about 40 characters fit).
            return Some(tr!("Hold anywhere for layouts").into());
        }
        let row = Row::Page(self.page);
        self.widgets(row).iter().enumerate().find_map(|(i, w)| {
            let hint = match w {
                // Translators: as "Hold anywhere for layouts", on a page
                // where some cards do something else when held: the clock is
                // one that opens the layout picker.
                Widget::Clock { .. } => tr!("Hold the clock for layouts").to_string(),
                // Translators: likewise; {name} is what a card calls
                // itself: "CPU", "Weather", "Browser".
                _ => tr!("Hold {name} for layouts", name = in_sentence(&own_name(w)?)),
            };
            opens(self.zone_span(row, i)).then_some(hint)
        })
    }

    /// The layout hint is due: two layouts or more, an owner who has never
    /// opened the picker, long enough since it last stood
    /// (`Learning::hint_due`) and since it last came up (`HINT_AGAIN`),
    /// and between `HINT_CALM` and `HINT_LATE` after a finger last lifted.
    /// `None` when it is not.
    fn hint_due(&self) -> Option<f64> {
        let lifted = self.lifted_at?;
        let waiting = self.layouts.len() >= 2
            && self.layout.is_some()
            && self.learning.hint_due(self.wall()?)
            && self.hint_shown.is_none_or(|t| self.now >= t + HINT_AGAIN);
        (waiting && self.now < lifted + HINT_LATE).then_some(lifted + HINT_CALM)
    }

    /// Shows the layout hint at a calm moment after a touch: nothing else
    /// over the page or on its way (a takeover, a name, the picker, a
    /// switch, the alarm), no finger on the strip, the page still, someone
    /// at the screen, and no reading critical anywhere; and only on a page
    /// it can say something true of (`layout_hint`). It is a name of
    /// its own kind: the same card, a touch ends it, and it counts as seen
    /// only once it has stood its whole time (`learn`).
    fn offer_hint(&mut self) {
        let Some(at) = self.hint_due() else {
            return;
        };
        let calm = self.now >= at
            && self.named.is_none()
            && self.failed.is_none()
            && self.cover.is_none()
            && self.fade.is_none()
            && self.picker.is_none()
            && self.switching.is_none()
            && self.alarm.is_empty()
            && !self.gestures.pressed()
            && self.slide.is_none()
            && self.motion == Motion::Still
            && !self.presence.away()
            && !self.page_severities().contains(&Severity::Crit);
        if !calm {
            return;
        }
        let Some(hint) = self.layout_hint() else {
            return;
        };
        let mut hint = Named::new(NameKind::Hint, hint, self.now);
        hint.lesson = true;
        self.named = Some(hint);
        self.hint_shown = Some(self.now);
        self.dirty = true;
    }

    /// The layout hint goes at once if it is no longer true of what is on
    /// the strip: another page, an edited layout, a first headline.
    fn check_hint(&mut self) {
        if let Some(n) = self.named.as_ref().filter(|n| n.kind == NameKind::Hint)
            && self.layout_hint().as_ref() != Some(&n.name)
        {
            self.end_name();
        }
    }

    /// The session locked or unlocked, the displays slept or woke. Going
    /// away, the strip lets go of everything on it, as for the alarm: a
    /// takeover goes, a moving page lands, the picker closes without
    /// switching, and the touch under way does nothing more. Coming back,
    /// the page is where it was, and bright: someone is there.
    fn presence_changed(&mut self, presence: Presence) {
        if presence == self.presence {
            return;
        }
        let was_away = self.presence.away();
        self.presence = presence;
        self.dirty = true;
        if presence.away() && !was_away {
            let touching = self.gestures.pressed() || self.slide.is_some();
            self.uncover();
            if let Motion::Settle { .. } = self.motion {
                self.finish_settle();
            }
            self.motion = Motion::Still;
            self.snapshots.clear();
            self.slide = None;
            self.pressed = None;
            self.picker = None;
            self.named = None;
            self.marquee_at = None;
            self.ignoring |= touching;
        } else if !presence.away() && was_away {
            self.active_at = Some(self.now);
        }
    }

    /// The new frame, if the picture changed since the last one. `mono` is
    /// monotonic time in seconds, on the same clock as touch samples.
    pub fn frame(&mut self, now: &Zoned, mono: f64) -> Option<Canvas> {
        self.wall = Some((now.timestamp().as_second(), mono));
        self.tick(mono);
        self.sync_bands();
        self.offer_crit_name();
        self.offer_failed();
        self.active_at.get_or_insert(self.now);
        if self.motion != Motion::Still {
            self.step(mono);
        }
        if let Some(offset) = self.offset() {
            return Some(self.slide(offset, now));
        }
        if let Some(alarm) = self.alarm() {
            let breathe_due = self.breathed_at.is_none_or(|t| mono - t >= BREATHE_STEP);
            if !self.dirty && !breathe_due {
                return None;
            }
            self.dirty = false;
            self.drawn_minute = None;
            self.breathed_at = Some(mono);
            let lit = self.pressed == Some(Lit::AlarmOk);
            let views: Vec<AlarmView> = alarm.readings.iter().map(AlarmReading::view).collect();
            let (canvas, named) = self.renderer.render_alarm(&views, lit, breathe(mono));
            // What the strip now names, for what a finger on it answers.
            let before = std::mem::take(&mut self.alarm_named);
            let since = |signal: &str| {
                let had = before.iter().find(|(s, _)| s == signal);
                had.map_or(self.now, |(_, t)| *t)
            };
            self.alarm_named = alarm.readings[..named]
                .iter()
                .map(|r| (r.signal.clone(), since(&r.signal)))
                .collect();
            return Some(canvas);
        }
        if self.breathed_at.take().is_some() {
            self.dirty = true;
        }
        // Displays asleep: dark, until they wake or the alarm rises.
        if self.presence.dark {
            if !self.dirty {
                return None;
            }
            self.dirty = false;
            self.drawn_minute = None;
            return Some(Canvas::new(crate::WIDTH, crate::HEIGHT, theme::OFF));
        }
        // Locked: the time alone, nothing of the page.
        if self.presence.locked {
            let minute = Some(now.timestamp().as_second().div_euclid(60));
            let dim = self.brightness(now);
            if !self.dirty && minute == self.drawn_minute && dim == self.drawn_dim {
                return None;
            }
            let canvas = self.render_locked(now, dim);
            self.dirty = false;
            self.drawn_minute = minute;
            self.drawn_dim = dim;
            return Some(canvas);
        }
        // The picker covers the whole strip, page markers too.
        if let Some(p) = &self.picker {
            if !self.dirty {
                return None;
            }
            self.dirty = false;
            self.drawn_minute = None;
            let level = self.level();
            let lit = self.picker_lit();
            let mut canvas = self
                .renderer
                .render_picker(&p.names, p.current, lit, p.position);
            canvas.dim(level, &[], level);
            return Some(canvas);
        }
        if let Some(cover) = self.cover {
            let seconds = self.cover_seconds(&cover);
            let until = *self
                .cover
                .as_mut()
                .expect("just matched")
                .until
                .get_or_insert(mono + seconds);
            // Never pulled from under a finger.
            if mono >= until && !self.gestures.pressed() && self.slide.is_none() {
                self.fade_out();
            }
        }
        if self.fade.is_some_and(|f| f.done(self.now)) {
            self.fade = None;
            self.dirty = true;
        }
        // Trouble on another page changes its marker and flag, though no
        // reading of the page shown changed.
        let marks: Vec<Severity> = self.markers().iter().map(|m| m.severity).collect();
        if marks != self.drawn_marks {
            self.drawn_marks = marks;
            self.dirty = true;
        }
        let stale = self.weather_stale();
        if stale != self.drawn_stale {
            self.drawn_stale = stale;
            self.dirty |= self.visible("weather.temp");
        }
        let minute = (self.clock_shown() || self.config.settings.night.is_some())
            .then(|| now.timestamp().as_second().div_euclid(60));
        let dim = self.brightness(now);
        if !self.dirty && !self.animating() && minute == self.drawn_minute && dim == self.drawn_dim
        {
            return None;
        }
        let canvas = self.compose(now, dim);
        self.dirty = false;
        self.drawn_minute = minute;
        self.drawn_dim = dim;
        Some(canvas)
    }

    /// The strip's picture now: the page, the takeover over it (fading in
    /// or out), dimmed as `dim` says, with the page markers on top.
    fn compose(&mut self, now: &Zoned, dim: f32) -> Canvas {
        let marquee = self.marquee_at.map(|t| (self.now - t) as f32);
        let mut moving = false;
        let level = self.level();
        // Warning and critical cards: the brightness setting alone.
        let mut alerts = Vec::new();
        let mut canvas = match self.cover {
            Some(c) => {
                let over = Row::Takeover(c.index);
                let full = self.span(over).1 == crate::WIDTH;
                let left = self.lane(over).0;
                let top = self.render_row(over, now, marquee);
                moving |= self.renderer.moving();
                let fading = self.fade.filter(|f| !f.out && f.index == c.index);
                if full && fading.is_none() {
                    let mut strip = Canvas::new(crate::WIDTH, crate::HEIGHT, theme::GROUND);
                    strip.copy_shifted(&top, left as i32);
                    strip
                } else {
                    let mut page = self.render_row(Row::Page(self.page), now, marquee);
                    moving |= self.renderer.moving();
                    match fading {
                        Some(f) => {
                            let t = f.progress(self.now);
                            let rise = ((1.0 - t) * theme::TAKEOVER_RISE).round() as i32;
                            page.blend_from(&top, left as i32, rise, t);
                        }
                        None => page.copy_shifted(&top, left as i32),
                    }
                    page
                }
            }
            None => {
                let mut page = self.render_row(Row::Page(self.page), now, marquee);
                moving |= self.renderer.moving();
                alerts = self.renderer.alerts().to_vec();
                if let Some(f) = self.fade.filter(|f| f.out) {
                    let row = Row::Takeover(f.index);
                    let left = self.lane(row).0;
                    let top = self.render_row(row, now, None);
                    page.blend_from(&top, left as i32, 0, 1.0 - f.progress(self.now));
                }
                page
            }
        };
        if let Some((named, (alpha, rise))) = self
            .named
            .as_ref()
            .and_then(|n| Some((n.clone(), n.look(self.now)?)))
        {
            let Named {
                kind, name, crit, ..
            } = named;
            let lane = self.bands().lane();
            let top = if kind == NameKind::Crit {
                let names = self.crit_names_now(&crit);
                self.renderer.render_crit_names(&names, lane)
            } else if named.mend.is_some() {
                let lit = self.pressed == Some(Lit::Mend);
                self.renderer.render_failed(&name, lane, lit)
            } else {
                self.renderer.render_name(kind.lead(), &name, lane)
            };
            canvas.blend_from(&top, 0, rise.round() as i32, alpha);
        }
        canvas.dim(dim, &alerts, level);
        let markers = self.markers();
        let bands = self.bands();
        let stood = self.band_names(self.page);
        self.renderer.draw_bands(&mut canvas, bands, &stood, level);
        self.renderer
            .draw_markers(&mut canvas, &markers, bands, dim, level);
        if !moving {
            self.marquee_at = None;
        }
        canvas
    }

    /// The weather shown is old: no new reading for `WEATHER_STALE`.
    fn weather_stale(&self) -> bool {
        self.signals
            .heard_at("weather.temp")
            .is_some_and(|t| self.now - t > WEATHER_STALE)
    }

    /// How long until the picture changes, or a timer is due, without any
    /// input: no time at all while animating, otherwise the soonest of a
    /// takeover ending, a long press reaching its threshold, the alarm
    /// clearing, a critical band's hold running out and the next minute
    /// on a clock, or never. `mono` is as for
    /// `frame`.
    pub fn next_wait(&self, now: &Zoned, mono: f64) -> Option<Duration> {
        // An effect waiting to be carried out, such as the picker's switch
        // made by a timer that fired inside `frame`, is due now; so is a
        // band's reading waiting to be named, now that nothing is in the
        // way (a takeover finished fading out inside `frame`), and
        // something that could not be done.
        let failed_waiting = self.failed.is_some() && self.free_for_failed();
        if self.animating()
            || !self.effects.is_empty()
            || self.crit_name_waiting()
            || failed_waiting
        {
            return Some(Duration::ZERO);
        }
        let after = |at: f64| Duration::from_secs_f64((at - mono).max(0.0));
        let mut soonest: Option<Duration> = None;
        let mut sooner = |d: Duration| soonest = Some(soonest.map_or(d, |s: Duration| s.min(d)));
        if !self.alarm.is_empty() {
            let at = self.breathed_at.map_or(mono, |t| t + BREATHE_STEP);
            sooner(after(at));
        }
        if self.config.settings.idle_dim
            && let Some(t) = self.active_at
        {
            let idle_at = t + f64::from(theme::IDLE_DIM_AFTER_S);
            if idle_at > mono {
                sooner(after(idle_at));
            }
        }
        if let Some(t) = self.signals.heard_at("weather.temp")
            && t + WEATHER_STALE >= mono
            && self.visible("weather.temp")
        {
            sooner(after(t + WEATHER_STALE + 0.001));
        }
        if self.clock_shown() || self.config.settings.night.is_some() {
            let ms = now.timestamp().as_millisecond().rem_euclid(60_000);
            sooner(Duration::from_millis((60_000 - ms) as u64));
        }
        // While a finger is down the next touch sample is the wake-up, but
        // a still finger may send none before its long press is due.
        let touching = self.gestures.pressed() || self.slide.is_some();
        if let Some(c) = self.cover.filter(|_| !touching) {
            sooner(after(c.until.unwrap_or(mono + self.cover_seconds(&c))));
        }
        // A still finger arms at the threshold, hold action or not: a slide
        // after it is a hold-then-slide, not a swipe.
        if !self.gestures.armed()
            && let Some((_, start)) = self.gestures.holding()
        {
            sooner(after(start + LONG_PRESS));
        }
        // The open picker: a tapped card's switch, or with no finger on
        // the strip, its quiet time running out.
        if let Some(p) = &self.picker {
            if let Some(at) = p.confirm_at {
                sooner(after(at + seconds(theme::MS_PICKER_CONFIRM)));
            } else if let Some(t) = p.quiet_since {
                sooner(after(t + seconds(theme::MS_PICKER_QUIET)));
            }
        }
        // The layout hint's calm moment after the last lift.
        if self.named.is_none()
            && let Some(at) = self.hint_due()
            && at > mono
        {
            sooner(after(at));
        }
        // A layout's name standing still: its fade out is next.
        if let Some(n) = &self.named
            && n.fades_at() > mono
        {
            sooner(after(n.fades_at()));
        }
        for signal in &self.alarm {
            if let Some(since) = self.watches.get(signal).and_then(|w| w.below_since) {
                sooner(after(since + ALARM_CLEARS));
            }
        }
        // A critical band held after its reading came back under.
        for fell in self.crit.values().flatten() {
            if fell + ALARM_CLEARS > mono {
                sooner(after(fell + ALARM_CLEARS));
            }
        }
        soonest
    }

    fn touch(&mut self, down: bool, x: f32, at: f64) {
        self.finger(down, x, at);
        // A band that waited for the finger: the strip reflows on the
        // lift, before the next touch can land on the old layout.
        if !down {
            self.sync_bands();
            self.offer_crit_name();
        }
    }

    fn finger(&mut self, down: bool, x: f32, at: f64) {
        self.now = self.now.max(at);
        self.active_at = Some(self.now);
        // A lift: a finger was down. Repeated up-samples are no new lift.
        if !down && (self.gestures.pressed() || self.slide.is_some() || self.touch_start.is_some())
        {
            self.lifted_at = Some(self.now);
        }
        self.expire_alarm();
        self.run_picker();
        // Locked or dark, a touch does nothing (it launches nothing, plays
        // nothing, turns no page), except on the alarm, which takes
        // touches as ever. Followed, so the recognizer knows where the
        // finger is; a finger still down when the strip comes back does
        // nothing until it lifts.
        if self.presence.away() && self.alarm.is_empty() {
            self.gestures.update(down, x, at);
            self.ignoring = down;
            if !down {
                self.touch_start = None;
            }
            return;
        }
        // A new touch while a tapped card confirms: the switch it was
        // about to make is made now, then the touch is the strip's as any
        // other. Chatter after the tap's lift is no new touch: the
        // recognizer drops it, and it waits out the confirmation.
        if self.picker.as_ref().is_some_and(Picker::confirming) {
            if down && self.gestures.would_press(at) {
                self.end_pick();
            } else {
                self.gestures.update(down, x, at);
                return;
            }
        }
        if down && self.touch_start.is_none() {
            self.touch_start = Some(x);
            let seen = |t: f64| self.now - t >= ALARM_SEEN;
            self.alarm_seen = self
                .alarm_named
                .iter()
                .filter(|(_, t)| seen(*t))
                .map(|(s, _)| s.clone())
                .collect();
        }
        // A touch on a takeover keeps it up for its full time again.
        if let Some(cover) = self.cover
            && self.started_on(Row::Takeover(cover.index))
        {
            let seconds = self.cover_seconds(&cover);
            self.cover.as_mut().expect("just matched").until = Some(at + seconds);
        }
        if self.ignoring {
            // Followed, so the recognizer knows where the touch is, but
            // nothing comes of it.
            self.gestures.update(down, x, at);
            if !down {
                self.ignoring = false;
                self.touch_start = None;
            }
            return;
        }
        let on_slider = self.slide.is_some()
            || (down
                && !self.gestures.pressed()
                && self.motion == Motion::Still
                && self.picker.is_none()
                && self.mend_at(x).is_none()
                && self.slider_at(x).is_some());
        if on_slider {
            self.slide_touch(down, x, at);
            if self.slide.is_some_and(|s| at - s.start >= MIN_TAP) {
                self.end_name();
            }
            if !down {
                self.touch_start = None;
            }
            return;
        }
        let landing = down && !self.gestures.pressed();
        if landing {
            // The article a tap opens is the one showing as the finger
            // lands: a headline that turns mid-tap must not open another.
            self.landing_link = match self.signals.live("news.link") {
                Some(Value::Text(t)) if news_live(&self.signals) => Some(t.clone()),
                _ => None,
            };
        }
        let was_pressed = self.gestures.pressed();
        let gesture = self.gestures.update(down, x, at);
        // On the key beside what could not be done, it stays up for the
        // finger to lift on; anywhere else a touch ends it, so the same key
        // tapped again is tried again.
        let mends = landing && self.gestures.pressed() && self.mend_at(x).is_some();
        if mends {
            if let Some(named) = self.named.as_mut() {
                named.start = self.now - named.fades().0;
            }
        } else if landing && self.gestures.pressed() {
            self.end_name();
            self.picker_landed();
        }
        // Light the zone as soon as the finger lands, so the strip
        // answers before the gesture is known; a swipe or a slide turns it
        // off.
        let mut pressed = match () {
            _ if !self.gestures.pressed() => None,
            _ if mends => Some(Lit::Mend),
            _ if landing && self.motion == Motion::Still && self.picker.is_none() => self.lit_at(x),
            _ => self.pressed,
        };
        if matches!(
            gesture,
            Some(Gesture::Drag { .. } | Gesture::HoldDrag { .. })
        ) {
            pressed = None;
        }
        if pressed != self.pressed {
            self.pressed = pressed;
            self.dirty = true;
        }
        if landing && self.gestures.pressed() {
            self.mending = mends;
        }
        if let Some(gesture) = gesture {
            if self.mending {
                self.mend(gesture);
            } else {
                self.gesture(gesture);
            }
        }
        if !down && was_pressed {
            self.picker_lifted(at);
        }
        if !down {
            self.ignoring = false;
            self.touch_start = None;
        }
    }

    /// A gesture that began on the key beside what could not be done: a
    /// tap, or a slow one, opens the settings window at the card; a swipe
    /// is the page's, as from anywhere, and a slide after a hold only lets
    /// go. Nothing under the name card hears of it.
    fn mend(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Tap { x } | Gesture::LongPress { x } => {
                if let Some(at) = self.mend_at(x) {
                    self.ask(Effect::OpenSettings(at), Touched::default());
                }
                self.end_name();
            }
            Gesture::Drag { .. } | Gesture::Release { .. } => {
                self.mending = false;
                self.end_name();
                self.gesture(gesture);
            }
            Gesture::HoldDrag { .. } => {
                self.end_name();
                self.ignoring = true;
            }
            Gesture::Armed { .. } | Gesture::HoldRelease { .. } => {}
        }
    }

    fn gesture(&mut self, gesture: Gesture) {
        if self.ignoring {
            return;
        }
        // The alarm takes every touch: OK acknowledges the readings it was
        // naming, a swipe does the same, and nothing else does anything.
        if !self.alarm.is_empty() {
            let ok = alarm_ok().start;
            match gesture {
                // A hold-then-slide is a swipe here: it never opens the
                // picker over the alarm.
                Gesture::Drag { .. } | Gesture::HoldDrag { .. } => {
                    self.answer();
                    self.ignoring = true;
                }
                Gesture::Tap { x } | Gesture::LongPress { x } if x >= ok as f32 => {
                    self.answer();
                }
                _ => {}
            }
            return;
        }
        if self.picker.is_some() {
            self.picker_gesture(gesture);
            return;
        }
        // A swipe on a takeover puts the page back; it does not also move
        // the page underneath. One that starts beside a partial takeover
        // is the page's: it moves the page, and the takeover goes.
        if let Some(cover) = self.cover
            && matches!(gesture, Gesture::Drag { .. })
        {
            let on_it = self.started_on(Row::Takeover(cover.index));
            self.uncover();
            if on_it {
                self.ignoring = true;
                return;
            }
        }
        match gesture {
            Gesture::Drag { dx } => {
                // Grabbing a page mid-spring: let go of the spring.
                if let Motion::Settle { .. } = self.motion {
                    self.finish_settle();
                }
                let offset = if self.neighbour(dx).is_some() {
                    dx.clamp(-WIDTH, WIDTH)
                } else {
                    rubber_band(dx)
                };
                self.motion = Motion::Drag { offset };
            }
            Gesture::Release { dx, velocity } => {
                let Motion::Drag { offset } = self.motion else {
                    return;
                };
                let commit = self.neighbour(dx).is_some()
                    && should_commit(dx.abs() / WIDTH, velocity * dx.signum());
                self.motion = Motion::Settle {
                    offset,
                    velocity,
                    target: if commit { WIDTH.copysign(dx) } else { 0.0 },
                };
                self.stepped_at = None;
            }
            Gesture::Tap { x } => {
                if let Some((_, key)) = self.media_key_at(x) {
                    self.act(Action::Media(key), Touched::default());
                } else if let Some(at) = self.settings_key_at(x) {
                    self.ask(Effect::OpenSettings(at), Touched::default());
                } else if let Some(action) = self.widget_at(x).and_then(|w| self.tap_of(w)).cloned()
                {
                    self.act(action, self.touched_at(x));
                } else if let Some(right) = self.band_at(x) {
                    // A tap on a critical band goes to its page. Only a
                    // tap: a swipe from it swipes, and a hold is a hold.
                    self.go_band(right);
                }
            }
            // The hold fill is full and stays so: its action waits for the
            // lift, and sliding away instead opens the picker. Where there
            // is no hold action, the picker opens now, so the row is in
            // view before the finger moves.
            Gesture::Armed { x } => {
                self.dirty = true;
                if !self.holds_at(x) {
                    self.open_picker();
                }
            }
            // On the lift, so it fires once however long the finger stayed.
            Gesture::LongPress { x } => {
                // A transport key held is a slow tap; the whole card as
                // play/pause keeps the widget's own long press.
                let action = match self.media_key_at(x) {
                    Some((true, key)) => Some(Action::Media(key)),
                    _ => self.widget_at(x).and_then(|w| self.hold_of(w)).cloned(),
                };
                if let Some(action) = action {
                    self.act(action, self.touched_at(x));
                }
            }
            // The first move opens the picker (the hold's own action is
            // off), or with one layout ends the touch quietly.
            Gesture::HoldDrag { dx } => self.pick(dx),
            // Only with no picker to open: the touch has ended quietly.
            Gesture::HoldRelease { .. } => {}
        }
    }

    /// A gesture on the open picker. Under the finger that opened it, a
    /// slide moves the row and the lift leaves it open (`picker_lifted`).
    /// After that it is a menu: a tap (or a slow one, held) on a card
    /// chooses it, and a slide or swipe scrolls the row as the opening
    /// slide did. Lifted while moving fast, a slide is a flick, and
    /// scrolls exactly one card that way however far the finger went.
    fn picker_gesture(&mut self, gesture: Gesture) {
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        let menu = p.lifted;
        match gesture {
            Gesture::Armed { .. } => {}
            Gesture::HoldDrag { dx } => self.pick(dx),
            // A swipe's travel counts from where it became one.
            Gesture::Drag { dx } => {
                let from = *p.swipe_from.get_or_insert(dx);
                self.pick(dx - from);
            }
            Gesture::HoldRelease { dx, velocity } => self.pick_lifted(dx, velocity),
            Gesture::Release { dx, velocity } => {
                let from = p.swipe_from.unwrap_or(dx);
                self.pick_lifted(dx - from, velocity);
            }
            // The opening hold's own lift: the row stays open.
            Gesture::Tap { x } | Gesture::LongPress { x } if menu => self.tap_card(x),
            Gesture::Tap { .. } | Gesture::LongPress { .. } => {}
        }
    }

    /// A slide on the picker lifted: a flick moves the highlight one card,
    /// a slower lift leaves it where the slide had it.
    fn pick_lifted(&mut self, dx: f32, velocity: f32) {
        if velocity.abs() > FLICK_SPEED {
            self.flick(velocity);
        } else {
            self.pick(dx);
        }
    }

    /// Whether a long press at `x` does something of its own: a widget's
    /// hold, or a transport key held (a slow tap). The same test as the
    /// lift's.
    fn holds_at(&self, x: f32) -> bool {
        matches!(self.media_key_at(x), Some((true, _)))
            || self.widget_at(x).and_then(|w| self.hold_of(w)).is_some()
    }

    /// Opens the layout picker over the whole strip, its row home and the
    /// layout in use highlighted, if there are two or more to choose from.
    /// True if it is open.
    fn open_picker(&mut self) -> bool {
        if self.picker.is_some() {
            return true;
        }
        let Some(current) = self.layout.filter(|_| self.layouts.len() >= 2) else {
            return false;
        };
        self.pressed = None;
        self.dirty = true;
        // It takes the whole strip: a takeover goes, a moving page
        // lands, a layout's name still showing goes.
        self.uncover();
        if let Motion::Settle { .. } = self.motion {
            self.finish_settle();
        }
        self.motion = Motion::Still;
        self.snapshots.clear();
        self.named = None;
        self.picker = Some(Picker::new(self.layouts.clone(), current));
        self.learned_layouts();
        true
    }

    /// A finger slid on the picker, `dx` from where its slide began:
    /// opens the picker on the first move of a hold-then-slide if arming
    /// did not, then slides its row with the finger, as a page follows a
    /// swipe, from where the row stood when the finger landed; the
    /// highlight moves a card per `PICKER_STEP` of travel, a finger moving
    /// left bringing the next layout (the one to the right) under the spot
    /// where the highlight was. It stops at the ends without wrapping.
    /// With fewer than two layouts the rest of the touch does nothing.
    fn pick(&mut self, dx: f32) {
        if !self.open_picker() {
            self.pressed = None;
            self.dirty = true;
            self.ignoring = true;
            return;
        }
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        if (dx - p.dx).abs() < PICKER_WOBBLE {
            return;
        }
        p.dx = dx;
        // The row moves with the finger and the highlight with it, card by
        // card, from where each stood when the finger landed: the
        // highlighted card stays under the spot it started at.
        let last = (p.names.len() - 1) as f32;
        let first = p.from_selected as f32;
        let cards = (-dx / PICKER_STEP).clamp(-first, last - first);
        let position = p.from + cards;
        let selected = (first + cards).round() as usize;
        if (selected, position) != (p.selected, p.position) {
            p.selected = selected;
            p.position = position;
            self.dirty = true;
        }
    }

    /// A flick on the picker: the highlight moves one card from where it
    /// was when the finger landed, the next for a finger moving left. At
    /// the end of the list there is none, and it stays.
    fn flick(&mut self, velocity: f32) {
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        p.selected = if velocity < 0.0 {
            (p.from_selected + 1).min(p.names.len() - 1)
        } else {
            p.from_selected.saturating_sub(1)
        };
        // The row stays where the finger left it: the lift's ease brings
        // it onto the card.
        self.dirty = true;
    }

    /// A finger landed on the open picker: the row stops where it is, as
    /// a page grabbed mid-spring does, and a slide moves it from there.
    /// The card under it lights (`picker_lit`).
    fn picker_landed(&mut self) {
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        self.dirty = true;
        p.ease = None;
        p.quiet_since = None;
        p.from = p.position;
        p.from_selected = p.selected;
        p.dx = 0.0;
        p.swipe_from = None;
    }

    /// A finger lifted at `at` with the picker open (and no card tapped):
    /// it stays open, waiting for a tap. The row eases onto the
    /// highlighted card, and the quiet time starts. Only chatter is
    /// ignored now, so a tap straight after the lift counts.
    fn picker_lifted(&mut self, at: f64) {
        let now = self.now;
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        self.gestures.expect_tap(at);
        if p.confirm_at.is_some() {
            return;
        }
        p.lifted = true;
        p.quiet_since = Some(now);
        if (p.position - picker_home(p.names.len(), p.selected)).abs() > 1e-3 {
            p.ease = Some(PickEase {
                from: p.position,
                start: now,
            });
        }
        self.dirty = true;
    }

    /// A tap on the open picker at `x`: on a card other than the current
    /// layout's, that card is highlighted where it stands and the switch to
    /// it follows `MS_PICKER_CONFIRM` later (`run_picker`). On the close
    /// key, the current layout's card, or anywhere else that is not a card
    /// (the title, the bare ground beyond the row), the picker closes and
    /// nothing switches. On a chevron, the row scrolls one card that way
    /// (`picker_scroll_at`) and waits.
    fn tap_card(&mut self, x: f32) {
        let now = self.now;
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        self.dirty = true;
        let count = p.names.len();
        if let Some(right) = picker_scroll_at(count, p.position, x) {
            // From where the row stands at rest, not the highlight, which
            // may be a card or two short of the row's end.
            let at = picker_home(count, p.selected).round() as usize;
            p.selected = if right {
                (at + 1).min(count - 1)
            } else {
                at.saturating_sub(1)
            };
            // The lift that ended the tap eases the row there.
            return;
        }
        if picker_close_span().contains(&x) {
            self.picker = None;
            return;
        }
        match picker_card_at(p.names.len(), p.position, x) {
            Some(card) if card != p.current => {
                p.selected = card;
                p.confirm_at = Some(now);
            }
            _ => self.picker = None,
        }
    }

    /// Brings the open picker to `now`: a tapped card's switch once it has
    /// shown, the picker closed once it has been quiet `MS_PICKER_QUIET`,
    /// the row easing onto the highlighted card after a lift.
    fn run_picker(&mut self) {
        let now = self.now;
        let Some(p) = self.picker.as_mut() else {
            return;
        };
        if let Some(at) = p.confirm_at {
            if now >= at + seconds(theme::MS_PICKER_CONFIRM) {
                self.end_pick();
            }
            return;
        }
        if p.quiet_since
            .is_some_and(|t| now >= t + seconds(theme::MS_PICKER_QUIET))
        {
            self.picker = None;
            self.dirty = true;
            return;
        }
        if let Some(ease) = p.ease {
            let position = ease.position(picker_home(p.names.len(), p.selected), now);
            if !ease.moving(now) {
                p.ease = None;
            }
            if position != p.position {
                p.position = position;
                self.dirty = true;
            }
        }
    }

    /// The picker card drawn filled with the accent: one a finger is acting
    /// on, and only while it is. The tapped card while it confirms; under
    /// a finger sliding the row (the opening one, or a scroll), the card
    /// the slide has brought to the highlight (`selected`); under a finger
    /// resting on the open menu, the card a tap there would choose, if it
    /// is on one; under the finger that opened it, before it moves, the
    /// layout in use, where the slide starts from. With no finger on the
    /// strip, none: the row waits for a tap, and nothing on it looks
    /// chosen, since lifting chooses nothing.
    fn picker_lit(&self) -> Option<usize> {
        let p = self.picker.as_ref()?;
        if p.confirming() {
            return Some(p.selected);
        }
        if !self.gestures.pressed() {
            return None;
        }
        let sliding = p.swipe_from.is_some() || p.dx != 0.0;
        if p.lifted && !sliding {
            return picker_card_at(p.names.len(), p.position, self.touch_start?);
        }
        Some(p.selected)
    }

    /// The picker closes, and the tapped layout goes on the strip unless it
    /// is the one there already.
    fn end_pick(&mut self) {
        let Some(p) = self.picker.take() else {
            return;
        };
        self.dirty = true;
        if p.selected != p.current {
            let name = p.names[p.selected].clone();
            self.switching = Some(name.clone());
            self.effects.push(Effect::SwitchLayout(name.clone()));
            // The row gives way to the new layout's name at once and at
            // full. Under it is still the old layout's page until the
            // switch lands, and that must not flash up in between.
            self.named = Some(Named::standing(NameKind::Layout, name, self.now));
        }
    }

    /// The layout's name after a switch goes at once.
    fn end_name(&mut self) {
        if self.named.take().is_some() {
            self.dirty = true;
        }
    }

    /// The rows on the strip, the one on top first: a takeover, then the
    /// page beside a partial one. None under the alarm.
    fn layers(&self) -> impl Iterator<Item = Row> + use<> {
        let cover = self.cover.map(|c| Row::Takeover(c.index));
        let page = match cover {
            Some(row) if self.span(row).1 == crate::WIDTH => None,
            _ => Some(Row::Page(self.page)),
        };
        let alarm = !self.alarm.is_empty();
        [cover, page].into_iter().flatten().filter(move |_| !alarm)
    }

    fn widgets(&self, row: Row) -> &[Widget] {
        match row {
            Row::Page(i) => &self.config.pages[i].widgets,
            Row::Takeover(i) => &self.config.takeovers[i].widgets,
        }
    }

    /// Where a row sits: its first pixel and its width. A takeover over
    /// one end of the strip is snapped to the card edge of the page under
    /// it nearest its own width, so it never cuts a card in two.
    fn span(&self, row: Row) -> (u32, u32) {
        match row {
            Row::Page(_) => (0, crate::WIDTH),
            Row::Takeover(i) => {
                let t = &self.config.takeovers[i];
                let (left, width) = t.span();
                if width == crate::WIDTH {
                    return (left, width);
                }
                let edges = snap_edges(&self.config.pages[self.page].widgets, t.align);
                // Only so far: over a card much wider than the gap, the
                // given width stands (the card is cut, as asked). Never
                // narrower than the floor: a cramped slider is worse than
                // a card covered whole.
                let floor = width.min(TAKEOVER_MIN);
                let snapped = edges
                    .into_iter()
                    .filter(|e| *e >= floor)
                    .min_by_key(|e| e.abs_diff(width))
                    .filter(|e| e.abs_diff(width) as f32 <= width as f32 * TAKEOVER_SNAP)
                    .unwrap_or(width);
                match t.align {
                    Align::Left => (0, snapped),
                    _ => (crate::WIDTH - snapped, snapped),
                }
            }
        }
    }

    /// Where a row is drawn and touched: its first pixel and its width.
    /// Its span (`span`), less the columns a critical band takes at
    /// either end (`Bands::lane`).
    fn lane(&self, row: Row) -> (u32, u32) {
        let (left, width) = self.span(row);
        let lane = self.bands_for(row).lane();
        let l = left.max(lane.start);
        let r = (left + width).min(lane.end);
        (l, r.saturating_sub(l))
    }

    /// The widths of a row's zones, from its lane's first pixel: the
    /// layout's, except on a snapped takeover, whose zones are scaled to
    /// its width (the last takes what rounding leaves); then the end zone
    /// beside a critical band gives up the band's columns (`fit_lane`).
    fn widths(&self, row: Row) -> Vec<u32> {
        let widgets = self.widgets(row);
        let given: Vec<u32> = widgets.iter().map(Widget::width).collect();
        let total: u32 = given.iter().sum();
        let (left, width) = self.span(row);
        let (lane, room) = self.lane(row);
        if !matches!(row, Row::Takeover(_)) || total == width || total == 0 {
            return fit_lane(&given, left, lane..lane + room);
        }
        let mut out: Vec<u32> = given
            .iter()
            .map(|w| (u64::from(*w) * u64::from(width) / u64::from(total)) as u32)
            .collect();
        let used: u32 = out.iter().sum();
        if let Some(last) = out.last_mut() {
            *last += width - used;
        }
        fit_lane(&out, left, lane..lane + room)
    }

    /// Whether the touch on the strip landed on `row`'s part of it.
    fn started_on(&self, row: Row) -> bool {
        let (left, width) = self.lane(row);
        self.touch_start
            .is_none_or(|x| x >= left as f32 && x < (left + width) as f32)
    }

    /// Whether a change to this signal changes the picture.
    fn visible(&self, name: &str) -> bool {
        if !self.alarm.is_empty() {
            return self.alarm.iter().any(|s| s == name);
        }
        if self.presence.away() {
            return false;
        }
        // A band's reading named on the name card shows its number.
        if self
            .named
            .as_ref()
            .is_some_and(|n| n.crit.signals().any(|s| s == name))
        {
            return true;
        }
        self.layers()
            .any(|row| signals_used(self.widgets(row)).any(|s| s == name))
    }

    /// Whether the strip shows the time, so it must redraw each minute.
    fn clock_shown(&self) -> bool {
        if self.presence.away() {
            return !self.presence.dark && self.alarm.is_empty();
        }
        self.layers().any(|row| shows_clock(self.widgets(row)))
    }

    /// The strip while the session is locked: the time alone, as a clock
    /// across the whole strip draws it, and no page markers. Nothing of
    /// the page shows, and nothing on it looks like it can be pressed.
    fn render_locked(&mut self, now: &Zoned, dim: f32) -> Canvas {
        let bands = self.bands();
        let lane = bands.lane();
        let clock = [Widget::Clock {
            width: lane.end - lane.start,
            icon: None,
            tap: None,
            hold: None,
        }];
        let ctx = Bind {
            signals: &self.signals,
            settings: &self.config.settings,
            weather: false,
            news: false,
            now,
            mono: self.now,
            marquee: None,
            music: None,
            art: &[],
        };
        let zones = bind_page(&clock, &ctx);
        let mut canvas = self.renderer.render_page_at(&zones, None, lane.start);
        canvas.dim(dim, &[], dim);
        let (stood, level) = (self.band_names(self.page), self.level());
        self.renderer.draw_bands(&mut canvas, bands, &stood, level);
        canvas
    }

    /// A row's zones, drawn, at its own width.
    fn render_row(&mut self, row: Row, now: &Zoned, marquee: Option<f32>) -> Canvas {
        let mut zones = self.bind(row, now, marquee);
        self.show_sliders(row, &mut zones);
        let touch = self.touch_on(row);
        let (left, width) = self.lane(row);
        if matches!(row, Row::Page(_)) {
            return self.renderer.render_page_at(&zones, touch, left);
        }
        let raised = self.span(row).1 < crate::WIDTH;
        self.renderer.render_row(&zones, touch, width, raised)
    }

    fn bind(&self, row: Row, now: &Zoned, marquee: Option<f32>) -> Vec<Zone> {
        let ctx = Bind {
            signals: &self.signals,
            settings: &self.config.settings,
            weather: self.config.weather.is_some(),
            news: self.config.news.as_ref().is_some_and(|n| n.has_feeds()),
            now,
            mono: self.now,
            marquee,
            music: self.config.music_action(),
            art: &self.art,
        };
        let mut zones = bind_page(self.widgets(row), &ctx);
        for (zone, w) in zones.iter_mut().zip(self.widths(row)) {
            zone.width = w;
        }
        zones
    }

    /// The finger on `row`, as drawn: the zone lit, the part of it, and how
    /// far its long press has come.
    fn touch_on(&self, row: Row) -> Option<Touch> {
        let Some(Lit::Zone(r, zone, part)) = self.pressed else {
            return None;
        };
        if r != row {
            return None;
        }
        let span = self.zone_span(row, zone);
        let hold = self.hold().filter(|h| h.zone == span);
        Some(Touch {
            zone,
            part,
            at: hold.as_ref().map_or(0.0, |h| h.x - h.zone.start as f32),
            hold: hold.map(|h| h.progress),
        })
    }

    /// The transport target under x in a media widget showing a track: its
    /// index, and whether it is drawn as a key.
    fn part_at(&self, row: Row, zone: usize, x: f32) -> Option<(usize, bool)> {
        let widget = &self.widgets(row)[zone];
        if !matches!(widget, Widget::Media { .. })
            || media(&self.signals, &[], None) == WidgetView::Media(None)
        {
            return None;
        }
        let span = self.zone_span(row, zone);
        let local = x - span.start as f32;
        let keys = media_keys(span.end - span.start);
        keys.iter()
            .position(|k| k.span.contains(&local))
            .map(|i| (i, keys[i].key))
    }

    /// What a tap on `widget` does (`layout::tap_of`).
    fn tap_of<'a>(&'a self, widget: &'a Widget) -> Option<&'a Action> {
        tap_of(widget, &self.signals, self.config.music_action())
    }

    /// What a long press on `widget` does (`layout::hold_of`).
    fn hold_of<'a>(&'a self, widget: &'a Widget) -> Option<&'a Action> {
        hold_of(widget, &self.signals)
    }

    /// The transport command under x, and whether it is drawn as a key.
    fn media_key_at(&self, x: f32) -> Option<(bool, MediaCommand)> {
        let (row, zone) = self.hit(x)?;
        let (part, key) = self.part_at(row, zone, x)?;
        let span = self.zone_span(row, zone);
        Some((key, media_keys(span.end - span.start)[part].command))
    }

    /// Shows the takeover that `signal` sets off, if there is one. The same
    /// takeover again only starts its time over. A different one waits for
    /// no finger: it would swap the widgets out from under a touch. None
    /// shows while the alarm is up, nor afterwards for this change.
    fn take_over(&mut self, signal: &str, old: Option<&Value>) {
        // Never over the alarm, and never while the strip shows no page:
        // the track's title would be on it.
        if !self.alarm.is_empty() || self.presence.away() {
            return;
        }
        let Some(index) = self
            .config
            .takeovers
            .iter()
            .position(|t| t.on_change.iter().any(|s| s == signal))
        else {
            return;
        };
        let same = self.cover.is_some_and(|c| c.index == index);
        let busy = self.gestures.pressed()
            || self.slide.is_some()
            || self.motion != Motion::Still
            || self.picker.is_some();
        if !same && busy {
            return;
        }
        // The level before this run of changes: a burst of volume steps
        // shows the change from where it started.
        let from = match (signal, old) {
            ("volume.level", Some(Value::Number(n, _))) => Some((*n / 100.0) as f32),
            _ => None,
        };
        let from = if same {
            self.cover.and_then(|c| c.from).or(from)
        } else {
            from
        };
        self.cover = Some(Cover {
            index,
            until: None,
            lease: None,
            from,
        });
        if !same {
            self.fade_in(index);
        }
    }

    /// A takeover comes up: it fades in over what is there.
    fn fade_in(&mut self, index: usize) {
        self.end_crit_name();
        self.pressed = None;
        self.dirty = true;
        self.fade = Some(Fade {
            index,
            start: self.now,
            out: false,
            from: None,
        });
    }

    /// The takeover goes, fading out over the page. Touches go to the page
    /// at once.
    fn fade_out(&mut self) {
        if let Some(c) = self.cover {
            self.uncover();
            self.fade = Some(Fade {
                index: c.index,
                start: self.now,
                out: true,
                from: c.from,
            });
        }
    }

    /// How long a takeover stays: its lease when shown on request.
    fn cover_seconds(&self, c: &Cover) -> f64 {
        c.lease.unwrap_or(self.config.takeovers[c.index].seconds)
    }

    fn uncover(&mut self) {
        self.fade = None;
        if self.cover.take().is_some() {
            self.pressed = None;
            self.slide = None;
            self.dirty = true;
        }
    }

    /// Follows a new reading of a watched signal: a rise to its `crit`
    /// raises the alarm if it is armed, and a fall under it starts the
    /// clocks for clearing and re-arming. A reading that is not a number
    /// is no data and changes nothing.
    fn watch(&mut self, name: &str) {
        let now = self.now;
        let Some(w) = self.watches.get_mut(name) else {
            return;
        };
        let Some(Value::Number(n, _)) = self.signals.get(name) else {
            return;
        };
        let mut raise = false;
        if *n >= w.crit {
            if !w.critical {
                // A rise, or a first reading already critical.
                w.critical = true;
                if !w.armed && w.below_since.is_some_and(|t| now - t >= ALARM_REARMS) {
                    w.armed = true;
                }
                w.below_since = None;
                raise = std::mem::take(&mut w.armed);
            }
        } else if w.critical || w.below_since.is_none() {
            w.critical = false;
            w.below_since = Some(now);
        }
        if raise {
            self.raise(name);
        }
    }

    /// Puts the alarm up for `signal`. It takes the whole strip at once: a
    /// takeover goes, a moving page lands, and the touch under way does
    /// nothing more. On an alarm already up it joins the readings there,
    /// after them, and a finger on OK goes on answering for those it saw.
    fn raise(&mut self, signal: &str) {
        self.dirty = true;
        if !self.alarm.is_empty() {
            if !self.alarm.iter().any(|s| s == signal) {
                self.alarm.push(signal.to_string());
            }
            return;
        }
        let touching = self.gestures.pressed() || self.slide.is_some();
        self.alarm.push(signal.to_string());
        self.uncover();
        if let Motion::Settle { .. } = self.motion {
            self.finish_settle();
        }
        self.motion = Motion::Still;
        self.snapshots.clear();
        self.slide = None;
        self.pressed = None;
        // The picker closes without switching, even after the lift: the
        // alarm is what matters now, and a new layout could stop
        // watching its reading.
        self.picker = None;
        self.named = None;
        self.ignoring |= touching;
    }

    /// Takes down every reading that has been back under its threshold for
    /// `ALARM_CLEARS`.
    fn expire_alarm(&mut self) {
        let (now, watches) = (self.now, &self.watches);
        let before = self.alarm.len();
        self.alarm.retain(|s| {
            !watches
                .get(s)
                .and_then(|w| w.below_since)
                .is_some_and(|t| now - t >= ALARM_CLEARS)
        });
        if self.alarm.len() != before {
            self.alarm_changed();
        }
    }

    /// Acknowledges every reading the alarm holds (`Input::Acknowledge`).
    fn acknowledge(&mut self) {
        if !self.alarm.is_empty() {
            self.alarm.clear();
            self.alarm_changed();
        }
    }

    /// OK, or a swipe: acknowledges the readings the alarm had been naming
    /// when the finger landed (`alarm_seen`), and no other. One that did
    /// not fit, or came up as the finger was landing or since, stays: the
    /// alarm goes on with it, and this touch does nothing more.
    fn answer(&mut self) {
        let seen = std::mem::take(&mut self.alarm_seen);
        self.alarm.retain(|s| !seen.contains(s));
        self.pressed = None;
        self.ignoring |= self.gestures.pressed();
        self.alarm_changed();
    }

    /// Readings left the alarm: redraw, and if it is gone, let a finger on
    /// it do nothing to what is now under it.
    fn alarm_changed(&mut self) {
        self.dirty = true;
        let held = &self.alarm;
        self.alarm_named.retain(|(s, _)| held.contains(s));
        if self.alarm.is_empty() {
            self.pressed = None;
            self.ignoring |= self.gestures.pressed() || self.slide.is_some();
        }
    }

    /// The zone under panel x, on whichever row is on top there.
    fn hit(&self, x: f32) -> Option<(Row, usize)> {
        let row = self.layers().find(|&row| {
            let (left, width) = self.lane(row);
            x >= left as f32 && x < (left + width) as f32
        })?;
        let mut right = self.lane(row).0 as f32;
        self.widths(row)
            .iter()
            .position(|w| {
                right += *w as f32;
                x < right
            })
            .map(|zone| (row, zone))
    }

    fn widget_at(&self, x: f32) -> Option<&Widget> {
        self.hit(x).map(|(row, zone)| &self.widgets(row)[zone])
    }

    /// The slider under x, if there is one.
    fn slider_at(&self, x: f32) -> Option<(Row, usize)> {
        self.hit(x)
            .filter(|&(row, zone)| matches!(self.widgets(row)[zone], Widget::Slider { .. }))
    }

    /// A zone's pixels on the strip.
    fn zone_span(&self, row: Row, zone: usize) -> Range<u32> {
        let widths = self.widths(row);
        let left = self.lane(row).0 + widths[..zone].iter().sum::<u32>();
        left..left + widths[zone]
    }

    /// The length of a slider's bar in pixels: the zone less its padding,
    /// so a drag from one end of the bar to the other is the full range.
    fn bar_length(&self, row: Row, zone: usize) -> f32 {
        let pad = theme::CARD_INSET + theme::PAD;
        (self.widths(row)[zone] as f32 - 2.0 * pad).max(1.0)
    }

    /// What a slider shows at rest, 0–1; 0 when it shows nothing.
    fn slider_value(&self, row: Row, zone: usize) -> f32 {
        let last = self.last_set.get(&(row, zone)).copied();
        match slider(&self.widgets(row)[zone], &self.signals, None, last, None) {
            WidgetView::Slider {
                fraction: Some(f), ..
            } => f,
            _ => 0.0,
        }
    }

    /// A touch while on a slider. The value moves by how far the finger
    /// travels, from where it was when the finger landed; landing, or a
    /// finger resting still, sets nothing. Values are only set once the
    /// touch has outlasted a lift bounce. The lift sample reports x = 0,
    /// so the release keeps the last position.
    fn slide_touch(&mut self, down: bool, x: f32, at: f64) {
        let Some(mut slide) = self.slide.take().or_else(|| {
            let (row, zone) = self.slider_at(x)?;
            let from = self.slider_value(row, zone);
            Some(Slide {
                row,
                zone,
                start: at,
                x0: x,
                from,
                fraction: from,
                moved: false,
                sent: Some(whole_percent(from)),
            })
        }) else {
            return;
        };
        self.dirty = true;
        let settled = at - slide.start >= MIN_TAP;
        if down {
            let dx = x - slide.x0;
            slide.moved |= dx.abs() >= SLIDER_SLOP;
            if slide.moved {
                let length = self.bar_length(slide.row, slide.zone);
                slide.fraction = (slide.from + dx / length).clamp(0.0, 1.0);
            }
            if settled {
                self.slid(&mut slide, false);
            }
            self.slide = Some(slide);
        } else if settled {
            self.slid(&mut slide, true);
        }
    }

    /// Turns a slider position into effects: volume and commands as the
    /// value changes, a seek on release. Nothing until the finger moves.
    fn slid(&mut self, slide: &mut Slide, done: bool) {
        let Widget::Slider { controls, .. } = &self.widgets(slide.row)[slide.zone] else {
            return;
        };
        if !slide.moved {
            return;
        }
        let percent = whole_percent(slide.fraction);
        let changed = slide.sent != Some(percent);
        let effect = match controls {
            SliderControl::Volume if changed => Some(Effect::Volume(percent)),
            SliderControl::Run(argv) if changed => Some(Effect::Run(
                argv.iter()
                    .map(|a| a.replace(SLIDER_VALUE, &percent.to_string()))
                    .collect(),
            )),
            SliderControl::Seek if done => match self.signals.get("media.length") {
                Some(Value::Number(length, _)) if *length > 0.0 => {
                    Some(Effect::Seek(f64::from(slide.fraction) * length))
                }
                _ => None,
            },
            _ => None,
        };
        if matches!(controls, SliderControl::Run(_)) {
            self.last_set
                .insert((slide.row, slide.zone), slide.fraction);
        }
        if let Some(effect) = effect {
            slide.sent = Some(percent);
            self.effects.push(effect);
        }
    }

    /// Replaces slider views with ones that show the finger's value while
    /// a finger is on them (drawn held, with a thumb), and a `run`
    /// slider's last value at rest.
    fn show_sliders(&self, row: Row, zones: &mut [Zone]) {
        // A volume takeover shows the change that brought it up.
        let from = match row {
            Row::Takeover(t) => match (self.cover, self.fade) {
                (Some(c), _) if c.index == t => c.from,
                (None, Some(f)) if f.out && f.index == t => f.from,
                _ => None,
            },
            Row::Page(_) => None,
        };
        for (i, widget) in self.widgets(row).iter().enumerate() {
            if let Widget::Slider { controls, .. } = widget {
                let held = self
                    .slide
                    .filter(|s| s.zone == i && s.row == row)
                    .map(|s| s.fraction);
                let last = self.last_set.get(&(row, i)).copied();
                // Kept under a finger: the change is still the news.
                let from = from.filter(|_| *controls == SliderControl::Volume);
                zones[i].view = slider(widget, &self.signals, held, last, from);
            }
        }
    }

    /// What lights under x when a finger lands: a zone whose tap or long
    /// press does something, or the alarm's OK key.
    fn lit_at(&self, x: f32) -> Option<Lit> {
        if !self.alarm.is_empty() {
            // Not for a finger that landed too soon to have seen anything:
            // the key would light and then do nothing.
            let answers = !self.alarm_seen.is_empty();
            return (answers && x >= alarm_ok().start as f32).then_some(Lit::AlarmOk);
        }
        let (row, zone) = self.hit(x)?;
        if let Some((part, _)) = self.part_at(row, zone, x) {
            return Some(Lit::Zone(row, zone, Some(part)));
        }
        let w = &self.widgets(row)[zone];
        (self.tap_of(w).is_some() || self.hold_of(w).is_some() || self.opens_settings(row, zone))
            .then_some(Lit::Zone(row, zone, None))
    }

    /// The widget under x, if its card is a key to the settings window
    /// (`opens_settings`).
    fn settings_key_at(&self, x: f32) -> Option<WidgetAt> {
        let (row, zone) = self.hit(x)?;
        self.opens_settings(row, zone)
            .then(|| self.card_at(x))
            .flatten()
    }

    /// Whether a tap on this zone's card opens the settings window at it:
    /// bound as it is drawn (`layout::bind_zone`), so what a finger finds
    /// is what the card shows. Wall time only words the card, so any will
    /// do here.
    fn opens_settings(&self, row: Row, zone: usize) -> bool {
        let Some(widget) = self.widgets(row).get(zone) else {
            return false;
        };
        let wall = Zoned::default();
        let ctx = Bind {
            signals: &self.signals,
            settings: &self.config.settings,
            weather: self.config.weather.is_some(),
            news: self.config.news.as_ref().is_some_and(|n| n.has_feeds()),
            now: &wall,
            mono: self.now,
            marquee: None,
            music: self.config.music_action(),
            art: &self.art,
        };
        bind_zone(widget, &ctx).opens_settings
    }

    /// The label of the key under x; `None` for a key without one, and for
    /// any other widget, whose name is its reading's, not its tap's.
    fn key_label_at(&self, x: f32) -> Option<String> {
        match self.widget_at(x)? {
            Widget::Key { label, .. } => label.clone(),
            _ => None,
        }
    }

    /// What a touch at x acts from.
    fn touched_at(&self, x: f32) -> Touched {
        Touched {
            label: self.key_label_at(x),
            card: self.card_at(x),
        }
    }

    /// The widget under x, as the caller knows it.
    fn card_at(&self, x: f32) -> Option<WidgetAt> {
        let (row, zone) = self.hit(x)?;
        Some(match row {
            Row::Page(page) => WidgetAt::Page { page, zone },
            Row::Takeover(takeover) => WidgetAt::Takeover { takeover, zone },
        })
    }

    fn act(&mut self, action: Action, from: Touched) {
        match action {
            Action::Page(target) => match target.as_str() {
                "next" => self.handle(Input::Step(1)),
                "prev" => self.handle(Input::Step(-1)),
                name => {
                    if let Some(i) = self.config.page_index(name) {
                        self.go_to(i);
                    }
                }
            },
            Action::Publish { signal, value } => {
                let value = match value.trim().parse::<f64>() {
                    Ok(n) => Value::Number(n, Unit::None),
                    Err(_) => Value::Text(value),
                };
                self.handle(Input::Signal(signal, value));
            }
            Action::News(NewsCommand::Open) => {
                if let Some(link) = self.landing_link.clone() {
                    self.ask(Effect::OpenLink(link), from);
                }
            }
            other => self.ask(Effect::Act(other), from),
        }
    }

    /// The page a drag of `dx` reveals: the next one when dragging left.
    fn neighbour(&self, dx: f32) -> Option<usize> {
        if dx < 0.0 {
            Some(self.page + 1).filter(|&p| p < self.config.pages.len())
        } else if dx > 0.0 {
            self.page.checked_sub(1)
        } else {
            None
        }
    }

    fn offset(&self) -> Option<f32> {
        match self.motion {
            Motion::Still => None,
            Motion::Drag { offset } | Motion::Settle { offset, .. } => Some(offset),
        }
    }

    /// Advances the spring to `mono`.
    fn step(&mut self, mono: f64) {
        let Motion::Settle {
            mut offset,
            mut velocity,
            target,
        } = self.motion
        else {
            return;
        };
        // Clamp so a stall (a slow frame, a debugger) cannot fling the page.
        let dt = self.stepped_at.map_or(0.0, |t| (mono - t).clamp(0.0, 0.05)) as f32;
        self.stepped_at = Some(mono);
        // Semi-implicit Euler in 4 ms steps: stable and accurate at this
        // stiffness.
        let steps = (dt / 0.004).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            velocity += (-STIFFNESS * (offset - target) - DAMPING * velocity) * h;
            offset += velocity * h;
        }
        self.motion = Motion::Settle {
            offset: offset.clamp(-WIDTH, WIDTH),
            velocity,
            target,
        };
        if (offset - target).abs() < 0.5 && velocity.abs() < 20.0 {
            self.finish_settle();
        }
    }

    fn finish_settle(&mut self) {
        let landing = self.landing.take();
        let mut turned = false;
        if let Motion::Settle { target, .. } = self.motion {
            if let Some(page) = landing.filter(|_| target != 0.0) {
                self.page = page;
            } else if target < 0.0 {
                self.page += 1;
            } else if target > 0.0 {
                self.page -= 1;
            }
            turned = target != 0.0;
        }
        self.motion = Motion::Still;
        self.snapshots.clear();
        self.dirty = true;
        if turned {
            self.name_page();
        }
    }

    /// The page a swipe or a band's tap has just turned to, named for a
    /// moment (its fades, `MS_PAGE_NAME` 0) by the layout name's card, so pages are
    /// told apart by more than their markers. While the owner is learning
    /// the pages it stays `MS_PAGE_NAME_LEARNING` between its fades, and
    /// counts once it has (`learn`). Not under a finger (a page
    /// grabbed mid-spring), not over the alarm or the picker, not while
    /// the strip shows no page, and nothing for a page with no name. A
    /// touch ends it at once (`end_name`), so it never takes a tap.
    fn name_page(&mut self) {
        // After a swipe the page's name alone: the readings its bands stand
        // for count as named, not shown after it (Matt, 2026-12-06: page
        // name then flash covered the page for about 2.3 s). They are named
        // when a band next appears or comes to stand for another.
        let due = self.crit_names_due(self.bands_of(self.page));
        self.crit_named.extend(due.signals().map(str::to_string));
        let name = self.config.pages[self.page].name.trim();
        let busy = self.gestures.pressed()
            || self.slide.is_some()
            || !self.alarm.is_empty()
            || self.picker.is_some()
            || self.presence.away();
        if name.is_empty() || busy {
            self.end_page_name();
            return;
        }
        let mut named = Named::new(NameKind::Page, name.to_string(), self.now);
        if self.learning.learning_pages() {
            named.stay = seconds(theme::MS_PAGE_NAME_LEARNING);
            named.lesson = true;
        }
        self.named = Some(named);
        self.dirty = true;
    }

    /// A page's name still showing goes: the strip shows another page.
    fn end_page_name(&mut self) {
        if self
            .named
            .as_ref()
            .is_some_and(|n| n.kind == NameKind::Page)
        {
            self.named = None;
            self.dirty = true;
        }
    }

    /// The current page shifted by `offset`, with its neighbour beside it.
    fn slide(&mut self, offset: f32, now: &Zoned) -> Canvas {
        let shift = offset.round() as i32;
        let mut frame = Canvas::new(crate::WIDTH, crate::HEIGHT, theme::GROUND);
        frame.copy_shifted(self.snapshot(self.page, now), shift);
        // The offset has the drag's sign, so it picks the same neighbour;
        // a band's tap brings its own page.
        if let Some(next) = self
            .landing
            .filter(|_| offset != 0.0)
            .or_else(|| self.neighbour(offset))
        {
            let width = crate::WIDTH as i32;
            let at = if shift < 0 {
                shift + width
            } else {
                shift - width
            };
            frame.copy_shifted(self.snapshot(next, now), at);
        }
        let dim = self.brightness(now);
        let markers = self.markers();
        let bands = self.bands();
        self.renderer
            .draw_markers(&mut frame, &markers, bands, dim, self.level());
        frame
    }

    fn snapshot(&mut self, page: usize, now: &Zoned) -> &Canvas {
        if !self.snapshots.contains_key(&page) {
            let row = Row::Page(page);
            let mut zones = self.bind(row, now, None);
            self.show_sliders(row, &mut zones);
            let left = self.lane(row).0;
            let mut canvas = self.renderer.render_page_at(&zones, None, left);
            let alerts = self.renderer.alerts().to_vec();
            canvas.dim(self.brightness(now), &alerts, self.level());
            // The page's own bands slide with it: they are its layout.
            let (bands, stood, level) = (self.bands_for(row), self.band_names(page), self.level());
            self.renderer.draw_bands(&mut canvas, bands, &stood, level);
            self.snapshots.insert(page, canvas);
        }
        &self.snapshots[&page]
    }

    fn go_to(&mut self, index: usize) {
        self.uncover();
        self.end_page_name();
        self.end_crit_name();
        self.marquee_at = None;
        self.motion = Motion::Still;
        self.landing = None;
        self.pressed = None;
        self.slide = None;
        self.snapshots.clear();
        if index < self.config.pages.len() && index != self.page {
            self.page = index;
            self.dirty = true;
        }
    }

    /// Swaps in a new config without a visible jump: the same page stays on
    /// screen if it still exists by name.
    fn reload(&mut self, config: Config) {
        let current = &self.config.pages[self.page].name;
        self.page = config
            .page_index(current)
            .unwrap_or(self.page.min(config.pages.len() - 1));
        if config.settings.font != self.font || config.settings.accent != self.theme.accent {
            self.font = config.settings.font;
            self.theme = Theme::new(config.settings.accent);
            self.renderer = Renderer::new(self.theme.clone(), self.font.load());
        }
        self.motion = Motion::Still;
        self.landing = None;
        self.end_page_name();
        self.fade = None;
        self.marquee_at = None;
        self.pressed = None;
        self.slide = None;
        // A takeover stays if it still exists by name, as an edit to it
        // from the settings window must not close it.
        let covering = self.cover.map(|c| &self.config.takeovers[c.index].name);
        let kept = covering.and_then(|name| config.takeovers.iter().position(|t| &t.name == name));
        self.cover = match (self.cover, kept) {
            (Some(c), Some(index)) => Some(Cover { index, ..c }),
            _ => None,
        };
        // Readings keep their alarm state; one no longer watched leaves
        // the alarm.
        self.watches = watches(&config, &self.watches);
        let watches = &self.watches;
        self.alarm.retain(|s| watches.contains_key(s));
        self.alarm_named.retain(|(s, _)| watches.contains_key(s));
        self.last_set.clear();
        self.snapshots.clear();
        self.dirty = true;
        self.config = config;
        // Another layout's pages: their bands are laid out afresh, and
        // none is held for a page that may now be another.
        self.bands = (usize::MAX, Bands::default());
        self.crit.clear();
        // What was named stays named while it is still critical: an edit
        // from the window does not name it again.
        let named = std::mem::take(&mut self.crit_named);
        self.follow_crit();
        let crit = &self.crit;
        self.crit_named = named
            .into_iter()
            .filter(|signal| crit.keys().any(|(_, s)| s == signal))
            .collect();
    }
}

/// The readings with a critical threshold on the layout's pages, by
/// signal, keeping the state of those in `old`. A signal on several
/// widgets is watched at the lowest `crit`, named by that widget's label;
/// a second reading by the label and its `second_label` ("GPU load").
/// Zone widths for a row whose first zone starts at `start`, fitted into
/// `lane` (the strip less a critical band's columns, `Bands::lane`). The
/// zones past an end of the lane give up the columns past it, the end
/// zone first: the end card narrows, and only once it is down to
/// `MIN_WIDGET_WIDTH` (a 40 px end key) does the next one give, so no
/// zone is squeezed under a touchable width while another has room. A
/// row inside its lane is as it was. The first zone then starts at
/// `lane.start` (or `start`, if later).
fn fit_lane(widths: &[u32], start: u32, lane: Range<u32>) -> Vec<u32> {
    let mut out = widths.to_vec();
    let end = start + out.iter().sum::<u32>();
    give_up(&mut out, lane.start.saturating_sub(start), false);
    give_up(&mut out, end.saturating_sub(lane.end), true);
    out
}

/// Takes `need` columns from `widths`, from its last zone inwards when
/// `from_end`, else from its first: down to `MIN_WIDGET_WIDTH` each, then,
/// only if that is not enough, to nothing.
fn give_up(widths: &mut [u32], mut need: u32, from_end: bool) {
    let n = widths.len();
    for floor in [MIN_WIDGET_WIDTH, 0] {
        for k in 0..n {
            let i = if from_end { n - 1 - k } else { k };
            let give = widths[i].saturating_sub(floor).min(need);
            widths[i] -= give;
            need -= give;
        }
    }
}

/// The widths a takeover at `align` may snap to over a page with these
/// widgets: the distances from that end of the strip to each card edge,
/// leaving out none and all.
fn snap_edges(widgets: &[Widget], align: Align) -> Vec<u32> {
    let mut edges = Vec::new();
    let mut x = 0;
    for w in widgets {
        x += w.width();
        let e = match align {
            Align::Left => x,
            _ => crate::WIDTH.saturating_sub(x - w.width()),
        };
        if e > 0 && e < crate::WIDTH {
            edges.push(e);
        }
    }
    edges
}

fn watches(config: &Config, old: &HashMap<String, Watch>) -> HashMap<String, Watch> {
    let mut out: HashMap<String, Watch> = HashMap::new();
    for page in &config.pages {
        for (widget, signal, _, crit) in thresholds(&page.widgets) {
            let (
                Some(crit),
                Widget::Value {
                    label,
                    signal: first,
                    second_label,
                    ..
                },
            ) = (crit, widget)
            else {
                continue;
            };
            let is_second = signal != first;
            if out.get(signal).is_some_and(|w| w.crit <= crit) {
                continue;
            }
            let mut watch = old.get(signal).cloned().unwrap_or(Watch {
                crit,
                label: String::new(),
                icon: icons::ACTIVITY,
                critical: false,
                below_since: None,
                armed: true,
            });
            watch.crit = crit;
            watch.label = if is_second {
                let name = second_label
                    .clone()
                    .unwrap_or_else(|| signal.rsplit('.').next().unwrap_or(signal).to_string());
                format!("{label} {name}").trim().to_string()
            } else {
                // As its card and its band call it: "RAM", not "Memory".
                card_name(label, signal)
            };
            watch.icon = watch_icon(widget, signal, !is_second);
            out.insert(signal.to_string(), watch);
        }
    }
    out
}

/// The icon a watched reading goes by: its widget's own, which stands for
/// the `first` reading only, else its signal's.
fn watch_icon(widget: &Widget, signal: &str, first: bool) -> char {
    widget
        .icon()
        .filter(|_| first)
        .and_then(icons::by_name)
        .unwrap_or_else(|| icons::for_signal(signal))
}

/// What is the matter with a reading named beside others on the alarm:
/// a few words that stand under its name.
fn alarm_state(hot: bool, under: bool) -> &'static str {
    match (hot, under) {
        // Translators: under a reading's name on the alarm, when several
        // readings are named side by side: "GPU" over "too hot". A
        // temperature over its critical limit. About 110 px at 18 px.
        (true, false) => tr!("too hot"),
        // Translators: as "too hot", for a reading that is not a
        // temperature: "Memory" over "too high".
        (false, false) => tr!("too high"),
        // Translators: as "too hot", once it has come back under its limit.
        (true, true) => tr!("was too hot"),
        // Translators: as "too high", once it has come back under its
        // limit. The longest of the four; about 110 px at 18 px.
        (false, true) => tr!("was too high"),
    }
}

/// A name for each reading, given their signals and their cards' labels,
/// no two alike. Two cards may both say "GPU", one its temperature and one
/// its load: the load is then "GPU load" (a temperature says so itself, by
/// its degrees). Any still alike take the word their signals differ in:
/// "Disk nvme0" and "Disk nvme1".
fn told_apart(readings: &[(&str, &str)]) -> Vec<String> {
    let is_load = |signal: &str| signal.ends_with(".load");
    let name = |&(signal, label): &(&str, &str)| {
        let shared = readings.iter().any(|(s, l)| *l == label && !is_load(s));
        if is_load(signal) && shared {
            // Translators: a load named beside another reading of the same
            // name: "GPU load" beside "GPU", its temperature.
            tr!("{name} load", name = label).trim().to_string()
        } else {
            label.to_string()
        }
    };
    let names: Vec<String> = readings.iter().map(name).collect();
    let word = |signal: &str, name: &str| {
        let alike = || readings.iter().zip(&names).filter(|(_, n)| *n == name);
        signal
            .split('.')
            .enumerate()
            .find(|(k, word)| alike().any(|((s, _), _)| s.split('.').nth(*k) != Some(word)))
            .map(|(_, word)| word.to_string())
    };
    readings
        .iter()
        .zip(&names)
        .map(|((signal, _), name)| match word(signal, name) {
            Some(word) => format!("{name} {word}").trim().to_string(),
            None => name.clone(),
        })
        .collect()
}

/// Where the alarm's red is in its slow breathing at `mono`, 0–1.
fn breathe(mono: f64) -> f32 {
    let period = f64::from(theme::MS_ALARM_BREATHE) / 1000.0;
    let phase = (mono / period).fract() as f32;
    0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()
}

/// A slider's 0–1 as the whole percent it sets.
fn whole_percent(fraction: f32) -> u8 {
    (fraction.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Resistance past the first or last page: the page follows the finger less
/// and less, approaching a third of the width. The formula iOS uses.
fn rubber_band(dx: f32) -> f32 {
    const C: f32 = 0.55;
    let limit = WIDTH / 3.0;
    (1.0 - 1.0 / (dx.abs() * C / limit + 1.0)) * limit * dx.signum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::Unit;
    use crate::widget::edge_flags;

    fn at(s: &str) -> Zoned {
        format!("2026-06-09T{s}-04:00[America/New_York]")
            .parse()
            .unwrap()
    }

    fn temp(name: &str, c: f64) -> Input {
        Input::Signal(name.into(), Value::Number(c, Unit::Celsius))
    }

    #[test]
    fn draws_once_then_only_on_change() {
        let mut e = Engine::new(Config::default_layout());
        assert!(e.frame(&at("16:17:05"), 0.0).is_some(), "first frame");
        assert!(e.frame(&at("16:17:30"), 0.0).is_none(), "nothing changed");

        e.handle(temp("cpu.temp", 50.0));
        assert!(
            e.frame(&at("16:17:31"), 0.0).is_some(),
            "visible signal changed"
        );

        e.handle(temp("cpu.load", 20.0));
        assert!(
            e.frame(&at("16:17:32"), 0.0).is_none(),
            "cpu.load is not on page 1"
        );

        assert!(e.frame(&at("16:18:00"), 0.0).is_some(), "the minute turned");
    }

    #[test]
    fn hidden_signals_are_still_recorded() {
        let mut e = Engine::new(Config::default_layout());
        e.handle(temp("cpu.load", 20.0));
        e.handle(Input::ShowPage(2));
        assert_eq!(e.signals().history("cpu.load"), [20.0]);
        assert!(e.frame(&at("16:17:05"), 0.0).is_some());
    }

    #[test]
    fn waits_for_the_next_minute_only_with_a_clock() {
        let mut e = Engine::new(Config::default_layout());
        assert_eq!(
            e.next_wait(&at("16:17:05"), 0.0),
            Some(Duration::from_secs(55))
        );
        e.handle(Input::ShowPage(1)); // Performance: no clock
        assert_eq!(e.next_wait(&at("16:17:05"), 0.0), None);
    }

    #[test]
    fn stepping_stops_at_the_ends() {
        let mut e = Engine::new(Config::default_layout());
        let last = e.config().pages.len() - 1;
        e.handle(Input::Step(-1));
        assert_eq!(e.page(), 0);
        e.handle(Input::Step(10));
        assert_eq!(e.page(), last);
        e.handle(Input::ShowPage(99));
        assert_eq!(e.page(), last);
    }

    #[test]
    fn reload_keeps_the_page_by_name() {
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(2)); // "System"
        let mut c = Config::default_layout();
        c.pages.remove(0); // "System" is now index 1
        e.handle(Input::Config(Box::new(c)));
        assert_eq!(e.page(), 1);
        assert_eq!(e.config().pages[e.page()].name, "System");
    }

    /// A reload never puts a blank frame on the strip: whether the layout
    /// is the same, its page moved, or its page gone, every frame drawn
    /// after it, until the strip is still, shows a page (cards on the
    /// ground), as the one before it did.
    #[test]
    fn a_reload_never_sends_a_blank_frame() {
        let now = at("16:17:05");
        let blank = |f: &Canvas| f.rgba().chunks(4).all(|p| p == &f.rgba()[..4]);
        let same = Config::default_layout();
        let mut moved = Config::default_layout();
        moved.pages.remove(0);
        let mut gone = Config::default_layout();
        gone.pages.truncate(1);
        for (what, c) in [("same", same), ("moved", moved), ("gone", gone)] {
            let mut e = Engine::new(Config::default_layout());
            e.handle(Input::ShowPage(2));
            let before = e.frame(&now, 1.0).expect("the first frame");
            assert!(!blank(&before));
            e.handle(Input::Config(Box::new(c)));
            let mut t = 1.0;
            let mut drawn = 0;
            loop {
                t += 1.0 / 60.0;
                if let Some(f) = e.frame(&now, t) {
                    drawn += 1;
                    assert!(!blank(&f), "{what}: a blank frame at {t}");
                }
                if !e.animating() || t > 5.0 {
                    break;
                }
            }
            assert!(drawn >= 1, "{what}: the reload redraws");
        }
    }

    #[test]
    fn reload_without_the_page_stays_in_range() {
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(3));
        let mut c = Config::default_layout();
        c.pages.truncate(1);
        e.handle(Input::Config(Box::new(c)));
        assert_eq!(e.page(), 0);
    }

    /// Drags from `from` to `to` over `secs` at 500 Hz, lifts, then runs
    /// the animation to rest at 60 fps. Returns the number of frames drawn.
    fn swipe(e: &mut Engine, from: f32, to: f32, secs: f64) -> usize {
        swipe_from(e, 10.0, from, to, secs)
    }

    /// `swipe`, starting at time `start`.
    fn swipe_from(e: &mut Engine, start: f64, from: f32, to: f32, secs: f64) -> usize {
        swipe_until(e, start, from, to, secs, Engine::animating)
    }

    /// As `swipe_from`, but only until the page stands still: a page's
    /// name, fading in and straight out, is still on the strip.
    fn swipe_landing(e: &mut Engine, start: f64, from: f32, to: f32, secs: f64) {
        swipe_until(e, start, from, to, secs, |e| e.motion != Motion::Still);
    }

    fn swipe_until(
        e: &mut Engine,
        start: f64,
        from: f32,
        to: f32,
        secs: f64,
        busy: fn(&Engine) -> bool,
    ) -> usize {
        let samples = (secs * 500.0) as usize;
        let mut t = start;
        for i in 0..=samples {
            let x = from + (to - from) * i as f32 / samples as f32;
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.002;
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: t,
        });
        let mut frames = 0;
        while busy(e) {
            t += 1.0 / 60.0;
            e.frame(&at("16:17:05"), t);
            frames += 1;
            assert!(frames < 120, "settles within 2 s");
        }
        frames
    }

    /// Page A: a clock that taps to page B (0–99), media with tap and hold
    /// (100–199), and a reading with no action (200–299). Page B: a clock.
    fn tappable() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "clock"
            width = 100
            tap = { page = "B" }
            [[page.widget]]
            type = "media"
            width = 100
            tap = { media = "play-pause" }
            hold = { run = ["pavucontrol"] }
            [[page.widget]]
            type = "value"
            width = 100
            label = "CPU"
            signal = "cpu.temp"

            [[page]]
            name = "B"
            [[page.widget]]
            type = "clock"
            width = 640
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    /// Holds a still finger at `x` for `secs`, sampling at 500 Hz.
    fn press(e: &mut Engine, x: f32, secs: f64) {
        let mut t = 10.0;
        while t < 10.0 + secs {
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.002;
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: t,
        });
    }

    fn pixel(canvas: &Canvas, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * crate::WIDTH + x) * 4) as usize;
        let rgba = canvas.rgba();
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    }

    #[test]
    fn a_finger_on_an_action_lights_its_zone_at_once() {
        let mut e = tappable();
        // A live reading: with none, its card would be a key to the
        // settings window.
        e.handle(temp("cpu.temp", 50.0));
        let now = at("16:17:05");
        e.frame(&now, 0.0);
        let lit = theme::CARD.mix(theme::KEY, 0.4);
        let lit = [lit.r, lit.g, lit.b];

        // The clock shows page B on a tap. (The idle media card beside it
        // is drawn as a key, which sinks rather than lights.)
        e.handle(Input::Touch {
            down: true,
            x: 50.0,
            at: 10.0,
        });
        let frame = e.frame(&now, 10.0).expect("the first sample redraws");
        assert_eq!(pixel(&frame, 50, 9), lit, "clock zone lit");
        assert_ne!(pixel(&frame, 150, 9), lit, "media zone not lit");

        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 10.1,
        });
        let frame = e.frame(&now, 10.1).expect("lifting redraws");
        assert_ne!(pixel(&frame, 50, 9), lit);

        // No action under the finger: nothing lights, nothing redraws.
        e.handle(Input::Touch {
            down: true,
            x: 250.0,
            at: 11.0,
        });
        assert!(e.frame(&now, 11.0).is_none());
    }

    #[test]
    fn an_idle_media_card_opens_what_the_music_key_runs() {
        let text = "[[page]]\nname = \"A\"\n\
            [[page.widget]]\ntype = \"media\"\nwidth = 320\n\
            [[page.widget]]\ntype = \"key\"\nwidth = 320\nlabel = \"Music\"\n\
            tap = { run = [\"rhythmbox\"] }\n";
        let mut e = Engine::new(Config::parse(text).expect("valid"));
        press(&mut e, 150.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec!["rhythmbox".into()]))]
        );
    }

    /// The default Music key asks the daemon to open the player and stays
    /// on its page: showing the fallback page is the daemon's to do, only
    /// when no player is found.
    #[test]
    fn the_default_music_key_asks_for_the_player() {
        let config = Config::default_layout();
        let launch = config.page_index("Launch").expect("a Launch page");
        let mut e = Engine::new(config);
        e.handle(Input::ShowPage(launch));
        // The fifth 128 px zone.
        press(&mut e, 4.0 * 128.0 + 64.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Player {
                fallback: Some("Music".into())
            })]
        );
        assert_eq!(e.page(), launch);
    }

    #[test]
    fn taps_and_holds_act() {
        let mut e = tappable();
        e.handle(temp("cpu.temp", 50.0));
        press(&mut e, 150.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Media(
                crate::config::MediaCommand::PlayPause
            ))]
        );
        press(&mut e, 150.0, 0.7);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec!["pavucontrol".into()]))]
        );
        assert!(e.take_effects().is_empty(), "taken once");

        press(&mut e, 250.0, 0.1); // no action there
        assert!(e.take_effects().is_empty());
        assert_eq!(e.page(), 0);
        press(&mut e, 50.0, 0.1);
        assert_eq!(e.page(), 1, "page actions are done by the engine");
    }

    /// The default System page with its readings in, the GPU's source
    /// then gone: its card is lost.
    fn gpu_lost() -> (Engine, usize) {
        let config = Config::default_layout();
        let system = config.page_index("System").expect("a System page");
        let mut e = Engine::new(config);
        e.handle(Input::ShowPage(system));
        e.tick(5.0);
        for (name, v) in [("cpu.temp", 50.0), ("gpu.temp", 60.0)] {
            e.handle(temp(name, v));
        }
        for name in ["cpu.load", "gpu.load", "mem.used"] {
            e.handle(Input::Signal(
                name.into(),
                Value::Number(20.0, Unit::Percent),
            ));
        }
        e.handle(Input::Signal(
            "net.down".into(),
            Value::Number(1e4, Unit::BytesPerSecond),
        ));
        e.handle(Input::Forget("gpu.temp".into()));
        (e, system)
    }

    /// A lost card is a key: a tap asks for the settings window at that
    /// widget, and the finger lights it as it lands, as on any key. A live
    /// card beside it stays inert.
    #[test]
    fn a_lost_card_opens_the_settings_window_at_it() {
        let (mut e, system) = gpu_lost();
        // The GPU is the second 192 px zone.
        press(&mut e, 288.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::OpenSettings(WidgetAt::Page {
                page: system,
                zone: 1
            })]
        );
        assert_eq!(e.page(), system, "no page change");
        // The CPU is live: a tap there does nothing.
        press(&mut e, 96.0, 0.1);
        assert!(e.take_effects().is_empty());

        // Lit as the finger lands.
        e.handle(Input::Touch {
            down: true,
            x: 288.0,
            at: 20.0,
        });
        assert!(
            matches!(e.pressed, Some(Lit::Zone(Row::Page(p), 1, None)) if p == system),
            "{:?}",
            e.pressed
        );
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 20.05,
        });
        assert_eq!(e.take_effects().len(), 1, "that touch was a tap too");

        // Back: inert again.
        e.handle(temp("gpu.temp", 61.0));
        press(&mut e, 288.0, 0.1);
        assert_eq!(e.take_effects(), []);
    }

    /// No reading yet and not set up are dead ends too: both open the
    /// window at the widget. A key with no action is not set up.
    #[test]
    fn no_reading_and_not_set_up_open_the_settings_window_too() {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "value"
            width = 200
            label = "CPU"
            signal = "cpu.temp"
            [[page.widget]]
            type = "value"
            width = 200
            label = ""
            signal = ""
            [[page.widget]]
            type = "key"
            width = 200
            "#,
        )
        .unwrap();
        let mut e = Engine::new(config);
        for (x, zone) in [(100.0, 0), (300.0, 1), (500.0, 2)] {
            press(&mut e, x, 0.1);
            assert_eq!(
                e.take_effects(),
                [Effect::OpenSettings(WidgetAt::Page { page: 0, zone })],
                "zone {zone}"
            );
        }
    }

    /// The owner's own tap that does something wins over the settings
    /// window, lost or not. One that only shows a page gives way while the
    /// reading is lost, and only then: before the first reading and with
    /// one, it shows its page.
    #[test]
    fn a_lost_cards_own_tap_wins_unless_it_only_shows_a_page() {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "value"
            width = 320
            label = "CPU"
            signal = "cpu.temp"
            tap = { page = "B" }
            [[page.widget]]
            type = "value"
            width = 320
            label = "GPU"
            signal = "gpu.temp"
            tap = { run = ["nvidia-settings"] }
            [[page]]
            name = "B"
            "#,
        )
        .unwrap();
        let mut e = Engine::new(config);
        press(&mut e, 160.0, 0.1);
        assert!(e.take_effects().is_empty());
        assert_eq!(e.page(), 1, "no reading yet: its page");
        e.handle(Input::ShowPage(0));
        e.handle(temp("cpu.temp", 50.0));
        e.handle(temp("gpu.temp", 50.0));
        e.handle(Input::Forget("cpu.temp".into()));
        e.handle(Input::Forget("gpu.temp".into()));
        press(&mut e, 480.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec!["nvidia-settings".into()]))]
        );
        press(&mut e, 160.0, 0.1);
        let at = WidgetAt::Page { page: 0, zone: 0 };
        assert_eq!(e.take_effects(), [Effect::OpenSettings(at)]);
        assert_eq!(e.page(), 0, "no page change");
        e.handle(temp("cpu.temp", 51.0));
        press(&mut e, 160.0, 0.1);
        assert!(e.take_effects().is_empty());
        assert_eq!(e.page(), 1, "the reading is back, and its page with it");
    }

    /// Locked, the strip shows no card, and a touch does nothing; the
    /// alarm takes every touch; a long press is no tap.
    #[test]
    fn a_lost_card_does_nothing_while_locked_under_the_alarm_or_held() {
        let (mut e, _) = gpu_lost();
        e.handle(Input::Presence(Presence {
            locked: true,
            dark: false,
        }));
        press(&mut e, 288.0, 0.1);
        assert!(e.take_effects().is_empty(), "locked");
        e.handle(Input::Presence(Presence::default()));

        press(&mut e, 288.0, 0.7);
        assert!(e.take_effects().is_empty(), "a hold is not a tap");

        // The CPU goes critical: the alarm is up over the whole strip.
        e.handle(temp("cpu.temp", 99.0));
        assert!(e.alarm().is_some());
        press(&mut e, 288.0, 0.1);
        assert!(e.take_effects().is_empty(), "under the alarm");
    }

    /// A lost card on a takeover names the takeover's widget.
    #[test]
    fn a_lost_card_on_a_takeover_names_the_takeover() {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "clock"
            width = 640
            [[takeover]]
            name = "Hot"
            on_change = ["gpu.temp"]
            seconds = 5
            [[takeover.widget]]
            type = "value"
            width = 640
            label = "GPU"
            signal = "gpu.temp"
            "#,
        )
        .unwrap();
        let mut e = Engine::new(config);
        e.handle(temp("gpu.temp", 50.0));
        e.handle(Input::Forget("gpu.temp".into()));
        e.handle(Input::ShowTakeover {
            name: "Hot".into(),
            seconds: 30.0,
        });
        assert_eq!(e.takeover(), Some("Hot"));
        press(&mut e, 320.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::OpenSettings(WidgetAt::Takeover {
                takeover: 0,
                zone: 0
            })]
        );
    }

    const TAP_LOST_CARD: &str = include_str!("../tests/traces/tap-lost-card.trace");

    /// A real tap's timing, on the lost GPU card of the default System
    /// page, asks for the settings window once.
    #[test]
    fn a_traced_tap_on_a_lost_card_opens_the_settings_window() {
        let (mut e, system) = gpu_lost();
        let r = replay(&mut e, TAP_LOST_CARD, 30.0, |_, _| {});
        let opened: Vec<_> = r
            .effects
            .iter()
            .filter(|(_, fx)| matches!(fx, Effect::OpenSettings(_)))
            .map(|(_, fx)| fx.clone())
            .collect();
        assert_eq!(
            opened,
            [Effect::OpenSettings(WidgetAt::Page {
                page: system,
                zone: 1
            })]
        );
    }

    #[test]
    fn a_swipe_from_a_lit_zone_turns_it_off_and_acts_on_nothing() {
        let mut e = tappable();
        swipe(&mut e, 150.0, 20.0, 0.1);
        assert_eq!(e.pressed, None);
        assert!(e.take_effects().is_empty());
    }

    /// Page A: a volume slider (0–199), a clock (200–299), a seek slider
    /// (300–499) and a run slider (500–639). Page B: a clock.
    fn sliders() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "slider"
            width = 200
            label = "Volume"
            controls = "volume"
            [[page.widget]]
            type = "clock"
            width = 100
            [[page.widget]]
            type = "slider"
            width = 200
            label = "Position"
            controls = "seek"
            [[page.widget]]
            type = "slider"
            width = 140
            label = "Screen"
            controls = { run = ["ddcutil", "setvcp", "10", "{value}"] }

            [[page]]
            name = "B"
            [[page.widget]]
            type = "clock"
            width = 640
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    /// Drags from `from` to `to` over `secs` at the strip's ~100 Hz, lifts.
    fn drag(e: &mut Engine, from: f32, to: f32, secs: f64) {
        let samples = (secs * 100.0) as usize;
        let mut t = 50.0;
        for i in 0..=samples {
            let x = from + (to - from) * i as f32 / samples.max(1) as f32;
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.01;
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: t,
        });
    }

    #[test]
    fn a_volume_drag_sends_each_level_once_and_never_swipes() {
        let mut e = sliders();
        let pad = theme::CARD_INSET + theme::PAD;
        drag(&mut e, pad, 200.0 - pad, 0.3);
        let levels: Vec<u8> = e
            .take_effects()
            .into_iter()
            .map(|fx| match fx {
                Effect::Volume(v) => v,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(levels.last(), Some(&100));
        assert!(levels.windows(2).all(|w| w[0] < w[1]), "{levels:?}");
        assert!(
            levels[0] <= 15,
            "starts from the value it had (none: 0), not a jump: {levels:?}"
        );
        assert_eq!(e.page(), 0, "a drag on a slider is not a swipe");
        assert!(e.slide.is_none());
    }

    #[test]
    fn a_lift_bounce_on_a_slider_sets_nothing() {
        let mut e = sliders();
        e.handle(Input::Touch {
            down: true,
            x: 120.0,
            at: 9.0,
        });
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 9.01,
        });
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn seek_waits_for_release_and_run_fills_in_the_value() {
        let mut e = sliders();
        e.handle(Input::Signal(
            "media.length".into(),
            Value::Number(200.0, Unit::None),
        ));
        let pad = theme::CARD_INSET + theme::PAD;
        let mid = 300.0 + 100.0; // the middle of the seek bar
        drag(&mut e, 300.0 + pad, mid, 0.2);
        assert_eq!(e.take_effects(), [Effect::Seek(100.0)]);

        // The run slider's bar is 118 px; with nothing set yet it starts at
        // 0, so 59 px to the right is 50.
        drag(&mut e, 520.0, 579.0, 0.1);
        let fx = e.take_effects();
        let Some(Effect::Run(argv)) = fx.last() else {
            panic!("{fx:?}")
        };
        assert_eq!(argv, &["ddcutil", "setvcp", "10", "50"]);
        // Held still, it sets nothing; the last value set is where the
        // next drag starts from.
        drag(&mut e, 600.0, 600.0, 0.1);
        assert!(e.take_effects().is_empty());
        drag(&mut e, 600.0, 570.5, 0.1);
        let fx = e.take_effects();
        assert!(
            matches!(fx.last(), Some(Effect::Run(argv)) if argv[3] == "25"),
            "{fx:?}"
        );
    }

    #[test]
    fn a_swipe_starting_beside_a_slider_still_swipes() {
        let mut e = sliders();
        swipe(&mut e, 290.0, 60.0, 0.1); // lands on the clock, crosses the volume
        assert_eq!(e.page(), 1);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn a_flick_left_moves_to_the_next_page() {
        let mut e = Engine::new(Config::default_layout());
        let frames = swipe(&mut e, 500.0, 300.0, 0.1);
        assert_eq!(e.page(), 1);
        assert!(frames > 5, "animated, not a jump: {frames} frames");
    }

    #[test]
    fn a_slow_short_drag_springs_back() {
        let mut e = Engine::new(Config::default_layout());
        swipe(&mut e, 500.0, 420.0, 1.0); // 12% of the width, slowly
        assert_eq!(e.page(), 0);
    }

    #[test]
    fn the_first_page_rubber_bands_and_stays() {
        let mut e = Engine::new(Config::default_layout());
        // Drag right by 300 px on the first page, then hold.
        for i in 0..=150 {
            let x = 100.0 + 2.0 * i as f32;
            e.handle(Input::Touch {
                down: true,
                x,
                at: 10.0 + i as f64 * 0.002,
            });
        }
        let Motion::Drag { offset } = e.motion else {
            panic!("dragging")
        };
        assert!(offset > 0.0 && offset < 120.0, "resists: {offset}");
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 10.4,
        });
        let mut t = 10.4;
        while e.animating() {
            t += 1.0 / 60.0;
            e.frame(&at("16:17:05"), t);
        }
        assert_eq!(e.page(), 0);
    }

    /// The last page resists a drag to the left as the first does to the
    /// right, and stays.
    #[test]
    fn the_last_page_rubber_bands_and_stays() {
        let mut e = Engine::new(Config::default_layout());
        let last = e.page_count() - 1;
        e.handle(Input::ShowPage(last));
        // Drag left by 300 px on the last page, then hold.
        for i in 0..=150 {
            let x = 540.0 - 2.0 * i as f32;
            e.handle(Input::Touch {
                down: true,
                x,
                at: 10.0 + i as f64 * 0.002,
            });
        }
        let Motion::Drag { offset } = e.motion else {
            panic!("dragging")
        };
        assert!(offset < 0.0 && offset > -120.0, "resists: {offset}");
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 10.4,
        });
        let mut t = 10.4;
        while e.animating() {
            t += 1.0 / 60.0;
            e.frame(&at("16:17:05"), t);
        }
        assert_eq!(e.page(), last);
    }

    #[test]
    fn frames_during_a_drag_show_both_pages() {
        let mut e = Engine::new(Config::default_layout());
        let first = e.frame(&at("16:17:05"), 0.0).unwrap();
        for i in 0..=100 {
            let x = 600.0 - 3.0 * i as f32;
            e.handle(Input::Touch {
                down: true,
                x,
                at: 10.0 + i as f64 * 0.002,
            });
        }
        let mid = e.frame(&at("16:17:05"), 10.2).unwrap();
        assert_ne!(first.rgba(), mid.rgba());
    }

    /// Page A: a clock. Page B: media. Takeovers for the track (5 s, media
    /// and seek) and the volume (2 s, one slider).
    fn covered() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "clock"
            width = 640

            [[page]]
            name = "B"
            [[page.widget]]
            type = "media"
            width = 640

            [[takeover]]
            name = "Now playing"
            on_change = ["media.title"]
            seconds = 5
            [[takeover.widget]]
            type = "media"
            width = 320
            [[takeover.widget]]
            type = "slider"
            width = 320
            label = "Position"
            controls = "seek"

            [[takeover]]
            name = "Volume"
            on_change = ["volume.level"]
            seconds = 2
            [[takeover.widget]]
            type = "slider"
            width = 640
            label = "Volume"
            controls = "volume"
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    fn title(t: &str) -> Input {
        Input::Signal("media.title".into(), Value::Text(t.into()))
    }

    #[test]
    fn a_change_covers_the_strip_until_its_time_is_up() {
        let mut e = covered();
        let now = at("16:17:05");
        e.handle(title("First"));
        assert_eq!(e.takeover(), None, "a first reading is not a change");
        e.frame(&now, 0.0);

        e.handle(title("Second"));
        assert_eq!(e.takeover(), Some("Now playing"));
        assert!(e.frame(&now, 1.0).is_some(), "drawn at once");
        assert_eq!(
            e.next_wait(&now, 1.0),
            Some(Duration::from_secs(5)),
            "wakes when it ends, sooner than the minute"
        );
        assert!(e.frame(&now, 5.9).is_none());
        assert!(e.frame(&now, 6.0).is_some(), "the page again");
        assert_eq!(e.takeover(), None);

        e.handle(title(""));
        assert_eq!(e.takeover(), None, "nothing playing is not news");
    }

    #[test]
    fn a_takeover_fades_in_and_out_and_frames_come_only_while_it_moves() {
        let mut e = covered();
        let now = at("16:17:05");
        e.handle(title("First"));
        let page = e.frame(&now, 0.0).expect("the page").rgba().to_vec();
        e.tick(10.0);
        e.handle(title("Second"));
        let mid = e.frame(&now, 10.1).expect("fading in").rgba().to_vec();
        assert_eq!(e.next_wait(&now, 10.1), Some(Duration::ZERO), "paced");
        let full = e.frame(&now, 10.5).expect("faded in").rgba().to_vec();
        assert!(mid != page && mid != full, "part way between the two");
        assert!(e.next_wait(&now, 10.5) > Some(Duration::from_secs(4)));
        assert!(e.frame(&now, 11.0).is_none(), "nothing moves: no frame");
        // At its time the takeover fades out over the page, from the frame
        // that finds it over.
        let mut t = 14.0;
        while e.takeover().is_some() {
            t += 0.05;
            e.frame(&now, t);
        }
        assert!(t < 15.5, "over after its five seconds: {t}");
        let out = e.frame(&now, t + 0.15).expect("fading out").rgba().to_vec();
        assert!(out != page && out != full);
        assert_eq!(e.frame(&now, 16.0).expect("gone").rgba(), &page[..]);
    }

    #[test]
    fn a_partial_takeover_snaps_to_the_card_edges_under_it() {
        let text = "[[page]]\nname = \"A\"\n\
            [[page.widget]]\ntype = \"clock\"\nwidth = 204\n\
            [[page.widget]]\ntype = \"clock\"\nwidth = 204\n\
            [[page.widget]]\ntype = \"clock\"\nwidth = 232\n\
            [[takeover]]\nname = \"V\"\non_change = [\"volume.level\"]\nseconds = 2\n\
            align = \"right\"\nwidth = 320\n\
            [[takeover.widget]]\ntype = \"slider\"\nwidth = 320\nlabel = \"V\"\ncontrols = \"volume\"\n";
        let mut e = Engine::new(Config::parse(text).expect("valid"));
        e.handle(Input::Signal(
            "volume.level".into(),
            Value::Number(40.0, Unit::Percent),
        ));
        e.handle(Input::Signal(
            "volume.level".into(),
            Value::Number(55.0, Unit::Percent),
        ));
        assert_eq!(e.takeover(), Some("V"));
        let row = Row::Takeover(0);
        // 232 is nearer 320, but would cramp the slider under the floor:
        // it ends at the next card edge out, covering that card whole.
        assert_eq!(e.span(row), (204, 436));
        assert_eq!(e.widths(row), [436]);
        assert_eq!(e.zone_span(row, 0), 204..640);
        assert_eq!(e.hit(300.0), Some((row, 0)));
        assert_eq!(e.hit(150.0), Some((Row::Page(0), 0)));
    }

    #[test]
    fn no_takeover_for_what_the_page_already_shows() {
        let mut e = covered();
        e.handle(Input::ShowPage(1)); // the media page
        e.handle(title("First"));
        e.handle(title("Second"));
        assert_eq!(e.takeover(), None);
    }

    #[test]
    fn a_touch_keeps_it_up_and_a_swipe_puts_the_page_back() {
        let mut e = covered();
        let now = at("16:17:05");
        e.handle(title("First"));
        e.handle(title("Second"));
        e.frame(&now, 0.0); // ends at 5 s
        press(&mut e, 100.0, 0.1); // at 10 s: now ends at 15 s
        e.frame(&now, 10.2);
        assert_eq!(e.takeover(), Some("Now playing"), "{:?}", e.cover);

        swipe(&mut e, 300.0, 100.0, 0.1);
        assert_eq!(e.takeover(), None);
        assert_eq!(e.page(), 0, "the swipe only dismissed it");
    }

    #[test]
    fn a_slider_on_a_takeover_works_and_restarts_its_time() {
        let mut e = covered();
        let level = |v| Input::Signal("volume.level".into(), Value::Number(v, Unit::Percent));
        e.handle(level(100.0));
        e.handle(level(90.0));
        assert_eq!(e.takeover(), Some("Volume"));
        e.frame(&at("16:17:05"), 0.0);
        // The bar is 624 px: 156 px to the left is a quarter, from 90 to 65.
        drag(&mut e, 300.0, 144.0, 0.2);
        let fx = e.take_effects();
        assert_eq!(fx.last(), Some(&Effect::Volume(65)), "{fx:?}");
        let Some(Cover {
            until: Some(until), ..
        }) = e.cover
        else {
            panic!("{:?}", e.cover)
        };
        assert!(until > 50.0 + 2.0, "the drag at 50 s restarted it: {until}");
        // The level the drag set comes back as a reading: still the same
        // takeover, not a new one.
        e.handle(level(65.0));
        assert_eq!(e.takeover(), Some("Volume"));
    }

    #[test]
    fn a_takeover_shown_on_request_lasts_its_lease() {
        let mut e = covered();
        let now = at("16:17:05");
        let show = || Input::ShowTakeover {
            name: "Volume".into(),
            seconds: 15.0,
        };
        e.handle(show());
        assert_eq!(e.takeover(), Some("Volume"));
        e.frame(&now, 0.0);
        e.frame(&now, 1.0); // its fade in is over
        assert!(e.frame(&now, 10.0).is_none(), "longer than its own 2 s");
        e.handle(show());
        e.frame(&now, 10.0);
        assert_eq!(e.takeover(), Some("Volume"));
        e.frame(&now, 24.0);
        assert_eq!(
            e.takeover(),
            Some("Volume"),
            "asked again: time starts over"
        );
        e.frame(&now, 25.0);
        assert_eq!(e.takeover(), None, "not renewed: it ends");

        e.handle(show());
        e.handle(Input::EndTakeover);
        assert_eq!(e.takeover(), None);
        e.handle(Input::ShowTakeover {
            name: "Nope".into(),
            seconds: 15.0,
        });
        assert_eq!(e.takeover(), None, "unknown names are ignored");
    }

    #[test]
    fn a_takeover_stays_through_a_reload_that_keeps_it() {
        let mut e = covered();
        e.handle(Input::ShowTakeover {
            name: "Volume".into(),
            seconds: 15.0,
        });
        let mut config = e.config().clone();
        config.takeovers[1].widgets[0] = config.takeovers[1].widgets[0].clone().with_width(600);
        e.handle(Input::Config(Box::new(config.clone())));
        assert_eq!(e.takeover(), Some("Volume"), "an edit to it keeps it");
        config.takeovers.remove(1);
        e.handle(Input::Config(Box::new(config)));
        assert_eq!(e.takeover(), None, "gone from the config: gone");
    }

    #[test]
    fn a_different_takeover_waits_for_the_finger_to_lift() {
        let mut e = covered();
        e.handle(title("First"));
        e.handle(Input::Touch {
            down: true,
            x: 100.0,
            at: 1.0,
        });
        e.handle(title("Second"));
        assert_eq!(e.takeover(), None);
    }

    #[test]
    fn a_forgotten_signal_is_shown_lost_and_returns_as_new() {
        let mut e = covered();
        let now = at("16:17:05");
        e.handle(title("First"));
        e.handle(Input::ShowPage(1)); // the media page
        e.frame(&now, 0.0);
        e.handle(Input::Forget("media.title".into()));
        assert!(e.signals().live("media.title").is_none());
        assert!(
            e.signals().lost_at("media.title").is_some(),
            "kept, as lost"
        );
        assert!(e.frame(&now, 0.1).is_some(), "redrawn without it");
        e.handle(Input::ShowPage(0));
        e.handle(title("Second"));
        assert_eq!(e.takeover(), None, "back again is a first reading");
    }

    // Relative sliders.

    fn volume(e: &mut Engine, v: f64) {
        e.handle(Input::Signal(
            "volume.level".into(),
            Value::Number(v, Unit::Percent),
        ));
    }

    /// Samples from `points` (time, x) with the finger down, then a lift
    /// at `lift`.
    fn trace(e: &mut Engine, points: &[(f64, f32)], lift: f64) {
        for &(at, x) in points {
            e.handle(Input::Touch { down: true, x, at });
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: lift,
        });
    }

    #[test]
    fn a_brush_on_a_slider_changes_nothing() {
        let mut e = sliders();
        volume(&mut e, 40.0);
        // A knuckle grazing it while typing: 20 ms, moving 10 px.
        trace(&mut e, &[(1.0, 120.0), (1.01, 125.0), (1.02, 130.0)], 1.02);
        assert!(e.take_effects().is_empty(), "a brush sets nothing");
        // A finger landing and resting, with a pixel of jitter.
        let rest: Vec<(f64, f32)> = (0..30)
            .map(|i| (2.0 + i as f64 * 0.01, 150.0 + (i % 2) as f32))
            .collect();
        trace(&mut e, &rest, 2.3);
        assert!(e.take_effects().is_empty(), "landing sets nothing");
        // A tap, on the volume and on the seek bar.
        e.handle(Input::Signal(
            "media.length".into(),
            Value::Number(200.0, Unit::None),
        ));
        press(&mut e, 30.0, 0.08);
        press(&mut e, 450.0, 0.08);
        assert!(e.take_effects().is_empty(), "a tap sets nothing");
        assert_eq!(e.page(), 0);
    }

    #[test]
    fn a_drag_moves_the_value_by_the_distance_from_where_it_was() {
        let mut e = sliders();
        let pad = theme::CARD_INSET + theme::PAD;
        let half = (200.0 - 2.0 * pad) / 2.0; // half the volume bar: 89 px
        volume(&mut e, 40.0);
        // From anywhere on the bar: half its length is half the range.
        drag(&mut e, 20.0, 20.0 + half, 0.3);
        assert_eq!(e.take_effects().last(), Some(&Effect::Volume(90)));
        volume(&mut e, 90.0);
        drag(&mut e, 180.0, 180.0 - half, 0.3);
        assert_eq!(e.take_effects().last(), Some(&Effect::Volume(40)));
        volume(&mut e, 40.0);
        // Clamped to the range, however far the finger goes.
        drag(&mut e, 100.0, 199.0, 0.3);
        drag(&mut e, 10.0, 199.0, 0.3);
        let fx = e.take_effects();
        assert_eq!(fx.last(), Some(&Effect::Volume(100)), "{fx:?}");
    }

    #[test]
    fn a_finger_on_a_slider_is_shown_held_at_its_value() {
        let mut e = sliders();
        volume(&mut e, 40.0);
        e.handle(Input::Touch {
            down: true,
            x: 150.0,
            at: 1.0,
        });
        let slide = e.slide.expect("the slider has the touch");
        assert!((slide.fraction - 0.4).abs() < 1e-6, "{slide:?}");
        let mut zones = e.bind(Row::Page(0), &at("16:17:05"), None);
        e.show_sliders(Row::Page(0), &mut zones);
        assert!(matches!(
            zones[0].view,
            WidgetView::Slider { active: true, fraction: Some(f), .. } if (f - 0.4).abs() < 1e-6
        ));
    }

    // Hold: armed at the threshold, fired on the lift.

    #[test]
    fn a_hold_arms_at_the_threshold_and_fires_once_on_the_lift() {
        let mut e = tappable();
        let now = at("16:17:05");
        let run = || vec![Effect::Act(Action::Run(vec!["pavucontrol".into()]))];
        let mut t = 10.0;
        while t < 10.49 {
            e.handle(Input::Touch {
                down: true,
                x: 150.0,
                at: t,
            });
            t += 0.01;
        }
        assert!(e.take_effects().is_empty(), "not before the threshold");
        let hold = e.hold().expect("on its way");
        assert_eq!(hold.zone, 100..200);
        assert!((0.95..1.0).contains(&hold.progress), "{hold:?}");
        e.handle(Input::Touch {
            down: true,
            x: 150.0,
            at: 10.5,
        });
        assert!(e.take_effects().is_empty(), "armed, not fired");
        let hold = e.hold().expect("armed: the fill stays full");
        assert_eq!(hold.progress, 1.0);
        assert!(e.frame(&now, 10.5).is_some(), "drawn full");
        assert!(!e.animating(), "a full fill needs no more frames");
        // A long hold: nothing until the lift, then the action once.
        trace(&mut e, &[(11.0, 150.0), (12.5, 150.0)], 13.0);
        assert_eq!(e.take_effects(), run(), "on the lift");
        assert!(e.take_effects().is_empty(), "once");
        assert_eq!(e.hold(), None);
    }

    #[test]
    fn a_hold_arms_without_a_sample_at_the_threshold() {
        let mut e = tappable();
        let now = at("16:17:05");
        e.handle(Input::Touch {
            down: true,
            x: 150.0,
            at: 10.0,
        });
        assert_eq!(e.hold().map(|h| h.progress), Some(0.0));
        e.tick(10.25);
        assert_eq!(e.hold().map(|h| h.progress), Some(0.5), "half way");
        assert!(e.animating(), "the fill is drawn as it grows");
        assert_eq!(e.next_wait(&now, 10.25), Some(Duration::ZERO));
        e.tick(10.5);
        assert!(e.take_effects().is_empty());
        assert_eq!(e.hold().map(|h| h.progress), Some(1.0));
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 11.0,
        });
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec!["pavucontrol".into()]))]
        );
    }

    #[test]
    fn a_hold_is_named_while_it_can_still_be_called_off() {
        use crate::text::drawn;
        let mut e = tappable();
        let now = at("16:17:05");
        e.handle(temp("cpu.temp", 50.0));
        e.frame(&now, 9.0);
        let mut at = 10.0;
        // Whether "Run pavucontrol" is on the strip `secs` after a finger
        // lands at `x`, sliding `by` at the end; then it lifts far off.
        let mut named = |x: f32, secs: f64, by: f32| {
            at += 5.0;
            e.frame(&now, at - 1.0);
            let down = |x, at| Input::Touch { down: true, x, at };
            e.handle(down(x, at));
            e.tick(at + secs);
            e.handle(down(x + by, at + secs));
            drawn::take();
            e.frame(&now, at + secs);
            let words: Vec<String> = drawn::take().into_iter().map(|d| d.text).collect();
            e.handle(Input::Touch {
                down: false,
                x: 0.0,
                at: at + secs + 0.01,
            });
            words.join(" ").contains("Run") && words.join(" ").contains("pavuc")
        };
        assert!(!named(150.0, 0.0, 0.0), "landing");
        // The longest tap ever recorded.
        assert!(!named(150.0, 0.22, 0.0), "a tap");
        assert!(named(150.0, 0.26, 0.0), "no tap any more");
        assert!(named(150.0, 0.5, 0.0), "armed");
        assert!(named(150.0, 3.0, 0.0), "for as long as it is");
        assert!(!named(150.0, 1.0, 60.0), "called off");
        assert!(!named(250.0, 0.4, 0.0), "a hold with nothing of its own");
    }

    #[test]
    fn a_still_finger_wakes_the_engine_at_the_threshold_even_with_no_hold_action() {
        // On the reading: nothing fills, but the press must arm on time, so
        // a slide after it is a hold-then-slide and not a swipe.
        let mut e = tappable();
        let now = at("16:17:05");
        e.handle(Input::Touch {
            down: true,
            x: 250.0,
            at: 10.0,
        });
        assert_eq!(e.hold(), None);
        let wait = e.next_wait(&now, 10.1).expect("a wake-up");
        assert!((wait.as_secs_f64() - 0.4).abs() < 1e-6, "{wait:?}");
    }

    #[test]
    fn lifting_before_the_threshold_is_a_tap() {
        let mut e = tappable();
        press(&mut e, 150.0, 0.45);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Media(
                crate::config::MediaCommand::PlayPause
            ))]
        );
    }

    #[test]
    fn a_held_finger_that_slides_away_never_holds_nor_swipes() {
        // With one layout there is no picker: the slide does nothing.
        let mut e = tappable();
        let mut points: Vec<(f64, f32)> =
            (0..60).map(|i| (10.0 + i as f64 * 0.01, 150.0)).collect();
        points.extend((0..30).map(|i| (10.6 + i as f64 * 0.01, 150.0 - i as f32 * 5.0)));
        trace(&mut e, &points, 10.9);
        assert!(e.take_effects().is_empty(), "sliding away cancels the hold");
        assert_eq!(e.page(), 0, "and is no swipe");
        // On the reading, with no hold action: the same. (Before
        // 2026-11-22, resting first and then swiping changed page.)
        let mut points: Vec<(f64, f32)> =
            (0..60).map(|i| (20.0 + i as f64 * 0.002, 250.0)).collect();
        points.extend((0..100).map(|i| (20.6 + i as f64 * 0.002, 250.0 - i as f32 * 2.5)));
        trace(&mut e, &points, 20.8);
        let mut t = 20.8;
        while e.animating() {
            t += 1.0 / 60.0;
            e.frame(&at("16:17:05"), t);
        }
        assert_eq!(e.page(), 0, "not swiped");
        assert!(e.take_effects().is_empty());
    }

    // The critical alarm.

    /// Page A: CPU (crit 90) and a clock that taps to B. Page B: GPU (warn
    /// 75, crit 85) and a load with a second reading, mem.used (crit 95).
    /// A volume takeover.
    fn alarmed() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "value"
            width = 200
            label = "CPU"
            signal = "cpu.temp"
            crit = 90
            [[page.widget]]
            type = "clock"
            width = 200
            tap = { page = "B" }

            [[page]]
            name = "B"
            [[page.widget]]
            type = "value"
            width = 200
            label = "GPU"
            signal = "gpu.temp"
            warn = 75
            crit = 85
            [[page.widget]]
            type = "value"
            width = 200
            label = "Load"
            signal = "cpu.load"
            second = "mem.used"
            second_crit = 95

            [[takeover]]
            name = "Volume"
            on_change = ["volume.level"]
            seconds = 2
            [[takeover.widget]]
            type = "slider"
            width = 640
            label = "Volume"
            controls = "volume"
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    fn reading(e: &mut Engine, at: f64, signal: &str, v: f64) {
        e.tick(at);
        e.handle(Input::Signal(
            signal.into(),
            Value::Number(v, Unit::Celsius),
        ));
    }

    /// The names of the alarm's readings, as it gives them.
    fn alarm_labels(e: &Engine) -> Vec<String> {
        let held = e.alarm().map(|a| a.readings).unwrap_or_default();
        held.into_iter().map(|r| r.label).collect()
    }

    /// The alarm's one reading.
    fn alarm_one(e: &Engine) -> AlarmReading {
        let mut held = e.alarm().expect("the alarm is up").readings;
        assert_eq!(held.len(), 1);
        held.remove(0)
    }

    #[test]
    fn a_reading_going_critical_raises_the_alarm_until_ok() {
        let mut e = alarmed();
        let now = at("16:17:05");
        reading(&mut e, 0.0, "cpu.temp", 50.0);
        assert_eq!(e.alarm(), None);
        reading(&mut e, 1.0, "cpu.temp", 92.0);
        let one = alarm_one(&e);
        assert_eq!(
            (one.label.as_str(), one.value.as_str(), one.limit.as_str()),
            ("CPU", "92°", "90°")
        );
        assert_eq!(e.alarm().unwrap().ok, 546..640);
        let frame = e.frame(&now, 1.0).expect("drawn at once");
        let [r, g, _] = pixel(&frame, 300, 2);
        assert!(r > 160 && g < 70, "filled red, breathing: {r} {g}");
        // A tap off the OK key does nothing, even just left of it; on it,
        // acknowledges.
        trace(&mut e, &[(2.0, 100.0), (2.05, 100.0)], 2.1);
        assert!(e.alarm().is_some());
        trace(&mut e, &[(2.3, 540.0), (2.35, 540.0)], 2.4);
        assert!(e.alarm().is_some(), "540 is left of the key");
        trace(&mut e, &[(3.0, 550.0), (3.05, 550.0)], 3.1);
        assert_eq!(e.alarm(), None, "acknowledged");
        assert!(e.take_effects().is_empty());
        assert!(e.frame(&now, 3.1).is_some(), "the page again");
        reading(&mut e, 4.0, "cpu.temp", 96.0);
        assert_eq!(e.alarm(), None, "still critical is not a new rise");
    }

    #[test]
    fn a_first_reading_already_critical_raises_it_but_no_data_never_does() {
        let mut e = alarmed();
        e.handle(Input::Signal("cpu.temp".into(), Value::Text("n/a".into())));
        assert_eq!(e.alarm(), None, "text is no data");
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        assert_eq!(alarm_labels(&e), ["CPU"], "the user should know");
        e.handle(Input::Forget("cpu.temp".into()));
        assert_eq!(e.alarm(), None, "its source gone: no data, no alarm");
    }

    #[test]
    fn the_alarm_says_when_the_reading_is_back_under() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        let words = |e: &Engine| alarm_one(e).view().headline;
        assert_eq!(words(&e), "CPU is too hot");
        reading(&mut e, 1.0, "cpu.temp", 74.0);
        let view = alarm_one(&e).view();
        assert_eq!(
            (
                view.headline.as_str(),
                view.detail.as_str(),
                view.value.as_str()
            ),
            (
                "CPU was too hot",
                "Back under its 90° limit · check the fans",
                "74°"
            )
        );
        reading(&mut e, 2.0, "cpu.temp", 93.0);
        assert_eq!(words(&e), "CPU is too hot", "over again");
    }

    #[test]
    fn the_alarm_clears_itself_ten_seconds_after_the_reading_drops() {
        let mut e = alarmed();
        let now = at("16:17:05");
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        reading(&mut e, 5.0, "cpu.temp", 80.0);
        // The red breathes, so it wakes often; it clears at 15 s.
        let wait = e.next_wait(&now, 5.0).expect("a wake-up");
        assert!(wait <= Duration::from_millis(80), "{wait:?}");
        e.tick(14.9);
        assert!(e.alarm().is_some(), "not yet");
        reading(&mut e, 14.9, "cpu.temp", 91.0);
        reading(&mut e, 15.0, "cpu.temp", 80.0);
        e.tick(24.9);
        assert!(e.alarm().is_some(), "back over restarts the ten seconds");
        e.tick(25.0);
        assert_eq!(e.alarm(), None, "cleared");
        assert!(e.frame(&now, 25.0).is_some(), "the page again");
    }

    #[test]
    fn it_rearms_after_thirty_seconds_under_and_not_before() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        e.handle(Input::Acknowledge);
        assert_eq!(e.alarm(), None);
        // Under for 29 s, then over: not re-armed.
        reading(&mut e, 1.0, "cpu.temp", 80.0);
        reading(&mut e, 30.0, "cpu.temp", 95.0);
        assert_eq!(e.alarm(), None, "29 s under is not enough");
        // 20 s under, a moment over, 20 s under: still not 30 s in a row.
        reading(&mut e, 31.0, "cpu.temp", 80.0);
        reading(&mut e, 51.0, "cpu.temp", 92.0);
        reading(&mut e, 52.0, "cpu.temp", 80.0);
        reading(&mut e, 72.0, "cpu.temp", 92.0);
        assert_eq!(e.alarm(), None, "the 30 s must be unbroken");
        // 30 s under, then over: raised again.
        reading(&mut e, 73.0, "cpu.temp", 80.0);
        reading(&mut e, 103.0, "cpu.temp", 92.0);
        assert_eq!(alarm_labels(&e), ["CPU"]);
    }

    #[test]
    fn an_alarm_that_cleared_itself_rearms_the_same_way() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        reading(&mut e, 1.0, "cpu.temp", 80.0);
        e.tick(11.0);
        assert_eq!(e.alarm(), None, "cleared at 10 s");
        reading(&mut e, 20.0, "cpu.temp", 95.0);
        assert_eq!(e.alarm(), None, "19 s under");
        reading(&mut e, 21.0, "cpu.temp", 80.0);
        reading(&mut e, 51.0, "cpu.temp", 95.0);
        assert!(e.alarm().is_some(), "30 s under");
    }

    /// Draws the strip at `t` and waits long enough for a finger to answer
    /// for what it names; the time then.
    fn seen(e: &mut Engine, t: f64) -> f64 {
        e.frame(&at("16:17:05"), t);
        t + ALARM_SEEN + 0.01
    }

    /// Several critical readings are all named, the first to come first,
    /// and one OK answers for all of them.
    #[test]
    fn several_critical_readings_are_all_named_and_ok_takes_what_it_names() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        reading(&mut e, 1.0, "gpu.temp", 88.0);
        assert_eq!(alarm_labels(&e), ["CPU", "GPU"]);
        // A second reading has its own threshold, and is named by the
        // widget's label and its own (here none: the signal's last word).
        reading(&mut e, 2.0, "mem.used", 97.0);
        assert_eq!(alarm_labels(&e), ["CPU", "GPU", "Load used"]);
        let t = seen(&mut e, 2.0);
        assert_eq!(e.alarm_named.len(), 3, "all three on the strip");
        tap(&mut e, 630.0, t);
        assert_eq!(e.alarm(), None, "all acknowledged");
        reading(&mut e, 4.0, "gpu.temp", 90.0);
        reading(&mut e, 4.0, "cpu.temp", 99.0);
        assert_eq!(e.alarm(), None, "none raises again while still critical");
    }

    /// A tap on OK, or a swipe, answers only for what the strip had been
    /// naming for `ALARM_SEEN` when the finger landed. A reading that goes
    /// critical as the finger comes down, or under it, stays on the alarm.
    #[test]
    fn a_reading_that_appears_as_a_finger_lands_is_not_answered() {
        for swiped in [false, true] {
            let answer = |e: &mut Engine, t: f64| {
                if swiped {
                    swipe_from(e, t, 500.0, 200.0, 0.1);
                } else {
                    tap(e, 600.0, t);
                }
            };
            // A moment before the finger lands, drawn, but too late to
            // hold the finger back.
            let mut e = alarmed();
            reading(&mut e, 0.0, "cpu.temp", 95.0);
            seen(&mut e, 0.0);
            reading(&mut e, 2.0, "gpu.temp", 88.0);
            seen(&mut e, 2.0);
            answer(&mut e, 2.2);
            assert_eq!(alarm_labels(&e), ["GPU"], "swiped {swiped}");
            // The rest of that hurry answers nothing either.
            answer(&mut e, 2.4);
            let t = seen(&mut e, 2.8);
            assert_eq!(alarm_labels(&e), ["GPU"], "swiped {swiped}");
            answer(&mut e, t + 0.3);
            assert_eq!(e.alarm(), None, "seen, and answered");
            assert_eq!((e.page(), e.take_effects().len()), (0, 0));

            // Not drawn yet at all: a lone alarm too.
            let mut e = alarmed();
            reading(&mut e, 5.0, "cpu.temp", 95.0);
            answer(&mut e, 5.01);
            assert_eq!(alarm_labels(&e), ["CPU"], "never shown");
        }

        // Under the finger on OK: the lift answers for the one it saw.
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        let t = seen(&mut e, 0.0);
        let touch = |e: &mut Engine, down, at| e.handle(Input::Touch { down, x: 600.0, at });
        touch(&mut e, true, t);
        assert_eq!(e.pressed, Some(Lit::AlarmOk));
        reading(&mut e, t + 0.05, "gpu.temp", 88.0);
        e.frame(&at("16:17:05"), t + 0.05);
        assert_eq!(e.pressed, Some(Lit::AlarmOk), "still its key");
        touch(&mut e, true, t + 0.1);
        touch(&mut e, false, t + 0.12);
        assert_eq!(alarm_labels(&e), ["GPU"]);

        // A key that would do nothing does not light.
        touch(&mut e, true, t + 0.3);
        assert_eq!(e.pressed, None);
    }

    /// One that clears itself under a finger on OK takes only itself: the
    /// finger still answers for the others it saw. The last to clear
    /// leaves the finger nothing to press.
    #[test]
    fn a_reading_that_clears_itself_leaves_the_others_up() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        reading(&mut e, 0.0, "gpu.temp", 88.0);
        reading(&mut e, 1.0, "cpu.temp", 60.0);
        let states = |e: &Engine| -> Vec<String> {
            let held = e.alarm().unwrap().readings;
            held.iter().map(|r| r.view().state).collect()
        };
        assert_eq!(states(&e), ["was too hot", "too hot"]);
        seen(&mut e, 1.0);
        let touch = |e: &mut Engine, down, at| e.handle(Input::Touch { down, x: 600.0, at });
        touch(&mut e, true, 10.98);
        touch(&mut e, true, 11.01);
        assert_eq!(alarm_labels(&e), ["GPU"], "the CPU's ten seconds are up");
        touch(&mut e, false, 11.05);
        assert_eq!(e.alarm(), None, "and OK took the GPU");
    }

    /// Eight disks and two GPUs: more than fit. The strip names some and
    /// counts the rest; OK answers for the named, and the rest come up,
    /// until every one has been named. `Input::Acknowledge` takes them all.
    #[test]
    fn what_does_not_fit_on_the_alarm_comes_up_after_ok() {
        let signals: Vec<String> = (0..8).map(|i| format!("disk{i}.temp")).collect();
        let row: String = signals
            .iter()
            .map(|s| {
                format!(
                    "[[page.widget]]\ntype = \"value\"\nwidth = 80\nlabel = \"Disk\"\n\
                     signal = \"{s}\"\ncrit = 60\n"
                )
            })
            .collect();
        let page = format!("[[page]]\nname = \"Disks\"\n{row}");
        let mut e = Engine::new(Config::parse(&page).unwrap());
        for s in &signals {
            reading(&mut e, 0.0, s, 70.0);
        }
        let mut all = e.alarm().unwrap().readings;
        assert_eq!((all.len(), all[3].label.as_str()), (8, "Disk disk3"));
        let mut t = 0.0;
        let mut taps = 0;
        while e.alarm().is_some() {
            t = seen(&mut e, t);
            let named: Vec<String> = e.alarm_named.iter().map(|(s, _)| s.clone()).collect();
            assert!((1..8).contains(&named.len()), "{named:?}");
            tap(&mut e, 600.0, t);
            let left = e.alarm().map(|a| a.readings).unwrap_or_default();
            for r in all.drain(..named.len()) {
                assert!(named.contains(&r.signal), "in order: {named:?}");
            }
            assert_eq!(left, all, "only the named went");
            t += 0.3;
            taps += 1;
        }
        assert!((3..=4).contains(&taps), "{taps}");

        let mut e = Engine::new(Config::parse(&page).unwrap());
        for s in &signals {
            reading(&mut e, 0.0, s, 70.0);
        }
        e.handle(Input::Acknowledge);
        assert_eq!(e.alarm(), None);
    }

    /// No two readings on the alarm have one name; a name that is the only
    /// one of its kind is the card's own.
    #[test]
    fn readings_of_one_name_are_told_apart() {
        let names = |readings: &[(&str, &str)]| told_apart(readings);
        assert_eq!(
            names(&[
                ("gpu.temp", "GPU"),
                ("gpu.load", "GPU"),
                ("cpu.temp", "CPU")
            ]),
            ["GPU", "GPU load", "CPU"]
        );
        assert_eq!(
            names(&[("cpu.load", "Load"), ("gpu.load", "Load")]),
            ["Load cpu", "Load gpu"]
        );
        assert_eq!(
            names(&[("disk.nvme0.temp", "Disk"), ("disk.nvme1.temp", "Disk")]),
            ["Disk nvme0", "Disk nvme1"]
        );
        assert_eq!(
            names(&[("a.temp", ""), ("a.load", ""), ("b.used", "")]),
            ["a", "load", "b"]
        );
        assert_eq!(names(&[("gpu.load", "GPU")]), ["GPU"]);
        // On the alarm: the load is named the same whichever else is up,
        // and one reading alone goes by its card.
        let card = |signal: &str| {
            format!(
                "[[page.widget]]\ntype = \"value\"\nwidth = 200\nlabel = \"GPU\"\n\
                 signal = \"{signal}\"\ncrit = 90\n"
            )
        };
        let page = format!(
            "[[page]]\nname = \"A\"\n{}{}",
            card("gpu.temp"),
            card("gpu.load")
        );
        let mut e = Engine::new(Config::parse(&page).unwrap());
        percent(&mut e, 0.0, "gpu.load", 99.0);
        assert_eq!(alarm_one(&e).view().headline, "GPU is too high");
        reading(&mut e, 0.0, "gpu.temp", 95.0);
        assert_eq!(alarm_labels(&e), ["GPU load", "GPU"]);
    }

    #[test]
    fn the_alarm_comes_before_takeovers() {
        let mut e = alarmed();
        volume(&mut e, 50.0);
        volume(&mut e, 60.0);
        assert_eq!(e.takeover(), Some("Volume"));
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        assert!(e.alarm().is_some());
        assert_eq!(e.takeover(), None, "the alarm took the strip");
        volume(&mut e, 70.0);
        assert_eq!(e.takeover(), None, "a volume change does not replace it");
        assert!(e.alarm().is_some());
        e.handle(Input::ShowTakeover {
            name: "Volume".into(),
            seconds: 10.0,
        });
        assert_eq!(e.takeover(), None, "nor a request");
        e.handle(Input::Acknowledge);
        assert_eq!((e.takeover(), e.page()), (None, 0), "the page resumes");
    }

    #[test]
    fn a_swipe_puts_the_alarm_away_without_moving_the_page() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        seen(&mut e, 0.0);
        swipe(&mut e, 500.0, 200.0, 0.1);
        assert_eq!(e.alarm(), None);
        assert_eq!(e.page(), 0);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn a_touch_under_way_when_the_alarm_rises_does_nothing_more() {
        let mut e = alarmed();
        e.handle(Input::Touch {
            down: true,
            x: 300.0, // the clock, which taps to page B
            at: 1.0,
        });
        reading(&mut e, 1.02, "cpu.temp", 95.0);
        trace(&mut e, &[(1.05, 300.0)], 1.1);
        assert_eq!(e.page(), 0, "the tap did not reach the page");
        assert!(e.alarm().is_some(), "nor the alarm");
    }

    #[test]
    fn pages_say_whether_they_hold_a_warning_or_a_critical_reading() {
        let mut e = alarmed();
        assert_eq!(e.page_count(), 2);
        assert_eq!(e.page_severities(), [Severity::Ok, Severity::Ok], "no data");
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        reading(&mut e, 0.0, "gpu.temp", 80.0);
        assert_eq!(e.page_severities(), [Severity::Crit, Severity::Warn]);
        e.handle(Input::Acknowledge);
        assert_eq!(
            e.page_severity(0),
            Severity::Crit,
            "acknowledged, still critical"
        );
        reading(&mut e, 1.0, "mem.used", 96.0);
        assert_eq!(
            e.page_severity(1),
            Severity::Crit,
            "a second reading counts"
        );
        reading(&mut e, 2.0, "cpu.temp", 60.0);
        assert_eq!(e.page_severity(0), Severity::Ok);
        assert_eq!(e.page_severity(9), Severity::Ok, "no such page");
    }

    #[test]
    fn a_reload_keeps_the_alarm_state_of_readings_still_watched() {
        let mut e = alarmed();
        reading(&mut e, 0.0, "cpu.temp", 95.0);
        e.handle(Input::Config(Box::new(e.config().clone())));
        assert!(e.alarm().is_some(), "an edit elsewhere keeps it");
        e.handle(Input::Acknowledge);
        e.handle(Input::Config(Box::new(e.config().clone())));
        reading(&mut e, 1.0, "cpu.temp", 96.0);
        assert_eq!(e.alarm(), None, "and keeps it acknowledged");
    }

    // A takeover over part of the strip.

    /// Page A: a clock tapping to B (0–100) and media (100–640). Page B: a
    /// clock. A 200 px takeover at the right on `mode`, with a key.
    fn partial() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "clock"
            width = 100
            tap = { page = "B" }
            [[page.widget]]
            type = "media"
            width = 540
            tap = { media = "play-pause" }

            [[page]]
            name = "B"
            [[page.widget]]
            type = "clock"
            width = 640

            [[takeover]]
            name = "Mode"
            on_change = ["mode"]
            seconds = 5
            align = "right"
            width = 200
            [[takeover.widget]]
            type = "key"
            width = 200
            icon = "moon"
            label = "Focus"
            tap = { run = ["focus"] }
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    fn mode(e: &mut Engine, m: &str) {
        e.handle(Input::Signal("mode".into(), Value::Text(m.into())));
    }

    #[test]
    fn a_partial_takeover_takes_touches_on_it_and_leaves_the_page_the_rest() {
        let mut e = partial();
        let now = at("16:17:05");
        mode(&mut e, "a");
        mode(&mut e, "b");
        assert_eq!(e.takeover(), Some("Mode"));
        e.frame(&now, 0.0); // ends at 5 s
        press(&mut e, 500.0, 0.1); // on it, at 10 s: now ends at 15 s
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec!["focus".into()]))]
        );
        press(&mut e, 300.0, 0.1); // the page's media, beside it
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Media(
                crate::config::MediaCommand::PlayPause
            ))]
        );
        assert_eq!(e.takeover(), Some("Mode"), "the page's touch left it up");
        let Some(Cover {
            until: Some(until), ..
        }) = e.cover
        else {
            panic!("{:?}", e.cover)
        };
        assert!(
            (until - 15.1).abs() < 0.01,
            "only its own touch restarted it: {until}"
        );
        press(&mut e, 50.0, 0.1);
        assert_eq!(e.page(), 1, "the page's tap still works");
    }

    #[test]
    fn a_partial_takeover_is_drawn_over_the_live_page() {
        let mut e = partial();
        let now = at("16:17:05");
        let page = e.frame(&now, 0.0).unwrap();
        mode(&mut e, "a");
        mode(&mut e, "b");
        let covered = e.frame(&now, 0.1).unwrap();
        let columns = |c: &Canvas, xs: Range<u32>| -> Vec<[u8; 3]> {
            xs.flat_map(|x| (0..crate::HEIGHT).map(move |y| (x, y)))
                .map(|(x, y)| pixel(c, x, y))
                .collect()
        };
        assert_eq!(
            columns(&page, 0..440),
            columns(&covered, 0..440),
            "page kept"
        );
        assert_ne!(columns(&page, 440..640), columns(&covered, 440..640));
        // The page stays live under it.
        e.handle(Input::Signal(
            "media.title".into(),
            Value::Text("Song".into()),
        ));
        e.handle(Input::Signal(
            "media.status".into(),
            Value::Text("playing".into()),
        ));
        assert!(e.frame(&now, 0.2).is_some(), "the page's change redraws");
    }

    #[test]
    fn a_swipe_on_a_partial_takeover_dismisses_it_and_beside_it_swipes_pages() {
        let mut e = partial();
        mode(&mut e, "a");
        mode(&mut e, "b");
        swipe(&mut e, 630.0, 450.0, 0.1);
        assert_eq!((e.takeover(), e.page()), (None, 0), "dismissed only");
        mode(&mut e, "c");
        assert_eq!(e.takeover(), Some("Mode"));
        swipe_from(&mut e, 20.0, 400.0, 100.0, 0.1);
        assert_eq!((e.takeover(), e.page()), (None, 1), "the page's swipe");
    }

    // Keys.

    #[test]
    fn a_key_taps_and_holds_like_any_widget_and_shows_nothing_live() {
        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "key"
            width = 80
            icon = "play"
            tap = { media = "play-pause" }
            hold = { run = ["notify-send", "held"] }
            [[page.widget]]
            type = "key"
            width = 80
            label = "Mute"
            "#,
        )
        .unwrap();
        assert_eq!(signals_used(&config.pages[0].widgets).count(), 0);
        let mut e = Engine::new(config);
        assert!(e.frame(&at("16:17:05"), 0.0).is_some());
        press(&mut e, 40.0, 0.1);
        press(&mut e, 40.0, 0.7);
        // No action: not set up, so a tap opens the settings window there.
        press(&mut e, 120.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [
                Effect::Act(Action::Media(crate::config::MediaCommand::PlayPause)),
                Effect::Act(Action::Run(vec!["notify-send".into(), "held".into()])),
                Effect::OpenSettings(WidgetAt::Page { page: 0, zone: 1 }),
            ]
        );
    }

    // Dimming.

    #[test]
    fn the_strip_dims_when_idle_and_at_night_but_not_over_trouble() {
        let mut e = alarmed();
        let day = at("16:17:05");
        reading(&mut e, 0.0, "cpu.temp", 50.0);
        assert!(e.frame(&day, 0.0).is_some());
        let idle = f64::from(theme::IDLE_DIM_AFTER_S);
        assert_eq!(e.brightness(&day), 1.0);
        // Wakes in time to dim (the clock's minute may come first).
        assert!(e.next_wait(&day, 1.0) <= Some(Duration::from_secs_f64(idle - 1.0)));
        e.tick(idle + 1.0);
        assert_eq!(e.brightness(&day), theme::IDLE_DIM);
        // A touch wakes it.
        trace(&mut e, &[(idle + 2.0, 300.0)], idle + 2.05);
        assert_eq!(e.brightness(&day), 1.0);
        // A warning on any page keeps it bright.
        reading(&mut e, idle + 3.0, "gpu.temp", 80.0);
        e.tick(2.0 * idle + 10.0);
        assert_eq!(e.brightness(&day), 1.0, "a warning is showing");
        reading(&mut e, 2.0 * idle + 11.0, "gpu.temp", 60.0);
        assert_eq!(e.brightness(&day), theme::IDLE_DIM);

        // Night: dimmer still, whatever the touches; the alarm undims.
        let mut c = e.config.clone();
        c.settings.night = Config::parse(
            "[settings]\nnight = { from = \"22:30\", to = \"07:00\" }\n[[page]]\nname = \"A\"\n",
        )
        .unwrap()
        .settings
        .night;
        c.settings.idle_dim = false;
        e.handle(Input::Config(Box::new(c)));
        let late = at("23:40:00");
        assert_eq!(e.brightness(&day), 1.0, "idle_dim off");
        assert_eq!(e.brightness(&late), theme::NIGHT_DIM);
        reading(&mut e, 2.0 * idle + 20.0, "cpu.temp", 95.0);
        assert!(e.alarm().is_some());
        assert_eq!(e.brightness(&late), 1.0, "the alarm is never dimmed");
    }

    /// Brightness 60 % with night hours set, on page B: GPU (warn 75) at
    /// x 0–199, a load card at 200–399.
    fn at_sixty() -> Engine {
        let mut e = alarmed();
        let mut c = e.config().clone();
        c.settings.brightness = 60;
        c.settings.night = Some(crate::config::Night {
            from: "22:30".into(),
            to: "07:00".into(),
        });
        e.handle(Input::Config(Box::new(c)));
        e.handle(Input::ShowPage(1));
        reading(&mut e, 0.0, "cpu.temp", 50.0);
        reading(&mut e, 0.0, "gpu.temp", 60.0);
        e
    }

    #[test]
    fn brightness_sets_the_level_and_idle_and_night_dim_below_it() {
        let mut e = at_sixty();
        let (day, late) = (at("16:17:05"), at("23:40:00"));
        assert!(e.frame(&day, 0.0).is_some());
        assert_eq!(e.level(), 0.6);
        assert_eq!(e.brightness(&day), 0.6);
        let idle = f64::from(theme::IDLE_DIM_AFTER_S);
        e.tick(idle + 1.0);
        assert!((e.brightness(&day) - 0.6 * theme::IDLE_DIM).abs() < 1e-6);
        // 60 % of the night dim would be 0.21: the frame stops at the
        // floor, where the quietest words still read.
        assert_eq!(e.brightness(&late), theme::DIM_FLOOR);
        // A touch undims to the level, not past it.
        trace(&mut e, &[(idle + 2.0, 300.0)], idle + 2.05);
        assert_eq!(e.brightness(&day), 0.6);
        // The alarm is at full whatever the setting.
        reading(&mut e, idle + 3.0, "cpu.temp", 95.0);
        assert!(e.alarm().is_some());
        assert_eq!((e.brightness(&late), e.level()), (1.0, 1.0));
    }

    #[test]
    fn a_warning_card_is_drawn_at_the_level_and_the_rest_dimmer() {
        let mut e = at_sixty();
        let late = at("23:40:00");
        reading(&mut e, 0.5, "gpu.temp", 80.0);
        let frame = e.frame(&late, 1.0).unwrap();
        // The bottom row of each card, under its bar (the second card has
        // no reading yet and says so at the left): plain surface, flat on
        // the second too, which opens the settings window (its mark says so).
        let warn = theme::dimmed(theme::WARN_SURFACE, 0.6);
        let calm = theme::dimmed(theme::CARD, theme::DIM_FLOOR);
        assert_eq!(pixel(&frame, 100, 45), [warn.r, warn.g, warn.b]);
        assert_eq!(pixel(&frame, 380, 45), [calm.r, calm.g, calm.b]);
    }

    #[test]
    fn something_over_the_page_is_at_the_level() {
        let mut e = at_sixty();
        let day = at("16:17:05");
        e.tick(f64::from(theme::IDLE_DIM_AFTER_S) + 1.0);
        e.handle(Input::Signal(
            "volume.level".into(),
            Value::Number(30.0, Unit::Percent),
        ));
        e.handle(Input::Signal(
            "volume.level".into(),
            Value::Number(40.0, Unit::Percent),
        ));
        assert!(e.takeover().is_some());
        assert_eq!(e.brightness(&day), 0.6);
    }

    // The session locked, the displays asleep.

    const LOCKED: Presence = Presence {
        locked: true,
        dark: false,
    };
    const DARK: Presence = Presence {
        locked: false,
        dark: true,
    };

    #[test]
    fn locked_the_strip_shows_the_time_alone_and_a_touch_does_nothing() {
        let mut e = tappable();
        let now = at("16:17:05");
        let page = e.frame(&now, 0.0).unwrap();
        e.handle(Input::Presence(LOCKED));
        let locked = e.frame(&now, 1.0).expect("locking redraws");
        assert_ne!(locked.rgba(), page.rgba());
        assert!(e.frame(&now, 2.0).is_none(), "still until the minute");
        assert!(e.frame(&at("16:18:00"), 3.0).is_some(), "the clock ticks");
        assert_eq!(e.brightness(&now), theme::IDLE_DIM, "dimmed as idle");
        assert!(!e.animating());
        // The page's tap, the media key, its hold, a hold for the picker:
        // nothing.
        e.handle(Input::Layouts {
            names: vec!["Main".into(), "Night".into()],
            current: Some(0),
        });
        press(&mut e, 50.0, 0.1);
        press(&mut e, 150.0, 0.1);
        press(&mut e, 150.0, 0.8);
        press(&mut e, 250.0, 0.8);
        assert!(e.take_effects().is_empty());
        assert_eq!(e.page(), 0);
        assert!(e.picker().is_none());
        // Unlocked: the page as it was, and touch acts again.
        e.handle(Input::Presence(Presence::default()));
        let back = e.frame(&now, 20.0).expect("unlocking redraws");
        assert_eq!(back.rgba(), page.rgba());
        press(&mut e, 150.0, 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Media(MediaCommand::PlayPause))]
        );
    }

    #[test]
    fn locked_a_slider_sets_nothing() {
        let mut e = sliders();
        e.handle(Input::Presence(LOCKED));
        let pad = theme::CARD_INSET + theme::PAD;
        drag(&mut e, pad, 200.0 - pad, 0.3);
        drag(&mut e, 310.0, 480.0, 0.3);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn locked_nothing_takes_over_and_a_takeover_up_goes() {
        let mut e = covered();
        e.handle(title("One"));
        e.handle(title("Two"));
        assert!(e.takeover().is_some());
        e.handle(Input::Presence(LOCKED));
        assert_eq!(e.takeover(), None, "the track's title goes");
        e.handle(title("Three"));
        assert_eq!(e.takeover(), None, "and no new one comes");
        e.handle(Input::ShowTakeover {
            name: "Volume".into(),
            seconds: 5.0,
        });
        assert_eq!(e.takeover(), None, "not even on request");
        e.handle(Input::Presence(Presence::default()));
        e.handle(title("Four"));
        assert!(e.takeover().is_some());
    }

    #[test]
    fn a_touch_under_way_when_the_session_locks_does_nothing_more() {
        let mut e = tappable();
        e.handle(Input::Touch {
            down: true,
            x: 150.0,
            at: 10.0,
        });
        e.handle(Input::Presence(LOCKED));
        e.handle(Input::Presence(Presence::default()));
        trace(&mut e, &[(10.05, 150.0)], 10.1);
        assert!(e.take_effects().is_empty());
        // And one that landed while locked does nothing on unlocking.
        e.handle(Input::Presence(LOCKED));
        e.handle(Input::Touch {
            down: true,
            x: 150.0,
            at: 11.0,
        });
        e.handle(Input::Presence(Presence::default()));
        trace(&mut e, &[(11.05, 150.0)], 11.1);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn the_picker_closes_without_switching_when_the_session_locks() {
        let mut e = switchable(&["Desk", "Main", "Night"], 1);
        e.handle(Input::Touch {
            down: true,
            x: 240.0,
            at: 10.0,
        });
        e.tick(10.6);
        assert!(e.picker().is_some(), "armed with no hold action: open");
        e.handle(Input::Presence(LOCKED));
        assert!(e.picker().is_none());
        // The finger slides two cards' worth and lifts: nothing.
        trace(&mut e, &[(10.7, 200.0), (10.8, 100.0)], 10.9);
        e.tick(20.0);
        assert!(carry_out(&mut e).is_empty());
        assert!(e.picker().is_none());
    }

    #[test]
    fn locked_or_dark_the_alarm_still_shows_and_ok_answers_it() {
        for presence in [LOCKED, DARK] {
            let mut e = alarmed();
            let now = at("16:17:05");
            reading(&mut e, 0.0, "cpu.temp", 50.0);
            e.handle(Input::Presence(presence));
            let away = e.frame(&now, 0.5).unwrap();
            reading(&mut e, 1.0, "cpu.temp", 95.0);
            assert!(e.alarm().is_some(), "{presence:?}");
            let alarm = e.frame(&now, 1.0).unwrap();
            let [r, g, b] = pixel(&alarm, 320, 1);
            assert!(r > 180 && g < 60 && b < 50, "red, undimmed: {r} {g} {b}");
            assert_eq!(e.brightness(&now), 1.0);
            // A tap off the OK key does nothing; on it, OK.
            trace(&mut e, &[(2.0, 200.0)], 2.08);
            assert!(e.alarm().is_some());
            trace(&mut e, &[(3.0, 600.0)], 3.08);
            assert_eq!(e.alarm(), None, "{presence:?}");
            assert!(e.take_effects().is_empty());
            // Back to what the strip showed.
            let after = e.frame(&now, 4.0).unwrap();
            assert_eq!(after.rgba(), away.rgba(), "{presence:?}");
        }
    }

    #[test]
    fn dark_the_strip_is_black_until_the_displays_wake() {
        let mut e = tappable();
        let now = at("16:17:05");
        let page = e.frame(&now, 0.0).unwrap();
        e.handle(Input::Presence(DARK));
        let dark = e.frame(&now, 1.0).unwrap();
        assert!(dark.rgba().chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert!(e.frame(&at("16:18:00"), 2.0).is_none(), "no clock to tick");
        press(&mut e, 50.0, 0.1);
        assert_eq!(e.page(), 0, "a touch on the dark strip turns no page");
        // Locked as well, still dark.
        e.handle(Input::Presence(Presence {
            locked: true,
            dark: true,
        }));
        assert!(
            e.frame(&now, 3.0)
                .unwrap()
                .rgba()
                .chunks(4)
                .all(|p| p[..3] == [0, 0, 0])
        );
        e.handle(Input::Presence(Presence::default()));
        assert_eq!(e.frame(&now, 30.0).unwrap().rgba(), page.rgba());
    }

    // Media transport keys.

    /// A media widget of each width on one page, from x = 0, playing.
    fn media_row(widths: &[u32]) -> Engine {
        let mut text = String::from("[[page]]\nname = \"A\"\n");
        for w in widths {
            text.push_str(&format!(
                "[[page.widget]]\ntype = \"media\"\nwidth = {w}\nhold = {{ media = \"next\" }}\n"
            ));
        }
        let mut e = Engine::new(Config::parse(&text).unwrap());
        for (name, v) in [
            ("media.title", "Weird Fishes"),
            ("media.artist", "Radiohead"),
            ("media.status", "Playing"),
        ] {
            e.handle(Input::Signal(name.into(), Value::Text(v.into())));
        }
        assert!(e.frame(&at("16:17:05"), 0.0).is_some());
        e
    }

    #[test]
    fn artwork_is_drawn_while_media_art_names_it() {
        let mut e = media_row(&[200, 440]);
        e.handle(Input::Signal(
            "media.status".into(),
            Value::Text("playing".into()),
        ));
        // Short enough not to scroll, so frames differ only by the art.
        e.handle(Input::Signal(
            "media.title".into(),
            Value::Text("Fish".into()),
        ));
        let now = at("16:17:05");
        let shot = |e: &mut Engine, t: f64| {
            e.handle(Input::Redraw);
            e.frame(&now, t).unwrap().rgba().to_vec()
        };
        let placeholder = shot(&mut e, 1.0);
        let art = |key: &str| {
            let rgba = crate::art::test_card(80, 60);
            Arc::new(Art::prepare(key, 80, 60, &rgba).unwrap())
        };
        // The pixels alone change nothing: no signal names them yet.
        e.handle(Input::Art(art("art-1")));
        assert!(e.art().is_none());
        assert_eq!(shot(&mut e, 2.0), placeholder);
        // Named, they are drawn, in both cards.
        e.handle(Input::Signal(
            "media.art".into(),
            Value::Text("art-1".into()),
        ));
        let drawn = shot(&mut e, 3.0);
        assert_eq!(e.art().map(|a| a.key()), Some("art-1"));
        assert_ne!(drawn, placeholder);
        // Not the track's any more: the placeholder.
        e.handle(Input::Signal(
            "media.art".into(),
            Value::Text(String::new()),
        ));
        assert_eq!(shot(&mut e, 4.0), placeholder);
        // The name first, then the pixels: drawn as they arrive.
        e.handle(Input::Signal(
            "media.art".into(),
            Value::Text("art-2".into()),
        ));
        assert_eq!(shot(&mut e, 5.0), placeholder);
        e.handle(Input::Art(art("art-2")));
        assert!(e.frame(&now, 6.0).is_some(), "arriving pixels redraw");
        assert_eq!(shot(&mut e, 6.5), drawn, "same image");
        // Only a few are kept, never dropping the one on show.
        for i in 3..10 {
            e.handle(Input::Art(art(&format!("art-{i}"))));
        }
        assert!(e.art.len() <= ART_KEPT);
        assert_eq!(e.art().map(|a| a.key()), Some("art-2"));
    }

    /// The middle of each drawn target of a media widget `width` wide that
    /// starts at `x0`.
    fn key_centres(x0: f32, width: u32) -> Vec<f32> {
        media_keys(width)
            .iter()
            .map(|k| x0 + (k.span.start + k.span.end) / 2.0)
            .collect()
    }

    fn media_act(c: MediaCommand) -> Effect {
        Effect::Act(Action::Media(c))
    }

    #[test]
    fn media_keys_are_where_they_are_drawn() {
        // Compact (128), medium (200), hero with one key (312).
        let mut e = media_row(&[128, 200, 312]);
        let compact = key_centres(0.0, 128);
        let hero = key_centres(328.0, 312);
        assert_eq!((compact.len(), hero.len()), (1, 1));
        press(&mut e, compact[0], 0.05);
        press(&mut e, 228.0, 0.05); // anywhere on the medium card
        press(&mut e, hero[0], 0.05);
        assert_eq!(
            e.take_effects(),
            vec![media_act(MediaCommand::PlayPause); 3]
        );
        // Beside a compact or hero key is the widget, which has no tap.
        press(&mut e, 120.0, 0.05);
        press(&mut e, 340.0, 0.05);
        assert!(e.take_effects().is_empty());
        // A long press on a key is a slow tap; on the medium card, whose
        // whole face is the key, it is the widget's own hold.
        press(&mut e, compact[0], 0.9);
        press(&mut e, 228.0, 0.9);
        assert_eq!(
            e.take_effects(),
            [
                media_act(MediaCommand::PlayPause),
                media_act(MediaCommand::Next),
            ]
        );
    }

    #[test]
    fn a_wide_media_widget_has_three_keys_in_order() {
        let mut e = media_row(&[428]);
        let keys = key_centres(0.0, 428);
        assert_eq!(keys.len(), 3);
        for x in &keys {
            press(&mut e, *x, 0.05);
        }
        assert_eq!(
            e.take_effects(),
            [
                media_act(MediaCommand::Previous),
                media_act(MediaCommand::PlayPause),
                media_act(MediaCommand::Next),
            ]
        );
        // Between two keys, and on the title, is the widget: it has no tap.
        let spans = media_keys(428);
        press(
            &mut e,
            (spans[0].span.end + spans[1].span.start) / 2.0,
            0.05,
        );
        press(&mut e, 40.0, 0.05);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn nothing_playing_has_no_keys() {
        let config = Config::parse(
            "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"media\"\nwidth = 428\n",
        )
        .unwrap();
        let mut e = Engine::new(config);
        assert!(e.frame(&at("16:17:05"), 0.0).is_some());
        for x in key_centres(0.0, 428) {
            press(&mut e, x, 0.05);
        }
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn the_accent_is_on_the_theme_and_follows_a_reload() {
        let mut c = Config::default_layout();
        let mut e = Engine::new(c.clone());
        assert_eq!(e.theme().accent, None, "absent: the default");
        c.settings.accent = Some(crate::theme::Rgb::hex(0xff8800));
        e.handle(Input::Config(Box::new(c)));
        assert_eq!(e.theme().accent, Some(crate::theme::Rgb::hex(0xff8800)));
        assert_eq!(e.renderer.theme().accent, e.theme().accent, "drawn with it");
    }

    /// A page with a news card on the left (0–319) and one whose tap and
    /// hold are the layout's own on the right.
    fn newsy() -> Engine {
        let config = Config::parse(
            r#"
            [news]
            feeds = ["https://news.example/rss.xml"]
            [[page]]
            name = "A"
            [[page.widget]]
            type = "news"
            width = 320
            [[page.widget]]
            type = "news"
            width = 320
            tap = { page = "B" }
            hold = { news = "open" }
            [[page]]
            name = "B"
            [[page.widget]]
            type = "clock"
            width = 640
            "#,
        )
        .unwrap();
        Engine::new(config)
    }

    fn headline(e: &mut Engine, title: &str, link: &str) {
        for (name, value) in [
            ("news.title", Value::Text(title.into())),
            ("news.source", Value::Text("Gazette".into())),
            ("news.link", Value::Text(link.into())),
            ("news.age", Value::Number(60.0, Unit::None)),
            ("news.lost", Value::Number(0.0, Unit::None)),
        ] {
            e.handle(Input::Signal(name.into(), value));
        }
    }

    #[test]
    fn a_tap_opens_the_headline_showing_when_the_finger_landed() {
        let mut e = newsy();
        headline(&mut e, "First", "https://news.example/1");
        e.handle(Input::Touch {
            down: true,
            x: 100.0,
            at: 10.0,
        });
        // The source turns to the next story under the finger.
        headline(&mut e, "Second", "https://news.example/2");
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 10.08,
        });
        assert_eq!(
            e.take_effects(),
            [Effect::OpenLink("https://news.example/1".into())]
        );
    }

    #[test]
    fn a_hold_on_a_headline_shows_the_next() {
        let mut e = newsy();
        headline(&mut e, "First", "https://news.example/1");
        press(&mut e, 100.0, 0.6);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::News(NewsCommand::Next))]
        );
    }

    /// With no headline to open (none yet, or every feed failing), a tap
    /// opens the settings window at the news widget, as on any card with
    /// nothing to show; no article opens, and a hold shows no next one.
    #[test]
    fn a_news_card_with_nothing_to_open_opens_the_settings_window() {
        let mut e = newsy();
        let now = at("16:17:05");
        let here = [Effect::OpenSettings(WidgetAt::Page { page: 0, zone: 0 })];
        // No headline yet.
        press(&mut e, 100.0, 0.08);
        assert_eq!(e.take_effects(), here);
        press(&mut e, 100.0, 0.6);
        assert_eq!(e.take_effects(), [], "a hold is no tap");
        e.handle(Input::Touch {
            down: true,
            x: 100.0,
            at: 20.0,
        });
        assert!(e.touch_on(Row::Page(0)).is_some(), "lit, as a key");
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 20.05,
        });
        e.take_effects();
        // Lost: every feed failing, the headline kept too old to open.
        headline(&mut e, "Old", "https://news.example/old");
        e.handle(Input::Signal(
            "news.lost".into(),
            Value::Number(1.0, Unit::None),
        ));
        press(&mut e, 100.0, 0.08);
        assert_eq!(e.take_effects(), here);
        assert!(e.frame(&now, 30.0).is_some());
    }

    #[test]
    fn a_news_cards_own_tap_and_hold_win() {
        let mut e = newsy();
        headline(&mut e, "First", "https://news.example/1");
        press(&mut e, 400.0, 0.6);
        assert_eq!(
            e.take_effects(),
            [Effect::OpenLink("https://news.example/1".into())],
            "its hold opens the article"
        );
        press(&mut e, 400.0, 0.08);
        assert_eq!(e.page(), 1, "its tap shows page B");
    }

    #[test]
    fn a_new_headline_redraws_but_never_takes_over() {
        let mut e = newsy();
        let now = at("16:17:05");
        headline(&mut e, "First", "https://news.example/1");
        e.frame(&now, 1.0);
        headline(&mut e, "Second", "https://news.example/2");
        assert!(e.frame(&now, 2.0).is_some(), "the card shows it");
        assert!(!e.animating(), "at once: no scroll, no fade");
        assert_eq!(e.takeover(), None);
        let e = Config::parse(
            "[[page]]\nname = \"A\"\n[[takeover]]\nname = \"N\"\non_change = [\"news.title\"]\n\
             seconds = 3\n[[takeover.widget]]\ntype = \"news\"\nwidth = 640\n",
        )
        .unwrap_err();
        assert!(e.0.contains("news never takes over"), "{e}");
    }

    // The layout picker, driven by the traces in tests/traces.

    const LAYOUTS: [&str; 3] = ["Desk", "Gaming", "Night"];

    /// Page Home: a key with a tap and a hold (0–159), a CPU reading with
    /// a crit (160–319), a volume slider (320–479) and a clock (480–639).
    /// Page Two: a clock.
    fn switchable_config() -> Config {
        Config::parse(
            r#"
            [[page]]
            name = "Home"
            [[page.widget]]
            type = "key"
            width = 160
            icon = "play"
            tap = { media = "play-pause" }
            hold = { run = ["notify-send", "held"] }
            [[page.widget]]
            type = "value"
            width = 160
            label = "CPU"
            signal = "cpu.temp"
            crit = 90
            [[page.widget]]
            type = "slider"
            width = 160
            label = "Volume"
            controls = "volume"
            [[page.widget]]
            type = "clock"
            width = 160

            [[page]]
            name = "Two"
            [[page.widget]]
            type = "clock"
            width = 640
            "#,
        )
        .unwrap()
    }

    fn layouts(e: &mut Engine, names: &[&str], current: usize) {
        e.handle(Input::Layouts {
            names: names.iter().map(|n| n.to_string()).collect(),
            current: Some(current),
        });
    }

    fn switchable(names: &[&str], current: usize) -> Engine {
        let mut e = Engine::new(switchable_config());
        layouts(&mut e, names, current);
        volume(&mut e, 40.0);
        e
    }

    fn load_trace(text: &str) -> Vec<(f64, bool, f32)> {
        text.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                (f[0].parse().unwrap(), f[1] == "1", f[2].parse().unwrap())
            })
            .collect()
    }

    const PICK_LEFT_TWO: &str = include_str!("../tests/traces/pick-left-two.trace");
    const PICK_BACK_CANCEL: &str = include_str!("../tests/traces/pick-back-cancel.trace");
    const PICK_FROM_KEY: &str = include_str!("../tests/traces/pick-from-key.trace");
    const PICK_ON_SLIDER: &str = include_str!("../tests/traces/pick-on-slider.trace");
    const HOLD_KEY_LIFT: &str = include_str!("../tests/traces/hold-key-lift.trace");

    const PICK_MATT_FLICK: &str = include_str!("../tests/traces/pick-matt-flick.trace");
    const PICK_SLOW_LEFT_ONE: &str = include_str!("../tests/traces/pick-slow-left-one.trace");
    const PICK_SLOW_RIGHT_FIRST: &str = include_str!("../tests/traces/pick-slow-right-first.trace");
    const PICK_FLICK_RIGHT: &str = include_str!("../tests/traces/pick-flick-right.trace");
    const PICK_FLICK_FAR: &str = include_str!("../tests/traces/pick-flick-far.trace");

    /// What a replay saw: each picker state while it was open, in order,
    /// and each effect with the time of the sample that made it.
    #[derive(Default)]
    struct Replay {
        pickers: Vec<Picker>,
        effects: Vec<(f64, Effect)>,
    }

    impl Replay {
        /// The highlighted layout as it changed: the row may move many
        /// times between two changes.
        fn selections(&self) -> Vec<usize> {
            let mut out: Vec<usize> = self.pickers.iter().map(|p| p.selected).collect();
            out.dedup();
            out
        }

        fn switches(&self) -> Vec<&str> {
            self.effects
                .iter()
                .filter_map(|(_, fx)| match fx {
                    Effect::SwitchLayout(name) => Some(name.as_str()),
                    _ => None,
                })
                .collect()
        }
    }

    /// Replays a trace from `t0`, calling `before` with each sample's time
    /// first, then lets the strip run on alone for a second, long enough
    /// for the picker to settle after a lift, or switch after a tap. A
    /// switch is carried out as the daemon does (`carry_out`).
    fn replay(e: &mut Engine, text: &str, t0: f64, before: impl FnMut(&mut Engine, f64)) -> Replay {
        replay_samples(e, &load_trace(text), t0, before)
    }

    fn replay_samples(
        e: &mut Engine,
        samples: &[(f64, bool, f32)],
        t0: f64,
        before: impl FnMut(&mut Engine, f64),
    ) -> Replay {
        replay_for(e, samples, t0, 1.0, before)
    }

    /// `replay_samples`, running on `tail` seconds after the last sample,
    /// ticking at 100 Hz.
    fn replay_for(
        e: &mut Engine,
        samples: &[(f64, bool, f32)],
        t0: f64,
        tail: f64,
        mut before: impl FnMut(&mut Engine, f64),
    ) -> Replay {
        let mut out = Replay::default();
        let last = samples.last().map_or(0.0, |s| s.0);
        let ticks = (tail * 100.0).round() as u32;
        let tail = (1..=ticks).map(|i| (last + f64::from(i) * 0.01, None));
        let touches = samples.iter().map(|&(t, down, x)| (t, Some((down, x))));
        for (t, sample) in touches.chain(tail) {
            let at = t0 + t;
            before(e, at);
            match sample {
                Some((down, x)) => e.handle(Input::Touch { down, x, at }),
                None => e.tick(at),
            }
            if let Some(p) = e.picker()
                && out.pickers.last() != Some(p)
            {
                out.pickers.push(p.clone());
            }
            for fx in carry_out(e) {
                out.effects.push((at, fx));
            }
        }
        out
    }

    /// Takes the engine's effects, carrying out a switch as the daemon
    /// does: the new layout, then the list saying it is on the strip.
    fn carry_out(e: &mut Engine) -> Vec<Effect> {
        let effects = e.take_effects();
        for fx in &effects {
            if let Effect::SwitchLayout(name) = fx {
                let i = e.layouts.iter().position(|n| n == name).unwrap();
                let names = e.layouts.clone();
                e.handle(Input::Config(Box::new(switchable_config())));
                e.handle(Input::Layouts {
                    names,
                    current: Some(i),
                });
            }
        }
        effects
    }

    /// A 100 ms tap at `x` from `at`, sampled every 10 ms as the strip
    /// reports.
    fn tap(e: &mut Engine, x: f32, at: f64) {
        for i in 0..10 {
            e.handle(Input::Touch {
                down: true,
                x,
                at: at + 0.01 * f64::from(i),
            });
        }
        lift(e, at + 0.1);
    }

    /// The centre of card `i` in the open picker: where a tap on it lands.
    fn card_x(e: &Engine, i: usize) -> f32 {
        let p = e.picker().expect("the picker is open");
        crate::widget::picker_lefts(p.names.len(), p.position)[i] + theme::PICKER_CARD_W / 2.0
    }

    /// How long a tapped card shows before the switch.
    fn confirm() -> f64 {
        seconds(theme::MS_PICKER_CONFIRM)
    }

    /// How long the open picker waits with no finger before it closes.
    fn quiet() -> f64 {
        seconds(theme::MS_PICKER_QUIET)
    }

    /// Opens the picker with `PICK_LEFT_TWO` (Desk on the strip, Night
    /// highlighted), then taps Night and lets the switch go out: the strip
    /// on Night, under its name.
    fn pick_night(e: &mut Engine) {
        replay(e, PICK_LEFT_TWO, 10.0, |_, _| {});
        let (t, x) = (e.now + 0.2, card_x(e, 2));
        tap(e, x, t);
        e.tick(t + 0.1 + confirm());
        assert_eq!(carry_out(e), [Effect::SwitchLayout("Night".into())]);
    }

    #[test]
    fn hold_then_slide_left_two_cards_leaves_the_row_open_and_a_tap_switches() {
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(Input::ShowPage(1));
        let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
        assert_eq!(
            r.selections(),
            [0, 1, 2],
            "opens on the current, then one card at a time"
        );
        assert_eq!(r.pickers[0].names, LAYOUTS);
        assert!(r.effects.is_empty(), "the lift switches nothing");
        let p = e.picker().expect("open after the lift");
        assert!(p.lifted() && !p.confirming());
        assert_eq!((p.selected, p.position), (2, 1.0), "on Night, the row home");

        // A tap on Night, where it stands: highlighted, then the switch.
        let (t, x) = (e.now + 0.5, card_x(&e, 2));
        tap(&mut e, x, t);
        assert!(e.picker().is_some_and(Picker::confirming));
        e.tick(t + 0.1 + confirm() - 0.001);
        assert!(e.take_effects().is_empty(), "not before it has shown");
        e.tick(t + 0.1 + confirm());
        assert_eq!(carry_out(&mut e), [Effect::SwitchLayout("Night".into())]);
        assert_eq!(e.picker(), None, "closed by the switch");
        assert_eq!(e.layout, Some(2));
        assert_eq!(e.page(), 0, "the new layout from its first page");
        assert_eq!(e.named.as_ref().map(|n| n.name.as_str()), Some("Night"));
    }

    /// The accent fill marks a card only while a finger acts on it: the
    /// slide's highlight under the finger that opened the row, nothing
    /// once it lifts (lifting chooses nothing), the card under a finger
    /// resting on the menu, and the tapped card while it confirms. The
    /// gesture is as before: the lift left the highlight on Night.
    #[test]
    fn the_picker_lights_a_card_only_under_a_finger() {
        let mut e = switchable(&LAYOUTS, 0);
        let mut lit_while_down = Vec::new();
        replay(&mut e, PICK_LEFT_TWO, 10.0, |e, _| {
            if e.gestures.pressed() && e.picker.is_some() {
                lit_while_down.push(e.picker_lit());
            }
        });
        assert_eq!(lit_while_down.last(), Some(&Some(2)), "Night, slid to");
        let p = e.picker().expect("open after the lift");
        assert_eq!((p.lifted(), p.selected), (true, 2));
        assert_eq!(e.picker_lit(), None, "no finger, no fill");

        // A finger resting on Gaming lights Gaming, not the old highlight.
        let (t, x) = (e.now + 0.5, card_x(&e, 1));
        for i in 0..3 {
            e.handle(Input::Touch {
                down: true,
                x,
                at: t + 0.01 * f64::from(i),
            });
        }
        assert_eq!(e.picker_lit(), Some(1));
        lift(&mut e, t + 0.05);
        assert!(e.picker().is_some_and(Picker::confirming));
        assert_eq!(e.picker_lit(), Some(1), "the tapped card, confirming");

        // On the title or the close key, nothing lights.
        for x in [20.0, 620.0] {
            let mut e = switchable(&LAYOUTS, 0);
            replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
            let t = e.now + 0.5;
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            e.handle(Input::Touch {
                down: true,
                x,
                at: t + 0.01,
            });
            assert!(e.picker().is_some());
            assert_eq!(e.picker_lit(), None, "{x}");
        }
    }

    #[test]
    fn the_row_slides_with_the_finger_and_the_highlight_steps_with_it() {
        // Three layouts fit, so the row stands centred (at 1.0) whichever
        // is on; a slide carries it from there, the highlight a card per
        // card of travel, and the lift brings it home.
        let mut e = switchable(&LAYOUTS, 0);
        let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
        let sliding: Vec<&Picker> = r.pickers.iter().filter(|p| !p.lifted()).collect();
        let positions: Vec<f32> = sliding.iter().map(|p| p.position).collect();
        assert!(
            positions.windows(2).all(|w| w[1] >= w[0]),
            "a finger moving left moves the row on: {positions:?}"
        );
        assert!(
            positions.iter().any(|p| p.fract() > 0.2 && p.fract() < 0.8),
            "between cards as the finger is: {positions:?}"
        );
        for p in &sliding {
            assert_eq!(p.selected, (p.position - 1.0).round() as usize, "{p:?}");
        }
        assert_eq!(positions.last(), Some(&3.0), "stopped at the last card");
        assert_eq!(
            e.picker().map(|p| p.position),
            Some(1.0),
            "home after the lift"
        );
    }

    #[test]
    fn sliding_back_to_the_current_layout_and_lifting_leaves_the_row_open_on_it() {
        let mut e = switchable(&LAYOUTS, 0);
        let r = replay(&mut e, PICK_BACK_CANCEL, 10.0, |_, _| {});
        assert_eq!(r.selections(), [0, 1, 2, 1, 0], "out two and back");
        assert!(r.effects.is_empty(), "{:?}", r.effects);
        let p = e.picker().expect("still open");
        assert!(p.lifted());
        assert_eq!((p.selected, p.position), (0, 1.0));
        assert_eq!((e.layout, e.named.is_none()), (Some(0), true));
    }

    #[test]
    fn a_held_key_fires_its_hold_once_on_the_lift_and_never_opens_the_picker() {
        let mut e = switchable(&LAYOUTS, 0);
        let lift = 10.0 + load_trace(HOLD_KEY_LIFT).last().unwrap().0;
        let r = replay(&mut e, HOLD_KEY_LIFT, 10.0, |_, _| {});
        assert_eq!(
            r.effects,
            [(
                lift,
                Effect::Act(Action::Run(vec!["notify-send".into(), "held".into()]))
            )]
        );
        assert!(r.pickers.is_empty());
    }

    #[test]
    fn a_held_key_slid_away_does_not_fire_and_opens_the_picker() {
        // Slid right, so it brings the previous layout.
        let mut e = switchable(&LAYOUTS, 1);
        let r = replay(&mut e, PICK_FROM_KEY, 10.0, |_, _| {});
        assert_eq!(r.selections(), [1, 0]);
        assert!(r.effects.is_empty(), "neither its hold nor a switch");
        assert_eq!(
            e.picker().map(|p| (p.lifted(), p.selected)),
            Some((true, 0)),
            "open on Desk"
        );
    }

    #[test]
    fn a_slider_held_then_slid_moves_and_never_opens_the_picker() {
        let mut e = switchable(&LAYOUTS, 0);
        let r = replay(&mut e, PICK_ON_SLIDER, 10.0, |_, _| {});
        assert!(r.pickers.is_empty());
        let levels: Vec<u8> = r
            .effects
            .iter()
            .map(|(_, fx)| match fx {
                Effect::Volume(v) => *v,
                other => panic!("{other:?}"),
            })
            .collect();
        // 60 px on a 140 px bar from 40 %.
        assert_eq!(levels.last(), Some(&83), "{levels:?}");
    }

    #[test]
    fn with_one_layout_a_hold_then_slide_ends_quietly() {
        for names in [&["Desk"][..], &[]] {
            let mut e = Engine::new(switchable_config());
            if !names.is_empty() {
                layouts(&mut e, names, 0);
            }
            e.handle(Input::ShowPage(1));
            let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
            assert!(r.pickers.is_empty() && r.effects.is_empty());
            assert_eq!(e.page(), 1, "and no swipe");
            assert_eq!(e.hold(), None);
        }
    }

    #[test]
    fn the_alarm_rising_closes_the_picker_without_switching() {
        let mut e = switchable(&LAYOUTS, 0);
        let mut raised = false;
        let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |e, at| {
            if at >= 10.95 && !raised {
                raised = true;
                assert!(e.picker().is_some(), "open when the alarm rises");
                reading(e, at, "cpu.temp", 95.0);
                assert_eq!(e.picker(), None, "closed at once");
            }
        });
        assert!(raised && !r.pickers.is_empty());
        assert!(r.switches().is_empty(), "{:?}", r.effects);
        assert!(e.alarm().is_some(), "the alarm stays up");
        assert_eq!(e.layout, Some(0));
    }

    #[test]
    fn while_the_alarm_is_up_the_picker_never_opens() {
        let mut e = switchable(&LAYOUTS, 0);
        reading(&mut e, 5.0, "cpu.temp", 95.0);
        seen(&mut e, 5.0);
        let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
        assert!(r.pickers.is_empty() && r.switches().is_empty());
        // Sliding on the alarm puts it away, as a swipe does.
        assert_eq!(e.alarm(), None);
    }

    #[test]
    fn swipes_taps_and_brushes_never_open_the_picker() {
        for (name, text) in [
            (
                "swipe-matt",
                include_str!("../tests/traces/swipe-matt.trace"),
            ),
            (
                "swipe-slow",
                include_str!("../tests/traces/swipe-slow.trace"),
            ),
            ("tap-matt", include_str!("../tests/traces/tap-matt.trace")),
            (
                "brush-lift-bounce",
                include_str!("../tests/traces/brush-lift-bounce.trace"),
            ),
        ] {
            let mut e = switchable(&LAYOUTS, 1);
            let r = replay(&mut e, text, 10.0, |e, at| e.tick(at));
            assert!(r.pickers.is_empty(), "{name}");
            assert!(r.switches().is_empty(), "{name}");
        }
    }

    #[test]
    fn the_picker_covers_the_strip_and_the_new_name_fades_over_the_page() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        let page = e.frame(&now, 9.0).expect("first frame");
        let mut picker_frames = 0;
        let samples = load_trace(PICK_LEFT_TWO);
        let lift = 10.0 + samples.last().unwrap().0;
        // Up to the lift only.
        let r = replay_for(&mut e, &samples, 10.0, 0.0, |e, at| {
            if e.picker().is_some() && e.frame(&now, at).is_some() {
                picker_frames += 1;
            }
        });
        assert_eq!(
            picker_frames,
            r.pickers.iter().filter(|p| !p.lifted()).count(),
            "drawn as it opens and each time the row moves, and only then"
        );
        assert!(picker_frames > 4, "the row slides: {picker_frames}");
        assert!(r.switches().is_empty(), "not on the lift");
        // Open with no finger on it, standing on Night: no redraws.
        e.frame(&now, lift + 0.3);
        assert!(!e.animating());
        assert!(e.frame(&now, lift + 0.4).is_none(), "standing open");
        // A tap on Night, then the switch once it has shown.
        let t = lift + 1.0;
        let x = card_x(&e, 2);
        tap(&mut e, x, t);
        assert!(e.frame(&now, t + 0.11).is_some(), "the tapped card shows");
        let switch = t + 0.1 + confirm();
        e.tick(switch - 0.001);
        assert!(e.take_effects().is_empty(), "not before its time");
        e.tick(switch);
        assert_eq!(e.take_effects(), [Effect::SwitchLayout("Night".into())]);
        // The row hands straight to the new name, at full, before the
        // switch lands: the old page never shows between the two.
        let shown = e.frame(&now, switch).expect("drawn");
        assert_ne!(
            pixel(&shown, 320, 30),
            pixel(&page, 320, 30),
            "the name covers the page at once"
        );
        assert!(!e.animating(), "standing, not fading in");
        // The daemon's switch lands 0.2 s later; the name's stay starts
        // then, so the wait eats none of it.
        let landed = switch + 0.2;
        e.tick(landed);
        e.handle(Input::Config(Box::new(switchable_config())));
        layouts(&mut e, &LAYOUTS, 2);
        let (_, stay, fade_out) = Named::times(NameKind::Layout);
        e.frame(&now, landed + 0.1).expect("drawn");
        assert_eq!(e.brightness(&now), 1.0);
        assert!(!e.animating(), "standing still");
        let wait = e.next_wait(&now, landed + 0.1).unwrap();
        assert!((wait.as_secs_f64() - (stay - 0.1)).abs() < 1e-3, "{wait:?}");
        e.tick(landed + stay + fade_out + 0.01);
        assert!(e.named.is_none(), "gone after its time");
        let after = e.frame(&now, switch + 3.0).expect("the page again");
        assert_eq!(pixel(&after, 320, 30), pixel(&page, 320, 30));
    }

    #[test]
    fn the_layouts_name_stays_a_second_and_a_half() {
        let (fade_in, stay, fade_out) = Named::times(NameKind::Layout);
        assert_eq!((fade_in, stay, fade_out), (0.22, 1.5, 0.32));
    }

    #[test]
    fn a_touch_on_the_new_layout_ends_its_name() {
        let mut e = switchable(&LAYOUTS, 0);
        pick_night(&mut e);
        assert!(e.named.is_some());
        let t = e.now + 0.5;
        trace(&mut e, &[(t, 600.0), (t + 0.05, 600.0)], t + 0.1);
        assert!(e.named.is_none());
    }

    #[test]
    fn a_switch_from_the_window_moves_no_page_and_shows_no_name() {
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(Input::ShowPage(1));
        e.handle(Input::Config(Box::new(switchable_config())));
        layouts(&mut e, &LAYOUTS, 2);
        assert_eq!((e.page(), e.named.is_none()), (1, true));
    }

    #[test]
    fn a_switch_from_the_window_closes_the_open_picker() {
        let mut e = switchable(&LAYOUTS, 0);
        replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
        assert!(e.picker().is_some());
        // The same list again changes nothing.
        layouts(&mut e, &LAYOUTS, 0);
        assert!(e.picker().is_some());
        layouts(&mut e, &LAYOUTS, 1);
        assert_eq!(e.picker(), None, "what it offered is out of date");
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn the_selection_stops_at_the_ends() {
        let mut e = switchable(&LAYOUTS, 1);
        // Held at 300, then 280 px left and a rest: far past the last card.
        let mut points: Vec<(f64, f32)> =
            (0..70).map(|i| (10.0 + i as f64 * 0.01, 300.0)).collect();
        points.extend((0..40).map(|i| (10.7 + i as f64 * 0.01, 300.0 - i as f32 * 7.0)));
        points.extend((0..40).map(|i| (11.1 + i as f64 * 0.01, 20.0)));
        for &(at, x) in &points {
            e.handle(Input::Touch { down: true, x, at });
        }
        assert_eq!(
            e.picker().map(|p| (p.selected, p.position)),
            Some((2, 2.0)),
            "the last, not wrapped, and the row no further"
        );
        lift(&mut e, 11.6);
        e.tick(11.95);
        let x = card_x(&e, 2);
        tap(&mut e, x, 12.0);
        e.tick(12.5);
        assert_eq!(e.take_effects(), [Effect::SwitchLayout("Night".into())]);
    }

    /// A still finger at `x` from 10 s to `until`, sampled every 10 ms as
    /// the strip reports, with the finger still down.
    fn rest(e: &mut Engine, x: f32, until: f64) {
        let mut t = 10.0;
        while t < until {
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.01;
        }
    }

    fn lift(e: &mut Engine, at: f64) {
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at,
        });
    }

    #[test]
    fn the_row_opens_as_a_still_finger_arms_and_stays_open_after_the_lift() {
        // On the clock (480–639), which has no hold of its own.
        let mut e = switchable(&LAYOUTS, 1);
        rest(&mut e, 560.0, 10.0 + LONG_PRESS - 0.01);
        assert_eq!(e.picker(), None, "not before it arms");
        rest(&mut e, 560.0, 10.0 + LONG_PRESS + 0.3);
        let p = e.picker().expect("open with the finger still");
        assert_eq!((p.current, p.selected, p.position), (1, 1, 1.0));
        assert!(!p.lifted());
        // Lifted without sliding: it stays open, on the current layout.
        lift(&mut e, 10.9);
        let p = e.picker().expect("open after the lift");
        assert!(p.lifted() && !p.confirming());
        assert_eq!((p.selected, p.position), (1, 1.0));
        e.tick(12.0);
        assert!(e.take_effects().is_empty());
        assert_eq!((e.layout, e.named.is_none()), (Some(1), true));
    }

    #[test]
    fn five_quiet_seconds_close_the_open_row() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        assert!(e.picker().is_some_and(Picker::lifted));
        let wait = e.next_wait(&now, 11.0).unwrap();
        assert!(
            (wait.as_secs_f64() - (quiet() - 0.2)).abs() < 1e-6,
            "{wait:?}"
        );
        e.tick(10.8 + quiet() - 0.001);
        assert!(e.picker().is_some(), "open until then");
        e.tick(10.8 + quiet());
        assert_eq!(e.picker(), None, "closed");
        assert!(e.take_effects().is_empty(), "nothing switched");
        assert_eq!(e.layout, Some(0));
        assert!(e.frame(&now, 16.0).is_some(), "the page again");
    }

    #[test]
    fn a_finger_on_the_open_row_holds_off_its_quiet_time() {
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        // A finger lands 4 s after the lift and stays past the 5 s, held
        // still, then slides left and back to where it was.
        let mut t = 14.8;
        while t < 15.4 {
            e.handle(Input::Touch {
                down: true,
                x: 320.0,
                at: t,
            });
            t += 0.01;
        }
        e.tick(10.8 + quiet() + 0.1);
        assert!(e.picker().is_some(), "not closed under a finger");
        let mut x = 320.0;
        while t < 16.0 {
            x -= 4.0;
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.01;
        }
        while t < 16.6 {
            x += 4.0;
            e.handle(Input::Touch {
                down: true,
                x,
                at: t,
            });
            t += 0.01;
        }
        lift(&mut e, t);
        let p = e.picker().expect("open after the slide");
        assert_eq!(p.selected, 0, "back where it was");
        e.tick(t + quiet() - 0.01);
        assert!(e.picker().is_some(), "the quiet time starts again");
        e.tick(t + quiet());
        assert_eq!(e.picker(), None);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn the_row_does_not_open_as_it_arms_on_a_hold_or_with_one_layout() {
        // The key (0–159) has a hold: armed, it waits for the lift.
        let mut e = switchable(&LAYOUTS, 1);
        rest(&mut e, 80.0, 10.0 + LONG_PRESS + 0.3);
        assert_eq!(e.picker(), None);
        assert_eq!(e.hold().map(|h| h.progress), Some(1.0), "armed");
        lift(&mut e, 10.9);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Run(vec![
                "notify-send".into(),
                "held".into()
            ]))],
            "its hold fires once, on the lift"
        );
        // With one layout there is nothing to choose.
        let mut e = switchable(&["Desk"], 0);
        rest(&mut e, 560.0, 10.0 + LONG_PRESS + 0.3);
        assert_eq!(e.picker(), None);
    }

    #[test]
    fn the_lift_eases_the_row_onto_the_highlight_and_leaves_it_open() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        let samples = load_trace(PICK_SLOW_LEFT_ONE);
        let lift = 10.0 + samples.last().unwrap().0;
        let r = replay_for(&mut e, &samples, 10.0, 0.0, |_, _| {});
        assert!(r.switches().is_empty(), "not on the lift");
        let p = e.picker().expect("still showing").clone();
        assert!(p.lifted() && !p.confirming());
        assert_eq!(p.selected, 1, "the highlight");
        assert!(p.position != 1.0, "the row just short of it: {p:?}");
        let from = p.position;
        let settle = PickEase::seconds();
        assert!(e.animating(), "frames at the display's pace");

        // Half way through: eased out, three quarters there.
        e.frame(&now, lift + settle / 2.0);
        let mid = e.picker().unwrap().position;
        let k = (mid - from) / (1.0 - from);
        assert!((k - 0.75).abs() < 1e-3, "{mid}");

        // Settled: on the card, standing still, open, its quiet time the
        // next thing due.
        e.frame(&now, lift + settle + 0.001);
        let p = e.picker().unwrap();
        assert_eq!((p.selected, p.position), (1, 1.0));
        assert!(!e.animating(), "standing");
        let wait = e.next_wait(&now, lift + settle + 0.001).unwrap();
        assert!(
            (wait.as_secs_f64() - (quiet() - settle - 0.001)).abs() < 1e-6,
            "{wait:?}"
        );
        assert!(e.frame(&now, lift + settle + 0.1).is_none(), "no redraw");
        e.tick(lift + 4.0);
        assert!(e.take_effects().is_empty(), "nothing switches by itself");
        assert!(e.picker().is_some());
    }

    #[test]
    fn back_on_the_current_layout_the_row_settles_back_and_stays_open() {
        // Slid half a card left and back to a third of one: the current
        // layout is still the highlight.
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 300.0, 10.7);
        for (i, x) in [290.0, 276.0, 260.0, 240.0, 252.0].into_iter().enumerate() {
            e.handle(Input::Touch {
                down: true,
                x,
                at: 10.7 + 0.1 * (i + 1) as f64,
            });
        }
        // Rested, so the lift is slow.
        for i in 0..20 {
            e.handle(Input::Touch {
                down: true,
                x: 252.0,
                at: 11.3 + 0.01 * i as f64,
            });
        }
        let p = e.picker().unwrap().clone();
        assert_eq!(p.selected, 0);
        assert!(p.position > 1.1, "{p:?}");
        lift(&mut e, 11.5);
        e.tick(11.5 + PickEase::seconds());
        let p = e.picker().expect("open, back on it");
        assert_eq!((p.selected, p.position), (0, 1.0), "home");
        assert!(e.take_effects().is_empty());
        assert_eq!(e.layout, Some(0));
    }

    #[test]
    fn a_tap_on_the_current_layouts_card_closes_the_open_row() {
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        // Desk, the current layout: the first card (102–253).
        tap(&mut e, 130.0, 11.0);
        assert_eq!(e.picker(), None);
        e.tick(12.0);
        assert!(e.take_effects().is_empty());
        assert_eq!((e.layout, e.named.is_none()), (Some(0), true));
    }

    #[test]
    fn a_tap_on_bare_ground_closes_the_open_row() {
        // Three cards fill the lane (102–573); left of it is the title,
        // on bare ground.
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        assert_eq!(picker_card_at(3, 1.0, 20.0), None, "nothing there");
        tap(&mut e, 20.0, 11.0);
        assert_eq!(e.picker(), None);
        e.tick(12.0);
        // Nothing switched, and the key under it on the page did not act.
        assert!(e.take_effects().is_empty());
        assert_eq!(e.layout, Some(0));
    }

    #[test]
    fn a_tap_between_two_cards_goes_to_the_nearer() {
        // Cards at 262–413 and 422–573 with the row on the first.
        assert_eq!(picker_card_at(3, 0.0, 417.0), Some(0));
        assert_eq!(picker_card_at(3, 0.0, 418.0), Some(1));
        assert_eq!(picker_card_at(3, 0.0, 258.0), Some(0));
        assert_eq!(picker_card_at(3, 0.0, 257.0), None);
        // A card is only where it is drawn whole, in the lane. Past its
        // end the close key takes the tap.
        assert_eq!(picker_card_at(3, 0.0, 573.0), Some(1));
        assert_eq!(picker_card_at(3, 0.0, 575.0), None);
        assert!(picker_close_span().contains(&575.0));
    }

    #[test]
    fn a_tap_on_the_close_key_closes_the_open_row_with_no_switch() {
        // Two layouts, and five: the key is in the same place whatever the
        // row shows, and wider to touch than it is drawn, to the strip's
        // end.
        let key = theme::PICKER_CLOSE_X + theme::PICKER_CLOSE_W / 2.0;
        // The slot before the key closes too, unless there are layouts
        // that way for it to scroll to.
        let slot = theme::PICKER_LANE_R + 1.0;
        for (names, from, x) in [
            (&LAYOUTS[..2], 0, key),
            (&LAYOUTS[..2], 0, slot),
            (&LAYOUTS[..2], 0, 639.0),
            (&FIVE[..], 2, key),
            (&FIVE[..], 2, theme::PICKER_CLOSE_X),
            (&FIVE[..], 2, 639.0),
            (&FIVE[..], 4, slot),
        ] {
            let mut e = switchable(names, from);
            rest(&mut e, 300.0, 10.8);
            lift(&mut e, 10.8);
            let p = e.picker().expect("open");
            assert!(p.lifted());
            assert_eq!(picker_card_at(p.names.len(), p.position, x), None);
            tap(&mut e, x, 11.0);
            assert_eq!(e.picker(), None, "{names:?} at {x}");
            e.tick(12.0);
            assert!(e.take_effects().is_empty(), "{names:?} at {x}");
            assert_eq!((e.layout, e.named.is_none()), (Some(from), true));
        }
        // A slow tap on it, held past half a second, closes it too.
        let mut e = switchable(&FIVE, 2);
        rest(&mut e, 300.0, 10.8);
        lift(&mut e, 10.8);
        for i in 0..80 {
            e.handle(Input::Touch {
                down: true,
                x: key,
                at: 11.0 + 0.01 * f64::from(i),
            });
        }
        lift(&mut e, 11.8);
        assert_eq!(e.picker(), None);
        e.tick(12.5);
        assert!(e.take_effects().is_empty());
        assert_eq!(e.layout, Some(2));
    }

    #[test]
    fn a_tap_on_a_chevron_scrolls_the_open_row_one_card() {
        let right = theme::PICKER_LANE_R + theme::PICKER_MORE_W / 2.0;
        let left = theme::PICKER_LANE_L - theme::PICKER_MORE_W / 2.0;
        // On the first of five, the row stands on its first three cards.
        let mut e = switchable(&FIVE, 0);
        rest(&mut e, 300.0, 10.8);
        lift(&mut e, 10.8);
        e.tick(11.5);
        let at = |e: &Engine| e.picker().expect("still open").position;
        assert_eq!(at(&e), 1.0);
        // Each tap brings one more in, to the end and no further, where
        // the chevron is gone and the slot is the close key's again.
        let mut t = 12.0;
        for (x, want) in [(right, 2.0), (right, 3.0), (left, 2.0), (left, 1.0)] {
            tap(&mut e, x, t);
            e.tick(t + 0.6);
            assert_eq!(at(&e), want, "at {x}");
            assert_eq!(e.picker_lit(), None, "nothing looks chosen");
            t += 1.0;
        }
        assert!(e.take_effects().is_empty(), "nothing switched");
        // At its first cards the row has nothing to the left: the title
        // closes, as it always has.
        tap(&mut e, left, t);
        assert_eq!(e.picker(), None);
        assert_eq!(e.layout, Some(0));
    }

    #[test]
    fn the_close_key_is_never_under_a_card() {
        // However the row stands, even mid-slide, a tap that closes is
        // never one that picks.
        for count in [2, 3, 5, 9] {
            for step in 0..=(count * 8) {
                let position = step as f32 / 8.0 - 0.5;
                for x in (0..640).map(|x| x as f32 + 0.5) {
                    let card = picker_card_at(count, position, x);
                    assert!(
                        card.is_none() || !picker_close_span().contains(&x),
                        "{count} at {position}: {x}"
                    );
                    // Nor does a chevron take a card's tap, or the key's.
                    assert!(
                        picker_scroll_at(count, position, x).is_none()
                            || card.is_none() && x < theme::PICKER_CLOSE_X,
                        "{count} at {position}: {x}"
                    );
                }
            }
        }
        const { assert!(theme::PICKER_CLOSE_W >= theme::TARGET_MIN) };
    }

    #[test]
    fn a_swipe_on_the_open_row_scrolls_it_without_switching() {
        let mut e = switchable(&FIVE, 2);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        // A slow drag left from Night's card, rested before the lift: the
        // row comes on with the finger, from where it stood, no jump.
        let mut t = 11.2;
        let mut positions = Vec::new();
        for i in 0..=26 {
            e.handle(Input::Touch {
                down: true,
                x: 480.0 - 5.0 * i as f32,
                at: t,
            });
            positions.push(e.picker().unwrap().position);
            t += 0.01;
        }
        for _ in 0..20 {
            e.handle(Input::Touch {
                down: true,
                x: 350.0,
                at: t,
            });
            t += 0.01;
        }
        assert!(
            positions.windows(2).all(|w| w[1] - w[0] < 0.15),
            "no jump as the swipe starts: {positions:?}"
        );
        let p = e.picker().unwrap();
        assert_eq!(p.selected, 3, "{p:?}");
        lift(&mut e, t);
        e.tick(t + 0.5);
        // Five don't fit: home shows the highlighted card, and no bare
        // ground beyond the last, which stands flush with the lane's end.
        let p = e.picker().expect("open after the swipe");
        assert_eq!((p.selected, p.position), (3, picker_home(5, 3)));
        assert!(p.position <= 3.0);
        assert!(e.take_effects().is_empty(), "a swipe switches nothing");
        assert_eq!((e.layout, e.page()), (Some(2), 0));

        // A flick on it: one card on from Night, wherever the finger went.
        let t = t + 1.0;
        for i in 0..=12 {
            e.handle(Input::Touch {
                down: true,
                x: 500.0 - 20.0 * i as f32,
                at: t + 0.01 * f64::from(i),
            });
        }
        lift(&mut e, t + 0.13);
        e.tick(t + 0.6);
        let p = e.picker().expect("open after the flick");
        assert_eq!((p.selected, p.position), (4, picker_home(5, 4)));
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn a_contact_starting_under_40_ms_after_the_lift_is_ignored() {
        let mut e = switchable(&LAYOUTS, 0);
        rest(&mut e, 560.0, 10.8);
        lift(&mut e, 10.8);
        // Chatter on Gaming's card: two reports inside 40 ms, then a third
        // report alone, too short for a tap.
        let x = card_x(&e, 1);
        for (down, at) in [(true, 10.81), (true, 10.83), (false, 10.835)] {
            e.handle(Input::Touch { down, x, at });
        }
        for (down, at) in [(true, 10.838), (true, 10.845), (false, 10.855)] {
            e.handle(Input::Touch { down, x, at });
        }
        let p = e.picker().expect("still open");
        assert!(!p.confirming(), "no tap: {p:?}");
        assert!(e.take_effects().is_empty());
        // A real tap 50 ms after a lift (the brush's) counts, as Matt's
        // did.
        tap(&mut e, x, 10.905);
        assert!(
            e.picker()
                .is_some_and(|p| p.confirming() && p.selected == 1)
        );
    }

    #[test]
    fn a_touch_during_the_confirmation_switches_at_once_and_is_a_touch() {
        let mut e = switchable(&LAYOUTS, 0);
        let samples = load_trace(PICK_SLOW_LEFT_ONE);
        let lift_at = 10.0 + samples.last().unwrap().0;
        replay_for(&mut e, &samples, 10.0, 0.5, |_, _| {});
        // Gaming, the middle card, tapped.
        let t = lift_at + 0.6;
        tap(&mut e, 320.0, t);
        assert!(e.picker().is_some_and(Picker::confirming));
        // Chatter after the tap's lift: no new touch. It neither cuts the
        // confirmation short nor cancels it.
        e.handle(Input::Touch {
            down: true,
            x: 205.0,
            at: t + 0.12,
        });
        lift(&mut e, t + 0.125);
        assert!(e.take_effects().is_empty());
        assert!(e.picker().is_some_and(Picker::confirming));
        // A tap on the key during the confirmation: the switch first, as
        // the finger lands, then the tap, on the new layout.
        let t = t + 0.18;
        e.handle(Input::Touch {
            down: true,
            x: 80.0,
            at: t,
        });
        assert_eq!(e.picker(), None, "the wait is over");
        assert_eq!(carry_out(&mut e), [Effect::SwitchLayout("Gaming".into())]);
        assert_eq!(e.layout, Some(1));
        assert!(e.named.is_none(), "no name under the finger");
        e.handle(Input::Touch {
            down: true,
            x: 80.0,
            at: t + 0.05,
        });
        lift(&mut e, t + 0.1);
        assert_eq!(
            e.take_effects(),
            [Effect::Act(Action::Media(MediaCommand::PlayPause))]
        );
        // And no second switch.
        e.tick(t + 2.0);
        assert!(e.take_effects().is_empty());
    }

    #[test]
    fn the_alarm_rising_while_the_row_is_open_wins_and_nothing_switches() {
        // Open with no finger on it, and a card tapped and showing.
        for tapped in [false, true] {
            let mut e = switchable(&LAYOUTS, 0);
            let samples = load_trace(PICK_SLOW_LEFT_ONE);
            let lift_at = 10.0 + samples.last().unwrap().0;
            replay_for(&mut e, &samples, 10.0, 0.0, |_, _| {});
            assert!(e.picker().is_some_and(Picker::lifted));
            if tapped {
                tap(&mut e, 320.0, lift_at + 0.3);
                assert!(e.picker().is_some_and(Picker::confirming));
            }
            reading(&mut e, lift_at + 0.45, "cpu.temp", 95.0);
            assert_eq!(e.picker(), None, "closed at once");
            assert!(e.alarm().is_some());
            e.tick(lift_at + 2.0);
            assert!(e.take_effects().is_empty(), "no switch");
            assert_eq!(e.layout, Some(0));
            assert!(e.alarm().is_some(), "the alarm stays up");
        }
    }

    #[test]
    fn no_takeover_comes_up_over_the_open_picker() {
        let mut e = covered();
        layouts(&mut e, &LAYOUTS, 0);
        let mut points: Vec<(f64, f32)> =
            (0..70).map(|i| (10.0 + i as f64 * 0.01, 300.0)).collect();
        points.extend((0..20).map(|i| (10.7 + i as f64 * 0.01, 300.0 - i as f32 * 6.0)));
        for &(at, x) in &points {
            e.handle(Input::Touch { down: true, x, at });
        }
        lift(&mut e, 10.9);
        assert!(e.picker().is_some_and(Picker::lifted));
        e.handle(Input::ShowTakeover {
            name: "Volume".into(),
            seconds: 5.0,
        });
        assert_eq!(e.takeover(), None);
    }

    const FIVE: [&str; 5] = ["Desk", "Gaming", "Movies", "Night", "Work"];

    /// A trace's samples, one list per touch.
    fn touches_of(text: &str) -> Vec<Vec<(f64, bool, f32)>> {
        let mut out: Vec<Vec<(f64, bool, f32)>> = Vec::new();
        let mut was_down = false;
        for sample in load_trace(text) {
            if sample.1 && !was_down {
                out.push(Vec::new());
            }
            if let Some(touch) = out.last_mut() {
                touch.push(sample);
            }
            was_down = sample.1;
        }
        out
    }

    /// An engine on a page that is one clock (no slider, no hold), with
    /// `names` and `current` as the store's layouts: Matt's tries.
    fn on_a_clock(names: &[&str], current: usize) -> Engine {
        let page = "[[page]]\nname = \"Main\"\n[[page.widget]]\ntype = \"clock\"\nwidth = 640\n";
        let mut e = Engine::new(Config::parse(page).unwrap());
        layouts(&mut e, names, current);
        e
    }

    #[test]
    fn matts_recorded_flicks_scroll_the_open_row_one_card_and_leave_it_open() {
        // His layouts on 2026-12-05 as that test had them, Main on the
        // strip. Each try held still, then flicked left and lifted while
        // moving. Until this change each switched to Forecast test 600 ms
        // after the lift; now the row stays open on it, for a tap.
        const MATT: [&str; 2] = ["Main", "Forecast test"];
        let touches = touches_of(PICK_MATT_FLICK);
        assert_eq!(touches.len(), 11);
        for (i, touch) in touches.iter().enumerate() {
            let mut e = on_a_clock(&MATT, 0);
            let mut opened = None;
            let r = replay_samples(&mut e, touch, 10.0, |e, at| {
                if e.picker().is_some() {
                    opened.get_or_insert(at);
                }
            });
            let n = i + 1;
            assert!(!r.pickers.is_empty(), "touch {n}: the picker opened");
            // Open from the moment it armed, with the finger still.
            let armed = touch[0].0 + 10.0 + LONG_PRESS;
            let lift = touch.last().unwrap().0 + 10.0;
            let opened = opened.unwrap();
            assert!(
                opened - armed < 0.025,
                "touch {n}: opened {:.3} s after it armed",
                opened - armed
            );
            assert!(lift - opened > 0.1, "touch {n}: in view before the flick");
            assert!(r.effects.is_empty(), "touch {n}: {:?}", r.effects);
            let p = e.picker().expect("open after the flick");
            assert!(p.lifted(), "touch {n}");
            assert_eq!(
                (p.names[p.selected].as_str(), p.position),
                ("Forecast test", 0.5),
                "touch {n}: one card on, and the row home"
            );
            assert_eq!(e.layout, Some(0), "touch {n}");
        }
    }

    #[test]
    fn matts_slow_hold_lift_then_tap_switches() {
        // pick-tries4 (2026-12-05): he held still 0.81 s, lifted, waited
        // 1.15 s and tapped the next card, the engine ticking all the time
        // as the daemon's loop does.
        let mut e = switchable(&["Forecast test", "Main"], 0);
        let samples = load_trace(&aimed_at_the_old_row(include_str!(
            "../tests/traces/menu-matt-slow-tap.trace"
        )));
        let t0 = 10.0;
        let mut out = Vec::new();
        let mut t = 0.0;
        for &(at, down, x) in &samples {
            while t + 0.01 < at {
                t += 0.01;
                e.tick(t0 + t);
            }
            t = at;
            // The daemon's clock runs to "now", a few ms after the report
            // was read, before the report is handled.
            e.tick(t0 + at + 0.004);
            e.handle(Input::Touch {
                down,
                x,
                at: t0 + at,
            });
            out.extend(carry_out(&mut e));
        }
        for _ in 0..100 {
            t += 0.01;
            e.tick(t0 + t);
            out.extend(carry_out(&mut e));
        }
        assert!(
            out.iter()
                .any(|fx| matches!(fx, Effect::SwitchLayout(n) if n == "Main")),
            "{out:?}"
        );
    }

    /// One of Matt's recordings with its taps (every touch after the
    /// first lift) moved with the card he aimed at. Until 2026-12-05 the
    /// row centred the current layout, so with two layouts Main stood at
    /// 418-597; the row is centred now, Main at 324-503.
    fn aimed_at_the_old_row(text: &str) -> String {
        let shift = crate::widget::picker_lefts(2, 0.5)[1] - crate::widget::picker_lefts(2, 0.0)[1];
        let mut lifted = false;
        text.lines()
            .map(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                if l.starts_with('#') || f.len() < 3 {
                    return l.to_string();
                }
                if f[1] == "0" {
                    lifted = true;
                }
                if !lifted || f[1] == "0" {
                    return l.to_string();
                }
                let x: f32 = f[2].parse().unwrap();
                format!("{} {} {}", f[0], f[1], x + shift)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    const MENU_MATT: [&str; 4] = [
        include_str!("../tests/traces/menu-matt-1.trace"),
        include_str!("../tests/traces/menu-matt-2.trace"),
        include_str!("../tests/traces/menu-matt-3.trace"),
        include_str!("../tests/traces/menu-matt-4.trace"),
    ];

    #[test]
    fn matts_hold_lift_tap_tries_switch_to_the_card_he_tapped() {
        // pick-tries3 (2026-12-05), Forecast test on the strip: held,
        // mostly slid right onto Main (which cannot move the row: Forecast
        // test is first), lifted, then tapped 50–136 ms later. Before this
        // change none of them switched: the lift closed the row, and the
        // 250 ms cooldown after a slide ate the tap.
        const MATT: [&str; 2] = ["Forecast test", "Main"];
        for (i, text) in MENU_MATT.iter().enumerate() {
            let n = i + 1;
            let text = &aimed_at_the_old_row(text);
            let touches = touches_of(text);
            assert_eq!(touches.len(), 2, "try {n}");
            let first_lift = 10.0 + touches[0].last().unwrap().0;
            let tap_lift = 10.0 + touches[1].last().unwrap().0;
            let mut e = on_a_clock(&MATT, 0);
            let tap_lands = 10.0 + touches[1][0].0;
            assert!(tap_lands > first_lift);
            let mut open_after_lift = false;
            let r = replay(&mut e, text, 10.0, |e, at| {
                // Just before the tap lands.
                if at == tap_lands {
                    open_after_lift = e.picker().is_some_and(Picker::lifted);
                }
            });
            assert!(
                open_after_lift,
                "try {n}: open between the lift and the tap"
            );
            if n == 3 {
                // Held still on Forecast test and tapped it again: the
                // current layout, so the row closes.
                assert!(r.effects.is_empty(), "try {n}: {:?}", r.effects);
                assert_eq!((e.picker(), e.layout), (None, Some(0)), "try {n}");
                continue;
            }
            assert_eq!(r.switches(), ["Main"], "try {n}");
            let switched = r.effects[0].0;
            assert!(
                switched - tap_lift >= confirm() - 1e-6 && switched - tap_lift < confirm() + 0.011,
                "try {n}: switched {:.3} s after the tap",
                switched - tap_lift
            );
            assert_eq!(e.layout, Some(1), "try {n}");
            assert_eq!(
                e.named.as_ref().map(|n| n.name.as_str()),
                Some("Main"),
                "try {n}: its name shows"
            );
        }
    }

    #[test]
    fn a_slow_drag_one_card_left_highlights_the_next_layout() {
        for (names, from) in [(&LAYOUTS[..], 0), (&FIVE[..], 2)] {
            let mut e = switchable(names, from);
            let r = replay(&mut e, PICK_SLOW_LEFT_ONE, 10.0, |_, _| {});
            assert_eq!(r.selections(), [from, from + 1], "{names:?}");
            assert!(r.effects.is_empty());
            let p = e.picker().expect("open");
            assert_eq!(
                (p.selected, p.position),
                (from + 1, picker_home(names.len(), from + 1))
            );
        }
    }

    #[test]
    fn a_slow_drag_right_at_the_first_layout_stays_put() {
        let mut e = switchable(&LAYOUTS, 0);
        let r = replay(&mut e, PICK_SLOW_RIGHT_FIRST, 10.0, |_, _| {});
        assert!(!r.pickers.is_empty(), "it opened");
        assert_eq!(r.selections(), [0]);
        assert!(
            r.pickers.iter().all(|p| p.position == 1.0),
            "no row past the end"
        );
        assert!(r.effects.is_empty(), "{:?}", r.effects);
        assert!(e.picker().is_some_and(Picker::lifted), "open on Desk");
        assert_eq!((e.layout, e.named.is_none()), (Some(0), true));
    }

    #[test]
    fn a_flick_right_scrolls_back_one_card() {
        // From the second of three, and from the fourth of five, where
        // its 120 px would have scrubbed two cards. A tap on the card
        // then switches, and names it.
        for (names, from, to) in [(&LAYOUTS[..], 1, "Desk"), (&FIVE[..], 3, "Movies")] {
            let mut e = switchable(names, from);
            let r = replay(&mut e, PICK_FLICK_RIGHT, 10.0, |_, _| {});
            assert!(r.effects.is_empty(), "{names:?}");
            let p = e.picker().expect("open");
            assert_eq!(p.names[p.selected], to, "{names:?}");
            assert_eq!(p.position, picker_home(names.len(), p.selected));
            let (t, x) = (e.now + 0.2, card_x(&e, p.selected));
            tap(&mut e, x, t);
            e.tick(t + 0.1 + confirm());
            assert_eq!(carry_out(&mut e), [Effect::SwitchLayout(to.into())]);
            assert_eq!(e.named.as_ref().map(|n| n.name.as_str()), Some(to));
        }
    }

    #[test]
    fn a_flick_scrolls_exactly_one_card_however_far_it_went() {
        let mut e = switchable(&FIVE, 1);
        let r = replay(&mut e, PICK_FLICK_FAR, 10.0, |_, _| {});
        assert!(
            r.selections().contains(&4),
            "the row had gone to the end: {:?}",
            r.selections()
        );
        assert!(r.effects.is_empty(), "{:?}", r.effects);
        let p = e.picker().expect("open");
        assert_eq!((p.selected, p.position), (2, 2.0), "one on from Gaming");
        // At the end of the list there is nothing that way.
        let mut e = switchable(&FIVE, 4);
        let r = replay(&mut e, PICK_FLICK_FAR, 10.0, |_, _| {});
        assert!(r.effects.is_empty(), "{:?}", r.effects);
        assert_eq!(e.picker().map(|p| p.selected), Some(4));
        assert_eq!(e.layout, Some(4));
    }

    // ------------------------------------------------- critical bands

    /// Three pages: a GPU reading on the first, a CPU reading on the last,
    /// and between them, shown, a key at the left end and a volume slider
    /// at the right. A full-width takeover for a new track.
    fn banded() -> Engine {
        let config = Config::parse(
            r#"
            [[page]]
            name = "Left"
            [[page.widget]]
            type = "value"
            width = 640
            label = "GPU"
            signal = "gpu.temp"
            warn = 75
            crit = 85

            [[page]]
            name = "Mid"
            [[page.widget]]
            type = "key"
            width = 128
            label = "Files"
            tap = { open = "~" }
            [[page.widget]]
            type = "clock"
            width = 300
            [[page.widget]]
            type = "slider"
            width = 212
            label = "Volume"
            controls = "volume"

            [[page]]
            name = "Right"
            [[page.widget]]
            type = "value"
            width = 640
            label = "CPU"
            signal = "cpu.temp"
            warn = 75
            crit = 90

            [[takeover]]
            name = "Now playing"
            on_change = ["media.title"]
            seconds = 5
            [[takeover.widget]]
            type = "media"
            width = 640
            "#,
        )
        .unwrap();
        let mut e = Engine::new(config);
        e.handle(Input::ShowPage(1));
        reading(&mut e, 0.0, "gpu.temp", 50.0);
        reading(&mut e, 0.0, "cpu.temp", 50.0);
        e
    }

    const MID: Row = Row::Page(1);
    const TAKE: u32 = theme::CRIT_BAND_TAKE;
    const GROUND_PX: [u8; 3] = [0x14, 0x11, 0x0f];
    const CRIT_PX: [u8; 3] = [0xd9, 0x34, 0x25];

    /// A reading goes critical and its alarm is answered.
    fn critical_after_ok(e: &mut Engine, at: f64, signal: &str, v: f64) {
        reading(e, at, signal, v);
        assert!(e.alarm().is_some(), "{signal} raised the alarm");
        e.handle(Input::Acknowledge);
    }

    /// Every zone of `row` is touched exactly where its card is drawn: the
    /// card from `CARD_INSET` inside the span to `CARD_INSET` before its
    /// end, ground at both edges, and a touch anywhere in the span finds
    /// the zone.
    fn spans_are_drawn(e: &Engine, row: Row, frame: &Canvas) {
        let (y, inset) = (26, theme::CARD_INSET as u32);
        for zone in 0..e.widths(row).len() {
            let span = e.zone_span(row, zone);
            assert_eq!(pixel(frame, span.start, y), GROUND_PX, "{zone} {span:?}");
            assert_eq!(pixel(frame, span.end - 1, y), GROUND_PX, "{zone} {span:?}");
            assert_ne!(pixel(frame, span.start + inset, y), GROUND_PX, "{zone}");
            assert_ne!(pixel(frame, span.end - inset - 1, y), GROUND_PX, "{zone}");
            for x in [span.start, span.end - 1] {
                assert_eq!(e.hit(x as f32), Some((row, zone)), "{x}");
            }
        }
    }

    #[test]
    fn zones_past_a_band_give_up_its_columns_the_end_one_first() {
        let home = [196, 138, 110, 196];
        assert_eq!(fit_lane(&home, 0, 0..640), home, "no band");
        assert_eq!(fit_lane(&home, 0, 0..621), [196, 138, 110, 177]);
        assert_eq!(fit_lane(&home, 0, 19..640), [177, 138, 110, 196]);
        assert_eq!(fit_lane(&[640], 0, 19..621), [602], "both ends");
        // A row short of the strip keeps its spare columns first.
        assert_eq!(fit_lane(&[300, 300], 0, 0..621), [300, 300]);
        assert_eq!(fit_lane(&[300, 330], 0, 0..621), [300, 321]);
        // An end zone at the narrowest a widget may be: the next gives.
        assert_eq!(fit_lane(&[100, 40], 0, 0..121), [81, 40]);
        // Only when none can give more does a zone go under it.
        assert_eq!(fit_lane(&[40, 40], 0, 0..61), [40, 21]);
        // A right-hand takeover from 320.
        assert_eq!(fit_lane(&[320], 320, 320..621), [301]);
    }

    /// While a page either side holds a critical reading (its alarm
    /// answered), the end card on that side narrows by the band and its
    /// gap, and its touch span with it; never for a warning; both sides
    /// at once; and back when it is no longer critical.
    #[test]
    fn a_critical_page_either_side_narrows_the_end_card_and_its_touch_span() {
        let now = at("16:17:05");
        let mut e = banded();
        let f = e.frame(&now, 0.5).expect("drawn");
        assert_eq!(e.widths(MID), [128, 300, 212]);
        spans_are_drawn(&e, MID, &f);
        assert_eq!(e.hit(1.0), Some((MID, 0)));
        assert_eq!(e.hit(639.0), Some((MID, 2)));

        // A warning to the right: a flag, no band, nothing moves.
        reading(&mut e, 1.0, "cpu.temp", 80.0);
        let f = e.frame(&now, 1.0).expect("drawn");
        assert_eq!(e.widths(MID), [128, 300, 212], "never for a warning");
        assert_eq!(pixel(&f, 635, 20), [0xff, 0xb2, 0x3e], "the warning flag");

        // Critical to the right.
        critical_after_ok(&mut e, 2.0, "cpu.temp", 95.0);
        let f = e.frame(&now, 2.0).expect("drawn");
        assert_eq!(e.widths(MID), [128, 300, 212 - TAKE]);
        assert_eq!(e.zone_span(MID, 2), 428..640 - TAKE);
        spans_are_drawn(&e, MID, &f);
        assert_eq!(pixel(&f, 625, 26), CRIT_PX, "the band");
        assert_eq!(pixel(&f, 639, 26), CRIT_PX, "flush with the end");
        assert_eq!(e.hit(625.0), None, "the band and its gap take no tap");
        // The slider's bar is the narrowed card's.
        let pad = theme::CARD_INSET + theme::PAD;
        assert_eq!(e.bar_length(MID, 2), (212 - TAKE) as f32 - 2.0 * pad);

        // And to the left: both ends.
        critical_after_ok(&mut e, 3.0, "gpu.temp", 90.0);
        let f = e.frame(&now, 3.0).expect("drawn");
        assert_eq!(e.widths(MID), [128 - TAKE, 300, 212 - TAKE]);
        assert_eq!(e.zone_span(MID, 0), TAKE..128);
        spans_are_drawn(&e, MID, &f);
        assert_eq!(pixel(&f, 1, 26), CRIT_PX);
        assert_eq!(e.hit(10.0), None);

        // Back under: the bands are held `ALARM_CLEARS`, then the cards
        // widen again, the right at a warning.
        reading(&mut e, 4.0, "cpu.temp", 80.0);
        reading(&mut e, 4.0, "gpu.temp", 50.0);
        e.frame(&now, 4.0);
        assert_eq!(e.widths(MID), [128 - TAKE, 300, 212 - TAKE], "held");
        let f = e.frame(&now, 4.0 + ALARM_CLEARS).expect("drawn");
        assert_eq!(e.widths(MID), [128, 300, 212]);
        assert_eq!(pixel(&f, 635, 20), [0xff, 0xb2, 0x3e], "the warning flag");
        spans_are_drawn(&e, MID, &f);
        assert_ne!(pixel(&f, 1, 26), CRIT_PX);
    }

    /// A band never moves a key or a slider under a finger: it comes, or
    /// goes, when the finger lifts. Meanwhile the critical flag stands in
    /// the end card's padding, which moves nothing.
    #[test]
    fn a_band_waits_for_the_finger_to_lift() {
        let now = at("16:17:05");
        let mut e = banded();
        e.frame(&now, 0.5);
        // A finger dragging the slider when the reading to the right goes
        // critical and the alarm is answered (from the window).
        e.handle(Input::Touch {
            down: true,
            x: 600.0,
            at: 1.0,
        });
        e.handle(Input::Touch {
            down: true,
            x: 610.0,
            at: 1.1,
        });
        critical_after_ok(&mut e, 1.2, "cpu.temp", 95.0);
        let f = e.frame(&now, 1.3).expect("drawn");
        assert_eq!(e.widths(MID), [128, 300, 212], "not under the finger");
        assert_eq!(pixel(&f, 635, 10), CRIT_PX, "its flag meanwhile");
        assert_ne!(pixel(&f, 625, 26), CRIT_PX, "no band yet");
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 1.4,
        });
        assert_eq!(e.widths(MID), [128, 300, 212 - TAKE], "on the lift");
        let f = e.frame(&now, 1.5).expect("drawn");
        assert_eq!(pixel(&f, 625, 26), CRIT_PX);

        // A finger on the key when the reading to the left goes critical,
        // then the right one comes back: neither end moves until the lift,
        // and the right one's band is held its `ALARM_CLEARS` after.
        e.handle(Input::Touch {
            down: true,
            x: 60.0,
            at: 2.0,
        });
        critical_after_ok(&mut e, 2.1, "gpu.temp", 90.0);
        reading(&mut e, 2.2, "cpu.temp", 50.0);
        e.frame(&now, 2.3);
        assert_eq!(e.widths(MID), [128, 300, 212 - TAKE]);
        assert_eq!(e.zone_span(MID, 0), 0..128);
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 2.4,
        });
        assert_eq!(e.widths(MID), [128 - TAKE, 300, 212 - TAKE]);
        let f = e.frame(&now, 2.2 + ALARM_CLEARS).expect("drawn");
        assert_eq!(e.widths(MID), [128 - TAKE, 300, 212]);
        spans_are_drawn(&e, MID, &f);
    }

    /// A reading hovering at its limit does not put the band up and down:
    /// it stays until the reading has been under for `ALARM_CLEARS`, as
    /// the alarm does, and the engine wakes for it to go.
    #[test]
    fn a_band_is_held_until_its_reading_has_been_under_a_while() {
        let now = at("16:17:05");
        let mut e = banded();
        e.frame(&now, 0.5);
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        e.frame(&now, 1.1);
        let banded = [128, 300, 212 - TAKE];
        assert_eq!(e.widths(MID), banded);
        // Under, over, under: each crossing within the hold.
        for (t, v) in [(2.0, 89.0), (3.0, 91.0), (4.0, 89.0)] {
            reading(&mut e, t, "cpu.temp", v);
            e.frame(&now, t + 0.1);
            assert_eq!(e.widths(MID), banded, "at {t}");
        }
        // Under since 4.0: the engine wakes when the hold runs out.
        let wait = e.next_wait(&now, 6.0).expect("a wake");
        assert!((wait.as_secs_f64() - (4.0 + ALARM_CLEARS - 6.0)).abs() < 1e-6);
        e.frame(&now, 4.0 + ALARM_CLEARS - 0.1);
        assert_eq!(e.widths(MID), banded, "not yet");
        let f = e.frame(&now, 4.0 + ALARM_CLEARS).expect("the band goes");
        assert_eq!(e.widths(MID), [128, 300, 212]);
        assert_ne!(pixel(&f, 625, 26), CRIT_PX);
        // A new layout holds no band for its pages (past `ALARM_REARMS`,
        // so the alarm is raised again).
        critical_after_ok(&mut e, 40.0, "cpu.temp", 95.0);
        e.frame(&now, 40.1);
        assert_eq!(e.widths(MID), banded);
        reading(&mut e, 41.0, "cpu.temp", 50.0);
        e.handle(Input::Config(Box::new(e.config.clone())));
        e.frame(&now, 41.1);
        assert_eq!(e.widths(MID), [128, 300, 212]);
    }

    /// The default layout's pages by name.
    fn default_page(e: &Engine, name: &str) -> usize {
        e.config().page_index(name).expect("a default page")
    }

    /// Trouble elsewhere is judged by reading, not by page: the CPU is on
    /// Home and on System, so with System shown a hot or critical CPU,
    /// lit on its own card, raises no marker, flag or band for Home. A
    /// reading System does not draw still does.
    #[test]
    fn trouble_elsewhere_leaves_out_the_readings_in_view() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (home, music, system) = (
            default_page(&e, "Home"),
            default_page(&e, "Music"),
            default_page(&e, "System"),
        );
        e.handle(Input::ShowPage(system));
        reading(&mut e, 1.0, "cpu.temp", 80.0);
        assert_eq!(e.page_severity(home), Severity::Warn, "Home holds it");
        assert_eq!(e.markers()[home].severity, Severity::Ok, "seen here");
        e.frame(&now, 1.0);
        assert!(edge_flags(&e.markers(), e.bands()).is_empty());

        critical_after_ok(&mut e, 2.0, "cpu.temp", 95.0);
        e.frame(&now, 2.0);
        assert_eq!(e.markers()[home].severity, Severity::Ok);
        assert_eq!(e.bands(), Bands::default(), "no band for the CPU in view");
        assert_eq!(e.widths(Row::Page(system)), [192, 192, 128, 128]);

        // From Music, between them, neither page shows it: a band each way.
        e.handle(Input::ShowPage(music));
        e.frame(&now, 2.1);
        assert_eq!(e.markers()[home].severity, Severity::Crit);
        assert_eq!(e.markers()[system].severity, Severity::Crit);
        assert!(e.bands().left && e.bands().right);

        // On Home, a GPU warning on System is out of view: its flag.
        e.handle(Input::ShowPage(home));
        reading(&mut e, 3.0, "gpu.temp", 85.0);
        e.frame(&now, 3.0);
        assert_eq!(e.markers()[system].severity, Severity::Warn, "the GPU");
        assert_eq!(e.bands(), Bands::default(), "the CPU is in view");
        let flags = edge_flags(&e.markers(), e.bands());
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].severity, Severity::Warn);
        // Idle dimming still asks whether anything at all is in trouble.
        assert_eq!(e.page_severity(system), Severity::Crit);
    }

    /// The band's hold is a reading's too: after the CPU comes back under,
    /// the band it held stays on a page that does not draw it, and never
    /// comes up on one that does.
    #[test]
    fn a_held_band_never_stands_for_a_reading_in_view() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (music, system) = (default_page(&e, "Music"), default_page(&e, "System"));
        e.handle(Input::ShowPage(music));
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        e.frame(&now, 1.0);
        assert!(e.bands().left);
        reading(&mut e, 2.0, "cpu.temp", 60.0);
        e.frame(&now, 2.1);
        assert!(e.bands().left, "held on Music");
        e.handle(Input::ShowPage(system));
        e.frame(&now, 2.2);
        assert_eq!(e.bands(), Bands::default(), "never on System");
        assert_eq!(e.widths(Row::Page(system)), [192, 192, 128, 128]);
        e.handle(Input::ShowPage(music));
        e.frame(&now, 2.3);
        assert!(e.bands().left, "still held on Music");
        e.frame(&now, 2.0 + ALARM_CLEARS);
        assert_eq!(e.bands(), Bands::default(), "and gone in its time");
    }

    /// Frames at 60 Hz from `t` until the page stands still; the time
    /// after the last.
    fn settle(e: &mut Engine, mut t: f64) -> f64 {
        let now = at("16:17:05");
        let mut frames = 0;
        while e.motion != Motion::Still {
            t += 1.0 / 60.0;
            e.frame(&now, t);
            frames += 1;
            assert!(frames < 120, "settles within 2 s");
        }
        t
    }

    /// A tap on a critical band (its columns, or the gap beside it) shows
    /// the nearest page that way holding a critical reading out of view,
    /// sliding in from that side on the page spring, past pages that hold
    /// none. The end card beside it keeps its own columns and its tap.
    #[test]
    fn a_tap_on_a_band_shows_its_page() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (home, system, desk) = (
            default_page(&e, "Home"),
            default_page(&e, "System"),
            default_page(&e, "Desk"),
        );
        e.handle(Input::ShowPage(desk));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        assert!(e.bands().left && !e.bands().right);
        let mut t = 2.0;
        for x in [0.0, 8.0, (TAKE - 1) as f32] {
            e.handle(Input::ShowPage(desk));
            e.frame(&now, t);
            assert_eq!(e.hit(x), None, "{x}: no zone's");
            tap(&mut e, x, t + 0.1);
            assert!(
                matches!(e.motion, Motion::Settle { target, .. } if target == WIDTH),
                "{x}: it slides in from the left"
            );
            e.frame(&now, t + 0.25);
            let f = e.frame(&now, t + 0.3).expect("moving");
            assert_ne!(pixel(&f, 1, 26), CRIT_PX, "{x}: the band goes with Desk");
            t = settle(&mut e, t + 0.3) + 1.0;
            assert_eq!(e.page(), system, "{x}: past Launch, to the GPU's page");
        }
        assert!(e.take_effects().is_empty());
        // Beside the gap the end card is Desk's clock, which taps to Home.
        e.handle(Input::ShowPage(desk));
        e.frame(&now, t);
        tap(&mut e, TAKE as f32, t + 0.1);
        assert_eq!(e.page(), home);
    }

    /// Only a tap: a swipe that starts on the band turns one page, as from
    /// anywhere, and a hold there is no tap. Locked, a tap on it does
    /// nothing, as every touch on the locked strip does nothing.
    #[test]
    fn only_a_tap_on_a_band_goes_there() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (launch, desk) = (default_page(&e, "Launch"), default_page(&e, "Desk"));
        e.handle(Input::ShowPage(desk));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        swipe_from(&mut e, 2.0, 5.0, 400.0, 0.15);
        assert_eq!(e.page(), launch, "one page, as any swipe");

        e.handle(Input::ShowPage(desk));
        e.frame(&now, 5.0);
        let mut t = 6.0;
        while t < 7.0 {
            e.handle(Input::Touch {
                down: true,
                x: 5.0,
                at: t,
            });
            t += 0.01;
        }
        lift(&mut e, t);
        settle(&mut e, t);
        assert_eq!(e.page(), desk, "a hold is no tap");

        e.handle(Input::Presence(Presence {
            locked: true,
            dark: false,
        }));
        e.frame(&now, 8.0);
        tap(&mut e, 5.0, 9.0);
        e.frame(&now, 9.5);
        assert_eq!((e.page(), e.motion), (desk, Motion::Still), "locked");
    }

    /// A swipe that turns the page names it for a moment, on the layout
    /// name's card: "Page" and the name, about a second at full. A page
    /// changed for the strip (the window's ShowPage, a step, a key's page
    /// action) or a swipe that springs back names nothing.
    #[test]
    fn a_swipe_names_the_page_it_turns_to() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        e.frame(&now, 0.5);
        swipe_landing(&mut e, 1.0, 500.0, 200.0, 0.15);
        assert_eq!(e.page(), 1);
        let n = e.named.clone().expect("named");
        assert_eq!((n.kind, n.name.as_str()), (NameKind::Page, "Music"));
        let (fade_in, stay, fade_out) = Named::times(NameKind::Page);
        assert_eq!((fade_in, stay, fade_out), (0.22, 0.0, 0.32), "no stay");
        e.handle(Input::Redraw);
        let named = e.frame(&now, n.start + fade_in + 0.05).expect("fading out");
        e.tick(n.start + fade_in + stay + fade_out + 0.01);
        assert!(e.named.is_none(), "gone after its time");
        let page = e.frame(&now, e.now).expect("the page again");
        assert_ne!(named.rgba(), page.rgba(), "it was drawn over the page");

        e.handle(Input::ShowPage(2));
        e.handle(Input::Step(1));
        assert_eq!(
            (e.page(), e.named.is_none()),
            (3, true),
            "not for the strip"
        );
        // A key's page action is no swipe either: Desk's clock taps to
        // Home.
        e.handle(Input::ShowPage(4));
        tap(&mut e, 100.0, 20.0);
        assert_eq!((e.page(), e.named.is_none()), (0, true));
        // Slow and short: it springs back, and names nothing.
        swipe_from(&mut e, 22.0, 300.0, 210.0, 1.0);
        assert_eq!((e.page(), e.named.is_none()), (0, true), "sprung back");
        // Back the other way, Home is named too.
        swipe_from(&mut e, 25.0, 500.0, 200.0, 0.15);
        swipe_landing(&mut e, 30.0, 200.0, 500.0, 0.15);
        assert_eq!(e.page(), 0);
        assert_eq!(e.named.as_ref().map(|n| n.name.as_str()), Some("Home"));
    }

    /// The page's name never takes a tap: a touch ends it at once, as the
    /// layout's, and the tap goes to the page under it. Nothing shows for
    /// a page with no name; and it is the page's, so it dims with the page
    /// by night (a layout's name does not).
    #[test]
    fn a_page_name_gives_way_to_a_touch_and_dims_with_the_page() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        e.frame(&now, 0.5);
        swipe_landing(&mut e, 1.0, 500.0, 200.0, 0.15);
        assert!(e.named.is_some());
        // Music's media card (nothing playing: it opens the player).
        let t = e.now + 0.3;
        tap(&mut e, 200.0, t);
        assert!(e.named.is_none(), "ended by the touch");
        assert_eq!(e.take_effects().len(), 1, "the tap reached the page");

        let mut c = Config::default_layout();
        c.pages[1].name = " ".into();
        c.settings.night = Some(crate::config::Night {
            from: "00:00".into(),
            to: "23:59".into(),
        });
        let mut e = Engine::new(c);
        e.frame(&now, 0.5);
        swipe_from(&mut e, 1.0, 500.0, 200.0, 0.15);
        assert_eq!((e.page(), e.named.is_none()), (1, true), "no name");
        // From the media card: the slider takes its own touches.
        swipe_landing(&mut e, 3.0, 380.0, 80.0, 0.15);
        assert_eq!(e.page(), 2);
        assert!(e.named.is_some());
        assert!(e.brightness(&now) < e.level(), "dimmed with the page");
    }

    /// A tap on a critical band names the page it shows, as a swipe does.
    #[test]
    fn a_tap_on_a_band_names_its_page() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(default_page(&e, "Desk")));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        tap(&mut e, 5.0, 2.0);
        settle(&mut e, 2.1);
        assert_eq!(e.named.as_ref().map(|n| n.name.as_str()), Some("System"));
    }

    /// The sentence on the name card about something that failed.
    fn said_failed(e: &Engine) -> Option<&str> {
        let n = e.named.as_ref().filter(|n| n.kind == NameKind::Failed);
        n.map(|n| n.name.as_str())
    }

    /// The default layout on Launch, its Browser key tapped at `t`, and
    /// the effect the caller was asked for.
    fn browser_tapped(t: f64) -> (Engine, Effect) {
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(default_page(&e, "Launch")));
        e.frame(&at("16:17:05"), t - 1.0);
        tap(&mut e, 190.0, t);
        let effect = e.take_effects().pop().expect("the key acts");
        (e, effect)
    }

    #[test]
    fn a_key_that_could_not_start_says_so_by_its_label() {
        let now = at("16:17:05");
        let (mut e, effect) = browser_tapped(10.0);
        e.frame(&now, 10.2);
        assert_eq!(said_failed(&e), None, "nothing until it fails");
        e.handle(Input::Failed(effect.clone()));
        assert_eq!(e.next_wait(&now, 10.3), Some(Duration::ZERO));
        assert!(e.frame(&now, 10.3).is_some());
        assert_eq!(said_failed(&e), Some("Browser did not open"));
        assert_eq!(Named::times(NameKind::Failed), (0.22, 2.0, 0.32));
        let stands = e.named.as_ref().map(|n| n.fades().1);
        assert_eq!(stands, Some(4.0), "longer, with a key to reach");
        // Bright by night: it answers a touch.
        assert_eq!(e.brightness(&now), e.level());
        // Once for a touch, and gone after its time, with a wake for it.
        e.handle(Input::Failed(effect));
        e.frame(&now, 11.0);
        let wait = e.next_wait(&now, 11.0).expect("a wake as it fades");
        assert!(wait <= Duration::from_secs_f64(3.6), "{wait:?}");
        e.frame(&now, 14.9);
        assert_eq!(said_failed(&e), None);
        assert!(e.failed.is_none());
    }

    /// The key beside the words opens the settings window at the card that
    /// failed. Touched anywhere else the words go and the touch is the
    /// page's: the same key tapped again is tried again.
    #[test]
    fn beside_a_failure_a_key_leads_to_the_cards_settings() {
        let now = at("16:17:05");
        let failed = || {
            let (mut e, effect) = browser_tapped(10.0);
            e.handle(Input::Failed(effect.clone()));
            e.frame(&now, 10.3);
            e.frame(&now, 10.8);
            assert!(said_failed(&e).is_some());
            (e, effect)
        };
        let launch = default_page(&failed().0, "Launch");
        let browser = WidgetAt::Page {
            page: launch,
            zone: 1,
        };
        for x in [513.0, 570.0, 639.0] {
            for held in [0.1, 0.8] {
                let (mut e, _) = failed();
                e.handle(Input::Touch {
                    down: true,
                    x,
                    at: 11.0,
                });
                assert_eq!(e.pressed, Some(Lit::Mend));
                assert!(said_failed(&e).is_some(), "still there to lift on");
                e.handle(Input::Touch {
                    down: true,
                    x,
                    at: 11.0 + held - 0.02,
                });
                e.handle(Input::Touch {
                    down: false,
                    x,
                    at: 11.0 + held,
                });
                e.tick(12.5);
                assert_eq!(
                    e.take_effects(),
                    [Effect::OpenSettings(browser)],
                    "{x} {held}"
                );
                assert!(e.named.is_none() && e.picker().is_none());
                assert_eq!(e.page(), launch);
            }
        }
        // The key itself, again.
        let (mut e, effect) = failed();
        tap(&mut e, 190.0, 11.0);
        assert_eq!(e.take_effects(), [effect], "tried again");
        assert_eq!(said_failed(&e), None);
        // A swipe from it is a swipe.
        let (mut e, _) = failed();
        for i in 0..12 {
            e.handle(Input::Touch {
                down: true,
                x: 600.0 - 30.0 * i as f32,
                at: 11.0 + 0.02 * f64::from(i),
            });
        }
        e.handle(Input::Touch {
            down: false,
            x: 270.0,
            at: 11.26,
        });
        settle(&mut e, 11.3);
        assert_eq!(e.page(), launch + 1);
        assert!(e.take_effects().is_empty());
        // Gone, its place is the page's: Launch's Music key.
        let (mut e, _) = failed();
        e.frame(&now, 16.0);
        tap(&mut e, 570.0, 17.0);
        assert!(matches!(
            e.take_effects()[..],
            [Effect::Act(Action::Player { .. })]
        ));
        // The settings window that does not open offers itself no key.
        let mut e = Engine::new(Config::default_layout());
        e.frame(&now, 1.0);
        let at = WidgetAt::Page { page: 0, zone: 2 };
        e.handle(temp("cpu.temp", 50.0));
        e.handle(Input::Forget("cpu.temp".into()));
        tap(&mut e, 390.0, 2.0);
        assert_eq!(e.take_effects(), [Effect::OpenSettings(at)]);
        e.handle(Input::Failed(Effect::OpenSettings(at)));
        e.frame(&now, 2.3);
        assert_eq!(said_failed(&e), Some("Settings did not open"));
        assert_eq!(e.named.as_ref().and_then(|n| n.mend), None);
    }

    /// It waits for a finger, a name on the card, the alarm and the lock,
    /// gives way to a touch, and is dropped once it is no news.
    #[test]
    fn a_failure_waits_for_a_free_strip_and_goes_stale() {
        let now = at("16:17:05");
        let touch = |down, at| Input::Touch { down, x: 60.0, at };

        // Under a finger; shown after the lift; a touch ends it.
        let (mut e, effect) = browser_tapped(10.0);
        e.handle(touch(true, 10.5));
        e.handle(Input::Failed(effect));
        e.frame(&now, 10.6);
        assert_eq!(said_failed(&e), None, "a finger is on the strip");
        e.handle(touch(false, 10.7));
        e.frame(&now, 10.8);
        assert!(said_failed(&e).is_some());
        e.handle(touch(true, 11.5));
        assert_eq!(said_failed(&e), None, "a touch ends it");

        // Behind the alarm, it takes the card down and keeps it down.
        let (mut e, effect) = browser_tapped(10.0);
        e.handle(Input::Failed(effect.clone()));
        e.frame(&now, 10.2);
        assert!(said_failed(&e).is_some());
        reading(&mut e, 10.5, "gpu.temp", 95.0);
        assert!(e.alarm().is_some());
        e.frame(&now, 10.6);
        assert_eq!(said_failed(&e), None, "never over the alarm");

        // Raised first: OK, then the reading's own name, then this.
        let (mut e, effect) = browser_tapped(10.0);
        reading(&mut e, 10.5, "gpu.temp", 95.0);
        e.handle(Input::Failed(effect));
        e.frame(&now, 10.6);
        assert!(e.named.is_none() && e.alarm().is_some());
        e.handle(Input::Acknowledge);
        e.frame(&now, 11.0);
        assert!(crit_named(&e).is_some(), "trouble first");
        e.frame(&now, 13.0);
        e.frame(&now, 13.1);
        assert!(said_failed(&e).is_some(), "{:?}", e.named);

        // Locked: nothing is said there, nor on an unlock too late.
        let (mut e, effect) = browser_tapped(10.0);
        e.handle(Input::Presence(LOCKED));
        e.handle(Input::Failed(effect));
        e.frame(&now, 10.6);
        assert!(e.named.is_none());
        e.tick(18.5);
        e.handle(Input::Presence(Presence::default()));
        e.frame(&now, 18.6);
        assert!(e.named.is_none() && e.failed.is_none(), "stale");

        // It failed long after the touch, or no touch asked for it.
        let (mut e, effect) = browser_tapped(10.0);
        e.tick(30.0);
        e.handle(Input::Failed(effect));
        e.frame(&now, 30.1);
        assert!(e.named.is_none() && e.failed.is_none(), "stale");
        e.handle(Input::Failed(Effect::OpenLink("https://a.example".into())));
        e.frame(&now, 30.2);
        assert!(e.named.is_none());
    }

    /// What it says: the key's label, never the command.
    #[test]
    fn a_failure_is_put_in_plain_words() {
        let run = Effect::Act(Action::Run(vec!["/opt/x/y".into(), "--z".into()]));
        let open = Effect::Act(Action::Open("/home/x/a.txt".into()));
        let player = Effect::Act(Action::Player { fallback: None });
        let link = Effect::OpenLink("https://a.example".into());
        let settings = Effect::OpenSettings(WidgetAt::Page { page: 0, zone: 0 });
        for (effect, key, words) in [
            (&run, Some("Games"), "Games did not start"),
            (&run, None, "The program did not start"),
            (&run, Some("  "), "The program did not start"),
            (
                &run,
                Some("Late-night streaming with chat"),
                "Late-night streamin… did not start",
            ),
            (&open, Some("Files"), "Files did not open"),
            (&open, None, "The app did not open"),
            (&player, Some("Music"), "Music did not open"),
            (&player, None, "The music player did not open"),
            (&link, None, "The article did not open"),
            (&settings, None, "Settings did not open"),
        ] {
            assert_eq!(failed_words(effect, key).as_deref(), Some(words));
        }
        // These start nothing.
        let media = Effect::Act(Action::Media(crate::config::MediaCommand::Next));
        assert_eq!(failed_words(&media, Some("Skip")), None);
        assert_eq!(failed_words(&Effect::Volume(3), None), None);
    }

    /// The band's reading named on the name card, on the band's side.
    fn crit_named(e: &Engine) -> Option<BandNames> {
        e.named
            .as_ref()
            .filter(|n| n.kind == NameKind::Crit)
            .map(|n| n.crit.clone())
    }

    fn percent(e: &mut Engine, at: f64, signal: &str, v: f64) {
        e.tick(at);
        e.handle(Input::Signal(
            signal.into(),
            Value::Number(v, Unit::Percent),
        ));
    }

    /// When the alarm is answered and its band stands, the reading it
    /// stands for is named on the name card at once, as its card names it,
    /// its number as the card writes it (live), and its page: about 1.7 s,
    /// at the brightness setting as all trouble. Once: not again while its
    /// band stands, a page away and back included, but again once its
    /// band has gone and come back.
    #[test]
    fn a_band_names_its_reading_on_the_name_card_once() {
        let now = at("16:17:05");
        let mut c = Config::default_layout();
        c.settings.night = Some(crate::config::Night {
            from: "00:00".into(),
            to: "23:59".into(),
        });
        let mut e = Engine::new(c);
        let (home, system) = (default_page(&e, "Home"), default_page(&e, "System"));
        e.handle(Input::ShowPage(home));
        e.frame(&now, 0.5);
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        assert_eq!(e.next_wait(&now, 1.0), Some(Duration::ZERO), "at once");
        e.frame(&now, 1.0);
        let named = crit_named(&e).expect("named");
        assert_eq!(named.left, None);
        let gpu = named.right.expect("on the band's side");
        assert_eq!(
            (gpu.name.as_str(), gpu.value.as_str(), gpu.page.as_str()),
            ("GPU", "95°", "System")
        );
        assert_eq!(Named::times(NameKind::Crit), (0.22, 1.2, 0.32));
        assert_eq!(e.brightness(&now), e.level(), "trouble: not dimmed");

        reading(&mut e, 1.5, "gpu.temp", 97.0);
        assert!(e.frame(&now, 1.5).is_some(), "its number redraws");
        let shown = e.crit_names_now(&crit_named(&e).unwrap());
        assert_eq!(shown.right.unwrap().value, "97°");

        e.frame(&now, 1.0 + 1.74 + 0.01);
        assert_eq!(e.named, None, "gone after its time");
        assert!(e.bands().right, "the band stays");
        assert!(e.brightness(&now) < e.level(), "the page dims again");
        e.handle(Input::ShowPage(system));
        e.frame(&now, 3.0);
        e.handle(Input::ShowPage(home));
        e.frame(&now, 3.5);
        assert_eq!(e.named, None, "not again while its band stands");
        // An edit from the window reloads the layout: still named.
        e.handle(Input::Config(Box::new(e.config().clone())));
        e.frame(&now, 3.6);
        assert!(e.bands().right);
        assert_eq!(e.named, None, "not again after a reload");

        // Back under, the hold runs out and the band goes; critical again
        // once the alarm has re-armed, the new band names it again.
        reading(&mut e, 4.0, "gpu.temp", 50.0);
        e.frame(&now, 4.0 + ALARM_CLEARS + 0.1);
        assert!(!e.bands().right, "gone");
        critical_after_ok(&mut e, 4.0 + ALARM_REARMS + 1.0, "gpu.temp", 95.0);
        e.frame(&now, e.now);
        assert!(crit_named(&e).is_some(), "named again");
    }

    /// A band that comes to stand for another reading names it: memory
    /// first ("RAM", as its narrow card), then the GPU, first on System,
    /// which the band then stands for. One it already named is not named
    /// again (memory, when the GPU is on its way back), and one that goes
    /// critical behind a band standing for an earlier one changes nothing.
    #[test]
    fn a_band_names_each_reading_it_comes_to_stand_for() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(default_page(&e, "Home")));
        e.frame(&now, 0.5);
        percent(&mut e, 1.0, "mem.used", 97.0);
        e.handle(Input::Acknowledge);
        e.frame(&now, 1.0);
        let named = crit_named(&e).and_then(|n| n.right).expect("named");
        assert_eq!((named.name.as_str(), named.value.as_str()), ("RAM", "97"));
        assert_eq!(named.unit, "%");
        e.frame(&now, 3.0);
        assert_eq!(e.named, None);

        critical_after_ok(&mut e, 4.0, "gpu.temp", 95.0);
        e.frame(&now, 4.0);
        let named = crit_named(&e).and_then(|n| n.right).expect("named");
        assert_eq!(named.name, "GPU", "first on System");
        e.frame(&now, 6.0);
        // The GPU on its way back: the band stands for memory again.
        reading(&mut e, 7.0, "gpu.temp", 50.0);
        e.frame(&now, 7.0);
        assert_eq!(e.band_names(e.page).right.unwrap().name, "RAM");
        assert_eq!(e.named, None, "named already");

        // The GPU first, then memory, after it in System's order: the
        // band still stands for the GPU, and names nothing new.
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(default_page(&e, "Home")));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        e.frame(&now, 3.0);
        assert_eq!(e.named, None);
        percent(&mut e, 4.0, "mem.used", 97.0);
        e.handle(Input::Acknowledge);
        e.frame(&now, 4.0);
        assert_eq!(e.named, None, "the band still stands for the GPU");
    }

    /// Not while the alarm is up or a finger is on the strip (the OK
    /// tapped: named on its lift), nor locked or dark (named on the
    /// unlock), nor over a takeover (named once it has gone), nor over a
    /// page's name after a swipe (named after it). A touch ends it at
    /// once and goes to the page; it does not come back.
    #[test]
    fn a_bands_reading_is_named_when_the_strip_is_free() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (home, system, launch) = (
            default_page(&e, "Home"),
            default_page(&e, "System"),
            default_page(&e, "Launch"),
        );
        e.handle(Input::ShowPage(home));
        e.frame(&now, 0.5);
        reading(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        assert!(e.alarm().is_some());
        assert_eq!(e.named, None, "not over the alarm");
        for i in 0..10 {
            e.handle(Input::Touch {
                down: true,
                x: 600.0,
                at: 2.0 + 0.01 * f64::from(i),
            });
            e.frame(&now, 2.0 + 0.01 * f64::from(i));
        }
        assert_eq!(e.named, None, "not under the finger");
        lift(&mut e, 2.1);
        assert!(e.alarm().is_none(), "OK");
        assert!(crit_named(&e).is_some(), "on the lift");
        // A touch ends it at once and goes to the page (Home's CPU card
        // shows System), and it does not come back.
        tap(&mut e, 400.0, 2.5);
        assert_eq!(e.named, None, "ended by the touch");
        assert_eq!(e.page(), system, "the tap went to the page");
        e.handle(Input::ShowPage(home));
        e.frame(&now, 5.0);
        assert_eq!(e.named, None);

        // Locked, and dark: named on the unlock.
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(home));
        e.handle(Input::Presence(Presence {
            locked: true,
            dark: false,
        }));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        for (dark, t) in [(false, 1.0), (true, 1.5)] {
            e.handle(Input::Presence(Presence { locked: true, dark }));
            e.frame(&now, t);
            assert_eq!(e.named, None, "locked, dark {dark}");
            assert_ne!(e.next_wait(&now, t), Some(Duration::ZERO));
        }
        e.handle(Input::Presence(Presence::default()));
        e.frame(&now, 2.0);
        assert!(crit_named(&e).is_some(), "on the unlock");

        // Over a takeover: named once it has gone.
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(home));
        percent(&mut e, 0.1, "volume.level", 40.0);
        e.frame(&now, 0.5);
        // (The alarm puts a takeover away: this one comes after the OK.)
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        percent(&mut e, 1.05, "volume.level", 55.0);
        assert_eq!(e.takeover(), Some("Volume"));
        e.frame(&now, 1.1);
        assert_eq!(e.named, None, "not over the takeover");
        let mut t = 1.1;
        while e.named.is_none() && t < 6.0 {
            t += 1.0 / 60.0;
            e.frame(&now, t);
            if e.named.is_none() && e.takeover().is_none() && !e.animating() {
                assert_eq!(e.next_wait(&now, t), Some(Duration::ZERO), "{t}");
            }
        }
        assert!(crit_named(&e).is_some(), "after the takeover");
        assert_eq!(e.takeover(), None);
        // A takeover coming up ends it: what the owner just did shows.
        percent(&mut e, t + 0.1, "volume.level", 60.0);
        assert_eq!(e.named, None);

        // On System the GPU is in view and nothing points at it. A swipe
        // to Launch: the page's name alone; the GPU is not named after it.
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(system));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        assert_eq!(e.named, None, "in view");
        swipe_landing(&mut e, 2.0, 500.0, 200.0, 0.15);
        assert_eq!(e.page(), launch);
        assert_eq!(e.named.as_ref().map(|n| n.kind), Some(NameKind::Page));
        let n = e.named.clone().unwrap();
        let (fade_in, stay, fade_out) = n.fades();
        e.frame(&now, n.start + fade_in + stay + fade_out + 0.01);
        assert!(crit_named(&e).is_none(), "not after the page's name");
        e.frame(&now, n.start + 10.0);
        assert!(crit_named(&e).is_none(), "nor later, for this band");
    }

    /// A reading back under its limit, its band still held, is named as
    /// back, never as trouble: named so, or turning so while its name
    /// stands, and critical again if it goes over again. One whose source
    /// goes has no number it came back to: it is not named, or its name
    /// goes.
    #[test]
    fn a_reading_back_under_is_never_named_as_critical() {
        let now = at("16:17:05");
        let named = |e: &Engine| {
            crit_named(e)
                .map(|n| e.crit_names_now(&n))
                .and_then(|n| n.right)
                .map(|r| (r.value, r.critical))
        };
        let mut e = Engine::new(Config::default_layout());
        let (home, system) = (default_page(&e, "Home"), default_page(&e, "System"));
        e.handle(Input::ShowPage(system));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        reading(&mut e, 2.0, "gpu.temp", 80.0);
        e.handle(Input::ShowPage(home));
        e.frame(&now, 3.0);
        assert!(e.bands().right, "held");
        assert_eq!(named(&e), Some(("80°".into(), false)));
        reading(&mut e, 3.2, "gpu.temp", 92.0);
        assert_eq!(named(&e), Some(("92°".into(), true)), "over again");
        reading(&mut e, 3.4, "gpu.temp", 85.0);
        assert_eq!(named(&e), Some(("85°".into(), false)));
        e.handle(Input::Forget("gpu.temp".into()));
        e.frame(&now, 3.5);
        assert_eq!(e.named, None, "no number to say");

        // Gone before it could be named: nothing is said beside its band.
        let mut e = Engine::new(Config::default_layout());
        e.handle(Input::ShowPage(system));
        critical_after_ok(&mut e, 1.0, "gpu.temp", 95.0);
        e.frame(&now, 1.0);
        e.handle(Input::Forget("gpu.temp".into()));
        e.handle(Input::ShowPage(home));
        e.frame(&now, 2.0);
        assert!(e.bands().right, "held");
        assert_eq!(e.named, None);
        assert_ne!(e.next_wait(&now, 2.0), Some(Duration::ZERO));
    }

    /// A band at each end: both readings named at once, each on its own
    /// side. One reading both bands stand for (on pages either way) is
    /// named once, on the side of the nearer page. A card's second reading
    /// is named by its card's name and its own ("GPU load").
    #[test]
    fn both_bands_are_named_at_once() {
        let now = at("16:17:05");
        let mut e = banded();
        e.handle(Input::ShowPage(1));
        e.frame(&now, 0.5);
        critical_after_ok(&mut e, 1.0, "gpu.temp", 90.0);
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        e.frame(&now, 1.0);
        let named = crit_named(&e).expect("named");
        let side = |r: &Option<BandReading>| r.as_ref().map(|r| (r.name.clone(), r.page.clone()));
        assert_eq!(side(&named.left), Some(("GPU".into(), "Left".into())));
        assert_eq!(side(&named.right), Some(("CPU".into(), "Right".into())));

        let config = Config::parse(
            r#"
            [[page]]
            name = "A"
            [[page.widget]]
            type = "value"
            width = 640
            label = "GPU"
            signal = "gpu.temp"
            second = "gpu.load"
            second_label = "load"
            second_crit = 95
            [[page]]
            name = "B"
            [[page.widget]]
            type = "clock"
            width = 640
            [[page]]
            name = "C"
            [[page.widget]]
            type = "clock"
            width = 640
            [[page]]
            name = "D"
            [[page.widget]]
            type = "value"
            width = 640
            label = "GPU"
            signal = "gpu.temp"
            second = "gpu.load"
            second_label = "load"
            second_crit = 95
            "#,
        )
        .unwrap();
        let mut e = Engine::new(config);
        e.handle(Input::ShowPage(2));
        e.frame(&now, 0.5);
        percent(&mut e, 1.0, "gpu.load", 99.0);
        e.handle(Input::Acknowledge);
        e.frame(&now, 1.0);
        assert!(e.bands().left && e.bands().right);
        let named = crit_named(&e).expect("named");
        assert_eq!(named.left, None, "once, on the nearer page's side");
        let load = named.right.expect("D is nearer");
        assert_eq!(
            (load.name.as_str(), load.value.as_str(), load.page.as_str()),
            ("GPU load", "99", "D")
        );
    }

    /// While the owner is learning the pages, a page's name stands a
    /// second between its fades, and each that stood its whole time is
    /// handed to the caller to keep. One a touch ended is not counted.
    /// Once `LEARN_PAGE_NAMES` have, the name fades in and straight out
    /// again; and with nothing said, everything counts as learned.
    #[test]
    fn a_page_name_holds_while_the_owner_is_learning() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        assert_eq!(e.learning(), Learning::LEARNED, "until the caller says");
        e.handle(Input::Learning(Learning::NEW));
        e.frame(&now, 0.5);
        swipe_landing(&mut e, 1.0, 500.0, 200.0, 0.15);
        let n = e.named.clone().expect("named");
        let (fade_in, stay, fade_out) = n.fades();
        assert_eq!((n.kind, stay), (NameKind::Page, 1.0), "held a second");
        e.tick(n.start + fade_in + 0.9);
        assert!(e.named.is_some() && e.take_effects().is_empty(), "standing");
        let wait = e.next_wait(&now, e.now).expect("a wake");
        assert!((wait.as_secs_f64() - 0.1).abs() < 1e-3, "{wait:?}");
        e.tick(n.start + fade_in + stay);
        let learned = Learning {
            page_names: 1,
            ..Learning::NEW
        };
        assert_eq!(e.take_effects(), [Effect::Learned(learned)]);
        e.tick(n.start + fade_in + stay + fade_out + 0.01);
        assert!(e.named.is_none(), "gone after its time");
        assert!(e.take_effects().is_empty(), "counted once");

        // Ended by a touch before its time: not read, not counted.
        swipe_landing(&mut e, 10.0, 380.0, 80.0, 0.15);
        assert_eq!(e.named.as_ref().map(|n| n.name.as_str()), Some("System"));
        let t = e.now + 0.3;
        tap(&mut e, 600.0, t);
        assert!(e.named.is_none(), "ended by the touch");
        e.tick(t + 3.0);
        assert!(
            !e.take_effects()
                .iter()
                .any(|fx| matches!(fx, Effect::Learned(_)))
        );
        assert_eq!(e.learning(), learned);

        // Learned: fades in and straight out, as before.
        e.handle(Input::Learning(Learning {
            page_names: LEARN_PAGE_NAMES,
            ..Learning::NEW
        }));
        swipe_landing(&mut e, 20.0, 200.0, 500.0, 0.15);
        let n = e.named.clone().expect("named");
        assert_eq!(n.fades(), Named::times(NameKind::Page));
        assert_eq!(n.fades().1, 0.0, "no stay");
        e.tick(n.start + 2.0);
        assert!(e.take_effects().is_empty(), "nothing more to learn");
    }

    /// Two layouts and an owner who has never opened the picker: a calm
    /// moment after a touch (`HINT_CALM` after the lift), the hint stands
    /// on the name's card for `MS_LAYOUT_HINT` and is handed to the caller
    /// to keep, with when, once it has; then not again that day.
    #[test]
    fn the_layout_hint_shows_at_a_calm_moment() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(Input::Learning(Learning::NEW));
        // The CPU reading, with a reading (with none it would be a key to
        // the settings window): a tap that does nothing.
        e.handle(temp("cpu.temp", 50.0));
        e.frame(&now, 0.5);
        tap(&mut e, 240.0, 1.0);
        let lifted = 1.1;
        e.tick(lifted + HINT_CALM - 0.1);
        assert!(e.named.is_none(), "not yet");
        let wait = e.next_wait(&now, e.now).expect("a wake");
        assert!((wait.as_secs_f64() - 0.1).abs() < 1e-3, "{wait:?}");
        e.tick(lifted + HINT_CALM);
        let n = e.named.clone().expect("the hint");
        assert_eq!(
            (n.kind, n.name.as_str()),
            (NameKind::Hint, "Hold CPU for layouts"),
            "the key beside it has a hold of its own"
        );
        assert_eq!(n.kind.lead(), "", "a sentence, no word before it");
        let (fade_in, stay, fade_out) = n.fades();
        assert_eq!(stay, 2.5);
        e.frame(&now, n.start + fade_in + 0.1).expect("drawn");
        assert!(e.take_effects().is_empty(), "not seen yet");
        e.tick(n.start + fade_in + stay);
        let seen = Learning {
            layout_hints: 1,
            hinted_at: e.wall(),
            ..Learning::NEW
        };
        let since = seen.hinted_at.expect("written down") - now.timestamp().as_second();
        assert!((0..10).contains(&since), "{since}");
        assert_eq!(e.take_effects(), [Effect::Learned(seen)]);
        e.tick(n.start + fade_in + stay + fade_out + 0.01);
        assert!(e.named.is_none(), "gone after its time");
        // Not again that day.
        tap(&mut e, 240.0, 20.0);
        e.tick(20.1 + HINT_CALM + 1.0);
        assert!(e.named.is_none());
        assert!(e.hint_due().is_none(), "nothing to wake for");
    }

    /// The hint says where a hold opens the picker on the page it stands
    /// over, checked by holding a finger there: anywhere on System and
    /// Desk, the clock on Home (its media card skips a track) and Launch
    /// (its Music key plays), and on Music, a slider beside a card with
    /// keys on it, nothing, so it does not show there. A long name is cut,
    /// never the sentence's end.
    #[test]
    fn the_layout_hint_is_true_of_the_page_it_shows_over() {
        let now = at("16:17:05");
        let on = |page: usize| {
            let mut e = Engine::new(Config::default_layout());
            layouts(&mut e, &LAYOUTS, 0);
            e.handle(Input::Learning(Learning::NEW));
            e.handle(title("One"));
            let playing = Value::Text("playing".into());
            e.handle(Input::Signal("media.status".into(), playing));
            e.handle(temp("cpu.temp", 50.0));
            e.handle(Input::ShowPage(page));
            e.frame(&now, 0.5);
            e
        };
        let clock = Some(("Hold the clock for layouts", 0));
        let anywhere = Some(("Hold anywhere for layouts", usize::MAX));
        for (name, want) in [
            ("Home", clock),
            ("Music", None),
            ("System", anywhere),
            ("Launch", clock),
            ("Desk", anywhere),
        ] {
            let page = default_page(&on(0), name);
            let mut e = on(page);
            assert_eq!(e.layout_hint().as_deref(), want.map(|w| w.0), "{name}");
            // At a calm moment after a touch, shown or not.
            e.lifted_at = Some(1.0);
            e.tick(1.0 + HINT_CALM);
            let shown = e.named.as_ref().map(|n| (n.kind, n.name.as_str()));
            assert_eq!(shown, want.map(|w| (NameKind::Hint, w.0)), "{name}");
            let Some((_, zone)) = want else {
                assert_eq!(e.hint_shown, None, "it waits for another page");
                continue;
            };
            let span = if zone == usize::MAX {
                0..crate::WIDTH
            } else {
                e.zone_span(Row::Page(page), zone)
            };
            for x in span.step_by(5) {
                let mut e = on(page);
                press(&mut e, x as f32, 0.7);
                assert!(e.picker().is_some(), "{name}: held at {x}");
                assert!(
                    e.take_effects()
                        .iter()
                        .all(|fx| matches!(fx, Effect::Learned(_)))
                );
            }
        }

        // Nothing playing, the media card has no keys on it.
        let mut e = on(default_page(&on(0), "Music"));
        e.handle(Input::Forget("media.status".into()));
        assert_eq!(e.layout_hint().as_deref(), Some("Hold Music for layouts"));

        let text = "[[page]]\nname = \"A\"\n\
            [[page.widget]]\ntype = \"key\"\nwidth = 320\nicon = \"gear\"\n\
            tap = { run = [\"a\"] }\n\
            [[page.widget]]\ntype = \"key\"\nwidth = 160\n\
            label = \"Everything in the studio\"\ntap = { run = [\"a\"] }\n\
            [[page.widget]]\ntype = \"key\"\nwidth = 160\nlabel = \"Other\"\n\
            hold = { run = [\"a\"] }\n";
        let e = Engine::new(Config::parse(text).unwrap());
        assert_eq!(
            e.layout_hint().as_deref(),
            Some("Hold Everything in the s… for layouts"),
            "a key with only an icon has no name to say"
        );
    }

    /// The hint goes as soon as it stops being true: another page comes on
    /// the strip, or a headline that takes the hold.
    #[test]
    fn the_layout_hint_goes_when_it_is_no_longer_true() {
        let now = at("16:17:05");
        let hinted = |text: &str| {
            let mut e = Engine::new(Config::parse(text).unwrap());
            layouts(&mut e, &LAYOUTS, 0);
            e.handle(Input::Learning(Learning::NEW));
            e.frame(&now, 0.5);
            e.lifted_at = Some(1.0);
            e.tick(1.0 + HINT_CALM);
            let hint = e.named.as_ref().map(|n| n.name.clone());
            assert_eq!(hint.as_deref(), Some("Hold anywhere for layouts"));
            e
        };
        let clock = "[[page.widget]]\ntype = \"clock\"\nwidth = 320\n";
        let key = "[[page.widget]]\ntype = \"key\"\nwidth = 320\nlabel = \"K\"\n\
            hold = { run = [\"a\"] }\n";
        let mut e = hinted(&format!(
            "[[page]]\nname = \"A\"\n{clock}[[page]]\nname = \"B\"\n{clock}{key}"
        ));
        e.handle(Input::ShowPage(1));
        e.tick(4.5);
        assert_eq!(e.named, None, "\"anywhere\" is untrue of B");
        assert_eq!(e.learning(), Learning::NEW, "not read, not counted");

        let news = "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"news\"\nwidth = 640\n\
            [news]\nfeeds = [\"https://example.org/f\"]\n";
        let mut e = hinted(news);
        for (name, v) in [
            ("news.title", "Ferry"),
            ("news.link", "https://example.org"),
        ] {
            e.handle(Input::Signal(name.into(), Value::Text(v.into())));
        }
        e.tick(4.5);
        assert_eq!(e.named, None, "a hold now shows the next headline");
    }

    /// The hint comes back until the owner has opened the picker, each
    /// time after twice as long, across restarts: over a year of touching
    /// the strip every hour it stands on days 0, 1, 3, 7, 15 and 31, and
    /// then every 30 days. Opening the picker ends it for good.
    #[test]
    fn the_layout_hint_repeats_ever_more_rarely_until_the_picker_is_opened() {
        let start = at("16:17:05");
        let mut learning = Learning::NEW;
        let mut stood = Vec::new();
        for hour in 0..24 * 365_i64 {
            // A daemon started anew each time: only `learning` is kept.
            let now = start.checked_add(jiff::SignedDuration::from_hours(hour));
            let wall = now.expect("in range").timestamp().as_second();
            if learning.hint_due(wall) {
                stood.push(hour / 24);
                learning.layout_hints += 1;
                learning.hinted_at = Some(wall);
            }
        }
        assert_eq!(stood[..9], [0, 1, 3, 7, 15, 31, 61, 91, 121]);
        assert_eq!(stood.len(), 17, "in a year: {stood:?}");

        let year = learning.hinted_at.unwrap() + 400 * DAY;
        assert!(learning.hint_due(year));
        learning.picker_opened = true;
        assert!(!learning.hint_due(year), "never once they have used it");

        // Written down by a clock since set back a year: not a year's
        // wait. A second or an hour back is no reason to repeat it.
        let set_back = Learning {
            layout_hints: 1,
            hinted_at: Some(year),
            ..Learning::NEW
        };
        assert!(set_back.hint_due(year - 365 * DAY));
        assert!(!set_back.hint_due(year - 3600));
        // Seen, but nobody wrote down when: due.
        let undated = Learning {
            hinted_at: None,
            ..set_back
        };
        assert!(undated.hint_due(year));
    }

    /// The whole way round in the engine: seen today, it comes back at a
    /// calm moment tomorrow and is counted, with nothing before.
    #[test]
    fn the_layout_hint_comes_back_the_next_day() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(temp("cpu.temp", 50.0));
        let once = Learning {
            layout_hints: 1,
            hinted_at: Some(now.timestamp().as_second() - DAY + 100),
            ..Learning::NEW
        };
        e.handle(Input::Learning(once));
        e.frame(&now, 0.5);
        tap(&mut e, 240.0, 1.0);
        e.tick(1.1 + HINT_CALM);
        assert!(e.named.is_none(), "a minute and a half early");
        tap(&mut e, 240.0, 200.0);
        e.tick(200.1 + HINT_CALM);
        assert_eq!(e.named.as_ref().map(|n| n.kind), Some(NameKind::Hint));
        e.tick(e.now + 3.0);
        assert_eq!(e.learning().layout_hints, 2);
        assert!(e.learning().hinted_at > once.hinted_at);
    }

    /// A touch ends the hint as it ends a name, and the touch goes to the
    /// page; ended before its time, it was not read, and it comes again,
    /// but not within the hour. It waits for a calm moment: not while a
    /// finger is down, not long after the last touch, never with one
    /// layout, and not once the owner has opened the picker themselves.
    #[test]
    fn the_layout_hint_waits_for_a_calm_moment_and_a_second_layout() {
        let now = at("16:17:05");
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(Input::Learning(Learning::NEW));
        e.handle(temp("cpu.temp", 50.0));
        e.frame(&now, 0.5);
        tap(&mut e, 240.0, 1.0);
        e.tick(1.1 + HINT_CALM);
        assert!(e.named.is_some());
        // The key: its tap reaches the page and the hint goes, unread.
        tap(&mut e, 80.0, 5.0);
        assert!(e.named.is_none(), "ended by the touch");
        assert_eq!(e.take_effects().len(), 1, "the tap acted");
        assert_eq!(e.learning(), Learning::NEW, "not read, not counted");
        e.tick(5.1 + HINT_CALM);
        assert!(e.named.is_none(), "not at once: the owner is busy");
        let later = 5.0 + HINT_AGAIN;
        tap(&mut e, 240.0, later);
        e.tick(later + 0.1 + HINT_CALM);
        assert_eq!(
            e.named.as_ref().map(|n| n.kind),
            Some(NameKind::Hint),
            "again, an hour on"
        );
        let later = later + HINT_AGAIN + 10.0;
        e.handle(Input::Touch {
            down: true,
            x: 240.0,
            at: later,
        });
        // Too late: the owner touched the strip long ago.
        lift(&mut e, later + 0.05);
        assert!(e.hint_due().is_some(), "it would have come");
        e.tick(later + 0.05 + HINT_LATE + 1.0);
        assert!(e.named.is_none());
        assert!(e.hint_due().is_none());

        // One layout: nothing to hint at.
        let mut e = switchable(&LAYOUTS[..1], 0);
        e.handle(Input::Learning(Learning::NEW));
        e.frame(&now, 0.5);
        tap(&mut e, 240.0, 1.0);
        e.tick(1.1 + HINT_CALM);
        assert!(e.named.is_none());

        // Opened the picker themselves: learned, and said so once.
        let mut e = switchable(&LAYOUTS, 0);
        e.handle(Input::Learning(Learning::NEW));
        e.frame(&now, 0.5);
        let r = replay(&mut e, PICK_LEFT_TWO, 10.0, |_, _| {});
        let learned: Vec<_> = r
            .effects
            .into_iter()
            .map(|(_, fx)| fx)
            .filter(|fx| matches!(fx, Effect::Learned(_)))
            .collect();
        let known = Learning {
            picker_opened: true,
            ..Learning::NEW
        };
        assert_eq!(learned, [Effect::Learned(known)]);
        let t = e.now + quiet() + 1.0;
        e.tick(t);
        assert!(e.picker().is_none(), "closed when quiet");
        tap(&mut e, 240.0, t + 1.0);
        e.tick(t + 1.1 + HINT_CALM);
        assert!(e.named.is_none(), "no hint for what they found");
    }

    const TAP_BAND_ENDS: &str = include_str!("../tests/traces/tap-band-ends.trace");

    /// The marks say what a finger finds, on every kind of widget, at each
    /// size, with readings, lost and before the first, with no action of
    /// its own, a tap, a hold and both: a hold mark exactly where a hold
    /// does something but open the picker, and a tap mark exactly where a
    /// tap does something and the card does not look it (a raised key, a
    /// dashed outline, the chevron to the settings window, or its own play
    /// key), but for a media card with three transport keys.
    #[test]
    fn a_mark_shows_exactly_where_a_tap_or_a_hold_acts() {
        use crate::widget::{Avail, WidgetView, has_hold_mark, has_open_mark, has_tap_mark};
        let now = at("16:17:05");
        let widgets = [
            "type = \"clock\"",
            "type = \"value\"\nlabel = \"CPU\"\nsignal = \"cpu.temp\"",
            "type = \"value\"\nlabel = \"CPU\"\nsignal = \"\"",
            "type = \"value\"\nlabel = \"W\"\nsignal = \"weather.temp\"",
            "type = \"rate\"\nlabel = \"Net\"\ndown = \"net.down\"\nup = \"net.up\"",
            "type = \"forecast\"",
            "type = \"news\"",
            "type = \"media\"",
            "type = \"key\"\nicon = \"gear\"\nlabel = \"Key\"",
        ];
        let text = |t: &str| Value::Text(t.into());
        let readings = [
            ("cpu.temp", Value::Number(50.0, Unit::Celsius)),
            ("weather.temp", Value::Number(14.0, Unit::Celsius)),
            ("net.down", Value::Number(12e3, Unit::BytesPerSecond)),
            ("net.up", Value::Number(3e3, Unit::BytesPerSecond)),
            ("news.title", text("Harbour ferry returns")),
            ("news.link", text("https://example.org")),
            ("media.title", text("Weird Fishes")),
            ("media.status", text("playing")),
        ];
        // A Music key on the next page: an idle media card opens it.
        let rest = "[[page]]\nname = \"B\"\n[[page.widget]]\ntype = \"key\"\nwidth = 128\n\
                    label = \"Music\"\ntap = { run = [\"player\"] }\n\
                    [weather]\nlocation = \"Lisbon\"\n[news]\nfeeds = [\"https://example.org/f\"]\n";
        let (mut taps, mut holds) = (0, 0);
        for widget in widgets {
            for width in [128u32, 200, 330, 440] {
                for (own_tap, own_hold) in
                    [(false, false), (true, false), (false, true), (true, true)]
                {
                    for state in ["live", "lost", "none"] {
                        let what = format!("{widget} {width} {own_tap} {own_hold} {state}");
                        let mut toml = format!(
                            "[[page]]\nname = \"A\"\n[[page.widget]]\n{widget}\nwidth = {width}\n"
                        );
                        if own_tap {
                            toml += "tap = { run = [\"tap\"] }\n";
                        }
                        if own_hold {
                            toml += "hold = { run = [\"hold\"] }\n";
                        }
                        let mut e = Engine::new(Config::parse(&(toml + rest)).expect(&what));
                        e.handle(Input::Layouts {
                            names: vec!["One".into(), "Two".into()],
                            current: Some(0),
                        });
                        if state != "none" {
                            for (name, v) in &readings {
                                e.handle(Input::Signal((*name).into(), v.clone()));
                            }
                        }
                        if state == "lost" {
                            for (name, _) in &readings {
                                e.handle(Input::Forget((*name).into()));
                            }
                        }
                        e.frame(&now, 0.5);
                        let zone = e.bind(Row::Page(0), &now, None).remove(0);
                        // Beside a media card's keys, which stand at the
                        // left when compact and at the right when not.
                        let x = if width < 150 { width - 20 } else { 60 };
                        tap(&mut e, x as f32, 1.0);
                        let tapped = e.take_effects();
                        press(&mut e, x as f32, 3.0);
                        let held = e.take_effects();

                        let acts = matches!(
                            tapped[..],
                            [Effect::Act(Action::Run(_)) | Effect::OpenLink(_)]
                        );
                        let looks_it = match &zone.view {
                            WidgetView::Key { .. } | WidgetView::OpenMusic => true,
                            WidgetView::News { avail, .. } if *avail == Avail::Live => true,
                            // Left unsaid: the corner would look like the
                            // skip key's.
                            WidgetView::Media(Some(_)) if media_keys(width).len() == 3 => true,
                            v => v.unavailable() == Some(&Avail::NotSetUp),
                        };
                        assert_eq!(has_tap_mark(&zone), acts && !looks_it, "{what}: {tapped:?}");
                        let chevron = has_open_mark(zone.opens_settings, &zone.view);
                        assert!(!(chevron && has_tap_mark(&zone)), "{what}: one mark");
                        assert_eq!(has_hold_mark(&zone), !held.is_empty(), "{what}: {held:?}");
                        assert_eq!(e.picker().is_some(), held.is_empty(), "{what}");
                        taps += u32::from(has_tap_mark(&zone));
                        holds += u32::from(has_hold_mark(&zone));
                    }
                }
            }
        }
        assert!(taps > 100 && holds > 200, "{taps} {holds}");
    }

    /// A slider takes every touch on it and has no actions of its own, and
    /// a tap that only plays and pauses is what the card's play key shows:
    /// neither has a mark.
    #[test]
    fn sliders_and_play_keys_have_no_marks() {
        use crate::widget::{has_hold_mark, has_tap_mark};
        let now = at("16:17:05");
        let mut e = Engine::new(
            Config::parse(
                "[[page]]\nname = \"A\"\n[[page.widget]]\ntype = \"media\"\nwidth = 330\n\
                 tap = { media = \"play-pause\" }\n\
                 [[page.widget]]\ntype = \"slider\"\nwidth = 212\nlabel = \"Volume\"\ncontrols = \"volume\"\n",
            )
            .unwrap(),
        );
        e.handle(title("One"));
        for zone in e.bind(Row::Page(0), &now, None) {
            assert!(!has_tap_mark(&zone) && !has_hold_mark(&zone), "{zone:?}");
        }
    }

    /// Default Home's CPU: with a reading its tap shows System and its
    /// corner says so; lost, it has the chevron instead and the tap opens
    /// the settings window there, which says why.
    #[test]
    fn homes_lost_cpu_says_why() {
        use crate::widget::{has_open_mark, has_tap_mark};
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let marks = |e: &Engine| {
            let cpu = &e.bind(Row::Page(0), &now, None)[2];
            (
                has_tap_mark(cpu),
                has_open_mark(cpu.opens_settings, &cpu.view),
            )
        };
        e.handle(temp("cpu.temp", 50.0));
        e.frame(&now, 0.5);
        assert_eq!(marks(&e), (true, false));
        e.handle(Input::Forget("cpu.temp".into()));
        e.frame(&now, 0.6);
        assert_eq!(marks(&e), (false, true));
        tap(&mut e, 390.0, 1.0);
        let at = WidgetAt::Page { page: 0, zone: 2 };
        assert_eq!(e.take_effects(), [Effect::OpenSettings(at)]);
        assert_eq!(e.page(), 0);
        e.handle(temp("cpu.temp", 51.0));
        e.frame(&now, 2.0);
        assert_eq!(marks(&e), (true, false));
        tap(&mut e, 390.0, 3.0);
        assert_eq!(e.page(), default_page(&e, "System"));
    }

    /// Matt's own tap at the strip's very edge (x 1), and its mirror at
    /// x 638, land on the bands: from Music, between Home and System with
    /// the CPU critical on both, the left one shows Home and the right one
    /// System.
    #[test]
    fn taps_at_the_strip_ends_land_on_the_bands() {
        let now = at("16:17:05");
        let mut e = Engine::new(Config::default_layout());
        let (home, music, system) = (
            default_page(&e, "Home"),
            default_page(&e, "Music"),
            default_page(&e, "System"),
        );
        e.handle(Input::ShowPage(music));
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        let samples = load_trace(TAP_BAND_ENDS);
        let mut landed = Vec::new();
        let mut t = 10.0;
        for touch in samples.split_inclusive(|&(_, down, _)| !down) {
            e.handle(Input::ShowPage(music));
            e.frame(&now, t);
            assert!(e.bands().left && e.bands().right);
            for &(dt, down, x) in touch {
                e.handle(Input::Touch {
                    down,
                    x,
                    at: t + dt - touch[0].0,
                });
            }
            t = settle(&mut e, t + 0.1) + 1.0;
            landed.push(e.page());
        }
        assert_eq!(landed, [home, system]);
    }

    /// A takeover over the strip leaves the band standing, its row
    /// narrowed as the page's is, and its touch spans with it.
    #[test]
    fn a_takeover_gives_the_band_its_columns_too() {
        let now = at("16:17:05");
        let mut e = banded();
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        e.handle(Input::Signal(
            "media.title".into(),
            Value::Text("One".into()),
        ));
        e.handle(Input::Signal(
            "media.title".into(),
            Value::Text("Two".into()),
        ));
        assert_eq!(e.takeover(), Some("Now playing"));
        let f = e.frame(&now, 1.0).expect("drawn");
        let over = Row::Takeover(0);
        assert_eq!(e.widths(over), [640 - TAKE]);
        assert_eq!(e.hit(600.0), Some((over, 0)));
        assert_eq!(e.hit(630.0), None);
        assert_eq!(pixel(&f, 625, 26), CRIT_PX);
    }

    /// Locked, the clock alone shows, and beside it the band: critical
    /// is not personal, and asks for action, as the alarm does. Dark, the
    /// strip stays black.
    #[test]
    fn locked_the_band_stands_beside_the_clock_and_dark_it_does_not() {
        let now = at("16:17:05");
        let mut e = banded();
        critical_after_ok(&mut e, 1.0, "cpu.temp", 95.0);
        e.handle(Input::Presence(Presence {
            locked: true,
            dark: false,
        }));
        let f = e.frame(&now, 1.0).expect("drawn");
        assert_eq!(pixel(&f, 625, 26), CRIT_PX);
        assert_eq!(pixel(&f, 621, 26), GROUND_PX, "the gap");
        assert_ne!(pixel(&f, 615, 26), GROUND_PX, "the clock's card");
        e.handle(Input::Presence(Presence {
            locked: true,
            dark: true,
        }));
        let f = e.frame(&now, 2.0).expect("drawn");
        assert_eq!(pixel(&f, 625, 26), [0, 0, 0]);
    }
}
