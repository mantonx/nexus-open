//! The Nexus Open settings window, built with Slint.
//!
//! The window is a storyboard of the layout: every page and takeover as a
//! strip. The one on the strip is the daemon's own frame, streamed over the
//! control socket, so it is always exactly what the strip shows; the others
//! are drawn here with the strip's renderer (`thumbs`). The strip being
//! edited is also the editor (`editor`): its changes are edits sent over
//! the same socket. If the daemon is not running the window says so, offers
//! to start it, and keeps retrying.

mod accent;
mod appearance;
mod editor;
mod files;
mod first_run;
mod gallery;
mod geometry;
mod here;
mod i18n;
mod inspector;
mod layouts;
mod names;
mod news;
mod settings;
mod signals;
mod simulate;
mod status;
mod takeovers;
mod thumbs;
mod tray;
mod window_size;

use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use nexus_control::{Client, Place, SignalEntry, Status};
use nexus_core::tr;
use nexus_doctor::Check;
use slint::{
    ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel, Weak,
};

slint::include_modules!();

/// Matches the old app's ID, so the existing desktop file and icon apply.
pub(crate) const APP_ID: &str = "io.nexus.open";
/// Strip size in pixels.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 48;
/// Wait between reconnection attempts while the daemon is down.
const RETRY: Duration = Duration::from_secs(1);
/// How often the page, takeover and revision are checked: a swipe on the
/// strip or `nexusctl edit` changes them without the window knowing, and
/// the outlines over the preview must follow quickly.
const STATUS_POLL: Duration = Duration::from_millis(250);
/// Signals are fetched every this many status polls.
const SIGNALS_EVERY: u64 = 4;
/// How often the checks run again: often while something is wrong, so
/// the problem goes away soon after it is fixed, and rarely otherwise.
const CHECK_FAILING: Duration = Duration::from_secs(5);
const CHECK_HEALTHY: Duration = Duration::from_secs(30);

/// Whether the frame stream is up; a change runs the checks again.
static STREAMING: AtomicBool = AtomicBool::new(false);
/// Whether the window is on screen. Hidden in the tray it asks the daemon
/// for nothing: no frames, no polling.
static VISIBLE: AtomicBool = AtomicBool::new(true);
/// Whether the tray icon is up, so closing the window can hide it.
static IN_TRAY: AtomicBool = AtomicBool::new(false);
/// Polling while hidden only checks, this often, whether it is shown.
const HIDDEN_WAIT: Duration = Duration::from_millis(250);

/// Asks the checks to run again now.
static RECHECK: OnceLock<Sender<()>> = OnceLock::new();

fn recheck() {
    if let Some(tx) = RECHECK.get() {
        let _ = tx.send(());
    }
}

/// Up and Down in a menu move focus the way Tab and Shift+Tab do
/// (controls.slint, `Nav.step`): a .slint file cannot ask for the next
/// control itself, so the key is sent to the window here, once the key that
/// asked for it has been handled, never from inside it. Within an open
/// popup, Slint keeps Tab inside it.
fn connect_nav(app: &AppWindow) {
    let weak = app.as_weak();
    app.global::<Nav>().on_step(move |forward| {
        let weak = weak.clone();
        slint::Timer::single_shot(Duration::ZERO, move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let key = SharedString::from(if forward {
                slint::platform::Key::Tab
            } else {
                slint::platform::Key::Backtab
            });
            let window = app.window();
            window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: key.clone() });
            window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: key });
        });
    });
}

/// Opens the window and runs until it is closed, or quit from the tray.
/// If a window is already open, shows that one instead. With a `place`
/// (a widget, from a tap on a card with nothing to show), the window goes
/// there, whichever window it is.
pub fn run(place: Option<Place>) -> Result<(), slint::PlatformError> {
    if nexus_control::ui_raise(place.as_ref()) {
        return Ok(());
    }
    // Creating the window also creates Slint's platform (the winit backend).
    let app = AppWindow::new()?;
    APP.with(|a| *a.borrow_mut() = Some(app.as_weak()));
    app.set_version(env!("CARGO_PKG_VERSION").into());
    app.set_homepage(env!("CARGO_PKG_REPOSITORY").into());
    // On Wayland the app ID is how the desktop finds the window's icon and
    // groups it in the task bar. It needs the platform to exist, and must be
    // set before the window is shown by `run`.
    slint::set_xdg_app_id(APP_ID)?;

    // Test-only, for captures: light or dark whatever the desktop says.
    // The user's Appearance; for captures, NEXUS_UI_SCHEME overrides it
    // without saving.
    let chosen = match std::env::var("NEXUS_UI_SCHEME").as_deref() {
        Ok("light") => appearance::Appearance::Light,
        Ok("dark") => appearance::Appearance::Dark,
        _ => appearance::load(),
    };
    app.global::<Theme>().set_forced(chosen.index());
    if let Some(mono) = monospace_family() {
        app.global::<Theme>().set_mono(mono.into());
    }
    // "Back" in the names the status uses for being away.
    app.set_back_words(status::BACK.into());
    app.invoke_apply_scheme();
    connect_nav(&app);
    let weak = app.as_weak();
    app.on_set_appearance(move |i| {
        let chosen = appearance::Appearance::from_index(i);
        appearance::save(chosen);
        if let Some(app) = weak.upgrade() {
            app.global::<Theme>().set_forced(chosen.index());
            app.invoke_apply_scheme();
        }
    });
    set_accent(None);
    // Each swatch as the strip draws it (its key face), not the raw preset.
    let swatches: Vec<slint::Color> = accent::PRESETS
        .iter()
        .map(|(_, c)| accent::slint(accent::roles(*c).base))
        .collect();
    app.set_accent_swatches(ModelRc::new(VecModel::from(swatches)));
    let names: Vec<SharedString> = accent::PRESETS
        .iter()
        .map(|(n, _)| {
            let mut name = i18n::shown(n);
            if let Some(first) = name.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            name.into()
        })
        .collect();
    app.set_accent_names(ModelRc::new(VecModel::from(names)));
    show_status(&app);

    let editor = editor::Editor::new(&app);
    editor::Editor::connect(&editor, &app);
    editor::install(&editor);
    if let Some(place) = place {
        open_at(place);
    }
    editor.borrow_mut().set_thumbs(thumbs::start(|done| {
        let _ = slint::invoke_from_event_loop(move || editor::pictures(done));
    }));
    // Opened while the service is down: the pages from the store, read
    // only, once it has had a moment to answer.
    let weak = app.as_weak();
    slint::Timer::single_shot(Duration::from_millis(1500), move || {
        editor::read_stored(weak);
    });

    let (tx, rx) = mpsc::channel();
    let _ = RECHECK.set(tx);
    app.on_start_service(|| start_service(How::Service));
    app.on_run_here(|| start_service(How::Here));
    app.on_restart_service(|| start_service(How::Restart));
    app.on_report_problem(report_problem);
    app.on_open_help(open_help);
    let weak = app.as_weak();
    app.on_open_log(move || {
        if let Some(app) = weak.upgrade() {
            app.set_log_text(SharedString::new());
        }
        let weak = weak.clone();
        let _ = thread::Builder::new().name("log".into()).spawn(move || {
            let text = status::log();
            let _ = weak.upgrade_in_event_loop(move |app| app.set_log_text(text.into()));
        });
    });
    let weak = app.as_weak();
    thread::Builder::new()
        .name("doctor".into())
        .spawn(move || run_checks(&weak, &rx))
        .map_err(|e| slint::PlatformError::Other(e.to_string()))?;

    window_size::restore(&app);
    app.window().on_close_requested(|| {
        with_app(window_size::save);
        if IN_TRAY.load(Ordering::Relaxed) {
            VISIBLE.store(false, Ordering::Relaxed);
        } else {
            let _ = slint::quit_event_loop();
        }
        slint::CloseRequestResponse::HideWindow
    });
    IN_TRAY.store(tray::start(tray_command), Ordering::Relaxed);
    listen_for_raise();

    spawn("frames", app.as_weak(), stream_frames)?;
    spawn("status", app.as_weak(), poll_status)?;

    app.show()?;
    // Not `app.run()`: that returns once the window is hidden, and hidden
    // in the tray the window must keep running.
    let ran = slint::run_event_loop_until_quit();
    // A daemon run from this window stops with it.
    here::stop();
    nexus_control::ui_unlisten();
    let _ = app.hide();
    ran
}

thread_local! {
    static APP: std::cell::RefCell<Option<Weak<AppWindow>>> = const { std::cell::RefCell::new(None) };
    /// The daemon's latest status (`None` while it cannot be reached) and
    /// the doctor's latest checks, for the status chip.
    static LAST: std::cell::RefCell<(Option<Status>, Vec<Check>)> =
        const { std::cell::RefCell::new((None, Vec::new())) };
    /// Why the last try to start the service failed, if it did.
    static START_FAILED: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
    /// A try to start it is under way: which one, so a later try's wait
    /// is not ended by an earlier one's timer.
    static STARTING: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    static START_TRIES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Tries to start the service that failed since it last answered.
    static FAILED_TRIES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Running it from this window was refused or failed to start: why.
    static HERE_FAILED: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// How "start" starts it: the service, or the daemon as this window's
/// child for the session (`here`).
#[derive(Clone, Copy, PartialEq)]
enum How {
    Service,
    /// The service runs but does not answer: stop it and start it again.
    Restart,
    Here,
}

/// How long a started service has to answer before the try counts as
/// failed.
const START_WAIT: Duration = Duration::from_secs(10);

/// The user's accent, derived as the strip derives it, into the theme.
pub(crate) fn set_accent(user: Option<nexus_core::theme::Rgb>) {
    let roles = accent::roles(user.unwrap_or(accent::DEFAULT));
    with_app(|app| {
        let t = app.global::<Theme>();
        t.set_accent_base(accent::slint(roles.base));
        t.set_accent_ink(accent::slint(roles.ink));
        t.set_accent_text(accent::slint(roles.text));
        t.set_accent_fill(accent::slint(roles.fill));
        t.set_accent_soft(accent::slint(roles.soft));
        t.set_accent_deep(accent::slint(roles.deep));
    });
}

/// Puts the status chip right, from the latest status and checks.
fn show_status(app: &AppWindow) {
    let here = here::state();
    // The service answers: whatever a try to start it said is over. Unless
    // it is the daemon this window runs: the service is still down then.
    if LAST.with(|l| l.borrow().0.is_some()) {
        STARTING.with(|s| s.set(None));
        START_FAILED.with(|f| *f.borrow_mut() = None);
        if here != here::State::Running {
            FAILED_TRIES.with(|t| t.set(0));
            HERE_FAILED.with(|f| *f.borrow_mut() = None);
        }
    }
    let starting = STARTING.with(std::cell::Cell::get).is_some();
    let tries = FAILED_TRIES.with(std::cell::Cell::get);
    let here_failed = HERE_FAILED.with(|f| f.borrow().clone()).or(match &here {
        here::State::Stopped(why) => Some(why.clone()),
        _ => None,
    });
    let view = LAST.with(|l| {
        let l = l.borrow();
        let view = status::view(l.0.as_ref(), &l.1);
        // A try to start it shows until the service answers; one that
        // failed holds until then too.
        match (&l.0, START_FAILED.with(|f| f.borrow().clone())) {
            (Some(_), _) if here == here::State::Running => status::from_window(view),
            (None, _) if starting => status::starting(view),
            (None, _) if here_failed.is_some() => {
                status::here_failed(view, here_failed.as_deref().unwrap_or_default())
            }
            (None, Some(why)) if why == status::NO_ANSWER => status::not_answering(view, tries),
            (None, Some(why)) => status::did_not_start(view, &why, tries),
            _ => view,
        }
    });
    // What Report did is said only while Report is offered.
    if !view.actions.contains(&"report") {
        app.set_report_note(SharedString::new());
    }
    app.set_status(StatusView {
        tone: view.tone.into(),
        icon: view.icon.into(),
        chip: view.chip.into(),
        headline: view.headline.into(),
        body: view.body.into(),
        actions: ModelRc::new(VecModel::from(
            view.actions
                .iter()
                .map(|a| SharedString::from(*a))
                .collect::<Vec<_>>(),
        )),
        here: view.here,
        away: view.away,
        banner: view.banner.into(),
        banner_body: view.banner_body.into(),
        detail: view.detail.into(),
        commands: ModelRc::new(VecModel::from(
            view.commands
                .into_iter()
                .map(|(does, line)| TermLine {
                    does: does.into(),
                    line: line.into(),
                })
                .collect::<Vec<_>>(),
        )),
        lock: view.lock.into(),
        hint: view.hint.into(),
    });
}

/// The desktop's monospace family, as fontconfig names it: Slint takes
/// a family's name, not the generic "monospace".
fn monospace_family() -> Option<String> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// "Start the service" (or "Run it from this window for now"): shows
/// "Starting…" at once, runs it off the UI thread, then waits for it to
/// answer. A start that fails, or that runs but does not answer in
/// `START_WAIT`, is shown as failed with why, and counted: after two, the
/// window offers to run it itself.
fn start_service(how: How) {
    let try_no = START_TRIES.with(|t| {
        t.set(t.get() + 1);
        t.get()
    });
    STARTING.with(|s| s.set(Some(try_no)));
    // A new try replaces what the last one said.
    START_FAILED.with(|f| *f.borrow_mut() = None);
    HERE_FAILED.with(|f| *f.borrow_mut() = None);
    with_app(show_status);
    let _ = thread::Builder::new().name("start".into()).spawn(move || {
        let result = match how {
            How::Service => status::start(),
            How::Restart => status::restart(),
            How::Here => here::start(),
        };
        let _ = slint::invoke_from_event_loop(move || {
            if STARTING.with(std::cell::Cell::get) != Some(try_no) {
                return; // answered already, or a newer try
            }
            let failed = move |why: String| {
                STARTING.with(|s| s.set(None));
                match how {
                    How::Service | How::Restart => {
                        FAILED_TRIES.with(|t| t.set(t.get() + 1));
                        START_FAILED.with(|f| *f.borrow_mut() = Some(why));
                    }
                    How::Here => HERE_FAILED.with(|f| *f.borrow_mut() = Some(why)),
                }
            };
            match result {
                Err(why) => failed(why),
                Ok(()) => slint::Timer::single_shot(START_WAIT, move || {
                    if STARTING.with(std::cell::Cell::get) == Some(try_no) {
                        // Run here, it may have stopped already: that says why.
                        let why = match (how, here::state()) {
                            (How::Here, here::State::Stopped(why)) => why,
                            (How::Here, _) => {
                                tr!("It was started ten seconds ago and has not answered.").into()
                            }
                            (How::Service | How::Restart, _) => status::NO_ANSWER.into(),
                        };
                        failed(why);
                        with_app(show_status);
                    }
                }),
            }
            with_app(show_status);
        });
        recheck();
    });
}

/// "Report the problem": the project's page for a new issue, in the
/// browser. The window has already copied the diagnostics; this says so,
/// or where to go if the browser could not be opened.
fn report_problem() {
    let note = match status::report() {
        Ok(()) => tr!("Your browser is opening the page for a new report. The diagnostics are copied: paste them into it.").to_string(),
        Err(why) => tr!(
            "The browser could not be opened ({why}). The page for a new report is {address}. The diagnostics are copied: paste them into it.",
            why = why,
            address = status::report_address()
        ),
    };
    with_app(|app| app.set_report_note(note.into()));
}

/// Help: the project's documentation, in the browser, opened the way a
/// news link is (checked, one argument, no shell).
fn open_help() {
    let docs = format!("{}/tree/HEAD/docs", env!("CARGO_PKG_REPOSITORY"));
    if let Err(why) = nexus_control::links::open(&docs) {
        editor::problem(tr!("Help could not be opened. {why}", why = why));
    }
}

/// Runs `f` with the window, on the UI thread.
fn with_app(f: impl FnOnce(&AppWindow)) {
    let app = APP.with(|a| a.borrow().as_ref().and_then(Weak::upgrade));
    if let Some(app) = app {
        f(&app);
    }
}

/// From the tray's thread: show, hide or quit the window.
fn tray_command(command: tray::Command) {
    let _ = slint::invoke_from_event_loop(move || match command {
        tray::Command::Show => show_window(),
        tray::Command::Hide => hide_window(),
        tray::Command::Toggle => {
            if VISIBLE.load(Ordering::Relaxed) {
                hide_window();
            } else {
                show_window();
            }
        }
        tray::Command::Quit => {
            with_app(window_size::save);
            let _ = slint::quit_event_loop();
        }
    });
}

fn show_window() {
    with_app(|app| {
        let _ = app.show();
    });
    if !VISIBLE.swap(true, Ordering::Relaxed) {
        recheck();
    }
}

fn hide_window() {
    with_app(|app| {
        window_size::save(app);
        let _ = app.hide();
    });
    VISIBLE.store(false, Ordering::Relaxed);
}

/// A second `nexusd ui` asks this window to show itself, at a place if
/// it names one (`Place::raise_line`).
fn listen_for_raise() {
    let Ok(listener) = nexus_control::ui_listen() else {
        return; // then a second window opens; nothing worse
    };
    let _ = thread::Builder::new().name("raise".into()).spawn(move || {
        use interprocess::local_socket::traits::ListenerExt;
        use std::io::{BufRead, BufReader, Read};
        for stream in listener.incoming().flatten() {
            // One short line; a window older than places sends "show".
            let mut line = String::new();
            let _ = BufReader::new(stream.take(256)).read_line(&mut line);
            let place = Place::from_raise_line(&line);
            let shown = slint::invoke_from_event_loop(move || {
                show_window();
                if let Some(place) = place {
                    open_at(place);
                }
            });
            if shown.is_err() {
                return;
            }
        }
    });
}

/// Goes to a place in the window: a widget, selected on its page.
fn open_at(place: Place) {
    match place {
        Place::Widget(id) => editor::open_at(id),
    }
}

fn spawn(
    name: &str,
    app: Weak<AppWindow>,
    body: fn(&Weak<AppWindow>),
) -> Result<(), slint::PlatformError> {
    thread::Builder::new()
        .name(name.into())
        .spawn(move || body(&app))
        .map(drop)
        .map_err(|e| slint::PlatformError::Other(e.to_string()))
}

/// Runs the `nexusctl doctor` checks now and again, and whenever asked,
/// for the onboarding banner and "Copy diagnostics". Off the UI thread:
/// they read /proc and the socket, and the window must open at once.
fn run_checks(app: &Weak<AppWindow>, again: &Receiver<()>) {
    loop {
        while !VISIBLE.load(Ordering::Relaxed) {
            thread::sleep(HIDDEN_WAIT);
        }
        let checks = nexus_doctor::run();
        let report = nexus_doctor::report(&checks);
        let failing = checks.iter().any(|c| c.state == nexus_doctor::State::Fail);
        let wait = if failing {
            CHECK_FAILING
        } else {
            CHECK_HEALTHY
        };
        let shown = app.upgrade_in_event_loop(move |app| {
            LAST.with(|l| l.borrow_mut().1 = checks);
            show_status(&app);
            app.set_diagnostics(report.into());
        });
        if shown.is_err() {
            return; // window closed
        }
        match again.recv_timeout(wait) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => while again.try_recv().is_ok() {},
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Shows every frame the daemon sends, reconnecting whenever the
/// connection drops. Returns once the window has closed.
fn stream_frames(app: &Weak<AppWindow>) {
    loop {
        // Hidden in the tray: no frames, so the daemon has no viewer.
        while !VISIBLE.load(Ordering::Relaxed) {
            thread::sleep(HIDDEN_WAIT);
        }
        let _why = watch_frames(app);
        if !VISIBLE.load(Ordering::Relaxed) {
            // Dropped on purpose; it is picked up again when shown.
            STREAMING.store(false, Ordering::Relaxed);
            continue;
        }
        // Only when it was up: retrying every second while the daemon is
        // down must not run the checks every second too.
        if STREAMING.swap(false, Ordering::Relaxed) {
            recheck();
        }
        // Fails only when the event loop has ended: the window is gone.
        let lost = app.upgrade_in_event_loop(|app| {
            app.set_connected(false);
            editor::connected(false);
            LAST.with(|l| l.borrow_mut().0 = None);
            show_status(&app);
        });
        if lost.is_err() {
            return;
        }
        thread::sleep(RETRY);
    }
}

/// Streams frames until the connection fails; returns why.
fn watch_frames(app: &Weak<AppWindow>) -> io::Error {
    let mut client = match Client::connect() {
        Ok(c) => c,
        Err(e) => return e,
    };
    match client.request("frames") {
        Ok(Ok(_)) => {}
        Ok(Err(message)) => return io::Error::other(message),
        Err(e) => return e,
    }
    // The daemon is back: the checks say so at once, not in 30 s, and
    // the layout is fetched afresh.
    if !STREAMING.swap(true, Ordering::Relaxed) {
        recheck();
        let _ = app.upgrade_in_event_loop(|_| editor::reconnected());
    }
    loop {
        let rgba = match client.next_frame() {
            Ok(f) => f,
            Err(e) => return e,
        };
        if !VISIBLE.load(Ordering::Relaxed) {
            return io::Error::other("window hidden");
        }
        if rgba.len() != (WIDTH * HEIGHT * 4) as usize {
            return io::Error::new(io::ErrorKind::InvalidData, "frame of the wrong size");
        }
        // The pixel buffer can cross threads; the Image built from it
        // cannot, so it is made on the UI thread.
        let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba, WIDTH, HEIGHT);
        let shown = app.upgrade_in_event_loop(move |app| {
            app.set_frame(Image::from_rgba8(pixels));
            if !app.get_connected() {
                app.set_connected(true);
                editor::connected(true);
            }
        });
        if shown.is_err() {
            return io::Error::other("window closed");
        }
    }
}

fn poll_status(app: &Weak<AppWindow>) {
    for tick in 0u64.. {
        if !VISIBLE.load(Ordering::Relaxed) {
            thread::sleep(HIDDEN_WAIT);
            continue;
        }
        // Signals once a second: the inspector's "Now 52 °C" lines.
        if tick % SIGNALS_EVERY == 0 {
            let entries = Client::connect()
                .ok()
                .and_then(|mut c| c.request("signals").ok()?.ok())
                .and_then(|data| serde_json::from_value::<Vec<SignalEntry>>(data).ok());
            if let Some(entries) = entries
                && app
                    .upgrade_in_event_loop(move |_| editor::signals(entries))
                    .is_err()
            {
                return;
            }
        }
        let status = Client::connect()
            .ok()
            .and_then(|mut c| c.request("status").ok()?.ok())
            .and_then(|data| serde_json::from_value::<Status>(data).ok());
        if let Some(status) = status {
            let shown = app.upgrade_in_event_loop(move |app| {
                app.set_daemon_version(status.version.as_str().into());
                editor::status(&status);
                let changed = LAST.with(|l| {
                    let mut l = l.borrow_mut();
                    let changed = l.0.as_ref().is_none_or(|old| {
                        old.device_error != status.device_error
                            || old.device_problem != status.device_problem
                            || old.store_error != status.store_error
                    });
                    l.0 = Some(status);
                    changed
                });
                if changed {
                    show_status(&app);
                }
            });
            if shown.is_err() {
                return; // window closed
            }
        }
        thread::sleep(STATUS_POLL);
    }
}
