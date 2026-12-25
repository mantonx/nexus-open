//! Carries out what taps, holds and slides ask for: the effects the engine
//! cannot do itself.
//!
//! Nothing here blocks the daemon thread: programs, URLs and media commands
//! are handed off, and slider values go to workers that only ever apply the
//! newest one. A tap or hold whose program could not be started is logged
//! and given back to the engine (`Input::Failed`), which says so on the
//! strip; see `start` for what counts.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use nexus_control::links::{checked_link, link_opener};
use nexus_core::config::{Action, NewsCommand};
use nexus_core::engine::{Effect, Input};
use nexus_sources::news::News;

use crate::run::Msg;

/// Told, from any thread, that what a touch asked for could not be done.
type OnFail = Box<dyn FnOnce() + Send>;

pub struct Effects {
    volume: Latest<u8>,
    slider: Latest<Vec<String>>,
    /// The news source, for "show the next headline"; `None` in demo mode.
    news: Option<News>,
    tx: Sender<Msg>,
}

impl Effects {
    pub fn new(tx: Sender<Msg>) -> Self {
        Effects {
            volume: Latest::spawn("set-volume", nexus_sources::set_volume),
            slider: Latest::spawn("slider-command", |argv: Vec<String>| {
                run_slider(&argv);
            }),
            news: None,
            tx,
        }
    }

    pub fn set_news(&mut self, news: News) {
        self.news = Some(news);
    }

    /// Gives `effect` back to the engine as one that could not be done.
    pub fn on_fail(&self, effect: &Effect) -> OnFail {
        let (tx, effect) = (self.tx.clone(), effect.clone());
        Box::new(move || {
            let _ = tx.send(Msg::Engine(Input::Failed(effect)));
        })
    }

    pub fn carry_out(&self, effect: Effect) {
        let failed = self.on_fail(&effect);
        match effect {
            Effect::Act(Action::News(NewsCommand::Next)) => {
                if let Some(news) = &self.news {
                    news.next();
                }
            }
            Effect::Act(action) => act(action, failed),
            Effect::OpenLink(link) => open_link(&link, failed),
            Effect::Volume(percent) => self.volume.set(percent),
            Effect::Seek(seconds) => {
                let _ = thread::Builder::new()
                    .name("media-seek".into())
                    .spawn(move || nexus_sources::media_seek(seconds));
            }
            Effect::Run(argv) => self.slider.set(argv),
            // The daemon does these itself, beside the store it owns
            // (`run.rs`); they never get here.
            Effect::SwitchLayout(_) | Effect::Learned(_) | Effect::OpenSettings(_) => {}
        }
    }
}

/// A worker that applies only the newest value. Values that arrive while a
/// job runs replace one another, so dragging a slider over a slow command
/// never builds a queue: the command catches up to where the finger is.
struct Latest<T> {
    tx: Sender<T>,
}

impl<T: Send + 'static> Latest<T> {
    fn spawn(name: &str, job: impl Fn(T) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<T>();
        thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                while let Ok(mut value) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        value = newer;
                    }
                    job(value);
                }
            })
            .expect("spawning a thread");
        Latest { tx }
    }

    fn set(&self, value: T) {
        let _ = self.tx.send(value);
    }
}

fn act(action: Action, failed: OnFail) {
    match action {
        // `run.rs` hands a player with a fallback page to `open_player`
        // itself, since only it can show the page; one that gets here has
        // nowhere to fall back to.
        Action::Player { .. } => open_player(&PLAYER_TOOLS, None, failed),
        Action::Run(argv) => launch(&argv, false, failed),
        Action::Open(target) => launch(&opener(&target), false, failed),
        Action::Media(command) => {
            // A D-Bus call can stall on a hung player; keep it off the
            // daemon thread.
            let _ = thread::Builder::new()
                .name("media-command".into())
                .spawn(move || nexus_sources::media_command(command));
        }
        // Done by the engine, or by `carry_out`, before it gets here.
        Action::Page(_) | Action::Publish { .. } | Action::News(_) => {}
    }
}

/// Opens the settings window, at a widget if given (its store ID), as
/// `nexusd ui --widget ID` from this same binary: a window already open
/// goes there instead (`nexus_control::ui_raise`). Under systemd it runs
/// as its own unit, as every launch does.
pub fn open_settings(widget: Option<i64>, failed: OnFail) {
    let argv = settings_command(std::env::current_exe().ok().as_deref(), widget);
    launch(&argv, false, failed);
}

/// `nexusd ui`, with `--widget ID` for a place: this binary where it can
/// be found (it may have been replaced since it started), else `nexusd`
/// on `PATH`, as the default layout's Settings key runs it.
fn settings_command(exe: Option<&Path>, widget: Option<i64>) -> Vec<String> {
    let program = exe
        .filter(|p| p.is_file())
        .map_or_else(|| "nexusd".to_string(), |p| p.display().to_string());
    let mut argv = vec![program, "ui".to_string()];
    if let Some(id) = widget {
        argv.extend(["--widget".to_string(), id.to_string()]);
    }
    argv
}

/// The programs that find and start the default music player. Fixed in
/// the daemon, never taken from a layout; tests swap in stubs.
pub struct PlayerTools {
    /// Prints the desktop file of the default app for a type.
    pub query: &'static [&'static str],
    /// Starts an app by its desktop file id.
    pub launcher: &'static str,
}

pub const PLAYER_TOOLS: PlayerTools = PlayerTools {
    query: &["xdg-mime", "query", "default", "audio/mpeg"],
    launcher: "gtk-launch",
};

/// How long the query may take before it counts as giving nothing.
const PLAYER_QUERY_TIMEOUT: Duration = Duration::from_secs(3);

/// Opens the default music player (`Action::Player`), off this thread: the
/// query is a shell script that can take a moment. When no player can be
/// found, `fallback` runs instead (it shows the Music page, which answers
/// the touch); without one it has `failed`. Either way one line is logged.
pub fn open_player(
    tools: &'static PlayerTools,
    fallback: Option<Box<dyn FnOnce() + Send>>,
    failed: OnFail,
) {
    let spawned = thread::Builder::new()
        .name("music-player".into())
        .spawn(move || match player_command(tools) {
            Ok(argv) => launch(&argv, true, failed),
            Err(why) => {
                let then = if fallback.is_some() {
                    "showing the page instead"
                } else {
                    "nothing to open"
                };
                eprintln!("nexusd: music player: {why}; {then}");
                match fallback {
                    Some(show) => show(),
                    None => failed(),
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("nexusd: music player: cannot start a thread: {e}");
    }
}

/// The command that starts the default music player: the launcher and the
/// desktop file id the query names, as one argument, never through a
/// shell. An error says why there is none.
fn player_command(tools: &PlayerTools) -> Result<Vec<String>, String> {
    let (program, args) = tools.query.split_first().ok_or("no query program")?;
    if find_program(tools.launcher).is_none() {
        return Err(format!("{} is not installed", tools.launcher));
    }
    let out = output_within(program, args, PLAYER_QUERY_TIMEOUT)?;
    let id = desktop_id(&out).ok_or_else(|| format!("{program} names no default player"))?;
    Ok(vec![tools.launcher.to_string(), id])
}

/// The desktop file id in the query's output ("org.gnome.Rhythmbox3.desktop"):
/// the first of a `;`-separated list, if it is a plain file name. Anything
/// else, such as a path or a name that would read as an option, is not one.
fn desktop_id(output: &str) -> Option<String> {
    let id = output
        .lines()
        .flat_map(|l| l.split(';'))
        .map(str::trim)
        .find(|s| !s.is_empty())?;
    let stem = id.strip_suffix(".desktop")?;
    let plain = !stem.is_empty()
        && !id.starts_with(['-', '.'])
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    plain.then(|| id.to_string())
}

/// A program's path, if `name` is on `PATH` (or is a path) and executable.
fn find_program(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return runnable(&p).then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| runnable(p))
}

fn runnable(p: &Path) -> bool {
    let Ok(m) = p.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        m.is_file()
    }
}

/// A program's standard output, if it starts, exits within `timeout` and
/// succeeds; otherwise why not. A program still running then is killed.
fn output_within(program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} did not answer"));
            }
            Err(e) => return Err(format!("{program}: {e}")),
        }
    };
    if !status.success() {
        return Err(format!("{program} failed ({status})"));
    }
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout
            .read_to_string(&mut out)
            .map_err(|e| format!("{program}: {e}"))?;
    }
    Ok(out)
}

/// Starts a program for a tap or hold, to run on its own; `failed` if it
/// could not be started.
///
/// As a systemd service, nexusd runs sandboxed: a read-only system, no GPU,
/// a short device list. A program started directly would inherit all of
/// that, so a GUI app would fail. Under systemd it is started with
/// `systemd-run --user` instead, which asks the user's service manager to
/// run it as its own unit, outside this sandbox, as if from the launcher.
///
/// With `literal`, the arguments are data from outside (a feed's link),
/// never to be expanded: the service manager expands `${VAR}` in a
/// command it runs, so under systemd each `$` is written `$$`.
fn launch(argv: &[String], literal: bool, failed: OnFail) {
    let systemd = systemd_unit().is_some();
    start(
        &command_line(argv, false, systemd, literal),
        systemd,
        failed,
    );
}

/// Runs a command line on its own, and calls `failed` if the program it is
/// for could not be started, which is one of two things:
///
/// - `argv` itself cannot be run (no such program, not executable);
/// - with `handoff`, `argv` is `systemd-run`, which only hands the program
///   over and exits at once: with success even if the program then fails or
///   is still running, and with an error when it could not start it (no
///   such program, no service manager to ask).
///
/// A program that starts and then ends with an error is not a failure to
/// start: many launchers do that with the app up. It is only logged, where
/// it can be seen (not after a handoff).
fn start(argv: &[String], handoff: bool, failed: OnFail) {
    let Some((program, args)) = argv.split_first() else {
        eprintln!("nexusd: tap action: no program to start");
        return failed();
    };
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if handoff {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn();
    let child = match spawned {
        Ok(child) => child,
        Err(e) => {
            eprintln!("nexusd: tap action: cannot start {program}: {e}");
            return failed();
        }
    };
    // Reap it when it exits, so it does not linger as a zombie.
    let program = program.clone();
    let reaper = thread::Builder::new()
        .name("launched".into())
        .spawn(move || match child.wait_with_output() {
            Ok(out) if out.status.success() => {}
            Ok(out) if handoff => {
                let why = String::from_utf8_lossy(&out.stderr);
                eprintln!("nexusd: tap action: cannot start it: {}", why.trim());
                failed();
            }
            Ok(out) => eprintln!("nexusd: tap action: {program} ended with {}", out.status),
            Err(e) => eprintln!("nexusd: tap action: {program}: {e}"),
        });
    if let Err(e) = reaper {
        eprintln!("nexusd: tap action: cannot start a thread: {e}");
    }
}

/// Runs a slider's command and returns once it has finished, which is how
/// a slider paces itself.
fn run_slider(argv: &[String]) {
    let argv = command_line(argv, true, systemd_unit().is_some(), false);
    let Some((program, args)) = argv.split_first() else {
        return;
    };
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(e) = status {
        eprintln!("nexusd: slider: cannot run {program}: {e}");
    }
}

/// The program and arguments that run `argv`: `argv` itself, or, under
/// systemd, `systemd-run` asked to run it. No shell either way.
fn command_line(argv: &[String], wait: bool, systemd: bool, literal: bool) -> Vec<String> {
    if !systemd || argv.is_empty() {
        return argv.to_vec();
    }
    let mut out: Vec<String> = ["systemd-run", "--user", "--collect", "--quiet"]
        .map(String::from)
        .to_vec();
    if wait {
        out.push("--wait".into());
    }
    out.push("--".into());
    out.push(argv[0].clone());
    out.extend(argv[1..].iter().map(|a| {
        if literal {
            a.replace('$', "$$")
        } else {
            a.clone()
        }
    }));
    out
}

/// Opens a link a source gave (a news article) in the default browser,
/// if it is safe to: see `checked_link`. A refused link does not open.
fn open_link(link: &str, failed: OnFail) {
    match checked_link(link) {
        Ok(url) => launch(&link_opener(&url, std::env::consts::OS), true, failed),
        Err(why) => {
            eprintln!("nexusd: news: not opening a link that {why}");
            failed();
        }
    }
}

/// The daemon's own systemd unit, when it runs as a service; `None` when
/// started by hand. Read from its cgroup, whose last part is the unit.
pub fn systemd_unit() -> Option<String> {
    if !cfg!(target_os = "linux") || std::env::var_os("INVOCATION_ID").is_none() {
        return None;
    }
    let cgroup = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    cgroup
        .trim_end()
        .rsplit('/')
        .next()
        .filter(|unit| unit.ends_with(".service"))
        .map(str::to_string)
}

/// `~` or `~/…` at the start of a target is the home folder, so a layout
/// can open it without knowing whose it is.
fn home_relative(target: &str, home: Option<&str>) -> String {
    match (target.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{home}{rest}")
        }
        _ => target.to_string(),
    }
}

/// The command that opens a URL or file with the desktop's default app.
fn opener(target: &str) -> Vec<String> {
    let home = std::env::var("HOME").ok();
    let target = &home_relative(target, home.as_deref());
    let argv: &[&str] = if cfg!(target_os = "macos") {
        &["open"]
    } else if cfg!(target_os = "windows") {
        // `start` is a cmd built-in; the empty string is its window title.
        &["cmd", "/C", "start", ""]
    } else {
        &["xdg-open"]
    };
    argv.iter()
        .map(|s| s.to_string())
        .chain([target.to_string()])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window is this binary's `ui`, at the widget a tap named; a
    /// binary that is gone (replaced by an upgrade) falls back to `nexusd`.
    #[test]
    fn the_settings_window_opens_from_this_binary_at_the_widget() {
        let exe = std::env::current_exe().unwrap();
        let shown = exe.display().to_string();
        assert_eq!(
            settings_command(Some(&exe), Some(42)),
            [shown.as_str(), "ui", "--widget", "42"]
        );
        assert_eq!(settings_command(Some(&exe), None), [shown.as_str(), "ui"]);
        let gone = Path::new("/nonexistent/nexusd (deleted)");
        assert_eq!(settings_command(Some(gone), None), ["nexusd", "ui"]);
        assert_eq!(
            settings_command(None, Some(7)),
            ["nexusd", "ui", "--widget", "7"]
        );
    }

    #[test]
    fn under_systemd_a_link_cannot_expand_variables() {
        let argv = link_opener("https://news.example/?k=${HOME}&$USER", "linux");
        assert_eq!(command_line(&argv, false, false, true), argv, "no systemd");
        assert_eq!(
            command_line(&argv, false, true, true),
            [
                "systemd-run",
                "--user",
                "--collect",
                "--quiet",
                "--",
                "xdg-open",
                "https://news.example/?k=$${HOME}&$$USER",
            ]
        );
        // A layout's own commands are the user's: unchanged, as before.
        let run = vec!["notify-send".to_string(), "${HOME}".into()];
        assert_eq!(
            command_line(&run, true, true, false)[4..],
            ["--wait", "--", "notify-send", "${HOME}"]
        );
    }

    #[test]
    fn a_desktop_id_is_read_from_the_query() {
        let id = |s: &str| desktop_id(s);
        assert_eq!(
            id("org.gnome.Rhythmbox3.desktop\n").as_deref(),
            Some("org.gnome.Rhythmbox3.desktop")
        );
        // A list: the first. Blank lines and spaces around it are not part
        // of it.
        assert_eq!(
            id("\n  vlc.desktop;mpv.desktop;\n").as_deref(),
            Some("vlc.desktop")
        );
        assert_eq!(id("").as_deref(), None, "nothing set");
        assert_eq!(id("\n \n").as_deref(), None);
        // Never a path, an option, or anything a shell would read.
        for bad in [
            "vlc",
            ".desktop",
            "/usr/share/applications/vlc.desktop",
            "--help.desktop",
            "vlc.desktop --class=x",
            "$(reboot).desktop",
            "a b.desktop",
        ] {
            assert_eq!(id(bad), None, "{bad}");
        }
    }

    /// Stubs for the query and the launcher: `sh` is on every Unix PATH,
    /// and the stub only prints, so no player starts.
    #[cfg(unix)]
    fn stub(query: &'static [&'static str], launcher: &'static str) -> PlayerTools {
        PlayerTools { query, launcher }
    }

    #[test]
    #[cfg(unix)] // the stubs are POSIX sh, true and false
    fn the_player_is_launched_by_its_id_as_one_argument() {
        let tools = stub(&["sh", "-c", "echo 'org.gnome.Rhythmbox3.desktop'"], "sh");
        assert_eq!(
            player_command(&tools).unwrap(),
            ["sh", "org.gnome.Rhythmbox3.desktop"]
        );
    }

    #[test]
    #[cfg(unix)] // the stubs are POSIX sh, true and false
    fn no_default_player_is_an_error_to_fall_back_on() {
        // The query prints nothing, or fails.
        for query in [&["true"][..], &["false"], &["sh", "-c", "echo"]] {
            let e = player_command(&stub(query, "sh")).unwrap_err();
            assert!(
                e.contains("names no default player") || e.contains("failed"),
                "{query:?}: {e}"
            );
        }
        // It prints something that is not a desktop file id.
        let e = player_command(&stub(&["sh", "-c", "echo '; rm -rf ~'"], "sh")).unwrap_err();
        assert!(e.contains("names no default player"), "{e}");
    }

    #[test]
    #[cfg(unix)] // the stubs are POSIX sh, true and false
    fn a_missing_tool_is_an_error_to_fall_back_on() {
        let e = player_command(&stub(&["nexus-test-no-such-xdg-mime"], "sh")).unwrap_err();
        assert!(e.contains("cannot run nexus-test-no-such-xdg-mime"), "{e}");
        let e = player_command(&stub(
            &["sh", "-c", "echo vlc.desktop"],
            "nexus-test-no-such-gtk-launch",
        ))
        .unwrap_err();
        assert!(e.contains("is not installed"), "{e}");
    }

    /// Whether `start` reports that it could not: the callback is dropped
    /// uncalled once it is known that it could.
    #[cfg(unix)]
    fn cannot_start(argv: &[&str], handoff: bool) -> bool {
        let (tx, rx) = mpsc::channel();
        let argv: Vec<String> = argv.iter().map(|a| a.to_string()).collect();
        let failed = Box::new(move || {
            let _ = tx.send(());
        });
        start(&argv, handoff, failed);
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(()) => true,
            Err(mpsc::RecvTimeoutError::Disconnected) => false,
            Err(e) => panic!("{argv:?}: {e}"),
        }
    }

    #[test]
    #[cfg(unix)] // the stubs are POSIX sh, true and false
    fn only_a_program_that_cannot_start_has_failed() {
        assert!(cannot_start(&["nexus-test-no-such-program"], false));
        assert!(cannot_start(&["/nonexistent/nexus-test"], false));
        assert!(cannot_start(&[], false));
        // Started, then ended, well or badly: no failed key.
        for argv in [&["true"][..], &["false"], &["sh", "-c", "exit 3"]] {
            assert!(!cannot_start(argv, false), "{argv:?}");
        }
        // The service manager's launcher says whether it could.
        assert!(cannot_start(
            &["sh", "-c", "echo Failed to find executable >&2; exit 1"],
            true
        ));
        assert!(!cannot_start(&["true"], true));
        assert!(cannot_start(&["nexus-test-no-such-systemd-run"], true));
    }

    /// What failed goes back to the engine as it was asked for.
    #[test]
    #[cfg(unix)]
    fn a_failed_effect_goes_back_to_the_engine() {
        let (tx, rx) = mpsc::channel();
        let effects = Effects::new(tx);
        for effect in [
            Effect::Act(Action::Run(vec!["nexus-test-no-such-program".into()])),
            Effect::OpenLink("javascript:alert(1)".into()),
        ] {
            effects.carry_out(effect.clone());
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(Msg::Engine(Input::Failed(back))) => assert_eq!(back, effect),
                _ => panic!("{effect:?} was not reported"),
            }
        }
        effects.carry_out(Effect::Act(Action::Run(vec!["false".into()])));
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    }

    #[test]
    fn with_no_player_and_no_page_it_has_failed() {
        static MISSING: PlayerTools = PlayerTools {
            query: &["nexus-test-no-such-xdg-mime"],
            launcher: "sh",
        };
        let (tx, rx) = mpsc::channel();
        let failed = Box::new(move || tx.send(()).expect("the test waits"));
        open_player(&MISSING, None, failed);
        rx.recv_timeout(Duration::from_secs(5)).expect("reported");
    }

    #[test]
    fn with_no_player_the_fallback_runs_off_the_calling_thread() {
        static MISSING: PlayerTools = PlayerTools {
            query: &[
                "nexus-test-no-such-xdg-mime",
                "query",
                "default",
                "audio/mpeg",
            ],
            launcher: "sh",
        };
        let (tx, rx) = mpsc::channel();
        let caller = thread::current().id();
        open_player(
            &MISSING,
            Some(Box::new(move || {
                let _ = tx.send(thread::current().id());
            })),
            Box::new(|| panic!("the page is the answer")),
        );
        let ran_on = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the fallback ran");
        assert_ne!(ran_on, caller);
    }

    #[test]
    fn a_query_that_hangs_is_given_up_on() {
        let start = Instant::now();
        let e = output_within("sleep", &["10"], Duration::from_millis(100)).unwrap_err();
        assert!(e.contains("did not answer"), "{e}");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_leading_tilde_is_the_home_folder() {
        let home = Some("/home/u");
        assert_eq!(home_relative("~", home), "/home/u");
        assert_eq!(home_relative("~/Music", home), "/home/u/Music");
        assert_eq!(home_relative("~other", home), "~other");
        assert_eq!(home_relative("https://x.org/~a", home), "https://x.org/~a");
        assert_eq!(home_relative("~", None), "~");
    }
}
