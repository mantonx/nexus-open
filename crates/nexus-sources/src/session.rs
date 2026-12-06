//! Whether anyone is at the screen: the session's lock, the machine's
//! sleep and the displays' power, for the strip to follow
//! (`nexus_core::engine::Input::Presence`).
//!
//! On Linux it is put together from standard interfaces, each optional:
//!
//! - logind, on the system bus: the user's display session's
//!   `LockedHint`, which KDE, GNOME and most lockers set, and the
//!   machine's `PrepareForSleep`. A delay inhibitor is held so the strip is
//!   drawn dark before the machine sleeps; it is let go once that frame is
//!   out, and taken again on waking.
//! - The desktop's screen saver, on the session bus: `ActiveChanged` from
//!   `org.freedesktop.ScreenSaver` (KDE and others) or
//!   `org.gnome.ScreenSaver`, for a locker that leaves `LockedHint` alone.
//! - DRM's connectors in sysfs: whether any connected display is lit.
//!   Every desktop and driver reports it there the same way, and no
//!   desktop-neutral bus interface does.
//!
//! Whatever is missing is left out. With none of it the strip simply never
//! locks or darkens, as before. Other systems have none of it yet.

use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

pub use nexus_core::engine::Presence;

/// A change in whether anyone is at the screen.
#[derive(Debug)]
pub struct Change {
    pub presence: Presence,
    /// The machine has just woken: the strip may be coming back from a
    /// reset, so it is worth looking for it often.
    pub woke: bool,
    /// Set when the machine is about to sleep. Send on it (or drop it)
    /// once the strip shows `presence`; sleep waits for that, for a moment
    /// at most.
    pub ready: Option<Sender<()>>,
}

/// Starts watching the session, telling `tell` the presence at once and
/// at every change. Stops when `tell` returns false.
pub fn spawn(tell: impl FnMut(Change) -> bool + Send + 'static) {
    #[cfg(target_os = "linux")]
    linux::spawn(tell);
    #[cfg(not(target_os = "linux"))]
    drop(tell);
}

/// What is known, from each place it comes from.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct State {
    /// logind's `LockedHint` for the user's display session.
    locked_hint: bool,
    /// The desktop's screen saver is up; it locks with it.
    saver: bool,
    /// Between `PrepareForSleep(true)` and `PrepareForSleep(false)`.
    sleeping: bool,
    /// The connected displays are all off ([`Displays`]).
    displays_off: bool,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl State {
    /// Locked if either says so: a locker may set only one. Dark while
    /// the machine sleeps or the displays are off.
    fn presence(&self) -> Presence {
        Presence {
            locked: self.locked_hint || self.saver,
            dark: self.sleeping || self.displays_off,
        }
    }
}

/// Reads in a row that must find every display off before the strip goes
/// dark: a mode change (a game going full screen) turns a display off for
/// a moment, and the strip should not blink with it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const OFF_READS: u32 = 2;

/// Whether the displays count as off, from one read after another.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Default)]
struct Displays {
    off_reads: u32,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl Displays {
    /// Takes one read ([`displays_off`]). Off once `OFF_READS` reads in a
    /// row found them off; on at the first read that finds one lit, or
    /// none connected.
    fn read(&mut self, off: Option<bool>) -> bool {
        self.off_reads = match off {
            Some(true) => self.off_reads.saturating_add(1),
            _ => 0,
        };
        self.off_reads >= OFF_READS
    }
}

/// Whether every connected display is off, from DRM's connectors under
/// `drm` (`/sys/class/drm`). A connector is lit when it is connected,
/// enabled and its DPMS reads "On". `None` when no display is connected
/// (a headless machine, a driver without DRM connectors): nothing is
/// known, which counts as on.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn displays_off(drm: &Path) -> Option<bool> {
    let read = |path: &Path| fs::read_to_string(path).ok().map(|s| s.trim().to_string());
    let mut connected = 0;
    for entry in fs::read_dir(drm).ok()?.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        // Connectors are card<N>-<type>-<n>; card<N> and renderD<N> are not.
        if !(name.starts_with("card") && name.contains('-')) {
            continue;
        }
        let dir = entry.path();
        if read(&dir.join("status")).as_deref() != Some("connected") {
            continue;
        }
        connected += 1;
        if read(&dir.join("enabled")).as_deref() == Some("enabled")
            && read(&dir.join("dpms")).as_deref() == Some("On")
        {
            return Some(false);
        }
    }
    (connected > 0).then_some(true)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    use std::thread;
    use std::time::{Duration, Instant};

    use zbus::blocking::{Connection, MessageIterator, fdo::DBusProxy};
    use zbus::zvariant::{OwnedFd, OwnedObjectPath, OwnedValue};
    use zbus::{MatchRule, message::Type};

    use super::{Change, Displays, State, displays_off};

    const LOGIN: &str = "org.freedesktop.login1";
    const LOGIN_PATH: &str = "/org/freedesktop/login1";
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    const SESSION: &str = "org.freedesktop.login1.Session";
    const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
    /// Where each desktop's screen saver answers `GetActive`.
    const SAVERS: [(&str, &str); 3] = [
        ("org.freedesktop.ScreenSaver", "/ScreenSaver"),
        (
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
        ),
        ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
    ];
    const DRM: &str = "/sys/class/drm";
    /// How often the displays are read. Nothing announces their power on
    /// every desktop, so it is read: a few small sysfs files a second.
    const POLL: Duration = Duration::from_secs(1);
    /// The longest sleep waits for the dark frame. logind waits up to its
    /// InhibitDelayMaxSec (5 s by default) for everyone; a frame takes
    /// the strip 20 ms.
    const SLEEP_GRACE: Duration = Duration::from_secs(1);
    /// The wait before watching again after a bus went away.
    const RETRY: Duration = Duration::from_secs(5);

    enum Event {
        /// A logind session's properties changed: the one at this path.
        Properties(String),
        /// `PrepareForSleep`: true going to sleep, false waking.
        Sleep(bool),
        /// The screen saver came up (true) or went down.
        Saver(bool),
        /// A session started or ended: the display session may be another.
        Sessions,
        /// A bus listener stopped: its bus went away.
        Deaf,
    }

    pub(super) fn spawn(mut tell: impl FnMut(Change) -> bool + Send + 'static) {
        let started = thread::Builder::new()
            .name("session-source".into())
            .spawn(move || {
                let mut logged: Option<String> = None;
                loop {
                    let system = Connection::system()
                        .map_err(|e| eprintln!("nexusd: session: no system bus ({e}); the strip will not follow the lock or sleep through logind"))
                        .ok();
                    let session = Connection::session().ok();
                    match watch(system, session, Path::new(DRM), &mut tell) {
                        Ok(()) => return,
                        Err(e) => {
                            if logged.as_ref() != Some(&e) {
                                eprintln!("nexusd: session: {e}; watching again shortly");
                                logged = Some(e);
                            }
                            thread::sleep(RETRY);
                        }
                    }
                }
            });
        if let Err(e) = started {
            eprintln!("nexusd: session: cannot start ({e}); the strip will not follow the lock");
        }
    }

    /// Watches until `tell` returns false (`Ok`) or a bus listener stops
    /// (`Err`, to be started again). `system` is where logind is, and
    /// `session` the desktop's bus; either may be missing.
    pub(super) fn watch(
        system: Option<Connection>,
        session: Option<Connection>,
        drm: &Path,
        tell: &mut dyn FnMut(Change) -> bool,
    ) -> Result<(), String> {
        let (events, heard) = mpsc::channel();
        let system = system.filter(|c| match listen_system(c, events.clone()) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("nexusd: session: cannot watch logind ({e}); the lock is read from the screen saver only");
                false
            }
        });
        if let Some(c) = &session
            && let Err(e) = listen_session(c, events.clone())
        {
            eprintln!("nexusd: session: cannot watch the screen saver ({e})");
        }
        let mut own = system.as_ref().and_then(display_session);
        let mut state = State {
            locked_hint: locked_hint(system.as_ref(), own.as_ref()),
            saver: session.as_ref().is_some_and(saver_active),
            ..State::default()
        };
        let mut displays = Displays::default();
        state.displays_off = displays.read(displays_off(drm));
        let mut inhibitor = system.as_ref().and_then(inhibit);
        let mut told = state.presence();
        if !tell(Change {
            presence: told,
            woke: false,
            ready: None,
        }) {
            return Ok(());
        }
        let mut next_read = Instant::now() + POLL;
        loop {
            let event = match heard
                .recv_timeout(next_read.saturating_duration_since(Instant::now()))
            {
                Ok(event) => Some(event),
                Err(RecvTimeoutError::Timeout) => None,
                // `events` is held here, so this cannot happen.
                Err(RecvTimeoutError::Disconnected) => return Err("the listeners are gone".into()),
            };
            let mut woke = false;
            let mut sleeping = None;
            match event {
                None => {
                    state.displays_off = displays.read(displays_off(drm));
                    next_read = Instant::now() + POLL;
                }
                Some(Event::Properties(path)) => {
                    if own.as_ref().is_some_and(|p| p.as_str() == path) {
                        state.locked_hint = locked_hint(system.as_ref(), own.as_ref());
                    }
                }
                Some(Event::Sessions) => {
                    own = system.as_ref().and_then(display_session);
                    state.locked_hint = locked_hint(system.as_ref(), own.as_ref());
                }
                Some(Event::Saver(active)) => state.saver = active,
                Some(Event::Sleep(true)) => {
                    state.sleeping = true;
                    sleeping = Some(mpsc::channel());
                }
                Some(Event::Sleep(false)) => {
                    state.sleeping = false;
                    woke = true;
                    if inhibitor.is_none() {
                        inhibitor = system.as_ref().and_then(inhibit);
                    }
                    state.locked_hint = locked_hint(system.as_ref(), own.as_ref());
                }
                Some(Event::Deaf) => return Err("a bus went away".into()),
            }
            let presence = state.presence();
            if presence == told && !woke && sleeping.is_none() {
                continue;
            }
            told = presence;
            let (ready, done) = sleeping.unzip();
            if !tell(Change {
                presence,
                woke,
                ready,
            }) {
                return Ok(());
            }
            if let Some(done) = done {
                // The strip is dark (or the moment is up): sleep may go on.
                let _ = done.recv_timeout(SLEEP_GRACE);
                drop(inhibitor.take());
            }
        }
    }

    /// The user's display session, as logind names it: the caller's own
    /// session, or for a service outside any, the user's graphical one.
    fn display_session(system: &Connection) -> Option<OwnedObjectPath> {
        let reply = system
            .call_method(Some(LOGIN), LOGIN_PATH, Some(MANAGER), "GetSession", &("auto",))
            .map_err(|e| eprintln!("nexusd: session: logind has no session for this user ({e}); the lock is read from the screen saver only"))
            .ok()?;
        reply.body().deserialize().ok()
    }

    fn locked_hint(system: Option<&Connection>, session: Option<&OwnedObjectPath>) -> bool {
        let (Some(system), Some(session)) = (system, session) else {
            return false;
        };
        system
            .call_method(
                Some(LOGIN),
                session.as_str(),
                Some(PROPERTIES),
                "Get",
                &(SESSION, "LockedHint"),
            )
            .ok()
            .and_then(|reply| reply.body().deserialize::<OwnedValue>().ok())
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(false)
    }

    fn saver_active(session: &Connection) -> bool {
        SAVERS.iter().any(|(name, path)| {
            session
                .call_method(Some(*name), *path, Some(*name), "GetActive", &())
                .ok()
                .and_then(|reply| reply.body().deserialize::<bool>().ok())
                .unwrap_or(false)
        })
    }

    /// Asks logind to hold sleep back until the strip is dark. Holding the
    /// returned descriptor holds it; closing it lets sleep go on.
    fn inhibit(system: &Connection) -> Option<OwnedFd> {
        use nexus_core::tr;
        // Translators: why Nexus Open delays sleep, as the desktop lists it.
        let why = tr!("Draws the strip dark before the machine sleeps");
        system
            .call_method(
                Some(LOGIN),
                LOGIN_PATH,
                Some(MANAGER),
                "Inhibit",
                &("sleep", "Nexus Open", why, "delay"),
            )
            .and_then(|reply| reply.body().deserialize::<OwnedFd>())
            .map_err(|e| eprintln!("nexusd: session: cannot delay sleep ({e}); the strip may keep its picture while the machine sleeps"))
            .ok()
    }

    fn listen_system(system: &Connection, events: Sender<Event>) -> zbus::Result<()> {
        let rules = [
            MatchRule::builder()
                .msg_type(Type::Signal)
                .sender(LOGIN)?
                .interface(PROPERTIES)?
                .member("PropertiesChanged")?
                .arg(0, SESSION)?
                .build(),
            MatchRule::builder()
                .msg_type(Type::Signal)
                .sender(LOGIN)?
                .interface(MANAGER)?
                .build(),
        ];
        listen(
            system,
            &rules,
            "session-logind",
            events,
            |member, path, message| match member {
                "PropertiesChanged" => Some(Event::Properties(path.to_string())),
                "PrepareForSleep" => message.body().deserialize().ok().map(Event::Sleep),
                "SessionNew" | "SessionRemoved" => Some(Event::Sessions),
                _ => None,
            },
        )
    }

    fn listen_session(session: &Connection, events: Sender<Event>) -> zbus::Result<()> {
        let mut rules = Vec::new();
        for interface in ["org.freedesktop.ScreenSaver", "org.gnome.ScreenSaver"] {
            rules.push(
                MatchRule::builder()
                    .msg_type(Type::Signal)
                    .interface(interface)?
                    .member("ActiveChanged")?
                    .build(),
            );
        }
        listen(
            session,
            &rules,
            "session-saver",
            events,
            |member, _, message| {
                (member == "ActiveChanged")
                    .then(|| message.body().deserialize().ok().map(Event::Saver))
                    .flatten()
            },
        )
    }

    /// Adds `rules` on `conn` and passes what `read` makes of each signal
    /// to `events`, from a thread of its own; `Event::Deaf` when the bus
    /// goes away.
    fn listen(
        conn: &Connection,
        rules: &[MatchRule<'static>],
        name: &str,
        events: Sender<Event>,
        read: fn(&str, &str, &zbus::Message) -> Option<Event>,
    ) -> zbus::Result<()> {
        let bus = DBusProxy::new(conn)?;
        for rule in rules {
            bus.add_match_rule(rule.clone())?;
        }
        let messages = MessageIterator::from(conn);
        thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _deaf = Deaf(events.clone());
                for message in messages.flatten() {
                    let header = message.header();
                    if header.message_type() != Type::Signal {
                        continue;
                    }
                    let (Some(member), Some(path)) = (header.member(), header.path()) else {
                        continue;
                    };
                    if let Some(event) = read(member.as_str(), path.as_str(), &message)
                        && events.send(event).is_err()
                    {
                        return;
                    }
                }
            })
            .map_err(|e| zbus::Error::Failure(e.to_string()))?;
        Ok(())
    }

    /// Says `Event::Deaf` however a listener stops.
    struct Deaf(Sender<Event>);

    impl Drop for Deaf {
        fn drop(&mut self) {
            let _ = self.0.send(Event::Deaf);
        }
    }

    #[cfg(test)]
    mod tests {
        //! Against a private dbus-daemon started here, with a stand-in
        //! logind and screen saver on it: never the user's buses.

        use std::collections::HashMap;
        use std::io::Read;
        use std::path::PathBuf;
        use std::process::{Child, Command, Stdio};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::Receiver;

        use super::*;
        use crate::session::Presence;
        use crate::session::tests::{Sysfs, connector};

        struct Bus {
            child: Child,
            address: String,
            dir: PathBuf,
        }

        impl Drop for Bus {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
                let _ = std::fs::remove_dir_all(&self.dir);
            }
        }

        /// A bus of our own: no service activation, nothing else on it.
        fn private_bus(name: &str) -> Option<Bus> {
            let dir =
                std::env::temp_dir().join(format!("nexus-session-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).ok()?;
            let config = dir.join("bus.conf");
            std::fs::write(
                &config,
                format!(
                    r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir={}</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>"#,
                    dir.display()
                ),
            )
            .ok()?;
            let mut child = match Command::new("dbus-daemon")
                .arg(format!("--config-file={}", config.display()))
                .args(["--nofork", "--print-address=1"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    eprintln!("no dbus-daemon ({e}); the bus test is skipped");
                    return None;
                }
            };
            let mut out = child.stdout.take()?;
            let mut address = String::new();
            let mut byte = [0u8];
            while out.read(&mut byte).ok()? == 1 && byte[0] != b'\n' {
                address.push(byte[0] as char);
            }
            Some(Bus {
                child,
                address,
                dir,
            })
        }

        fn connect(bus: &Bus) -> Connection {
            zbus::blocking::connection::Builder::address(bus.address.as_str())
                .unwrap()
                .build()
                .unwrap()
        }

        const SESSION_PATH: &str = "/org/freedesktop/login1/session/_31";

        struct Manager {
            /// The read end of each inhibitor handed out: it reads to its
            /// end once the watcher lets go.
            held: Sender<std::io::PipeReader>,
        }

        #[zbus::interface(name = "org.freedesktop.login1.Manager")]
        impl Manager {
            fn get_session(&self, _id: &str) -> OwnedObjectPath {
                OwnedObjectPath::try_from(SESSION_PATH).unwrap()
            }

            fn inhibit(&self, what: &str, _who: &str, _why: &str, mode: &str) -> OwnedFd {
                assert_eq!((what, mode), ("sleep", "delay"));
                let (reader, writer) = std::io::pipe().unwrap();
                self.held.send(reader).unwrap();
                OwnedFd::from(std::os::fd::OwnedFd::from(writer))
            }
        }

        struct Session(Arc<AtomicBool>);

        #[zbus::interface(name = "org.freedesktop.login1.Session")]
        impl Session {
            #[zbus(property)]
            fn locked_hint(&self) -> bool {
                self.0.load(Ordering::Relaxed)
            }
        }

        fn next(changes: &Receiver<Change>) -> Change {
            changes
                .recv_timeout(Duration::from_secs(5))
                .expect("a change within 5 s")
        }

        /// The whole round on a private bus: the lock from logind and from
        /// the screen saver, the displays going off, and sleep waiting for
        /// the dark frame before letting go of the inhibitor.
        #[test]
        fn follows_the_lock_sleep_and_displays_on_a_private_bus() {
            let Some(bus) = private_bus("watch") else {
                return;
            };
            let sysfs = Sysfs::new("watch");
            connector(&sysfs.0, "card1-DP-3", "connected", "enabled", "On");

            let logind = connect(&bus);
            let locked = Arc::new(AtomicBool::new(false));
            let (held, inhibitors) = mpsc::channel();
            logind
                .object_server()
                .at(LOGIN_PATH, Manager { held })
                .unwrap();
            logind
                .object_server()
                .at(SESSION_PATH, Session(Arc::clone(&locked)))
                .unwrap();
            logind.request_name(LOGIN).unwrap();
            let desktop = connect(&bus);

            let (told, changes) = mpsc::channel();
            let (system, session, drm) = (connect(&bus), connect(&bus), sysfs.0.clone());
            thread::spawn(move || {
                let _ = watch(Some(system), Some(session), &drm, &mut |c| {
                    told.send(c).is_ok()
                });
            });
            let first = next(&changes);
            assert_eq!(first.presence, Presence::default());
            let mut inhibitor = inhibitors
                .recv_timeout(Duration::from_secs(5))
                .expect("an inhibitor is taken at once");

            // logind's hint.
            locked.store(true, Ordering::Relaxed);
            let changed: HashMap<&str, zbus::zvariant::Value> =
                HashMap::from([("LockedHint", true.into())]);
            logind
                .emit_signal(
                    None::<&str>,
                    SESSION_PATH,
                    PROPERTIES,
                    "PropertiesChanged",
                    &(SESSION, changed, Vec::<&str>::new()),
                )
                .unwrap();
            assert_eq!(
                next(&changes).presence,
                Presence {
                    locked: true,
                    dark: false
                }
            );
            locked.store(false, Ordering::Relaxed);
            let changed: HashMap<&str, zbus::zvariant::Value> =
                HashMap::from([("LockedHint", false.into())]);
            logind
                .emit_signal(
                    None::<&str>,
                    SESSION_PATH,
                    PROPERTIES,
                    "PropertiesChanged",
                    &(SESSION, changed, Vec::<&str>::new()),
                )
                .unwrap();
            assert_eq!(next(&changes).presence, Presence::default());

            // A screen saver that locks without the hint.
            desktop
                .emit_signal(
                    None::<&str>,
                    "/ScreenSaver",
                    "org.freedesktop.ScreenSaver",
                    "ActiveChanged",
                    &(true,),
                )
                .unwrap();
            assert!(next(&changes).presence.locked);
            desktop
                .emit_signal(
                    None::<&str>,
                    "/org/gnome/ScreenSaver",
                    "org.gnome.ScreenSaver",
                    "ActiveChanged",
                    &(false,),
                )
                .unwrap();
            assert!(!next(&changes).presence.locked);

            // The displays go off: dark after two reads, about 2 s.
            connector(&sysfs.0, "card1-DP-3", "connected", "enabled", "Off");
            let off = next(&changes);
            assert!(off.presence.dark && !off.presence.locked);
            connector(&sysfs.0, "card1-DP-3", "connected", "enabled", "On");
            assert!(!next(&changes).presence.dark);

            // Sleep: dark at once, and the inhibitor is held until the
            // daemon says the frame is out.
            logind
                .emit_signal(
                    None::<&str>,
                    LOGIN_PATH,
                    MANAGER,
                    "PrepareForSleep",
                    &(true,),
                )
                .unwrap();
            let asleep = next(&changes);
            assert!(asleep.presence.dark);
            let ready = asleep.ready.expect("sleep waits for the frame");
            let mut rest = Vec::new();
            ready.send(()).unwrap();
            inhibitor.read_to_end(&mut rest).unwrap();
            // Waking: lit again, woke, and the inhibitor taken again.
            logind
                .emit_signal(
                    None::<&str>,
                    LOGIN_PATH,
                    MANAGER,
                    "PrepareForSleep",
                    &(false,),
                )
                .unwrap();
            let awake = next(&changes);
            assert!(awake.woke && !awake.presence.dark && awake.ready.is_none());
            inhibitors
                .recv_timeout(Duration::from_secs(5))
                .expect("the inhibitor is taken again on waking");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A stand-in for /sys/class/drm.
    pub(super) struct Sysfs(pub PathBuf);

    impl Sysfs {
        pub(super) fn new(name: &str) -> Sysfs {
            let dir = std::env::temp_dir()
                .join(format!("nexus-session-drm-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Sysfs(dir)
        }
    }

    impl Drop for Sysfs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub(super) fn connector(drm: &Path, name: &str, status: &str, enabled: &str, dpms: &str) {
        let dir = drm.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        fs::write(dir.join("enabled"), format!("{enabled}\n")).unwrap();
        fs::write(dir.join("dpms"), format!("{dpms}\n")).unwrap();
    }

    #[test]
    fn displays_are_off_when_every_connected_one_is() {
        let sysfs = Sysfs::new("parse");
        let drm = &sysfs.0;
        // Nothing connected: nothing known, so on.
        assert_eq!(displays_off(drm), None);
        fs::create_dir_all(drm.join("card1")).unwrap();
        fs::create_dir_all(drm.join("renderD128")).unwrap();
        // An unplugged connector reads "On"; it is not a display.
        connector(drm, "card1-DP-1", "disconnected", "disabled", "On");
        assert_eq!(displays_off(drm), None);
        connector(drm, "card1-DP-3", "connected", "enabled", "On");
        assert_eq!(displays_off(drm), Some(false));
        connector(drm, "card1-HDMI-A-1", "connected", "enabled", "Off");
        assert_eq!(displays_off(drm), Some(false), "one lit is enough");
        connector(drm, "card1-DP-3", "connected", "enabled", "Off");
        assert_eq!(displays_off(drm), Some(true));
        // Turned off in the desktop's settings: not lit either.
        connector(drm, "card1-DP-3", "connected", "disabled", "On");
        assert_eq!(displays_off(drm), Some(true));
        assert_eq!(displays_off(&drm.join("missing")), None);
    }

    #[test]
    fn displays_count_as_off_only_after_two_reads() {
        let mut d = Displays::default();
        assert!(!d.read(Some(true)), "a mode change is not sleep");
        assert!(!d.read(Some(false)));
        assert!(!d.read(Some(true)));
        assert!(d.read(Some(true)));
        assert!(d.read(Some(true)));
        assert!(!d.read(None), "nothing known is on");
        assert!(!d.read(Some(true)));
        assert!(!d.read(Some(false)), "one lit wakes at once");
    }

    #[test]
    fn either_lock_locks_and_sleep_or_dark_displays_darken() {
        let away = |locked_hint, saver, sleeping, displays_off| {
            State {
                locked_hint,
                saver,
                sleeping,
                displays_off,
            }
            .presence()
        };
        assert_eq!(away(false, false, false, false), Presence::default());
        assert!(away(true, false, false, false).locked);
        assert!(away(false, true, false, false).locked);
        let p = away(false, false, true, false);
        assert!(p.dark && !p.locked);
        assert!(away(false, false, false, true).dark);
        assert_eq!(
            away(true, true, true, true),
            Presence {
                locked: true,
                dark: true
            }
        );
    }
}
