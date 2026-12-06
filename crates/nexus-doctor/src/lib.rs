//! The checks behind `nexusctl doctor` and the settings window's
//! onboarding: everything the strip needs, in the order a problem would
//! show up. Each failure names the problem and the exact fix.

#[cfg(target_os = "linux")]
use std::path::Path;

use nexus_control::{Client, Status};
#[cfg(target_os = "linux")]
use nexus_core::trc;
use nexus_core::{tr, trn};
#[cfg(target_os = "linux")]
use nexus_device::DeviceError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ok,
    Fail,
    /// Neither: worth knowing, nothing to fix here.
    Note,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub what: String,
    pub state: State,
    pub detail: String,
    /// What to do, for a failure; may be several lines.
    pub fix: String,
}

/// Every check, in order.
pub fn run() -> Vec<Check> {
    let mut r = Report(Vec::new());
    let status = daemon(&mut r);
    device(&mut r);
    store(&mut r, status.as_ref());
    other_devices(&mut r);
    r.0
}

/// A Corsair device that is plugged in, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceLine {
    pub name: String,
    pub id: u16,
    /// What the app does with it, or will.
    pub support: String,
    /// Ready, or what blocks it.
    pub state: String,
    /// What to do about it, if anything.
    pub fix: String,
}

/// Every Corsair device plugged in. Nothing is sent to any of them.
#[cfg(target_os = "linux")]
pub fn devices() -> Vec<DeviceLine> {
    use nexus_device::catalog::{self, Support};
    use nexus_device::hidraw::{self, Missing};

    let found = hidraw::scan();
    // A device whose interfaces were all taken from the HID driver has no
    // hidraw node, so the scan cannot see it; the USB bus can.
    let hidden: Vec<DeviceLine> = catalog::PRODUCTS
        .iter()
        .filter(|p| !found.iter().any(|f| f.product == p.id))
        .filter_map(|p| {
            let missing = hidraw::missing(p.id, p.interfaces[0]);
            (missing != Missing::Unplugged).then(|| {
                let e = DeviceError::from(missing);
                DeviceLine {
                    name: p.name.into(),
                    id: p.id,
                    support: support(p.support),
                    state: blocked_state(&e),
                    fix: blocked_fix(&e, Thing::of(p.id)),
                }
            })
        })
        .collect();

    fn support(s: Support) -> String {
        match s {
            Support::Supported(what) => tr!("supported: {what}", what = what),
            Support::Planned(what) => tr!("planned: {what}", what = what),
        }
    }

    found
        .into_iter()
        .map(|f| {
            let known = catalog::product(f.product);
            // An interface the app opens that has no hidraw node.
            let blocked = known.and_then(|p| {
                p.interfaces
                    .iter()
                    .find(|i| !f.nodes.iter().any(|n| n.interface == Some(**i)))
                    .map(|i| DeviceError::from(hidraw::missing(p.id, *i)))
            });
            let name = known.map_or(f.name.clone(), |p| p.name.to_string());
            let support = known.map_or(tr!("not supported").into(), |p| support(p.support));
            let used: Vec<&nexus_device::hidraw::Node> = f
                .nodes
                .iter()
                .filter(|n| {
                    known.is_some_and(|p| n.interface.is_some_and(|i| p.interfaces.contains(&i)))
                })
                .collect();
            let others: Vec<String> = used
                .iter()
                .flat_map(|n| &n.holders)
                .filter(|(_, who)| who != "nexusd")
                .map(|(pid, who)| tr!("{program} (pid {pid})", program = who, pid = pid))
                .collect();
            let (state, fix) = if known.is_none() {
                (tr!("nothing to do").to_string(), String::new())
            } else if let Some(e) = &blocked {
                (blocked_state(e), blocked_fix(e, Thing::of(f.product)))
            } else if used.iter().any(|n| !n.access) {
                (tr!("no access").to_string(), rule_fix(rule_installed()))
            } else if !others.is_empty() {
                (
                    tr!("in use by {programs}", programs = others.join(", ")),
                    tr!("Two programs driving one device fight over it; quit the other one.")
                        .into(),
                )
            } else {
                (trc!("device state", "ready").to_string(), String::new())
            };
            DeviceLine {
                name,
                id: f.product,
                support,
                state,
                fix,
            }
        })
        .chain(hidden)
        .collect()
}

/// How `nexusctl devices` puts why a device cannot be opened.
#[cfg(target_os = "linux")]
fn blocked_state(e: &DeviceError) -> String {
    match e {
        DeviceError::InUse(holders) if holders.is_empty() => {
            tr!("in use by another program").into()
        }
        DeviceError::InUse(holders) => tr!(
            "in use by {programs}",
            programs = nexus_device::names(holders)
        ),
        DeviceError::Detached => tr!("left without its driver").into(),
        DeviceError::NotReady => trc!("device state", "starting").into(),
        DeviceError::NotFound => tr!("not plugged in").into(),
        e => e.to_string(),
    }
}

/// Which device a fix is about: the strip, or another Corsair device.
/// Each fix is written out whole for each, so a translation never has to
/// fit a name into a sentence built around it.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Strip,
    Device,
}

#[cfg(target_os = "linux")]
impl Thing {
    fn of(id: u16) -> Thing {
        if id == 0x1b8e {
            Thing::Strip
        } else {
            Thing::Device
        }
    }
}

/// What to do when `thing` (the strip) cannot be opened because another
/// program took it, or let go of it without giving it back.
///
/// The old Go Nexus Open claims the strip through usbfs, detaching the HID
/// driver with USBDEVFS_DISCONNECT, and on exit only releases the
/// interface: it never reattaches the driver (USBDEVFS_CONNECT), and the
/// kernel does not rebind by itself. So after quitting it the strip stays
/// dark until it is replugged; rebinding by hand needs root. A libusb
/// program that set auto-detach does reattach, so for other programs the
/// replug is only needed if the strip stays dark.
#[cfg(target_os = "linux")]
fn blocked_fix(e: &DeviceError, thing: Thing) -> String {
    let strip = thing == Thing::Strip;
    match e {
        DeviceError::InUse(holders) if holders.iter().any(|(_, n)| n == "nexus-open") => {
            let fix = if strip {
                tr!(
                    "The old Nexus Open has taken the strip. Quit it: click its tray icon and choose Quit.\n\
                     Then unplug the strip and plug it back in: the old app does not hand the strip back when it quits. \
                     nexusd picks it up again by itself."
                )
            } else {
                tr!(
                    "The old Nexus Open has taken the device. Quit it: click its tray icon and choose Quit.\n\
                     Then unplug the device and plug it back in: the old app does not hand the device back when it quits. \
                     nexusd picks it up again by itself."
                )
            };
            fix.into()
        }
        DeviceError::InUse(holders) if !holders.is_empty() => {
            let programs = nexus_device::names(holders);
            if strip {
                tr!(
                    "Quit {programs}. If the strip stays dark after that, unplug the strip and plug it back in. \
                     nexusd picks it up again by itself.",
                    programs = programs
                )
            } else {
                tr!(
                    "Quit {programs}. If the device stays dark after that, unplug the device and plug it back in. \
                     nexusd picks it up again by itself.",
                    programs = programs
                )
            }
        }
        DeviceError::InUse(_) => if strip {
            tr!(
                "Another program has taken the strip, but this user cannot see which; it may run \
                 as another user. Quit it (the old Nexus Open: from its tray icon).\n\
                 If the strip stays dark after that, unplug the strip and plug it back in. \
                 nexusd picks it up again by itself."
            )
        } else {
            tr!(
                "Another program has taken the device, but this user cannot see which; it may run \
                 as another user. Quit it (the old Nexus Open: from its tray icon).\n\
                 If the device stays dark after that, unplug the device and plug it back in. \
                 nexusd picks it up again by itself."
            )
        }
        .into(),
        DeviceError::Detached => if strip {
            tr!(
                "Unplug the strip and plug it back in; nexusd picks it up again by itself.\n\
                 A program that used it, such as the old Nexus Open, let go without \
                 giving it back to its driver."
            )
        } else {
            tr!(
                "Unplug the device and plug it back in; nexusd picks it up again by itself.\n\
                 A program that used it, such as the old Nexus Open, let go without \
                 giving it back to its driver."
            )
        }
        .into(),
        DeviceError::NotReady => if strip {
            tr!(
                "Normal for a few seconds after the strip is plugged in or the computer wakes.\n\
                 If it lasts, unplug the strip and plug it back in."
            )
        } else {
            tr!(
                "Normal for a few seconds after the device is plugged in or the computer wakes.\n\
                 If it lasts, unplug the device and plug it back in."
            )
        }
        .into(),
        _ => String::new(),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn devices() -> Vec<DeviceLine> {
    Vec::new()
}

/// Corsair devices other than the strip: a note, since none is needed
/// for the strip and their support is still to come.
fn other_devices(r: &mut Report) {
    let others: Vec<DeviceLine> = devices().into_iter().filter(|d| d.id != 0x1b8e).collect();
    if !others.is_empty() {
        let names: Vec<String> = others
            .iter()
            .map(|d| format!("{} ({})", d.name, d.state))
            .collect();
        r.note(
            "other devices",
            &tr!(
                "{devices}; see nexusctl devices",
                devices = names.join(", ")
            ),
        );
    }
}

/// The checks as text, the way `nexusctl doctor` prints them and "Copy
/// diagnostics" copies them.
pub fn text(checks: &[Check]) -> String {
    let mut out = String::new();
    for c in checks {
        let tag = match c.state {
            State::Ok => "ok  ",
            State::Fail => "FAIL",
            State::Note => "--  ",
        };
        out += &format!("  {tag}  {}: {}\n", c.what, c.detail);
        for line in c.fix.lines() {
            out += &format!("        {line}\n");
        }
    }
    out
}

/// What to paste into a bug report: versions, the system, and every
/// check. The home directory is shown as ~, so a report says nothing
/// about who made it. Nothing from the layout is included: it can hold
/// where the user lives.
pub fn report(checks: &[Check]) -> String {
    let mut out = format!("Nexus Open {}\n", env!("CARGO_PKG_VERSION"));
    out += &format!("System: {}\n", system());
    for var in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"] {
        if let Ok(v) = std::env::var(var) {
            out += &format!("{var}: {v}\n");
        }
    }
    out += "\n";
    out += &text(checks);
    match std::env::var("HOME") {
        Ok(home) if home.len() > 1 => out.replace(&home, "~"),
        _ => out,
    }
}

/// The OS by name and the kernel, where they can be read.
fn system() -> String {
    #[cfg(target_os = "linux")]
    {
        let name = std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|t| {
                t.lines()
                    .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                    .map(|v| v.trim_matches('"').to_string())
            })
            .unwrap_or_else(|| "Linux".into());
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        return format!("{name}, kernel {}", kernel.trim());
    }
    #[allow(unreachable_code)]
    std::env::consts::OS.to_string()
}

struct Report(Vec<Check>);

impl Report {
    fn push(&mut self, what: &str, state: State, detail: &str, fix: &str) {
        self.0.push(Check {
            what: what.into(),
            state,
            detail: detail.into(),
            fix: fix.into(),
        });
    }

    fn ok(&mut self, what: &str, detail: &str) {
        self.push(what, State::Ok, detail, "");
    }

    fn fail(&mut self, what: &str, detail: &str, fix: &str) {
        self.push(what, State::Fail, detail, fix);
    }

    fn note(&mut self, what: &str, detail: &str) {
        self.push(what, State::Note, detail, "");
    }
}

fn daemon(r: &mut Report) -> Option<Status> {
    let status = Client::connect()
        .ok()
        .and_then(|mut c| c.request("status").ok()?.ok())
        .and_then(|data| serde_json::from_value::<Status>(data).ok());
    match &status {
        Some(s) => {
            r.ok(
                "daemon",
                &tr!(
                    "nexusd {version} running (pid {pid})",
                    version = s.version,
                    pid = s.pid
                ),
            );
            match &s.device_error {
                None => r.ok("daemon device", tr!("connected and showing frames")),
                Some(why) => r.note("daemon device", why),
            }
        }
        None => r.fail("daemon", tr!("nexusd is not running"), &start_fix()),
    }
    status
}

/// How to start the daemon: through its service where one is installed,
/// since a daemon started by hand stops with the terminal.
fn start_fix() -> String {
    #[cfg(target_os = "linux")]
    {
        let user_units = std::env::var_os("HOME")
            .map(|h| Path::new(&h).join(".config/systemd/user/nexusd.service"));
        let installed = user_units.is_some_and(|p| p.exists())
            || Path::new("/usr/lib/systemd/user/nexusd.service").exists();
        if installed {
            return tr!("Start its service: systemctl --user start nexusd\n\
                        Why it stopped: journalctl --user -u nexusd -e")
            .into();
        }
    }
    tr!("Start it with: nexusd run").into()
}

#[cfg(target_os = "linux")]
fn device(r: &mut Report) {
    use std::fs::OpenOptions;

    for rule in [
        "/usr/lib/udev/rules.d/99-corsair-nexus.rules",
        "/etc/udev/rules.d/99-corsair-nexus.rules",
    ] {
        if Path::new(rule).exists() {
            r.fail(
                "old udev rule",
                &tr!("{rule} is installed", rule = rule),
                &tr!(
                    "It sorts after 73-seat-late.rules, so it never grants access. Remove it:\n\
                     sudo rm {rule} && sudo udevadm control --reload",
                    rule = rule
                ),
            );
        }
    }

    let node = match nexus_device::hidraw::locate() {
        Ok(node) => {
            r.ok(
                "device",
                &tr!("iCUE Nexus found at {path}", path = node.display()),
            );
            node
        }
        Err(DeviceError::NotFound) => {
            r.fail(
                "device",
                tr!("no iCUE Nexus found"),
                tr!("Check it is plugged in. `lsusb | grep 1b1c:1b8e` should list it."),
            );
            return;
        }
        Err(e) => {
            r.fail("device", &e.to_string(), &blocked_fix(&e, Thing::Strip));
            return;
        }
    };

    match OpenOptions::new().read(true).write(true).open(&node) {
        Ok(_) => r.ok("access", tr!("this user can open the device")),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            r.fail(
                "access",
                tr!("permission denied"),
                &rule_fix(rule_installed()),
            );
        }
        Err(e) => r.fail("access", &e.to_string(), ""),
    }

    let holders = nexus_device::hidraw::holders(&node);
    let others: Vec<&(u32, String)> = holders
        .iter()
        .filter(|(_, name)| name != "nexusd")
        .collect();
    if others.is_empty() {
        let detail = if holders.is_empty() {
            tr!("no process has it open").to_string()
        } else {
            tr!("held by nexusd only").to_string()
        };
        r.ok("holders", &detail);
    } else {
        let list: Vec<String> = others
            .iter()
            .map(|(pid, n)| tr!("{program} (pid {pid})", program = n, pid = pid))
            .collect();
        let fix = if others.iter().any(|(_, n)| n == "nexus-open") {
            tr!(
                "The old Nexus Open service is running and fights over the device:\n\
                 systemctl --user disable --now nexus-open"
            )
        } else {
            tr!("Stop the other program so only nexusd draws on the strip.")
        };
        r.fail(
            "holders",
            &tr!("also open in {programs}", programs = list.join(", ")),
            fix,
        );
    }
}

/// The rule's file names: the packaged one, and the wider one a source
/// checkout installs by hand (`packaging/udev/70-nexus.rules`).
#[cfg(target_os = "linux")]
const RULES: [&str; 2] = ["70-nexus-open.rules", "70-nexus.rules"];

/// Whether a udev rule that grants access to the strip is installed.
#[cfg(target_os = "linux")]
fn rule_installed() -> bool {
    rule_installed_in(&[
        Path::new("/etc/udev/rules.d"),
        Path::new("/usr/lib/udev/rules.d"),
        Path::new("/lib/udev/rules.d"),
    ])
}

#[cfg(target_os = "linux")]
fn rule_installed_in(dirs: &[&Path]) -> bool {
    dirs.iter()
        .any(|d| RULES.iter().any(|rule| d.join(rule).exists()))
}

/// Where a copy of the rule waits to be installed: the tarball's
/// install.sh leaves one in the user's data folder.
#[cfg(target_os = "linux")]
fn rule_copy() -> Option<std::path::PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))?;
    Some(data.join("nexusd").join(RULES[0])).filter(|p| p.exists())
}

/// What to do when the strip cannot be opened for lack of permission.
#[cfg(target_os = "linux")]
fn rule_fix(installed: bool) -> String {
    rule_fix_with(installed, rule_copy().as_deref())
}

#[cfg(target_os = "linux")]
fn rule_fix_with(installed: bool, copy: Option<&Path>) -> String {
    let apply = "sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw";
    if installed {
        return tr!(
            "The udev rule is installed but not applied to this device yet.\n\
             Unplug the Nexus and plug it back in, or apply it now:\n\
             {apply}",
            apply = apply
        );
    }
    match copy {
        Some(copy) => tr!(
            "Install the udev rule that came with Nexus Open, then apply it:\n\
             sudo install -m 644 {rule} /etc/udev/rules.d/\n\
             {apply}",
            rule = copy.display(),
            apply = apply
        ),
        None => tr!(
            "The udev rule is missing. Reinstalling the Nexus Open package puts it back.\n\
             From a source checkout, install it and apply it:\n\
             sudo install -m 644 packaging/udev/70-nexus-open.rules /etc/udev/rules.d/\n\
             {apply}",
            apply = apply
        ),
    }
}

#[cfg(not(target_os = "linux"))]
fn device(r: &mut Report) {
    r.note(
        "device",
        tr!("device checks are not implemented on this OS yet"),
    );
}

fn store(r: &mut Report, status: Option<&Status>) {
    match status {
        Some(s) => match &s.store_error {
            None => r.ok(
                "store",
                // Both forms say "pages", as the doctor always has, "1 pages"
                // included: English output is kept exactly as it was.
                &trn!(
                    "{path} (layout \"{layout}\", {pages} pages)",
                    "{path} (layout \"{layout}\", {pages} pages)",
                    s.pages.len(),
                    path = &s.store_path,
                    layout = &s.layout,
                    pages = s.pages.len()
                ),
            ),
            Some(e) => r.fail(
                "store",
                &tr!("{path} cannot be used", path = s.store_path),
                &tr!(
                    "{error}\nThe strip shows the default layout and changes are not saved until this is fixed.",
                    error = e
                ),
            ),
        },
        None => match nexus_control::default_store_path() {
            Some(path) if path.exists() => r.note(
                "store",
                &tr!("{path} exists; start nexusd to check it", path = path.display()),
            ),
            Some(path) => r.note(
                "store",
                &tr!(
                    "{path} does not exist yet; nexusd creates it on first start",
                    path = path.display()
                ),
            ),
            None => r.fail("store", tr!("cannot find the user's state directory"), ""),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_lists_each_check_with_its_fix_indented() {
        let checks = [
            Check {
                what: "daemon".into(),
                state: State::Ok,
                detail: "running".into(),
                fix: String::new(),
            },
            Check {
                what: "access".into(),
                state: State::Fail,
                detail: "permission denied".into(),
                fix: "Unplug it.\nPlug it back in.".into(),
            },
        ];
        assert_eq!(
            text(&checks),
            "  ok    daemon: running\n  FAIL  access: permission denied\n        Unplug it.\n        Plug it back in.\n"
        );
    }

    /// The old app never gives the strip back to its driver, so quitting
    /// it is not enough: the fix must say to replug.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_strip_taken_by_the_old_app_needs_a_replug_after_quitting_it() {
        let old = DeviceError::InUse(vec![(42, "nexus-open".into())]);
        let fix = blocked_fix(&old, Thing::Strip);
        assert!(fix.contains("tray icon"), "{fix}");
        assert!(
            fix.contains("Then unplug the strip and plug it back in"),
            "{fix}"
        );
        let left = blocked_fix(&DeviceError::Detached, Thing::Strip);
        assert!(
            left.starts_with("Unplug the strip and plug it back in"),
            "{left}"
        );
        let unseen = blocked_fix(&DeviceError::InUse(vec![]), Thing::Strip);
        assert!(unseen.contains("cannot see which"), "{unseen}");
        assert_eq!(blocked_state(&old), "in use by nexus-open (pid 42)");
    }

    /// Both rule names count as installed, and the fix names a file that
    /// exists: the tarball's copy when there is one.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_rule_fix_names_the_rule_that_can_be_installed() {
        let dir = std::env::temp_dir().join(format!("nexus-doctor-rules-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!rule_installed_in(&[&dir]));
        for rule in RULES {
            std::fs::write(dir.join(rule), "").unwrap();
            assert!(rule_installed_in(&[&dir]), "{rule}");
            std::fs::remove_file(dir.join(rule)).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();

        let applied = rule_fix_with(true, None);
        assert!(applied.contains("Unplug the Nexus"), "{applied}");
        assert!(
            applied.contains("udevadm trigger --subsystem-match=hidraw"),
            "{applied}"
        );
        let copy = Path::new("/home/u/.local/share/nexusd/70-nexus-open.rules");
        let tarball = rule_fix_with(false, Some(copy));
        assert!(
            tarball.contains("sudo install -m 644 /home/u/.local/share/nexusd/70-nexus-open.rules /etc/udev/rules.d/"),
            "{tarball}"
        );
        let missing = rule_fix_with(false, None);
        assert!(
            missing.contains("Reinstalling the Nexus Open package"),
            "{missing}"
        );
        assert!(
            missing.contains("packaging/udev/70-nexus-open.rules"),
            "{missing}"
        );
    }

    #[test]
    fn the_report_hides_the_home_directory() {
        let Ok(home) = std::env::var("HOME") else {
            return;
        };
        let checks = [Check {
            what: "store".into(),
            state: State::Ok,
            detail: format!("{home}/.local/state/nexusd/nexusd.db"),
            fix: String::new(),
        }];
        let r = report(&checks);
        assert!(r.contains("~/.local/state/nexusd/nexusd.db"), "{r}");
        assert!(!r.contains(&home));
    }
}

#[cfg(test)]
mod troubleshooting {
    /// Every check the doctor can report has a section in the
    /// troubleshooting page, named after it.
    #[test]
    fn every_check_has_a_section() {
        // A Windows checkout may have CRLF line endings.
        let page = include_str!("../../../docs/TROUBLESHOOTING.md").replace("\r\n", "\n");
        // Whitespace flattened: rustfmt may put a check's name on the line
        // after `r.note(`.
        let source = include_str!("lib.rs")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( \"", "(\"");
        let mut names: Vec<&str> = Vec::new();
        for call in [r#"r.ok(""#, r#"r.fail(""#, r#"r.note(""#, r#"what: ""#] {
            for part in source.split(call).skip(1) {
                let name = &part[..part.find('"').unwrap()];
                // Skip this test's own patterns and the unit test's data.
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        for name in names {
            assert!(
                page.contains(&format!("\n## {name}\n")),
                "docs/TROUBLESHOOTING.md has no section for `{name}`"
            );
        }
    }
}
