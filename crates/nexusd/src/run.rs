//! `nexusd run`: the daemon.
//!
//! One thread owns the engine and the device. Everything else (the touch
//! reader, the config watcher, sources) runs on its own thread and sends a
//! `Msg` down one channel. The loop sleeps on that channel until a message
//! arrives or the engine's next deadline passes, so an unchanging strip
//! costs no CPU.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use jiff::Zoned;
use nexus_control::{
    ArtReply, DeviceProblem, EditRequest, Export, Layout, LayoutEntry, PageTarget, Request,
    SignalEntry, Status,
};
use nexus_core::art::Art;
use nexus_core::config::{self, ConfigError};
use nexus_core::demo;
use nexus_core::engine::{Effect, Engine, Input, WidgetAt};
use nexus_core::signal::Value;
use nexus_core::tr;
use nexus_device::protocol::{TouchCalibration, parse_touch};
use nexus_device::{DeviceError, Surface};
use nexus_sources::Publish;
use nexus_store::{Edit, Store, text};
use serde_json::json;

use crate::control::{self, Frame, Reply};
use crate::locale::{self, Regional};
use crate::notify::Notifier;

/// How often to look for the device while it is unplugged.
const RECONNECT_POLL: Duration = Duration::from_millis(250);
/// How often to look while another program has the strip.
const HELD_POLL: Duration = Duration::from_secs(1);
/// How long after the strip is lost, or the machine wakes, it is looked
/// for often: it is coming back, and every poll's wait is added to the
/// time it stays dark.
const SETTLE: Duration = Duration::from_secs(10);
/// How often to look meanwhile.
const SETTLE_POLL: Duration = Duration::from_millis(50);
/// How long the device must stay unopenable before why is logged. After a
/// resume where the USB controller lost power, the strip resets and is
/// back about 2.5 s after the machine (docs/USB_PROTOCOL.md,
/// "Reconnection"); on the way its node is missing, then its interface is
/// for a moment bound to no driver, then its node lacks the seat's access,
/// none of which is worth telling anyone to install a udev rule over.
const DEVICE_ERROR_GRACE: Duration = Duration::from_secs(10);
/// Frame pacing while a page animates: about 60 fps. A frame takes the
/// device 15–17 ms to accept, so this is close to the most it sustains.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
/// Days of daily store backups kept.
const BACKUPS: usize = 7;
/// How often the demo source publishes.
const DEMO_INTERVAL: Duration = Duration::from_secs(1);

/// Everything the daemon thread reacts to.
pub enum Msg {
    Engine(Input),
    Device(nexus_device::Input),
    /// A request from the control socket and where to send the answer.
    Control(Request, Sender<Reply>),
    /// A viewer (the settings window) wants every frame.
    Subscribe(SyncSender<Frame>),
    /// The session locked or unlocked, the displays slept or woke, the
    /// machine is about to sleep or has woken.
    Session(nexus_sources::session::Change),
}

impl From<nexus_device::Input> for Msg {
    fn from(input: nexus_device::Input) -> Self {
        Msg::Device(input)
    }
}

pub struct Options {
    pub db: Option<PathBuf>,
    pub demo: bool,
    /// Never open the strip; frames go to viewers only.
    pub no_device: bool,
    /// Log touches and frames sent here (`frame_log`).
    pub frame_log: Option<PathBuf>,
}

pub fn run(options: Options) -> Result<(), Box<dyn Error>> {
    let store_path = match options.db {
        Some(path) => path,
        None => {
            nexus_control::default_store_path().ok_or("cannot find the user's state directory")?
        }
    };
    // The config file of earlier versions, imported on first start. Sources
    // run in its folder, where their scripts are kept.
    let legacy = nexus_control::default_config_path();
    // Claim the socket first: it doubles as the guard against a second
    // daemon fighting over the device.
    let listener = nexus_control::listen().map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel();
    control::serve(listener, tx.clone());
    let (store, store_error) = open_store(&store_path, legacy.as_deref(), locale::regional());
    let (config, _) = store.load(store.active_layout()?)?;
    let sources_dir = legacy.unwrap_or_else(|| store_path.clone());
    let sources = crate::sources::Sources::new(tx.clone(), &sources_dir);
    let frame_log = match &options.frame_log {
        Some(path) => Some(
            crate::frame_log::FrameLog::create(path)
                .map_err(|e| format!("cannot write the frame log {}: {e}", path.display()))?,
        ),
        None => None,
    };
    let learned = crate::learned::path_for(&store_path);
    let mut daemon = Daemon {
        engine: Engine::new(config),
        store,
        store_path,
        learned,
        store_error,
        device: None,
        next_attempt: Instant::now(),
        last_device_error: None,
        failing_since: None,
        logged_device_error: None,
        tx: tx.clone(),
        viewers: Vec::new(),
        current: None,
        calibration: TouchCalibration::default(),
        origin: Instant::now(),
        last_frame: Instant::now(),
        frame_log,
        weather: None,
        news: None,
        media: None,
        effects: crate::actions::Effects::new(tx.clone()),
        sources,
        notifier: Notifier::from_env(),
        asleep: None,
        settle_until: None,
    };
    if options.no_device {
        // Put the next attempt out of reach, as for an OS without a backend,
        // so the loop neither opens the strip nor wakes to retry.
        daemon.next_attempt = Instant::now() + Duration::from_secs(86_400 * 365);
        daemon.last_device_error = Some((DeviceProblem::NoDevice, NO_DEVICE.into()));
    } else {
        // Not without the strip: a throwaway daemon beside the user's (the
        // capture rig) must not follow their session.
        let tx = tx.clone();
        nexus_sources::spawn_session(move |change| tx.send(Msg::Session(change)).is_ok());
    }
    daemon.sources.apply(&daemon.engine.config().sources);
    let (learning, unread) = crate::learned::load(&daemon.learned);
    if let Some(e) = unread {
        eprintln!(
            "nexusd: could not read {}, so the strip's hints start over: {e}",
            daemon.learned.display()
        );
    }
    daemon.engine.handle(Input::Learning(learning));
    daemon.tell_layouts();
    if options.demo {
        spawn_demo(publisher(tx));
    } else {
        nexus_sources::spawn_machine(publisher(tx.clone()));
        daemon.media = Some(nexus_sources::spawn_media(
            publisher(tx.clone()),
            art_sink(tx.clone()),
            daemon.engine.config().media.album_art,
        ));
        nexus_sources::spawn_volume(publisher(tx.clone()));
        let weather = nexus_sources::spawn_weather(publisher(tx.clone()));
        let _ = weather.send(daemon.engine.config().weather.clone());
        daemon.weather = Some(weather);
        // Fetches nothing until the layout names a feed.
        let news = nexus_sources::spawn_news(publisher(tx));
        news.configure(daemon.engine.config().news.clone());
        daemon.effects.set_news(news.clone());
        daemon.news = Some(news);
    }
    daemon.notifier.ready();
    daemon.run(&rx)
}

struct Daemon {
    engine: Engine,
    /// Everything the strip is configured with. Only this thread writes it.
    store: Store,
    store_path: PathBuf,
    /// What the strip has taught its owner, kept beside the store
    /// (`learned.rs`).
    learned: PathBuf,
    /// Why the store could not be opened; the default layout is shown from
    /// memory and edits are refused.
    store_error: Option<String>,
    device: Option<Box<dyn Surface>>,
    /// When to next try to open the device, while it is missing.
    next_attempt: Instant,
    /// Why the device cannot be opened right now, for `status`: its id,
    /// and the English log line.
    last_device_error: Option<(DeviceProblem, String)>,
    /// When opening it started failing.
    failing_since: Option<Instant>,
    /// The reason last logged: each is logged once, not on every retry.
    logged_device_error: Option<String>,
    tx: Sender<Msg>,
    /// Settings windows receiving frames.
    viewers: Vec<SyncSender<Frame>>,
    /// The frame last produced, for a viewer that just connected.
    current: Option<Frame>,
    calibration: TouchCalibration,
    /// Origin of the monotonic clock shared by touch samples and animation.
    origin: Instant,
    last_frame: Instant,
    /// `--frame-log`: each touch read and each frame sent, timed.
    frame_log: Option<crate::frame_log::FrameLog>,
    /// Carries out what taps, holds and slides ask for.
    effects: crate::actions::Effects,
    /// Tells the weather source where to look; `None` in demo mode.
    weather: Option<Sender<Option<config::Weather>>>,
    /// Tells the news source which feeds to read; `None` in demo mode.
    news: Option<nexus_sources::news::News>,
    /// Tells the media source where artwork may come from; `None` in demo
    /// mode.
    media: Option<nexus_sources::Media>,
    /// The config's external source programs.
    sources: crate::sources::Sources,
    /// systemd's readiness and watchdog. Pinged from this thread, since it
    /// is the one that owns the device: a hang here freezes the strip.
    notifier: Notifier,
    /// The machine is about to sleep: answered once the dark frame is on
    /// the strip, and sleep goes on.
    asleep: Option<Sender<()>>,
    /// Until when the strip is looked for often ([`SETTLE`]).
    settle_until: Option<Instant>,
}

impl Daemon {
    fn run(&mut self, rx: &Receiver<Msg>) -> Result<(), Box<dyn Error>> {
        loop {
            self.notifier.alive();
            if self.device.is_none() && Instant::now() >= self.next_attempt {
                self.connect();
            }
            // Timers fire on time even with no device or viewer to draw
            // for: a long press held still, the alarm clearing itself.
            self.engine.tick(self.origin.elapsed().as_secs_f64());
            self.carry_out();
            let now = Zoned::now();
            self.show(&now);
            if let Some(asleep) = self.asleep.take() {
                let _ = asleep.send(());
            }

            // Sleep until something happens or the picture is due to change.
            let mut wait = self
                .engine
                .next_wait(&now, self.origin.elapsed().as_secs_f64());
            if self.engine.animating() {
                wait = Some(FRAME_INTERVAL.saturating_sub(self.last_frame.elapsed()));
            }
            if self.device.is_none() {
                let retry = self.next_attempt.saturating_duration_since(Instant::now());
                wait = Some(wait.map_or(retry, |w| w.min(retry)));
            }
            // An idle strip would otherwise sleep until a message comes.
            if let Some(max) = self.notifier.max_wait() {
                wait = Some(wait.map_or(max, |w| w.min(max)));
            }
            let first = match wait {
                Some(w) => match rx.recv_timeout(w) {
                    Ok(msg) => Some(msg),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                },
                None => match rx.recv() {
                    Ok(msg) => Some(msg),
                    Err(_) => return Ok(()),
                },
            };

            // The engine's clock, for readings: they carry no time, and the
            // alarm's clearing and re-arming are timed from them.
            self.engine.tick(self.origin.elapsed().as_secs_f64());
            // Handle everything already queued before drawing, so a burst of
            // updates becomes one frame.
            for msg in first.into_iter().chain(rx.try_iter()) {
                match msg {
                    Msg::Engine(input) => self.engine.handle(input),
                    Msg::Device(nexus_device::Input::Report(report, read_at)) => {
                        self.touch(&report, read_at);
                    }
                    Msg::Device(nexus_device::Input::Gone(e)) => self.lost(&e.to_string()),
                    Msg::Control(request, answer) => {
                        let _ = answer.send(self.control(request));
                    }
                    Msg::Subscribe(viewer) => {
                        match &self.current {
                            Some(frame) => {
                                let _ = viewer.try_send(frame.clone());
                            }
                            None => self.engine.handle(Input::Redraw),
                        }
                        self.viewers.push(viewer);
                    }
                    Msg::Session(change) => self.session(change),
                }
            }
            self.carry_out();
        }
    }

    /// Carries out what the engine asked for. A layout switch is done here,
    /// since this thread owns the store; the rest by `Effects`.
    fn carry_out(&mut self) {
        for effect in self.engine.take_effects() {
            match effect {
                Effect::SwitchLayout(name) => self.switch_layout(&name),
                // Lost, a hint shows again after a restart: logged, and
                // the strip goes on.
                Effect::Learned(learning) => {
                    if let Err(e) = crate::learned::save(&self.learned, learning) {
                        eprintln!("nexusd: could not write {}: {e}", self.learned.display());
                    }
                }
                Effect::OpenSettings(at) => self.open_settings(at),
                // With no player to open, the fallback page is shown, as
                // if the key had shown it: through the engine, from here.
                // On that page already, showing it would answer nothing:
                // the strip says that the player did not open.
                Effect::Act(config::Action::Player { ref fallback }) => {
                    let failed = self.effects.on_fail(&effect);
                    let page = fallback
                        .as_ref()
                        .and_then(|p| self.engine.config().page_index(p))
                        .filter(|i| *i != self.engine.page());
                    let tx = self.tx.clone();
                    let show = page.map(|i| -> Box<dyn FnOnce() + Send> {
                        Box::new(move || {
                            let _ = tx.send(Msg::Engine(Input::ShowPage(i)));
                        })
                    });
                    crate::actions::open_player(&crate::actions::PLAYER_TOOLS, show, failed);
                }
                other => self.effects.carry_out(other),
            }
        }
    }

    /// Opens the settings window at a widget whose card has nothing to
    /// show, tapped on the strip: its store ID, from the layout on the
    /// strip. Without one (the store cannot be read, or the layout moved
    /// under the tap) the window still opens, and the log says why it is
    /// not at the widget.
    fn open_settings(&mut self, at: WidgetAt) {
        let found = self
            .store
            .active_layout()
            .and_then(|id| self.store.ids(id))
            .map_err(|e| e.to_string())
            .and_then(|ids| {
                let (rows, row, zone) = match at {
                    WidgetAt::Page { page, zone } => (&ids.pages, page, zone),
                    WidgetAt::Takeover { takeover, zone } => (&ids.takeovers, takeover, zone),
                };
                rows.get(row)
                    .and_then(|r| r.widgets.get(zone).copied())
                    .ok_or_else(|| format!("the layout has no widget at {at:?}"))
            });
        let widget = match found {
            Ok(id) => Some(id),
            Err(why) => {
                eprintln!("nexusd: opening the settings window, but not at the widget: {why}");
                None
            }
        };
        let failed = self.effects.on_fail(&Effect::OpenSettings(at));
        crate::actions::open_settings(widget, failed);
    }

    /// Puts a layout on the strip, chosen with the layout picker. It is
    /// the same edit the settings window sends (`Edit::Activate`), through
    /// the same request, so it is undoable as "Switch layout", the store's
    /// revision moves and the window follows, and the engine is told.
    fn switch_layout(&mut self, name: &str) {
        let id = match self.store.layout_named(name) {
            Ok(Some(id)) => id,
            Ok(None) => {
                eprintln!(
                    "nexusd: no layout called \"{name}\" to switch to; it may have just been renamed"
                );
                return;
            }
            Err(e) => {
                eprintln!("nexusd: could not switch to the layout \"{name}\": {e}");
                return;
            }
        };
        let edit = Request::Edit(Box::new(EditRequest {
            edit: Edit::Activate { layout: id },
            base: None,
        }));
        if let Err(e) = self.control(edit) {
            eprintln!("nexusd: could not switch to the layout \"{name}\": {e}");
        }
    }

    /// Tells the engine the store's layouts and which is on the strip, for
    /// the layout picker.
    fn tell_layouts(&mut self) {
        let layouts = match self.store.layouts() {
            Ok(layouts) => layouts,
            Err(e) => {
                eprintln!("nexusd: could not list the layouts: {e}");
                Vec::new()
            }
        };
        let active = self.store.active_layout().ok();
        let current = layouts.iter().position(|(id, _)| Some(*id) == active);
        let names = layouts.into_iter().map(|(_, name)| name).collect();
        self.engine.handle(Input::Layouts { names, current });
    }

    /// Passes a touch report to the engine, timed by when it was read.
    fn touch(&mut self, report: &[u8], read_at: Instant) {
        if let Some(t) = parse_touch(report) {
            let x = f32::from(self.calibration.to_panel_x(t.x));
            let at = read_at.duration_since(self.origin);
            if let Some(log) = self.frame_log.as_mut() {
                log.touch(at, t.down, x);
            }
            self.engine.handle(Input::Touch {
                down: t.down,
                x,
                at: at.as_secs_f64(),
            });
        }
    }

    /// Follows the session: the engine shows the strip locked or dark; on
    /// waking, the strip is looked for often while it comes back.
    fn session(&mut self, change: nexus_sources::session::Change) {
        if change.presence != self.engine.presence() {
            eprintln!(
                "nexusd: session {}, displays {}",
                if change.presence.locked {
                    "locked"
                } else {
                    "unlocked"
                },
                if change.presence.dark { "dark" } else { "on" }
            );
        }
        self.engine.handle(Input::Presence(change.presence));
        if change.woke {
            self.settle_until = Some(Instant::now() + SETTLE);
        }
        if change.ready.is_some() {
            self.asleep = change.ready;
        }
    }

    fn connect(&mut self) {
        match open_device(&self.tx) {
            Ok(device) => {
                eprintln!("nexusd: device connected");
                self.device = Some(device);
                self.last_device_error = None;
                self.failing_since = None;
                self.logged_device_error = None;
                self.engine.handle(Input::Redraw);
            }
            Err(e) => {
                let message = e.to_string();
                let now = Instant::now();
                let since = *self.failing_since.get_or_insert(now);
                if worth_logging(since, now, &message, self.logged_device_error.as_deref()) {
                    eprintln!("nexusd: {message}");
                    self.logged_device_error = Some(message.clone());
                }
                self.last_device_error = Some((DeviceProblem::from(&e), message));
                let settling = self.settle_until.is_some_and(|until| now < until);
                self.next_attempt = now + retry_after(&e, settling);
            }
        }
    }

    /// Sends a frame if the picture changed. Without a device nothing is
    /// drawn, so the change is still pending when the device returns.
    ///
    /// With neither a device nor a viewer, nothing is drawn: the change
    /// stays pending until one appears.
    fn show(&mut self, now: &Zoned) {
        if self.device.is_none() && self.viewers.is_empty() {
            return;
        }
        let started = Instant::now();
        let mono = started.duration_since(self.origin).as_secs_f64();
        let Some(frame) = self.engine.frame(now, mono) else {
            return;
        };
        self.last_frame = Instant::now();
        let frame: Frame = frame.rgba().into();
        let drawn = Instant::now();
        control::broadcast(&mut self.viewers, &frame);
        self.current = Some(frame.clone());
        let sending = Instant::now();
        let sent = match self.device.as_mut() {
            Some(device) => device.send_frame(&frame).map(|()| sending.elapsed()),
            None => Ok(Duration::ZERO),
        };
        if let Some(log) = self.frame_log.as_mut() {
            log.frame(
                started.duration_since(self.origin),
                drawn - started,
                *sent.as_ref().unwrap_or(&Duration::ZERO),
                self.engine.animating(),
            );
        }
        if let Err(e) = sent {
            self.lost(&e.to_string());
        }
    }

    /// Answers a control request.
    fn control(&mut self, request: Request) -> Reply {
        let pages = &self.engine.config().pages;
        match request {
            Request::Status => {
                let (device_problem, device_error) =
                    device_status(self.device.is_some(), self.last_device_error.as_ref());
                let alarms: Vec<String> = self
                    .engine
                    .alarm()
                    .map(|a| a.readings.into_iter().map(|r| r.label).collect())
                    .unwrap_or_default();
                let status = Status {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    pid: std::process::id(),
                    device_error,
                    device_problem,
                    page: pages[self.engine.page()].name.clone(),
                    pages: pages.iter().map(|p| p.name.clone()).collect(),
                    layout: self
                        .store
                        .active_layout()
                        .and_then(|id| self.store.layout_name(id))
                        .unwrap_or_default(),
                    store_path: self.store_path.display().to_string(),
                    store_error: self.store_error.clone(),
                    takeover: self.engine.takeover().map(str::to_string),
                    alarm: alarms.first().cloned(),
                    alarms,
                    revision: self.store.revision().unwrap_or_default(),
                };
                serde_json::to_value(status).map_err(|e| e.to_string())
            }
            Request::Signals => {
                let signals = self.engine.signals();
                let mono = self.origin.elapsed().as_secs_f64();
                let since = |at: Option<f64>| at.map(|at| (mono - at).max(0.0));
                let entries: Vec<SignalEntry> = signals
                    .names()
                    .into_iter()
                    .map(|name| {
                        let value = signals.get(name);
                        let (number, unit) = match value {
                            Some(Value::Number(n, unit)) => {
                                (Some(*n), Some(unit.name().to_string()))
                            }
                            _ => (None, None),
                        };
                        SignalEntry {
                            name: name.to_string(),
                            value: match value {
                                Some(Value::Number(n, unit)) => format!("{n} ({unit:?})"),
                                Some(Value::Text(t)) => t.clone(),
                                None => String::new(),
                            },
                            number,
                            unit,
                            age: since(signals.heard_at(name)),
                            lost: since(signals.lost_at(name)),
                        }
                    })
                    .collect();
                serde_json::to_value(entries).map_err(|e| e.to_string())
            }
            Request::Page(target) => {
                let input = match target {
                    PageTarget::Next => Input::Step(1),
                    PageTarget::Prev => Input::Step(-1),
                    PageTarget::Index(i) if i < pages.len() => Input::ShowPage(i),
                    PageTarget::Index(i) => {
                        return Err(tr!(
                            "no page {n}; there are {count}",
                            n = i + 1,
                            count = pages.len()
                        ));
                    }
                    PageTarget::Name(name) => match self.engine.config().page_index(&name) {
                        Some(i) => Input::ShowPage(i),
                        None => {
                            let names: Vec<&str> = pages.iter().map(|p| p.name.as_str()).collect();
                            return Err(format!(
                                "no page named \"{name}\"; pages are: {}",
                                names.join(", ")
                            ));
                        }
                    },
                };
                self.engine.handle(input);
                Ok(json!(null))
            }
            Request::Reload => self.reload().map(|()| json!(null)),
            Request::ShowTakeover { name, seconds } => {
                let known = self
                    .engine
                    .config()
                    .takeovers
                    .iter()
                    .any(|t| t.name == name);
                if !known {
                    return Err(tr!("no takeover named \"{name}\"", name = name));
                }
                self.engine.handle(Input::ShowTakeover { name, seconds });
                Ok(json!(null))
            }
            Request::EndTakeover => {
                self.engine.handle(Input::EndTakeover);
                Ok(json!(null))
            }
            Request::Edit(request) => {
                self.writable()?;
                let now = self.store.revision().map_err(|e| e.to_string())?;
                if let Some(base) = request.base
                    && base != now
                {
                    return Err(format!(
                        "the layout changed since this edit was started (revision {base}, now {now}); nothing was applied"
                    ));
                }
                self.backup();
                let revision = self.store.edit(&request.edit).map_err(|e| e.to_string())?;
                self.reload()?;
                Ok(json!({ "revision": revision }))
            }
            Request::Undo | Request::Redo => {
                self.writable()?;
                let undo = matches!(request, Request::Undo);
                let step = if undo {
                    self.store.undo()
                } else {
                    self.store.redo()
                };
                match step.map_err(|e| e.to_string())? {
                    Some(label) => {
                        self.reload()?;
                        let revision = self.store.revision().map_err(|e| e.to_string())?;
                        Ok(json!({ "label": label, "revision": revision }))
                    }
                    None if undo => Err(tr!("nothing to undo").into()),
                    None => Err(tr!("nothing to redo").into()),
                }
            }
            Request::Export(name) => {
                let store = &self.store;
                let id = match &name {
                    Some(name) => store
                        .layout_named(name)
                        .map_err(|e| e.to_string())?
                        .ok_or_else(|| tr!("no layout called \"{name}\"", name = name))?,
                    None => store.active_layout().map_err(|e| e.to_string())?,
                };
                let (config, notes) = store.load(id).map_err(|e| e.to_string())?;
                let export = Export {
                    id,
                    layout: store.layout_name(id).map_err(|e| e.to_string())?,
                    text: text::write(&config, &notes),
                    revision: store.revision().map_err(|e| e.to_string())?,
                };
                serde_json::to_value(export).map_err(|e| e.to_string())
            }
            Request::Layout => {
                let store = &self.store;
                let id = store.active_layout().map_err(|e| e.to_string())?;
                let loaded = store.load(id).map_err(|e| e.to_string())?;
                let layout = Layout {
                    id,
                    name: store.layout_name(id).map_err(|e| e.to_string())?,
                    revision: store.revision().map_err(|e| e.to_string())?,
                    config: loaded.0,
                    notes: loaded.1,
                    ids: store.ids(id).map_err(|e| e.to_string())?,
                    undo: store.undo_label().map_err(|e| e.to_string())?,
                    redo: store.redo_label().map_err(|e| e.to_string())?,
                    layouts: store
                        .layouts()
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .map(|(id, name)| LayoutEntry { id, name })
                        .collect(),
                };
                serde_json::to_value(layout).map_err(|e| e.to_string())
            }
            Request::Import(import) => {
                self.writable()?;
                let (config, notes) = text::parse(&import.text).map_err(|e| e.to_string())?;
                self.backup();
                let id = self
                    .store
                    .import(&import.name, &config, &notes, false)
                    .map_err(|e| e.to_string())?;
                if import.activate {
                    self.store
                        .edit(&Edit::Activate { layout: id })
                        .map_err(|e| e.to_string())?;
                    self.reload()?;
                } else {
                    self.tell_layouts();
                }
                Ok(json!({ "layout": id }))
            }
            Request::Publish(name, value) => {
                self.engine.handle(Input::Signal(name, value));
                Ok(json!(null))
            }
            Request::Touch { x, hold } => {
                // A still finger sampled every 10 ms, then lifted: long
                // enough to clear the brush guard, or the long-press time.
                let start = self.origin.elapsed().as_secs_f64();
                let length = if hold { 0.6 } else { 0.08 };
                let mut t = 0.0;
                while t < length {
                    self.engine.handle(Input::Touch {
                        down: true,
                        x,
                        at: start + t,
                    });
                    t += 0.01;
                }
                self.engine.handle(Input::Touch {
                    down: false,
                    x: 0.0,
                    at: start + length,
                });
                Ok(json!(null))
            }
            Request::Drag { from, to } => {
                // 30 samples 10 ms apart: the strip's own report rate.
                let start = self.origin.elapsed().as_secs_f64();
                for i in 0..=30 {
                    self.engine.handle(Input::Touch {
                        down: true,
                        x: from + (to - from) * i as f32 / 30.0,
                        at: start + f64::from(i) * 0.01,
                    });
                }
                self.engine.handle(Input::Touch {
                    down: false,
                    x: 0.0,
                    at: start + 0.31,
                });
                Ok(json!(null))
            }
            Request::HoldDrag { from, to } => {
                // Still at `from` past the long press, a 0.4 s slide to
                // `to`, and a rest there so the picker catches up with the
                // finger before it lifts; 10 ms apart throughout.
                let start = self.origin.elapsed().as_secs_f64();
                let (hold, slide, rest): (u32, u32, u32) = (60, 40, 30);
                for i in 0..=hold + slide + rest {
                    let k = (i.saturating_sub(hold) as f32 / slide as f32).min(1.0);
                    self.engine.handle(Input::Touch {
                        down: true,
                        x: from + (to - from) * k,
                        at: start + f64::from(i) * 0.01,
                    });
                }
                self.engine.handle(Input::Touch {
                    down: false,
                    x: 0.0,
                    at: start + f64::from(hold + slide + rest + 1) * 0.01,
                });
                Ok(json!(null))
            }
            // Handled by the connection thread before it gets here.
            Request::Frames => Err("frames is handled by the connection".into()),
            Request::Art => {
                let art = self.engine.art().map(|a| ArtReply::new(a));
                serde_json::to_value(art).map_err(|e| e.to_string())
            }
        }
    }

    fn lost(&mut self, why: &str) {
        if self.device.take().is_some() {
            eprintln!("nexusd: device lost ({why}); waiting for it to return");
        }
        self.next_attempt = Instant::now();
        self.settle_until = Some(Instant::now() + SETTLE);
    }

    /// Shows the store's layout on the strip: the engine, the weather and
    /// news sources and the external sources all follow it.
    fn reload(&mut self) -> Result<(), String> {
        let (config, _) = self
            .store
            .active_layout()
            .and_then(|id| self.store.load(id))
            .map_err(|e| e.to_string())?;
        if config.weather != self.engine.config().weather
            && let Some(weather) = &self.weather
        {
            let _ = weather.send(config.weather.clone());
        }
        if config.news != self.engine.config().news
            && let Some(news) = &self.news
        {
            news.configure(config.news.clone());
        }
        if config.media != self.engine.config().media
            && let Some(media) = &self.media
        {
            media.set_album_art(config.media.album_art);
        }
        self.sources.apply(&config.sources);
        if &config != self.engine.config() {
            self.engine.handle(Input::Config(Box::new(config)));
        }
        // Layouts may have been added, renamed, deleted or switched.
        self.tell_layouts();
        Ok(())
    }

    /// Edits need the real store, not the stand-in shown when it failed.
    fn writable(&self) -> Result<(), String> {
        match &self.store_error {
            None => Ok(()),
            Some(e) => Err(tr!(
                "the store could not be opened ({error}), so the default layout is shown and changes cannot be saved; fix it and restart nexusd",
                error = e
            )),
        }
    }

    /// A copy of the store before the first change of each day, in
    /// `backups/` beside it; the last BACKUPS days are kept. A failure is
    /// logged and does not block the change.
    fn backup(&self) {
        let Some(dir) = self.store_path.parent().map(|d| d.join("backups")) else {
            return;
        };
        let day = Zoned::now().date();
        let path = dir.join(format!("nexusd-{day}.db"));
        if path.exists() {
            return;
        }
        let made = fs::create_dir_all(&dir)
            .map_err(|e| e.to_string())
            .and_then(|()| self.store.backup(&path).map_err(|e| e.to_string()));
        if let Err(e) = made {
            eprintln!("nexusd: backup to {} failed: {e}", path.display());
            return;
        }
        let mut old: Vec<PathBuf> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("nexusd-") && n.ends_with(".db"))
            })
            .collect();
        old.sort();
        let excess = old.len().saturating_sub(BACKUPS);
        for path in &old[..excess] {
            let _ = fs::remove_file(path);
        }
    }
}

/// Opens the store, filling it on first start: from the earlier versions'
/// config file if there is one (which is then renamed, never deleted), else
/// from the bundled default. If it cannot be opened, the default layout is
/// shown from memory and the reason is returned. Only on that first start,
/// and only for the clock and temperature nobody has written, do the
/// `regional` settings decide; a store that holds a layout is never
/// changed by them.
fn open_store(path: &Path, legacy: Option<&Path>, regional: Regional) -> (Store, Option<String>) {
    let opened = (|| -> Result<Store, Box<dyn Error>> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut store = Store::open(path)?;
        if store.is_empty()? {
            seed(&mut store, legacy, regional)?;
        }
        Ok(store)
    })();
    match opened {
        Ok(store) => (store, None),
        Err(e) => {
            eprintln!(
                "nexusd: {}: {e}\nnexusd: showing the default layout; changes cannot be saved until this is fixed",
                path.display()
            );
            let mut store = Store::open_in_memory().expect("an in-memory database opens");
            let (config, notes) = bundled_default(regional).expect("the bundled default is valid");
            store
                .import("Default", &config, &notes, true)
                .expect("the bundled default imports");
            (store, Some(e.to_string()))
        }
    }
}

fn seed(
    store: &mut Store,
    legacy: Option<&Path>,
    regional: Regional,
) -> Result<(), Box<dyn Error>> {
    if let Some(file) = legacy.filter(|f| f.exists()) {
        let read = fs::read_to_string(file)
            .map_err(|e| e.to_string())
            .and_then(|t| {
                let (mut config, notes) = text::parse(&t).map_err(|e| e.to_string())?;
                // What the file writes is the person's choice; only what it
                // leaves out comes from the regional settings.
                locale::apply(&mut config.settings, regional, locale::written(&t));
                Ok((config, notes))
            });
        match read {
            Ok((config, notes)) => {
                // Older files carry copies of the bundled help as comments;
                // they are not the person's notes.
                let notes = notes.without_lines_in(config::DEFAULT);
                store.import("Main", &config, &notes, true)?;
                let kept = file.with_extension("toml.imported");
                match fs::rename(file, &kept) {
                    Ok(()) => eprintln!(
                        "nexusd: imported {} as the layout \"Main\"; the file is now {}",
                        file.display(),
                        kept.display()
                    ),
                    Err(e) => eprintln!(
                        "nexusd: imported {} as the layout \"Main\" but could not rename it ({e}); it is no longer read",
                        file.display()
                    ),
                }
                return Ok(());
            }
            Err(e) => eprintln!(
                "nexusd: {} could not be imported ({e}); starting from the default layout and leaving the file as it is",
                file.display()
            ),
        }
    }
    let (config, notes) = bundled_default(regional)?;
    store.import("Default", &config, &notes, true)?;
    Ok(())
}

/// The bundled default layout, its clock and temperature taken from the
/// regional settings: the file writes them only to show the choices.
fn bundled_default(regional: Regional) -> Result<(config::Config, text::Notes), ConfigError> {
    let (mut config, notes) = text::parse(config::DEFAULT)?;
    locale::apply(&mut config.settings, regional, locale::Written::default());
    Ok((config, notes))
}

/// Hands a source's readings to the daemon thread, and forgets the signals
/// of one that crashed until it publishes them again. Returns false once
/// the daemon has gone, which tells the source to stop.
fn publisher(tx: Sender<Msg>) -> impl FnMut(Publish) -> bool + Send + 'static {
    move |publish| {
        let send = |input| tx.send(Msg::Engine(input)).is_ok();
        match publish {
            Publish::Readings(readings) => readings
                .into_iter()
                .all(|(name, value)| send(Input::Signal(name.to_string(), value))),
            Publish::Lost(names) => names
                .into_iter()
                .all(|name| send(Input::Forget(name.to_string()))),
        }
    }
}

/// Hands the media source's artwork to the daemon thread, as `publisher`
/// does readings.
fn art_sink(tx: Sender<Msg>) -> impl FnMut(Arc<Art>) -> bool + Send + 'static {
    move |art| tx.send(Msg::Engine(Input::Art(art))).is_ok()
}

fn spawn_demo(mut publish: impl FnMut(Publish) -> bool + Send + 'static) {
    let start = Instant::now();
    thread::Builder::new()
        .name("demo-source".into())
        .spawn(move || {
            while publish(Publish::Readings(demo::readings(
                start.elapsed().as_secs_f64(),
            ))) {
                thread::sleep(DEMO_INTERVAL);
            }
        })
        .expect("spawning a thread");
}

#[cfg(target_os = "linux")]
fn open_device(tx: &Sender<Msg>) -> Result<Box<dyn Surface>, DeviceError> {
    let device = nexus_device::hidraw::Nexus::open()?;
    device.spawn_reader(tx.clone())?;
    Ok(Box::new(device))
}

#[cfg(not(target_os = "linux"))]
fn open_device(_: &Sender<Msg>) -> Result<Box<dyn Surface>, DeviceError> {
    Err(DeviceError::Unsupported)
}

/// The reason `status` gives for a daemon run with `--no-device`, in the
/// log's English (`DeviceProblem::NoDevice` words it for a person).
const NO_DEVICE: &str = "the strip is not used: started with --no-device";

/// Why there is no device, for `status`: the id, which clients decide by
/// and word in their own language, and the English log line, which a
/// window older than the id matches, so it is never translated here.
/// Both `None` while `connected`.
fn device_status(
    connected: bool,
    last: Option<&(DeviceProblem, String)>,
) -> (Option<DeviceProblem>, Option<String>) {
    if connected {
        return (None, None);
    }
    let (problem, words) = last
        .cloned()
        .unwrap_or_else(|| (DeviceProblem::NotYet, "not connected yet".into()));
    (Some(problem), Some(words))
}

/// How long to wait before looking for the strip again after `e`.
/// `settling`: it was just lost, or the machine just woke ([`SETTLE`]).
fn retry_after(e: &DeviceError, settling: bool) -> Duration {
    match e {
        // Retrying cannot help on an OS without a backend.
        DeviceError::Unsupported => Duration::from_secs(86_400),
        // Taken by another program: only the user ends that, by quitting
        // it and replugging, and each attempt walks /proc looking for the
        // holder.
        DeviceError::InUse(_) => HELD_POLL,
        // A strip coming back is bound to no driver for the moment between
        // appearing on USB and the HID driver taking it, which reads the
        // same as a driver detached for good. Waiting HELD_POLL there cost
        // up to a second after a resume.
        _ if settling => SETTLE_POLL,
        DeviceError::Detached => HELD_POLL,
        _ => RECONNECT_POLL,
    }
}

/// Whether a device error is worth logging: it has lasted the grace
/// period, and it is not the reason already logged.
fn worth_logging(since: Instant, now: Instant, message: &str, logged: Option<&str>) -> bool {
    now.saturating_duration_since(since) >= DEVICE_ERROR_GRACE && logged != Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::config::{ClockFormat, Settings, Temperature};

    /// A folder of its own for each test, emptied first.
    fn scratch(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nexusd-run-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn settings(store: &Store) -> Settings {
        store
            .load(store.active_layout().unwrap())
            .unwrap()
            .0
            .settings
    }

    /// The regional settings of the United States: 12-hour, Fahrenheit.
    const US: Regional = Regional {
        clock: Some(ClockFormat::H12),
        temperature: Some(Temperature::Fahrenheit),
    };

    #[test]
    fn a_new_store_takes_its_clock_and_temperature_from_the_region() {
        let dir = scratch("region-new");
        let (store, error) = open_store(&dir.join("nexusd.db"), None, US);
        assert_eq!(error, None);
        let s = settings(&store);
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H12, Temperature::Fahrenheit)
        );
        // Saying nothing keeps the bundled default's.
        let (store, _) = open_store(&dir.join("other.db"), None, Regional::default());
        let s = settings(&store);
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H24, Temperature::Celsius)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stored_choice_is_never_replaced_by_the_region() {
        let dir = scratch("region-kept");
        let path = dir.join("nexusd.db");
        // A store made before, with 24 h and Celsius chosen.
        drop(open_store(&path, None, Regional::default()));
        let (store, error) = open_store(&path, None, US);
        assert_eq!(error, None);
        let s = settings(&store);
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H24, Temperature::Celsius)
        );
        // Nor when the store opens in the region's favour first, then
        // somewhere else.
        let metric = Regional {
            clock: Some(ClockFormat::H24),
            temperature: Some(Temperature::Celsius),
        };
        let other = dir.join("other.db");
        drop(open_store(&other, None, US));
        let (store, _) = open_store(&other, None, metric);
        let s = settings(&store);
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H12, Temperature::Fahrenheit)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_imported_file_keeps_what_it_writes() {
        let dir = scratch("region-legacy");
        let file = dir.join("nexus.toml");
        let text = config::DEFAULT.replace("temperature = \"celsius\"", "");
        assert!(text.contains("clock = \"24h\""));
        fs::write(&file, &text).unwrap();
        let (store, error) = open_store(&dir.join("nexusd.db"), Some(&file), US);
        assert_eq!(error, None);
        assert_eq!(store.layouts().unwrap()[0].1, "Main");
        let s = settings(&store);
        // The clock it writes stays; the temperature it leaves out is the
        // region's.
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H24, Temperature::Fahrenheit)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// Coming back from a loss or a resume the strip is looked for every
    /// 50 ms, its driverless moment included; otherwise at the usual
    /// pace.
    #[test]
    fn a_strip_coming_back_is_looked_for_often() {
        assert_eq!(retry_after(&DeviceError::Detached, true), SETTLE_POLL);
        assert_eq!(retry_after(&DeviceError::NotReady, true), SETTLE_POLL);
        assert_eq!(retry_after(&DeviceError::NotFound, true), SETTLE_POLL);
        let denied = DeviceError::PermissionDenied("/dev/hidraw15".into());
        assert_eq!(retry_after(&denied, true), SETTLE_POLL);
        assert_eq!(
            retry_after(&DeviceError::InUse(Vec::new()), true),
            HELD_POLL
        );
        assert_eq!(retry_after(&DeviceError::Detached, false), HELD_POLL);
        assert_eq!(retry_after(&DeviceError::NotFound, false), RECONNECT_POLL);
        assert!(retry_after(&DeviceError::Unsupported, true) > SETTLE);
    }

    /// `status` carries the id and the log's English for the same
    /// reason, and in English they read the same.
    #[test]
    fn the_status_names_the_device_problem_by_id_and_in_words() {
        assert_eq!(device_status(true, None), (None, None));
        let no_device = (DeviceProblem::NoDevice, NO_DEVICE.to_string());
        let not_yet = device_status(false, None);
        let blocked = DeviceError::InUse(vec![(4242, "steam".into())]);
        let blocked = (DeviceProblem::from(&blocked), blocked.to_string());
        for (problem, words) in [
            device_status(false, Some(&no_device)),
            not_yet.clone(),
            device_status(false, Some(&blocked)),
        ] {
            let (problem, words) = (problem.unwrap(), words.unwrap());
            assert_eq!(problem.words(), words, "{problem:?}");
        }
        assert_eq!(not_yet.0, Some(DeviceProblem::NotYet));
        assert_eq!(
            device_status(true, Some(&blocked)),
            (None, None),
            "connected"
        );
    }

    #[test]
    fn a_device_error_is_logged_once_and_only_if_it_lasts() {
        let start = Instant::now();
        let soon = start + Duration::from_secs(3);
        let later = start + DEVICE_ERROR_GRACE;
        // The reconnect after a resume: never logged.
        assert!(!worth_logging(start, soon, "no permission", None));
        // A real problem: logged once it lasts, then not again.
        assert!(worth_logging(start, later, "no permission", None));
        assert!(!worth_logging(
            start,
            later,
            "no permission",
            Some("no permission")
        ));
        // A new reason is logged.
        assert!(worth_logging(
            start,
            later,
            "not found",
            Some("no permission")
        ));
    }
}
