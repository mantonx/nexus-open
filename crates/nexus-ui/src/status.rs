//! The header's status chip: what is wrong, if anything, said plainly,
//! with buttons that fix it. The cause comes from the daemon (why it has
//! no strip) and the doctor's checks; a shell command is only ever an
//! extra detail for those who want it.
//!
//! "Start the service" and "Open the log" run `systemctl` and
//! `journalctl` on the user's `nexusd.service`; a start first clears a
//! failed state (`reset-failed`), which is what stops systemd from
//! starting a service that failed too often. When starting it fails
//! twice, the window offers to run the daemon itself for the session
//! (`here`), and to report the problem with the diagnostics. The commands are built
//! here, apart from running them, so tests check what would run; and
//! `NEXUS_UI_SERVICE_STUB` (for the capture rig and tests only) puts a
//! harmless program in front of them, so a test never touches the real
//! service.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nexus_control::{DeviceProblem, Status};
use nexus_core::{tr, trn};
use nexus_doctor::{Check, State};

/// The service's unit.
pub const UNIT: &str = "nexusd.service";
/// Test-only: a program run with the real command as its arguments, in
/// place of the command.
pub const STUB_ENV: &str = "NEXUS_UI_SERVICE_STUB";
/// Test-only: pretend the daemon reports this about the strip
/// (`in-use`, `old-app`, `detached`, `unplugged`, `no-access`).
pub const FAKE_DEVICE_ENV: &str = "NEXUS_UI_FAKE_DEVICE";

/// What the chip and its panel show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// "ok", "note" (works, worth knowing), "app" (the app cannot show
    /// the layout on the strip: a state to fix, not a reading, so never
    /// amber), "stopped", "starting", or "failed" (a try to start it
    /// failed: the one real fault, shown critical).
    pub tone: &'static str,
    /// What the chip's icon means: "ok", "info", "plug", "busy", "lock",
    /// "save", "power", "wait" or "fail".
    pub icon: &'static str,
    /// The chip's words.
    pub chip: String,
    pub headline: String,
    pub body: String,
    /// What can be done, in the order shown, the first the main one:
    /// "start", "retry", "run-here", "report" or "log". The banner and the
    /// chip's popover show the same, in this order. There is no "Try
    /// again" for the strip: the service retries it by itself (every
    /// second at most) and the window follows within a second, so such a
    /// button would do nothing.
    pub actions: Vec<&'static str>,
    /// The daemon runs as this window's child: the banner says so even
    /// while the pictures are live.
    pub here: bool,
    /// The strip is not showing this layout, though the service runs: the
    /// pictures are dimmed and the banner says why. Editing still works.
    pub away: bool,
    /// The banner under the header, when there is one: its first line and
    /// what follows it. Empty when all is well.
    pub banner: String,
    pub banner_body: String,
    /// What the checks found, in words, when there is no banner to say
    /// it; may be empty.
    pub detail: String,
    /// The fix as terminal commands, for those who use one: what each
    /// does, and the command, one per line. Only the ones that fit this
    /// state; none when the window has nothing to add.
    pub commands: Vec<(String, String)>,
    /// While the service cannot take an edit: the inspector's one line
    /// naming the lock, and what a click on a locked page is told. Empty
    /// while editing works.
    pub lock: String,
    pub hint: String,
}

/// One service state's names, said the same wherever the window shows
/// the state: the chip, the banner's heading (and the popover's, without a
/// banner), the inspector's lock line, and the hint a click on a locked
/// page gets. Every view of the service takes its words from one of the
/// constants below, never its own, so the places cannot drift apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Names {
    pub chip: &'static str,
    pub heading: &'static str,
    pub lock: &'static str,
    pub hint: &'static str,
}

pub const STOPPED_NAMES: Names = Names {
    chip: tr!("Not running"),
    heading: tr!("The service is not running"),
    lock: tr!("Locked: the service is not running."),
    hint: tr!("Start the service to edit"),
};
pub const STARTING_NAMES: Names = Names {
    chip: tr!("Starting…"),
    heading: tr!("The service is starting"),
    lock: tr!("Locked: the service is starting."),
    hint: tr!("Editing opens once the service answers"),
};
pub const DID_NOT_START_NAMES: Names = Names {
    chip: tr!("Did not start"),
    heading: tr!("The service did not start"),
    lock: tr!("Locked: the service did not start."),
    hint: tr!("Try again to edit"),
};
pub const NOT_ANSWERING_NAMES: Names = Names {
    chip: tr!("Not answering"),
    heading: tr!("The service is not answering"),
    lock: tr!("Locked: the service is not answering."),
    hint: tr!("Restart the service to edit"),
};
pub const FAILED_TWICE_NAMES: Names = Names {
    chip: tr!("Failed to start"),
    heading: tr!("The service failed to start, twice"),
    lock: tr!("Locked: the service failed to start."),
    hint: tr!("Run it from this window to edit"),
};
pub const DID_NOT_RUN_NAMES: Names = Names {
    chip: tr!("Did not run"),
    heading: tr!("The service did not run from this window, either"),
    lock: tr!("Locked: the service did not run from this window."),
    hint: tr!("Report the problem; editing needs the service"),
};
pub const RUNNING_HERE_NAMES: Names = Names {
    chip: tr!("Running here"),
    heading: tr!("Running here, from this window, for now"),
    lock: "",
    hint: "",
};
/// Said once when the service answers again after being down a while:
/// the state it is back to, in the words the chip used for its absence.
pub const BACK: &str = tr!("The service is running again");

/// The view's words for a service state, all from its one set of names.
fn named(mut v: View, n: Names) -> View {
    v.chip = n.chip.into();
    v.headline = n.heading.into();
    v.banner = n.heading.into();
    v.lock = n.lock.into();
    v.hint = n.hint.into();
    v
}

/// A command to type, and what it does.
fn command(does: &str, line: &str) -> (String, String) {
    (does.into(), line.into())
}

/// The commands in a doctor's fix, which mixes words and commands: each
/// command, with the words that introduce it ("…, then apply it:") or
/// that lead it ("Start it: …"). The words alone are said elsewhere.
fn commands_in(fix: &str) -> Vec<(String, String)> {
    let is_command = |l: &str| {
        ["sudo ", "systemctl ", "journalctl ", "nexusd", "nexusctl "]
            .iter()
            .any(|c| l.starts_with(c))
    };
    let mut out = Vec::new();
    let mut lead = "";
    for line in fix.lines().map(str::trim) {
        if is_command(line) {
            out.push(command(lead, line));
            lead = "";
        } else if let Some((does, cmd)) = line.split_once(": ").filter(|(_, c)| is_command(c)) {
            out.push(command(does, cmd));
            lead = "";
        } else {
            lead = line.strip_suffix(':').unwrap_or("");
        }
    }
    out
}

const RESET: &str = "systemctl --user reset-failed nexusd";
const START: &str = "systemctl --user start nexusd";
const RESTART: &str = "systemctl --user restart nexusd";
const JOURNAL: &str = "journalctl --user -u nexusd -e";

/// Not running, and it has not failed: start it, and read why it stopped.
fn stopped_commands(installed: bool) -> Vec<(String, String)> {
    if installed {
        vec![
            command(tr!("Start it"), START),
            command(tr!("Why it stopped"), JOURNAL),
        ]
    } else {
        vec![command(tr!("Start it"), "nexusd run")]
    }
}

/// A start that failed: clear the failure, start it, read why.
pub fn failed_commands(installed: bool) -> Vec<(String, String)> {
    if installed {
        vec![
            command(tr!("Clear the failure"), RESET),
            command(tr!("Start it"), START),
            command(tr!("Why it stopped"), JOURNAL),
        ]
    } else {
        stopped_commands(false)
    }
}

/// It runs, but does not answer: restart it, and read what it last did.
fn stuck_commands(installed: bool) -> Vec<(String, String)> {
    if installed {
        vec![
            command(tr!("Restart it"), RESTART),
            command(tr!("What it last did"), JOURNAL),
        ]
    } else {
        stopped_commands(false)
    }
}

/// The status for the chip. `status` is the daemon's latest answer, or
/// `None` while it cannot be reached; `checks` are the doctor's.
pub fn view(status: Option<&Status>, checks: &[Check]) -> View {
    let failed: Vec<&Check> = checks.iter().filter(|c| c.state == State::Fail).collect();
    let fix_of = |what: &str| {
        failed
            .iter()
            .find(|c| c.what == what)
            .map(|c| c.fix.clone())
            .unwrap_or_default()
    };
    let Some(status) = status else {
        return named(
            View {
                tone: "stopped",
                icon: "power",
                body: STOPPED.into(),
                actions: vec!["start", "log"],
                banner_body: STOPPED.into(),
                commands: stopped_commands(installed()),
                ..View::default()
            },
            STOPPED_NAMES,
        );
    };
    if let Some(e) = &status.store_error {
        return View {
            tone: "app",
            icon: "save",
            chip: tr!("Cannot save").into(),
            headline: tr!("Changes cannot be saved").into(),
            body: tr!(
                "The strip shows the default layout, and nothing changed here is kept, because the file that holds your layouts cannot be used: {e}. The log may say more.",
                e = e
            ),
            actions: vec!["log"],
            commands: commands_in(&fix_of("store")),
            ..View::default()
        };
    }
    let problem = fake_device().unwrap_or_else(|| device_problem(status));
    let Some(problem) = problem else {
        let others: Vec<String> = failed
            .iter()
            .map(|c| tr!("{what}: {detail}", what = c.what, detail = c.detail))
            .collect();
        if !others.is_empty() {
            return View {
                tone: "note",
                icon: "info",
                chip: tr!("Strip connected").into(),
                headline: tr!("The strip is working").into(),
                body: tr!("It shows your layout and follows every change here. One check found something worth fixing; the details are below.").into(),
                detail: others.join("\n"),
                ..View::default()
            };
        }
        return View {
            tone: "ok",
            icon: "ok",
            chip: tr!("Strip connected").into(),
            headline: tr!("The strip is working").into(),
            body: tr!("It shows your layout and follows every change made here at once.").into(),
            ..View::default()
        };
    };
    device_view(&problem, &fix_of("device"))
}

/// Why the daemon has no strip, by its id.
///
/// Compatibility: a daemon older than the id sends only its English
/// words. The window and the daemon ship in one package, and an upgrade
/// restarts the service, but a daemon started by hand (`nexusd run` in a
/// terminal), or one the restart missed, keeps running the old version
/// beside a new window, which talks to whatever answers. So when the id
/// is absent, or one this version does not know, the words are read as
/// the id they stand for, here and nowhere else. This can go once no
/// daemon a window may meet lacks the id.
fn device_problem(status: &Status) -> Option<DeviceProblem> {
    match (&status.device_problem, &status.device_error) {
        (Some(DeviceProblem::Unknown) | None, Some(why)) => Some(from_words(why)),
        (problem, _) => problem.clone(),
    }
}

/// The id an older daemon's words stand for: its `DeviceError` text, or
/// its `--no-device` reason. Words it does not recognise are shown as
/// they are.
fn from_words(why: &str) -> DeviceProblem {
    if why.contains("--no-device") {
        DeviceProblem::NoDevice
    } else if let Some(who) = why.strip_prefix("the strip is in use by ") {
        DeviceProblem::InUse {
            holders: holders_in(who.trim()),
        }
    } else if why.contains("left without its driver") {
        DeviceProblem::Detached
    } else if why.contains("not there yet") {
        DeviceProblem::NotReady
    } else if why.contains("no permission") {
        DeviceProblem::PermissionDenied {
            path: String::new(),
        }
    } else if why.contains("no iCUE Nexus found") || why.contains("unplugged") {
        DeviceProblem::NotFound
    } else {
        DeviceProblem::Other { detail: why.into() }
    }
}

/// "steam (pid 4242), obs (pid 7)" as its processes; none for "another
/// program; …", which names none.
fn holders_in(who: &str) -> Vec<(u32, String)> {
    if who.starts_with("another program") {
        return Vec::new();
    }
    who.split(", ")
        .map(|h| {
            let (name, pid) = h.split_once(" (pid").unwrap_or((h, ""));
            let pid = pid.trim().trim_end_matches(')').trim().parse().unwrap_or(0);
            (pid, name.trim().to_string())
        })
        .collect()
}

/// Why the daemon has no strip, in plain words.
fn device_view(problem: &DeviceProblem, fix: &str) -> View {
    let warn = |icon: &'static str, chip: &str, headline: &str, body: String| View {
        tone: "app",
        icon,
        chip: chip.into(),
        headline: headline.into(),
        banner: headline.into(),
        banner_body: tr!(
            "{body} {still_editable}",
            body = body,
            still_editable = STILL_EDITABLE
        ),
        body,
        away: true,
        commands: commands_in(fix),
        ..View::default()
    };
    match problem {
        DeviceProblem::NoDevice => View {
            tone: "note",
            icon: "info",
            chip: tr!("Running, no strip").into(),
            headline: tr!("Running without the strip").into(),
            body: tr!("The service was started for testing and leaves the strip alone. Everything here works; the pictures come from the service.").into(),
            ..View::default()
        },
        DeviceProblem::InUse { holders } if holders.is_empty() => warn(
            "busy",
            tr!("Strip in use"),
            tr!("Another program is using the strip"),
            tr!("Quit it (an older Nexus Open: from its tray icon) and Nexus Open takes the strip back by itself. If the strip stays dark after that, unplug it and plug it back in.").into(),
        ),
        DeviceProblem::InUse { holders }
            if holders.iter().any(|(_, n)| n.contains("nexus-open")) =>
        {
            warn(
                "busy",
                tr!("Strip in use"),
                tr!("The old Nexus Open app has the strip"),
                tr!("Quit it from its tray icon, then unplug the strip and plug it back in: the old app does not hand it back by itself. Nexus Open picks it up as soon as it is free.").into(),
            )
        }
        DeviceProblem::InUse { holders } => {
            let (name, count) = programs(holders);
            warn(
                "busy",
                tr!("Strip in use"),
                &trn!(
                    "{name} is using the strip",
                    "{name} are using the strip",
                    count,
                    name = &name
                ),
                tr!(
                    "Quit {name} and Nexus Open takes the strip back by itself. If the strip stays dark after that, unplug it and plug it back in.",
                    name = name
                ),
            )
        }
        DeviceProblem::Detached => warn(
            "plug",
            tr!("Replug the strip"),
            tr!("The strip needs to be plugged in again"),
            tr!("A program that used it let go without handing it back. Unplug the strip and plug it back in; Nexus Open picks it up by itself.").into(),
        ),
        DeviceProblem::NotReady => View {
            tone: "note",
            icon: "wait",
            chip: tr!("Starting").into(),
            headline: tr!("The strip is getting ready").into(),
            body: tr!("It was just plugged in, or the computer just woke. It shows your layout in a few seconds.").into(),
            ..View::default()
        },
        DeviceProblem::PermissionDenied { .. } => warn(
            "lock",
            tr!("No access"),
            tr!("Nexus Open may not use the strip"),
            tr!("The rule that lets it reach the strip is missing. Reinstalling Nexus Open puts it back; then unplug the strip and plug it back in.").into(),
        ),
        DeviceProblem::NotFound | DeviceProblem::Disconnected => warn(
            "plug",
            tr!("No strip"),
            tr!("The strip is not plugged in"),
            tr!("Plug in the iCUE Nexus. Nexus Open finds it by itself and shows your layout.")
                .into(),
        ),
        // Nothing to do but wait, or read the log: said in the problem's
        // own words.
        DeviceProblem::NotYet
        | DeviceProblem::Unsupported
        | DeviceProblem::Io { .. }
        | DeviceProblem::Other { .. }
        | DeviceProblem::Unknown => {
            let mut v = warn(
                "plug",
                tr!("Strip problem"),
                tr!("The strip cannot be used"),
                tr!(
                    "{body}. Nexus Open keeps trying by itself; the log may say more.",
                    body = sentence(&problem.words())
                ),
            );
            v.actions = vec!["log"];
            v
        }
    }
}

/// Words that start a sentence, with a capital.
fn sentence(words: &str) -> String {
    let mut body = words.to_string();
    if let Some(first) = body.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    body
}

/// steam and obs, holding the strip, as "Steam and OBS".
/// The programs holding the strip as people know them, each once ("Steam
/// and OBS"), and how many they are, for the verb: two processes of one
/// program are one program.
fn programs(holders: &[(u32, String)]) -> (String, usize) {
    let mut names: Vec<String> = Vec::new();
    for name in holders
        .iter()
        .map(|(_, name)| name.trim())
        .filter(|n| !n.is_empty())
        .map(known_name)
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let text = match names.as_slice() {
        [] => tr!("Another program").into(),
        [one] => one.clone(),
        [rest @ .., last] => tr!("{rest} and {last}", rest = rest.join(", "), last = last),
    };
    (text, names.len().max(1))
}

/// A process name as people know the program: "steam" is "Steam".
fn known_name(process: &str) -> String {
    match process.to_ascii_lowercase().as_str() {
        "icue" | "icue.exe" => "iCUE".into(),
        "obs" => "OBS".into(),
        "openrgb" => "OpenRGB".into(),
        "steamwebhelper" | "steam" => "Steam".into(),
        _ => {
            let mut c = process.chars();
            c.next()
                .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
        }
    }
}

/// Test-only: the device state to pretend, from `NEXUS_UI_FAKE_DEVICE`.
/// `Some(None)` pretends the strip is connected ("connected", for product
/// screenshots taken with a `--no-device` daemon); `Some(Some(problem))`
/// pretends a problem; `None` uses what the daemon reports.
fn fake_device() -> Option<Option<DeviceProblem>> {
    let v = std::env::var(FAKE_DEVICE_ENV).ok()?;
    fake_device_from(&v)
}

fn fake_device_from(v: &str) -> Option<Option<DeviceProblem>> {
    let holder = |pid, name: &str| DeviceProblem::InUse {
        holders: vec![(pid, name.into())],
    };
    Some(Some(match v {
        "connected" => return Some(None),
        "in-use" => holder(4242, "steam"),
        "old-app" => holder(1700, "nexus-open"),
        "detached" => DeviceProblem::Detached,
        "unplugged" => DeviceProblem::NotFound,
        "no-access" => DeviceProblem::PermissionDenied {
            path: "/dev/hidraw3".into(),
        },
        _ => return None,
    }))
}

/// Whether the service is installed for this user, as the doctor checks.
pub fn installed() -> bool {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let user = home.map(|h| h.join(".config/systemd/user").join(UNIT));
    user.is_some_and(|p| p.exists())
        || ["/usr/lib/systemd/user", "/etc/systemd/user"]
            .iter()
            .any(|d| Path::new(d).join(UNIT).exists())
}

/// What "Start the service" runs: the service when it is installed, else
/// this program's own daemon, in the background.
pub fn start_command(installed: bool, exe: &Path) -> Vec<String> {
    if installed {
        ["systemctl", "--user", "start", UNIT]
            .map(String::from)
            .to_vec()
    } else {
        vec![exe.display().to_string(), "run".into()]
    }
}

/// What "Restart the service" runs: a service that runs but does not
/// answer is stopped and started again.
pub fn restart_command() -> Vec<String> {
    ["systemctl", "--user", "restart", UNIT]
        .map(String::from)
        .to_vec()
}

/// "Restart the service": only for the installed service; the answer
/// says why not otherwise.
pub fn restart() -> Result<(), String> {
    if !installed() {
        return Err(
            tr!("It was not started as a service, so it cannot be restarted from here.").into(),
        );
    }
    let argv = stubbed(restart_command(), stub());
    let out = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| could_not_run(&e))?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() {
            tr!("The system gave no reason.").into()
        } else {
            tr!("The system said: {why}", why = why)
        })
    }
}

/// What clears the service's failed state before a start: systemd will
/// not start a service again that failed too often until it is cleared.
pub fn reset_command() -> Vec<String> {
    ["systemctl", "--user", "reset-failed", UNIT]
        .map(String::from)
        .to_vec()
}

/// What "Open the log" runs: the service's recent log, as text.
pub fn log_command() -> Vec<String> {
    [
        "journalctl",
        "--user",
        "-u",
        UNIT,
        "-n",
        "200",
        "--no-pager",
        "-o",
        "short",
    ]
    .map(String::from)
    .to_vec()
}

/// `argv` behind the stub, if one is set.
pub fn stubbed(argv: Vec<String>, stub: Option<String>) -> Vec<String> {
    match stub {
        Some(stub) if !stub.is_empty() => std::iter::once(stub).chain(argv).collect(),
        _ => argv,
    }
}

fn stub() -> Option<String> {
    std::env::var(STUB_ENV).ok()
}

/// Starts the daemon. Blocks until `systemctl` answers (a few seconds at
/// most); a daemon started directly is left running in the background.
/// Returns what went wrong, if anything.
pub fn start() -> Result<(), String> {
    let installed = installed();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if installed {
        // Its answer does not matter: a service that has not failed has
        // nothing to clear, and the start says what is wrong.
        let reset = stubbed(reset_command(), stub());
        let _ = Command::new(&reset[0])
            .args(&reset[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let argv = stubbed(start_command(installed, &exe), stub());
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if !installed && std::env::var_os(STUB_ENV).is_none() {
        return cmd.spawn().map(drop).map_err(|e| could_not_run(&e));
    }
    let out = cmd.output().map_err(|e| could_not_run(&e))?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() {
            tr!("The system gave no reason.").into()
        } else {
            tr!("The system said: {why}", why = why)
        })
    }
}

/// The service's recent log, or why there is none, and what the daemon
/// run from this window wrote, if it ran.
pub fn log() -> String {
    let service = service_log();
    let here = crate::here::output();
    if here.is_empty() {
        service
    } else {
        tr!(
            "{service}\n\nRun from this window:\n{here}",
            service = service,
            here = here
        )
    }
}

fn service_log() -> String {
    let argv = stubbed(log_command(), stub());
    match Command::new(&argv[0]).args(&argv[1..]).output() {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if text.is_empty() || text.starts_with("-- No entries --") {
                tr!("The service has not written anything to its log yet.").into()
            } else {
                text
            }
        }
        Ok(out) => tr!(
            "The log could not be read: {why}",
            why = String::from_utf8_lossy(&out.stderr).trim()
        ),
        Err(e) => tr!("The log could not be read: {why}", why = e),
    }
}

/// Why the command that starts the service did not run, in plain words.
fn could_not_run(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => {
            tr!("The program that starts it was not found on this computer.").into()
        }
        std::io::ErrorKind::PermissionDenied => {
            tr!("This computer did not allow the program that starts it to run.").into()
        }
        _ => tr!("The program that starts it did not run: {why}.", why = e),
    }
}

/// The stopped view after a try to start it failed: the one real fault
/// here, so it is shown critical, chip and banner alike, with the reason.
/// `tries` is how many tries have failed: after the first, Try again;
/// after more, starting it again is not the way forward, so the window
/// offers to run it itself and to report the problem.
pub fn did_not_start(v: View, why: &str, tries: u32) -> View {
    let commands = failed_commands(installed());
    failed(v, DID_NOT_START_NAMES, why, tries, commands)
}

/// A start that ran, but the service has not answered since: not the
/// same story as one that did not start, so not the same words, and the
/// way forward is a restart, where the service can be restarted.
pub fn not_answering(v: View, tries: u32) -> View {
    stuck(v, tries, installed())
}

fn stuck(v: View, tries: u32, installed: bool) -> View {
    let mut v = failed(
        v,
        NOT_ANSWERING_NAMES,
        tr!("It started, but has not answered since."),
        tries,
        stuck_commands(installed),
    );
    if tries < 2 && installed {
        v.body = tr!("It started, but has not answered since. Restarting it often helps. Your layouts are safe.").into();
        v.banner_body = v.body.clone();
        v.actions = vec!["restart", "log"];
    }
    v
}

fn failed(v: View, names: Names, why: &str, tries: u32, commands: Vec<(String, String)>) -> View {
    let mut v = if tries < 2 {
        let mut v = named(v, names);
        v.body = tr!("{why} Your layouts are safe.", why = why);
        v.actions = vec!["retry", "log"];
        v
    } else {
        // Trying again is not the way forward any more: the heading says
        // so, and the words say what is.
        let mut v = named(v, FAILED_TWICE_NAMES);
        v.body = tr!("This window can run it for now, until you quit it. Report the problem too, so it can be fixed.").into();
        v.actions = vec!["run-here", "report", "log"];
        v
    };
    v.tone = "failed";
    v.icon = "fail";
    v.banner_body = v.body.clone();
    v.commands = commands;
    v
}

/// The words a refused run from the window leads with: what happened,
/// why, and what to do instead, before anything else is said.
pub const REFUSED: &str = tr!(
    "This window did not run it: the service is still running, and two would fight over the strip. Restart the service instead."
);

/// The daemon run from this window stopped, or could not start: the end
/// of what the window can do. What is left is the report.
pub fn here_failed(v: View, why: &str) -> View {
    let mut v = if why == crate::here::STILL_RUNNING {
        // Refused, not failed: the service is there, it does not answer.
        // Two would fight over the strip, so the way forward is a restart.
        let mut v = named(v, NOT_ANSWERING_NAMES);
        v.body = REFUSED.into();
        v.actions = vec!["restart", "report", "log"];
        v.commands = stuck_commands(installed());
        v
    } else {
        let mut v = named(v, DID_NOT_RUN_NAMES);
        v.body = tr!("{why} Report the problem, so it can be fixed.", why = why);
        v.actions = vec!["report", "log"];
        // In a terminal, its own words say why it stops.
        v.commands = vec![command(
            tr!("Run it here, to see why it stops"),
            "nexusd run",
        )];
        v
    };
    v.tone = "failed";
    v.icon = "fail";
    v.banner_body = v.body.clone();
    v
}

/// The service answers, and it is the daemon this window runs: the strip
/// works, for as long as the window does. Said in a banner, as the pictures
/// are live.
pub fn from_window(mut v: View) -> View {
    let note = tr!(
        "The strip works until you quit the window; closed to the tray, it keeps running. Report the problem, so the service can be fixed."
    );
    v.here = true;
    if v.away {
        // The strip's own problem leads; this is said after it.
        v.body = tr!("{why} This window runs the service for now.", why = v.body);
        v.banner_body = tr!(
            "{why} This window runs the service for now.",
            why = v.banner_body
        );
    } else {
        // The chip's words open the banner's heading: one name for it,
        // short enough for the chip's slot.
        v = named(v, RUNNING_HERE_NAMES);
        v.tone = "note";
        v.icon = "info";
        v.body = note.into();
        v.banner_body = note.into();
    }
    v.actions = vec!["report", "log"];
    v
}

/// The stopped view while a try to start it is under way: never the same
/// as stopped, so a press of Start or Try again always shows it was heard.
/// The chip says "Starting…"; the banner says what it waits for, with a
/// moving mark instead of a button, as there is nothing to press.
pub fn starting(v: View) -> View {
    let mut v = named(v, STARTING_NAMES);
    v.tone = "starting";
    v.icon = "wait";
    v.body = tr!("This takes a few seconds. Nothing here can be changed until it answers.").into();
    v.banner_body = v.body.clone();
    v.actions = Vec::new();
    // It is being started: nothing to type meanwhile.
    v.commands = Vec::new();
    v
}

/// Report the problem: the project's page for a new issue, in the
/// browser, opened through the same checked opener as Help (or the stub,
/// in the rig). The window copies the diagnostics as it does this.
pub fn report() -> Result<(), String> {
    let url = report_address();
    if let Some(stub) = stub().filter(|s| !s.is_empty()) {
        let checked = nexus_control::links::checked_link(&url).map_err(String::from)?;
        let argv = stubbed(
            nexus_control::links::link_opener(&checked, std::env::consts::OS),
            Some(stub),
        );
        return Command::new(&argv[0])
            .args(&argv[1..])
            .status()
            .map(drop)
            .map_err(|e| e.to_string());
    }
    nexus_control::links::open(&url)
}

/// Where a problem is reported.
pub fn report_address() -> String {
    format!("{}/issues/new", env!("CARGO_PKG_REPOSITORY"))
}

/// What a start that ran but has not answered is recorded as (shown by
/// `not_answering`, never as a reason of its own).
pub const NO_ANSWER: &str = "no answer";

/// The stopped service, in the popover.
const STOPPED: &str = tr!("Nothing here can be changed until it runs. Your layouts are safe.");

/// Said with every state where the strip is not showing the layout but the
/// service runs.
const STILL_EDITABLE: &str = tr!("You can keep editing meanwhile.");

#[cfg(test)]
mod tests {
    use super::*;

    fn status(device_error: Option<&str>) -> Status {
        Status {
            version: "0.1.0".into(),
            pid: 1,
            device_error: device_error.map(String::from),
            device_problem: None,
            page: "Home".into(),
            pages: vec!["Home".into()],
            layout: "Main".into(),
            store_path: "/tmp/x.db".into(),
            store_error: None,
            takeover: None,
            alarm: None,
            alarms: Vec::new(),
            revision: 1,
        }
    }

    #[test]
    fn a_stopped_daemon_offers_to_start_it() {
        let v = view(None, &[]);
        assert_eq!(v.tone, "stopped");
        assert_eq!(v.actions, ["start", "log"]);
        assert!(!v.body.contains("systemctl"), "{}", v.body);
    }

    #[test]
    fn a_strip_in_use_names_the_program_in_plain_words() {
        let v = view(
            Some(&status(Some("the strip is in use by steam (pid 4242)"))),
            &[],
        );
        assert_eq!(v.chip, "Strip in use");
        assert_eq!(v.headline, "Steam is using the strip");
        assert!(
            v.away && v.actions.is_empty(),
            "dimmed, with nothing to press"
        );
        assert!(v.banner_body.contains("keep editing"), "{}", v.banner_body);
        let old = view(
            Some(&status(Some("the strip is in use by nexus-open (pid 9)"))),
            &[],
        );
        assert!(old.body.contains("unplug the strip"), "{}", old.body);
        assert_eq!(
            programs(&holders_in("a (pid 1), b (pid 2), c (pid 3)")),
            ("A, B and C".into(), 3)
        );
        // Two processes of one program are one program; two programs
        // take the plural.
        assert_eq!(
            programs(&holders_in("steam (pid 1), steamwebhelper (pid 2)")),
            ("Steam".into(), 1)
        );
        let two = view(
            Some(&status(Some(
                "the strip is in use by steam (pid 1), obs (pid 2)",
            ))),
            &[],
        );
        assert_eq!(two.headline, "Steam and OBS are using the strip");
    }

    #[test]
    fn a_strip_left_without_its_driver_asks_for_a_replug() {
        let v = view(
            Some(&status(Some(
                "the strip was left without its driver by another program; unplug it and plug it back in",
            ))),
            &[],
        );
        assert_eq!(v.chip, "Replug the strip");
        assert!(v.body.starts_with("A program that used it"));
    }

    #[test]
    fn app_states_are_never_amber_and_a_failed_start_is_critical() {
        for why in [
            "the strip is in use by steam (pid 4242)",
            "no iCUE Nexus found; is it plugged in?",
            "no permission to open /dev/hidraw3",
        ] {
            let v = view(Some(&status(Some(why))), &[]);
            assert_eq!(v.tone, "app", "{why}");
        }
        assert_eq!(view(Some(&status(Some("no permission"))), &[]).icon, "lock");
        let failed = did_not_start(view(None, &[]), "No reason.", 1);
        assert_eq!((failed.tone, failed.icon), ("failed", "fail"));
        assert_eq!(failed.actions, ["retry", "log"]);
        let starting = starting(view(None, &[]));
        assert_eq!(starting.tone, "starting");
        assert_ne!(starting.chip, view(None, &[]).chip);
        assert!(
            starting.actions.is_empty(),
            "nothing to press twice while it starts"
        );
        // "Starting…" is the chip's alone.
        for words in [
            &starting.headline,
            &starting.body,
            &starting.banner,
            &starting.banner_body,
        ] {
            assert!(!words.contains("Starting"), "{words}");
        }
    }

    /// The way forward never needs a terminal: Try again once; after
    /// that, run it from this window, or report it.
    #[test]
    fn a_start_that_keeps_failing_offers_a_way_without_a_terminal() {
        let once = stuck(view(None, &[]), 1, false);
        assert_eq!(once.actions[0], "retry");
        // Installed, a stuck service is restarted, and that leads.
        let stuck_once = stuck(view(None, &[]), 1, true);
        assert_eq!(stuck_once.actions, ["restart", "log"]);
        let twice = not_answering(view(None, &[]), 2);
        assert_eq!(twice.actions, ["run-here", "report", "log"]);
        assert!(twice.body.contains("run it for now"), "{}", twice.body);
        assert_ne!(
            once.headline, twice.headline,
            "the heading says it failed again"
        );
        let refused = here_failed(view(None, &[]), crate::here::STILL_RUNNING);
        assert_eq!(
            refused.chip, "Not answering",
            "the chip and the heading agree"
        );
        assert_eq!(refused.actions, ["restart", "report", "log"]);
        assert!(!refused.body.contains("second one"), "{}", refused.body);
        let again = did_not_start(view(None, &[]), "No reason.", 3);
        assert_eq!(again.actions[0], "run-here");
        let gone = here_failed(view(None, &[]), "It stopped.");
        assert_eq!(gone.actions, ["report", "log"]);
        assert_eq!(gone.body.matches("Report the problem").count(), 1);
        let stopped = view(None, &[]);
        let wait = starting(view(None, &[]));
        let here = from_window(view(Some(&status(None)), &[]));
        for v in [
            &once,
            &stuck_once,
            &twice,
            &again,
            &gone,
            &refused,
            &stopped,
            &wait,
            &here,
        ] {
            assert_eq!(v.body, v.banner_body, "one story");
            assert_eq!(v.headline, v.banner, "one heading");
            // Two short lines at most, at about 70 characters each.
            assert!(v.body.chars().count() <= 140, "{}", v.body);
            for word in ["systemctl", "journalctl", "terminal"] {
                assert!(!v.body.contains(word), "{}", v.body);
            }
        }
        // One state, one name: chip, heading, lock line and hint all come
        // from one set of names, and a refusal says it was one.
        for (v, n) in [
            (&stopped, STOPPED_NAMES),
            (&wait, STARTING_NAMES),
            (&once, NOT_ANSWERING_NAMES),
            (&stuck_once, NOT_ANSWERING_NAMES),
            (&refused, NOT_ANSWERING_NAMES),
            (&twice, FAILED_TWICE_NAMES),
            (&again, FAILED_TWICE_NAMES),
            (&gone, DID_NOT_RUN_NAMES),
            (&here, RUNNING_HERE_NAMES),
        ] {
            assert_eq!(
                (
                    v.chip.as_str(),
                    v.headline.as_str(),
                    v.lock.as_str(),
                    v.hint.as_str()
                ),
                (n.chip, n.heading, n.lock, n.hint),
            );
        }
        assert!(refused.body.starts_with("This window did not run it"));
        for n in [
            STOPPED_NAMES,
            STARTING_NAMES,
            DID_NOT_START_NAMES,
            NOT_ANSWERING_NAMES,
            FAILED_TWICE_NAMES,
            DID_NOT_RUN_NAMES,
        ] {
            // The lock line names the state the heading does.
            let state = n.heading.trim_start_matches("The service ");
            assert!(n.lock.contains(state.split(',').next().unwrap()), "{n:?}");
        }
        // Each state its own commands, or none.
        assert_eq!(
            failed_commands(true)[0],
            command("Clear the failure", RESET)
        );
        assert_eq!(stuck_commands(true)[0].1, RESTART);
        assert!(here.commands.is_empty(), "nothing to type while it runs");
        assert!(wait.commands.is_empty());
        assert_ne!(refused.commands, gone.commands);
        assert_ne!(
            stuck_once.commands,
            did_not_start(view(None, &[]), "No reason.", 1).commands
        );
        assert!(report_address().ends_with("/issues/new"));
        assert!(nexus_control::links::checked_link(&report_address()).is_ok());
    }

    #[test]
    fn running_from_the_window_says_so_with_live_pictures() {
        let v = from_window(view(Some(&status(None)), &[]));
        assert!(v.here && !v.away);
        assert_eq!(v.tone, "note");
        assert!(
            v.banner_body.contains("until you quit the window"),
            "{}",
            v.banner_body
        );
        assert_eq!(v.actions, ["report", "log"]);
        let away = from_window(view(
            Some(&status(Some("no iCUE Nexus found; is it plugged in?"))),
            &[],
        ));
        assert_eq!(away.chip, "No strip", "the strip's own problem leads");
        assert!(away.here && away.banner_body.contains("This window runs the service"));
    }

    /// A status from this daemon: the id, and its English log words.
    fn status_of(problem: DeviceProblem, words: &str) -> Status {
        Status {
            device_problem: Some(problem),
            ..status(Some(words))
        }
    }

    /// Every reason the daemon gives reads the same by its id as an older
    /// daemon's words for it do: the id path changes nothing shown.
    #[test]
    fn each_device_problem_reads_the_same_by_its_id_as_by_its_words() {
        use nexus_device::DeviceError;
        let mut reasons: Vec<(DeviceProblem, String)> = [
            DeviceError::NotFound,
            DeviceError::NotReady,
            DeviceError::InUse(vec![]),
            DeviceError::InUse(vec![(4242, "steam".into())]),
            DeviceError::InUse(vec![(1700, "nexus-open".into())]),
            DeviceError::InUse(vec![(1, "a".into()), (2, "obs".into()), (3, "icue".into())]),
            DeviceError::Detached,
            DeviceError::PermissionDenied("/dev/hidraw3".into()),
            DeviceError::Disconnected,
            DeviceError::Unsupported,
            DeviceError::Io(std::io::Error::other("broken pipe")),
        ]
        .iter()
        .map(|e| (DeviceProblem::from(e), e.to_string()))
        .collect();
        reasons.push((
            DeviceProblem::NoDevice,
            "the strip is not used: started with --no-device".into(),
        ));
        reasons.push((DeviceProblem::NotYet, "not connected yet".into()));
        for (problem, words) in reasons {
            let by_words = view(Some(&status(Some(&words))), &[]);
            let by_id = view(Some(&status_of(problem.clone(), &words)), &[]);
            assert_eq!(by_id, by_words, "{problem:?}");
        }
    }

    /// The id decides, whatever the words say.
    #[test]
    fn the_id_decides_not_the_words() {
        let steam = DeviceProblem::InUse {
            holders: vec![(4242, "steam".into())],
        };
        let v = view(Some(&status_of(steam, "no iCUE Nexus found")), &[]);
        assert_eq!(v.chip, "Strip in use");
        assert_eq!(v.headline, "Steam is using the strip");
        let v = view(
            Some(&status_of(
                DeviceProblem::NotFound,
                "the strip is in use by steam (pid 4242)",
            )),
            &[],
        );
        assert_eq!(v.chip, "No strip");
        let v = view(Some(&status_of(DeviceProblem::NoDevice, "")), &[]);
        assert_eq!(v.chip, "Running, no strip");
        let v = view(
            Some(&status_of(
                DeviceProblem::Io {
                    detail: "broken pipe".into(),
                },
                "something else",
            )),
            &[],
        );
        assert_eq!(v.chip, "Strip problem");
        assert!(
            v.body.starts_with("Device I/O error: broken pipe. "),
            "{}",
            v.body
        );
    }

    /// An id this version does not know, from a newer daemon: the words
    /// it sent with it are read as before.
    #[test]
    fn an_unknown_id_is_read_by_its_words() {
        let v = view(
            Some(&status_of(
                DeviceProblem::Unknown,
                "the strip is in use by steam (pid 4242)",
            )),
            &[],
        );
        assert_eq!(v.headline, "Steam is using the strip");
        let v = view(
            Some(&status_of(DeviceProblem::Unknown, "the strip is on fire")),
            &[],
        );
        assert_eq!(v.chip, "Strip problem");
        assert!(v.body.starts_with("The strip is on fire. "), "{}", v.body);
    }

    #[test]
    fn a_pretend_connected_strip_hides_the_no_device_state() {
        assert_eq!(fake_device_from("connected"), Some(None));
        assert_eq!(fake_device_from("bogus"), None);
        assert!(matches!(fake_device_from("in-use"), Some(Some(_))));
    }

    #[test]
    fn running_without_the_strip_reads_as_a_state() {
        let v = view(Some(&status(Some("started with --no-device"))), &[]);
        assert_eq!(v.chip, "Running, no strip");
        assert_eq!(v.tone, "note");
    }

    #[test]
    fn all_well_is_quiet() {
        let v = view(Some(&status(None)), &[]);
        assert_eq!(v.tone, "ok");
        assert_eq!(v.chip, "Strip connected");
        assert!(v.actions.is_empty() && !v.away && v.banner.is_empty());
    }

    #[test]
    fn no_shell_command_is_ever_the_body() {
        for why in [
            "no iCUE Nexus found; is it plugged in?",
            "no permission to open /dev/hidraw3; install packaging/udev/70-nexus.rules",
            "the strip is in use by another program; `nexusctl doctor` names it",
        ] {
            let v = view(Some(&status(Some(why))), &[]);
            for word in ["sudo", "systemctl", "nexusctl", "udevadm", "`"] {
                assert!(!v.body.contains(word), "{why}: {}", v.body);
            }
        }
    }

    #[test]
    fn the_fixes_run_the_users_service_and_can_be_stubbed() {
        let exe = Path::new("/usr/bin/nexusd");
        assert_eq!(
            start_command(true, exe),
            ["systemctl", "--user", "start", "nexusd.service"]
        );
        assert_eq!(start_command(false, exe), ["/usr/bin/nexusd", "run"]);
        assert_eq!(
            reset_command(),
            ["systemctl", "--user", "reset-failed", "nexusd.service"]
        );
        assert_eq!(
            log_command()[..4],
            ["journalctl", "--user", "-u", "nexusd.service"]
        );
        assert_eq!(
            stubbed(
                vec!["systemctl".into(), "--user".into()],
                Some("/tmp/stub".into())
            ),
            ["/tmp/stub", "systemctl", "--user"]
        );
        assert_eq!(stubbed(vec!["a".into()], None), ["a"]);
    }
}
