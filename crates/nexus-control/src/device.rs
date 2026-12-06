//! Why the daemon has no strip, as an id that travels with `status`.
//!
//! Clients decide what to show by the id, never by matching words, and
//! word it with [`DeviceProblem::words`]: the one place the device's
//! problems are put into words a person reads, marked for translation and
//! said in the client's own language (the daemon runs in the service's
//! locale, which need not be the window's).
//!
//! `Status::device_error` still carries the same problem as the daemon's
//! English log text (`DeviceError`'s `Display` in nexus-device), for a
//! client older than the id, which matches those words.

use nexus_core::tr;
use nexus_device::DeviceError;
use serde::{Deserialize, Deserializer, Serialize};

/// Why there is no strip. Serialized as `{"id": "in-use", "holders":
/// [[4242, "steam"]]}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "kebab-case")]
pub enum DeviceProblem {
    /// The daemon was started with `--no-device`: it leaves the strip alone.
    NoDevice,
    /// The daemon has not tried to open the strip yet.
    NotYet,
    /// No strip is plugged in.
    NotFound,
    /// Plugged in, but not ready to be opened yet, as for a moment after a
    /// replug or a resume.
    NotReady,
    /// Another program has the strip: the processes seen holding it, by
    /// pid and process name; empty when none can be seen.
    InUse { holders: Vec<(u32, String)> },
    /// A program let go of the strip without handing it back to its
    /// driver; only a replug brings it back.
    Detached,
    /// This user may not open the strip's device node, at `path`.
    PermissionDenied { path: String },
    /// The strip was unplugged while in use.
    Disconnected,
    /// This operating system has no way to talk to the strip yet.
    Unsupported,
    /// The system refused for another reason; `detail` is its own words.
    Io { detail: String },
    /// Anything else, in the daemon's words (English).
    Other { detail: String },
    /// An id this version does not know, from a newer daemon: show
    /// `device_error`'s words instead.
    #[serde(other)]
    Unknown,
}

impl From<&DeviceError> for DeviceProblem {
    fn from(e: &DeviceError) -> Self {
        match e {
            DeviceError::NotFound => DeviceProblem::NotFound,
            DeviceError::NotReady => DeviceProblem::NotReady,
            DeviceError::InUse(holders) => DeviceProblem::InUse {
                holders: holders.clone(),
            },
            DeviceError::Detached => DeviceProblem::Detached,
            DeviceError::PermissionDenied(path) => DeviceProblem::PermissionDenied {
                path: path.display().to_string(),
            },
            DeviceError::Disconnected => DeviceProblem::Disconnected,
            DeviceError::Unsupported => DeviceProblem::Unsupported,
            DeviceError::Io(e) => DeviceProblem::Io {
                detail: e.to_string(),
            },
            // A frame of the wrong size is the daemon's own fault, never a
            // reason the strip cannot be opened.
            DeviceError::BadFrame(_) => DeviceProblem::Other {
                detail: e.to_string(),
            },
        }
    }
}

impl DeviceProblem {
    /// The problem in words, as `nexusctl status`, the doctor and the
    /// window's last resort say it. In English, the same as the daemon's
    /// log line for it.
    pub fn words(&self) -> String {
        match self {
            DeviceProblem::NoDevice => {
                tr!("the strip is not used: started with --no-device").into()
            }
            DeviceProblem::NotYet => tr!("not connected yet").into(),
            DeviceProblem::NotFound => tr!("no iCUE Nexus found; is it plugged in?").into(),
            DeviceProblem::NotReady => {
                // Translators: hidraw is the name of the kind of device file the strip is opened through; keep it as it is.
                tr!("the iCUE Nexus is plugged in but its hidraw node is not there yet").into()
            }
            DeviceProblem::InUse { holders } if holders.is_empty() => {
                // Translators: `nexusctl doctor` is a command; keep it as it is.
                tr!("the strip is in use by another program; `nexusctl doctor` names it").into()
            }
            DeviceProblem::InUse { holders } => tr!(
                // Translators: {programs} lists the programs, each as "name (pid 42)", joined by ", ".
                "the strip is in use by {programs}",
                programs = programs(holders)
            ),
            DeviceProblem::Detached => tr!(
                "the strip was left without its driver by another program; unplug it and plug it back in"
            )
            .into(),
            DeviceProblem::PermissionDenied { path } => tr!(
                // Translators: {path} is the device file, such as /dev/hidraw3; 70-nexus-open.rules is a file name and `nexusctl doctor` a command.
                "no permission to open {path}; the udev rule (70-nexus-open.rules) is missing or not applied yet, and `nexusctl doctor` says how to fix it",
                path = path
            ),
            DeviceProblem::Disconnected => tr!("the iCUE Nexus was unplugged").into(),
            DeviceProblem::Unsupported => {
                tr!("talking to the iCUE Nexus is not implemented on this operating system yet")
                    .into()
            }
            DeviceProblem::Io { detail } => tr!(
                // Translators: {detail} is the system's own message.
                "device I/O error: {detail}",
                detail = detail
            ),
            DeviceProblem::Other { detail } => detail.clone(),
            DeviceProblem::Unknown => tr!("a problem this version does not know").into(),
        }
    }
}

/// Processes as "nexus-open (pid 42), other (pid 43)".
fn programs(holders: &[(u32, String)]) -> String {
    holders
        .iter()
        .map(|(pid, name)| tr!("{program} (pid {pid})", program = name, pid = pid))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `Status::device_problem` as sent, or `None` if it is missing or cannot
/// be read: the client then has `device_error`'s words, as from a daemon
/// older than the id. A field this version cannot read never costs the
/// whole status.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DeviceProblem>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(d)?;
    Ok(value.and_then(|v| serde_json::from_value(v).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::path::PathBuf;

    fn every_error() -> Vec<DeviceError> {
        vec![
            DeviceError::NotFound,
            DeviceError::NotReady,
            DeviceError::InUse(vec![]),
            DeviceError::InUse(vec![(4242, "steam".into())]),
            DeviceError::InUse(vec![(42, "nexus-open".into()), (7, "obs".into())]),
            DeviceError::Detached,
            DeviceError::PermissionDenied(PathBuf::from("/dev/hidraw3")),
            DeviceError::Disconnected,
            DeviceError::BadFrame(10),
            DeviceError::Unsupported,
            DeviceError::Io(io::Error::other("broken pipe")),
        ]
    }

    /// While there are no translations, the words are the log line's, so
    /// `nexusctl status` and the doctor read as before the id.
    #[test]
    fn in_english_the_words_are_the_log_line() {
        for e in every_error() {
            assert_eq!(DeviceProblem::from(&e).words(), e.to_string(), "{e:?}");
        }
    }

    #[test]
    fn the_id_goes_over_the_wire_and_back() {
        let problems = [
            DeviceProblem::NoDevice,
            DeviceProblem::NotYet,
            DeviceProblem::InUse {
                holders: vec![(4242, "steam".into())],
            },
            DeviceProblem::PermissionDenied {
                path: "/dev/hidraw3".into(),
            },
            DeviceProblem::Io {
                detail: "broken pipe".into(),
            },
        ];
        for p in problems {
            let json = serde_json::to_value(&p).unwrap();
            assert_eq!(serde_json::from_value::<DeviceProblem>(json).unwrap(), p);
        }
        assert_eq!(
            serde_json::to_string(&DeviceProblem::InUse {
                holders: vec![(4242, "steam".into())]
            })
            .unwrap(),
            r#"{"id":"in-use","holders":[[4242,"steam"]]}"#
        );
    }

    #[test]
    fn an_id_from_a_newer_daemon_is_unknown_not_an_error() {
        let p: DeviceProblem =
            serde_json::from_str(r#"{"id":"on-fire","temperature":90}"#).unwrap();
        assert_eq!(p, DeviceProblem::Unknown);
    }

    fn status_json(extra: &str) -> String {
        format!(
            r#"{{"version":"0.4.0","pid":1,"device_error":"the strip is in use by steam (pid 4242)","page":"Home","pages":["Home"],"layout":"Main","store_path":"/tmp/x.db","store_error":null{extra}}}"#
        )
    }

    /// A daemon older than the id sends none: its status still reads, and
    /// its words are what the client has.
    #[test]
    fn a_status_without_the_id_reads_as_the_daemons_words() {
        let s: crate::Status = serde_json::from_str(&status_json("")).unwrap();
        assert_eq!(s.device_problem, None);
        assert_eq!(
            s.device_words().as_deref(),
            Some("the strip is in use by steam (pid 4242)")
        );
    }

    /// An id this version cannot read never costs the whole status.
    #[test]
    fn an_unreadable_or_unknown_id_falls_back_to_the_words() {
        for extra in [
            r#","device_problem":{"id":"in-use","holders":"steam"}"#,
            r#","device_problem":42"#,
            r#","device_problem":{"id":"on-fire"}"#,
        ] {
            let s: crate::Status = serde_json::from_str(&status_json(extra)).unwrap();
            assert!(
                matches!(s.device_problem, None | Some(DeviceProblem::Unknown)),
                "{extra}"
            );
            assert_eq!(
                s.device_words().as_deref(),
                Some("the strip is in use by steam (pid 4242)"),
                "{extra}"
            );
        }
    }

    /// With the id, the words come from it, not from the daemon's text.
    #[test]
    fn the_words_come_from_the_id() {
        let s: crate::Status =
            serde_json::from_str(&status_json(r#","device_problem":{"id":"not-found"}"#)).unwrap();
        assert_eq!(s.device_problem, Some(DeviceProblem::NotFound));
        assert_eq!(
            s.device_words().as_deref(),
            Some("no iCUE Nexus found; is it plugged in?")
        );
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["device_problem"]["id"], "not-found");
        let connected = crate::Status {
            device_error: None,
            device_problem: None,
            ..s
        };
        assert_eq!(connected.device_words(), None);
        assert!(
            serde_json::to_value(&connected)
                .unwrap()
                .get("device_problem")
                .is_none()
        );
    }
}
