//! What "Add" offers: every kind of widget, ready to use, at a sensible
//! size, in three groups. The gallery shows each one rendered (see
//! `thumbs`); choosing one inserts it and makes room (`geometry::make_room`).

use nexus_core::config::{Action, ForecastShow, MediaCommand, SliderControl, Widget};
use nexus_core::tr_noop;

/// A group in the gallery.
pub const GROUPS: [&str; 3] = [
    tr_noop!("Readings"),
    tr_noop!("Controls"),
    tr_noop!("Time and weather"),
];

/// One thing to add.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    /// One line under its picture: what it shows or does.
    pub about: &'static str,
    /// Index into `GROUPS`.
    pub group: usize,
    /// The widget at the width it would like.
    pub widget: Widget,
}

/// A reading at `width`: its signal, thresholds and an optional second
/// signal beside it.
fn value(
    width: u32,
    (label, signal): (&str, &str),
    warn: Option<f64>,
    crit: Option<f64>,
    second: Option<&str>,
) -> Widget {
    Widget::Value {
        width,
        label: label.into(),
        signal: signal.into(),
        graph: None,
        warn,
        crit,
        second: second.map(Into::into),
        second_warn: None,
        second_crit: None,
        second_label: None,
        scale: None,
        icon: None,
        tap: None,
        hold: None,
    }
}

/// Everything the gallery offers, in order.
pub fn presets() -> Vec<Preset> {
    vec![
        Preset {
            name: tr_noop!("CPU temperature"),
            about: tr_noop!("How hot the processor is, amber from 75 °C"),
            group: 0,
            widget: value(
                196,
                ("CPU", "cpu.temp"),
                Some(75.0),
                Some(90.0),
                Some("cpu.load"),
            ),
        },
        Preset {
            name: tr_noop!("GPU temperature"),
            about: tr_noop!("How hot the graphics card is"),
            group: 0,
            widget: value(
                196,
                ("GPU", "gpu.temp"),
                Some(80.0),
                Some(90.0),
                Some("gpu.load"),
            ),
        },
        Preset {
            name: tr_noop!("CPU load"),
            about: tr_noop!("How busy the processor is"),
            group: 0,
            widget: value(124, ("Load", "cpu.load"), None, None, None),
        },
        Preset {
            name: tr_noop!("Memory"),
            about: tr_noop!("How much memory is in use"),
            group: 0,
            widget: value(124, ("Memory", "mem.used"), Some(85.0), Some(95.0), None),
        },
        Preset {
            name: tr_noop!("Network"),
            about: tr_noop!("Download and upload speed"),
            group: 0,
            widget: Widget::Rate {
                width: 160,
                icon: None,
                label: "Network".into(),
                down: "net.down".into(),
                up: "net.up".into(),
                tap: None,
                hold: None,
            },
        },
        Preset {
            name: tr_noop!("Volume slider"),
            about: tr_noop!("Drag along it to set the volume"),
            group: 1,
            widget: Widget::Slider {
                width: 208,
                icon: None,
                label: "Volume".into(),
                controls: SliderControl::Volume,
                signal: None,
                tap: None,
                hold: None,
            },
        },
        Preset {
            name: tr_noop!("Now playing"),
            about: tr_noop!("The track, with a tap to play or pause"),
            group: 1,
            widget: Widget::Media {
                width: 240,
                icon: None,
                tap: Some(Action::Media(MediaCommand::PlayPause)),
                hold: Some(Action::Media(MediaCommand::Next)),
            },
        },
        Preset {
            name: tr_noop!("Launch key"),
            about: tr_noop!("Opens a website or app with a tap"),
            group: 1,
            widget: Widget::Key {
                width: 124,
                sub: None,
                icon: Some("globe-simple".into()),
                label: Some("Browser".into()),
                tap: Some(Action::Open("https://".into())),
                hold: None,
            },
        },
        Preset {
            name: tr_noop!("Next page key"),
            about: tr_noop!("Shows the next page with a tap"),
            group: 1,
            widget: Widget::Key {
                width: 96,
                sub: None,
                icon: Some("arrow-right".into()),
                label: Some("Next".into()),
                tap: Some(Action::Page("next".into())),
                hold: None,
            },
        },
        Preset {
            name: tr_noop!("Clock"),
            about: tr_noop!("The time, and the date when there is room"),
            group: 2,
            widget: Widget::Clock {
                width: 192,
                icon: None,
                tap: None,
                hold: None,
            },
        },
        Preset {
            name: tr_noop!("Weather"),
            about: tr_noop!("The temperature outside"),
            group: 2,
            widget: value(120, ("Weather", "weather.temp"), None, None, None),
        },
        Preset {
            name: tr_noop!("Weather forecast"),
            about: tr_noop!("The weather to come: the next change and the day, hours or days"),
            group: 2,
            widget: Widget::Forecast {
                width: 200,
                show: ForecastShow::NextParts,
                icon: None,
                tap: None,
                hold: None,
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::config::{Config, MIN_WIDGET_WIDTH, Page};

    #[test]
    fn every_preset_makes_a_valid_layout_on_its_own() {
        for p in presets() {
            assert!(p.group < GROUPS.len(), "{}", p.name);
            assert!(p.widget.width() >= MIN_WIDGET_WIDTH, "{}", p.name);
            let mut c = Config::default_layout();
            c.pages = vec![Page {
                name: "Test".into(),
                widgets: vec![p.widget.clone()],
            }];
            c.takeovers.clear();
            c.validate().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        }
    }

    #[test]
    fn every_group_has_something() {
        let all = presets();
        for (g, name) in GROUPS.iter().enumerate() {
            assert!(all.iter().any(|p| p.group == g), "{name}");
        }
    }
}
