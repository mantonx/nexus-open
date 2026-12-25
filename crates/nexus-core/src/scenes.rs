//! The design's reference frames (`DESIGN.md`, `examples/design_system`),
//! rebuilt from real layouts and signal values and drawn by the shipped
//! renderer: whole pages through the `Engine`, single widgets through
//! `layout` and `Renderer`. Shared by the `design_system` example, which
//! writes them out, and the image tests, which compare them with stored
//! frames.
//!
//! The readings are the reference's: a Sunday at 10:53, in °F, on a
//! machine whose CPU idles at 115°.

use std::sync::Arc;

use jiff::Zoned;

use crate::art::{self, Art};
use crate::canvas::Canvas;
use crate::config::{Align, ClockFormat, Config, Night, Temperature, Weather};
use crate::engine::{Engine, Input, Presence};
use crate::layout::{Bind, bind_page, slider};
use crate::signal::{Signals, Unit, Value};
use crate::theme::{GROUND, Rgb, Theme};
use crate::widget::{MediaKey, Renderer, Touch, WidgetView, media_keys};
use crate::{HEIGHT, WIDTH, demo};

/// One frame, named as the reference names it, in its sheet's group.
pub struct Frame {
    pub group: &'static str,
    pub name: String,
    pub canvas: Canvas,
}

/// °F as the °C the signals carry.
fn f(fahrenheit: f64) -> f64 {
    (fahrenheit - 32.0) * 5.0 / 9.0
}

/// What the machine is doing, in the reference's numbers.
#[derive(Clone)]
struct World {
    cpu: f64,
    gpu: f64,
    cpu_load: f64,
    gpu_load: f64,
    mem: f64,
    down: f64,
    up: f64,
    weather: bool,
    /// The track, playing or paused.
    track: Option<bool>,
    volume: f64,
}

fn idle() -> World {
    World {
        cpu: 115.0,
        gpu: 106.0,
        cpu_load: 6.0,
        gpu_load: 2.0,
        mem: 31.0,
        down: 12_000.0,
        up: 3_000.0,
        weather: true,
        track: None,
        volume: 40.0,
    }
}

fn music() -> World {
    World {
        track: Some(true),
        ..idle()
    }
}

fn hot() -> World {
    World {
        cpu: 172.0,
        gpu: 160.0,
        cpu_load: 62.0,
        gpu_load: 97.0,
        mem: 54.0,
        ..music()
    }
}

fn critical() -> World {
    World {
        gpu: 199.0,
        ..hot()
    }
}

pub const TITLE: &str = "Weird Fishes / Arpeggi";

fn track(playing: bool) -> Vec<(&'static str, Value)> {
    vec![
        ("media.title", Value::Text(TITLE.into())),
        ("media.artist", Value::Text("Radiohead".into())),
        (
            "media.status",
            Value::Text(if playing { "playing" } else { "paused" }.into()),
        ),
        ("media.position", Value::Number(97.0, Unit::None)),
        ("media.length", Value::Number(318.0, Unit::None)),
    ]
}

/// Stand-in artwork for frames: `art::test_card`, wider than tall so the
/// centre crop shows, never a real cover.
pub fn test_art() -> Arc<Art> {
    let (w, h) = (360, 300);
    Arc::new(Art::prepare("art-test", w, h, &art::test_card(w, h)).expect("a test card"))
}

/// The engine given `test_art` and told it is the track's.
fn with_art(e: &mut Engine) {
    e.handle(Input::Art(test_art()));
    e.handle(Input::Signal(
        "media.art".into(),
        Value::Text("art-test".into()),
    ));
}

/// A headline, as the news source publishes it.
pub const HEADLINE: &str = "Harbour ferry returns to service after a two-week repair";

fn news_signals(title: &str, age: f64, lost: bool) -> Vec<(&'static str, Value)> {
    vec![
        ("news.title", Value::Text(title.into())),
        ("news.source", Value::Text("Harbour Gazette".into())),
        (
            "news.link",
            Value::Text("https://news.example/ferry-returns".into()),
        ),
        ("news.age", Value::Number(age, Unit::None)),
        ("news.count", Value::Number(14.0, Unit::None)),
        ("news.lost", Value::Number(f64::from(lost), Unit::None)),
    ]
}

fn weather_signals() -> Vec<(&'static str, Value)> {
    vec![
        ("weather.temp", Value::Number(f(58.0), Unit::Celsius)),
        ("weather.code", Value::Number(3.0, Unit::None)),
        ("weather.condition", Value::Text("Cloudy".into())),
        ("weather.high", Value::Number(f(61.0), Unit::Celsius)),
        ("weather.low", Value::Number(f(49.0), Unit::Celsius)),
        ("weather.day", Value::Number(1.0, Unit::None)),
    ]
}

impl World {
    fn signals(&self) -> Vec<(&'static str, Value)> {
        let mut s = vec![
            ("cpu.temp", Value::Number(f(self.cpu), Unit::Celsius)),
            ("gpu.temp", Value::Number(f(self.gpu), Unit::Celsius)),
            ("cpu.load", Value::Number(self.cpu_load, Unit::Percent)),
            ("gpu.load", Value::Number(self.gpu_load, Unit::Percent)),
            ("mem.used", Value::Number(self.mem, Unit::Percent)),
            ("net.down", Value::Number(self.down, Unit::BytesPerSecond)),
            ("net.up", Value::Number(self.up, Unit::BytesPerSecond)),
            ("volume.level", Value::Number(self.volume, Unit::Percent)),
            ("volume.muted", Value::Number(0.0, Unit::None)),
        ];
        if self.weather {
            s.extend(weather_signals());
        }
        match self.track {
            Some(playing) => s.extend(track(playing)),
            None => s.push(("media.status", Value::Text("stopped".into()))),
        }
        s
    }
}

/// The bundled default layout, in °F, with a weather location and the
/// given accent.
fn layout(accent: Option<Rgb>, weather: bool) -> Config {
    let mut c = Config::default_layout();
    c.settings.temperature = Temperature::Fahrenheit;
    c.settings.accent = accent;
    c.weather = weather.then(|| Weather {
        location: Some("Jersey City".into()),
        latitude: None,
        longitude: None,
    });
    c
}

/// An engine on `config` with the world's readings in, on page `page`.
fn engine(config: Config, world: &World, page: &str) -> Engine {
    let index = config.page_index(page).expect("the page exists");
    let mut e = Engine::new(config);
    for (name, value) in world.signals() {
        e.handle(Input::Signal(name.into(), value));
    }
    e.handle(Input::Acknowledge);
    e.handle(Input::ShowPage(index));
    e
}

/// The moment after an alarm's OK, gone by: the reading its band stands
/// for named on the name card (`crit-name-*`), then the page shown again,
/// which ends that. The band frames show the strip after the moment.
fn named_already(e: &mut Engine, now: &Zoned) {
    e.frame(now, 0.0);
    e.handle(Input::ShowPage(e.page()));
}

/// The engine's frame at `mono`, drawn whether or not it changed.
fn shot(e: &mut Engine, now: &Zoned, mono: f64) -> Canvas {
    e.handle(Input::Redraw);
    e.frame(now, mono).expect("a redraw draws")
}

struct Out {
    frames: Vec<Frame>,
}

impl Out {
    fn save(&mut self, group: &'static str, name: impl Into<String>, canvas: Canvas) {
        self.frames.push(Frame {
            group,
            name: name.into(),
            canvas,
        });
    }
}

/// Every reference frame, drawn with the default accent, then the scenes
/// that show the accent with each of `accents`.
pub fn frames(accents: &[(&str, Rgb)]) -> Vec<Frame> {
    let mut out = Out { frames: Vec::new() };
    scenes(&mut out, None, "", "scenes", None);
    default_pages(&mut out);
    takeovers(&mut out);
    news_page(&mut out);
    forecast_frames(&mut out);
    live_pages(&mut out);
    specimens(&mut out);
    layout_switch(&mut out);
    for (name, rgb) in accents {
        scenes(
            &mut out,
            Some(*rgb),
            &format!("accent-{name}-"),
            "accents",
            Some(&["2-music", "severity", "6-first-run"]),
        );
    }
    out.frames
}

fn scenes(
    out: &mut Out,
    accent: Option<Rgb>,
    prefix: &str,
    group: &'static str,
    only: Option<&[&str]>,
) {
    let now = demo::sample_time();
    let want = |n: &str| only.is_none_or(|o| o.contains(&n));
    let name = |n: &str| format!("{prefix}{n}");
    if want("1-idle") {
        let mut e = engine(layout(accent, true), &idle(), "Home");
        out.save(group, name("1-idle"), shot(&mut e, &now, 1.0));
    }
    if want("2-music") {
        let mut e = engine(layout(accent, true), &music(), "Music");
        out.save(group, name("2-music"), shot(&mut e, &now, 1.0));
    }
    if want("3-hot") {
        let mut e = engine(layout(accent, true), &hot(), "System");
        out.save(group, name("3-hot"), shot(&mut e, &now, 1.0));
    }
    if want("4-critical") {
        let mut e = alarmed(accent);
        out.save(group, name("4-critical"), shot(&mut e, &now, 0.0));
    }
    if want("5-volume") {
        let mut e = volume_up(layout(accent, true));
        out.save(group, name("5-volume"), shot(&mut e, &now, 1.0));
    }
    if want("6-first-run") {
        let world = World {
            weather: false,
            ..idle()
        };
        let mut e = engine(layout(accent, false), &world, "Home");
        out.save(group, name("6-first-run"), shot(&mut e, &now, 1.0));
    }
    if want("severity") {
        // Accent controls right beside warning and critical cards, with
        // the markers of five pages, two of them critical.
        let mut c = layout(accent, true);
        let row = |w: &str| format!("[[page]]\nname = \"{w}\"\n");
        let text = format!(
            "{}{}{}{}{}",
            row("S")
                + &value("CPU", "cpu.temp", 124, "warn = 75\ncrit = 90\n")
                + &value("GPU", "gpu.temp", 124, "warn = 80\ncrit = 90\n")
                + "[[page.widget]]\ntype = \"media\"\nwidth = 260\n"
                + "[[page.widget]]\ntype = \"slider\"\nwidth = 132\nlabel = \"Volume\"\ncontrols = \"volume\"\n",
            row("B") + "[[page.widget]]\ntype = \"clock\"\nwidth = 640\n",
            // A reading S does not draw: a page's marker counts only
            // what is out of view, and S has the GPU's temperature.
            row("C") + &value("GPU", "gpu.load", 640, "crit = 90\n"),
            row("D") + "[[page.widget]]\ntype = \"clock\"\nwidth = 640\n",
            row("E") + "[[page.widget]]\ntype = \"clock\"\nwidth = 640\n",
        );
        let pages = Config::parse(&text).expect("a valid layout");
        c.pages = pages.pages;
        let mut e = engine(c, &critical(), "S");
        named_already(&mut e, &now);
        out.save(group, name("severity"), shot(&mut e, &now, 1.0));
    }
    if want("narrow-keys") {
        // Sixteen keys at the 40 px minimum, none set up: each shows its
        // icon in its outline, and no words run into the next.
        let mut c = layout(accent, true);
        let text = format!(
            "[[page]]\nname = \"K\"\n{}",
            "[[page.widget]]\ntype = \"key\"\nwidth = 40\n".repeat(16)
        );
        c.pages = Config::parse(&text).expect("a valid layout").pages;
        let mut e = engine(c, &idle(), "K");
        out.save(group, name("narrow-keys"), shot(&mut e, &now, 1.0));
    }
}

/// A value widget's TOML.
fn value(label: &str, signal: &str, width: u32, extra: &str) -> String {
    format!(
        "[[page.widget]]\ntype = \"value\"\nwidth = {width}\nlabel = \"{label}\"\nsignal = \"{signal}\"\n{extra}"
    )
}

/// The GPU at 199°: the alarm is up.
fn alarmed(accent: Option<Rgb>) -> Engine {
    let config = layout(accent, true);
    let index = config.page_index("Home").expect("Home");
    let mut e = Engine::new(config);
    e.handle(Input::ShowPage(index));
    for (name, value) in critical().signals() {
        e.handle(Input::Signal(name.into(), value));
    }
    assert!(e.alarm().is_some(), "the GPU raised the alarm");
    e
}

/// Home with music playing, and the volume just turned from 40 to 55.
fn volume_up(config: Config) -> Engine {
    let mut e = engine(config, &music(), "Home");
    e.handle(Input::Signal(
        "volume.level".into(),
        Value::Number(55.0, Unit::Percent),
    ));
    assert_eq!(e.takeover(), Some("Volume"));
    e
}

/// The optional News page of docs/LAYOUT.md, with a feed and a headline:
/// a wide news card beside the clock.
fn news_page(out: &mut Out) {
    let now = demo::sample_time();
    let mut c = layout(None, true);
    let page = Config::parse(NEWS_PAGE).expect("the News page is valid");
    c.pages.extend(page.pages);
    c.news = page.news;
    let mut e = engine(c, &idle(), "News");
    for (name, value) in news_signals(HEADLINE, 12.0 * 60.0, false) {
        e.handle(Input::Signal(name.into(), value));
    }
    out.save("news", "news-page", shot(&mut e, &now, 1.0));
}

/// The example News page in docs/LAYOUT.md.
pub const NEWS_PAGE: &str = r#"[news]
feeds = ["https://news.example/rss.xml"]

[[page]]
name = "News"

[[page.widget]]
type = "clock"
width = 128

[[page.widget]]
type = "news"
width = 512
"#;

/// An hour-long track 9 min 26 s in, and one past its first hour.
const LONG_TRACK: (f64, f64) = (566.0, 2592.0);
const HOURS_TRACK: (f64, f64) = (3753.0, 7800.0);

/// The track, paused, at `at` seconds of `length`.
fn track_at(e: &mut Engine, (at, length): (f64, f64)) {
    e.handle(Input::Signal(
        "media.position".into(),
        Value::Number(at, Unit::None),
    ));
    e.handle(Input::Signal(
        "media.length".into(),
        Value::Number(length, Unit::None),
    ));
}

/// The owner's layout as the strip first drew it, where it went wrong
/// (2026-11-22): six widgets on a page, so every zone is 106 or 107 px,
/// two of them compact temperatures in °F; a media page with a seek
/// slider and an hour-long track; and a page with no widgets yet.
fn live_pages(out: &mut Out) {
    let now = demo::sample_time();
    let row = |w: &str| format!("[[page]]\nname = \"{w}\"\n");
    let text = format!(
        "{}{}{}",
        row("Glance")
            + "[[page.widget]]\ntype = \"clock\"\nwidth = 107\n"
            + "[[page.widget]]\ntype = \"media\"\nwidth = 107\n"
            + &value("Weather", "weather.temp", 107, "")
            + &value("CPU", "cpu.temp", 107, "warn = 75\ncrit = 90\n")
            + &value("GPU", "gpu.temp", 106, "warn = 80\ncrit = 90\n")
            + "[[page.widget]]\ntype = \"rate\"\nwidth = 106\nlabel = \"Network\"\ndown = \"net.down\"\nup = \"net.up\"\n",
        row("Media")
            + "[[page.widget]]\ntype = \"media\"\nwidth = 214\n"
            + "[[page.widget]]\ntype = \"slider\"\nwidth = 213\nlabel = \"Seek\"\ncontrols = \"seek\"\n"
            + "[[page.widget]]\ntype = \"slider\"\nwidth = 213\nlabel = \"Volume\"\ncontrols = \"volume\"\n",
        row("Empty"),
    );
    let mut c = layout(None, true);
    c.pages
        .extend(Config::parse(&text).expect("a valid layout").pages);
    let world = World {
        cpu: 111.0,
        gpu: 120.0,
        down: 8_000.0,
        track: Some(false),
        ..idle()
    };
    let mut e = engine(c.clone(), &world, "Glance");
    track_at(&mut e, LONG_TRACK);
    out.save("live", "live-p1-compact-temps", shot(&mut e, &now, 1.0));
    // The same page with a three-digit rate: "512 kB/s" in 106 px.
    let busy = World {
        down: 512_000.0,
        ..world.clone()
    };
    let mut e = engine(c.clone(), &busy, "Glance");
    track_at(&mut e, LONG_TRACK);
    out.save("live", "live-p1-rate", shot(&mut e, &now, 1.0));
    // A song, not an hour-long track: "1:37" in the 107 px media card.
    let mut e = engine(c.clone(), &world, "Glance");
    track_at(&mut e, (97.0, 318.0));
    out.save("live", "live-p1-song", shot(&mut e, &now, 1.0));
    let mut e = engine(c.clone(), &world, "Media");
    track_at(&mut e, LONG_TRACK);
    out.save("live", "live-p5-seek", shot(&mut e, &now, 1.0));
    let mut e = engine(c.clone(), &world, "Media");
    track_at(&mut e, HOURS_TRACK);
    out.save("live", "live-p5-seek-hours", shot(&mut e, &now, 1.0));
    let mut e = engine(c, &world, "Empty");
    out.save("live", "live-p6-empty-page", shot(&mut e, &now, 1.0));

    // One compact temperature at every width a layout may give it, widest
    // first: each step of the ladder, the name in place of the icon, and
    // the icon alone where no number fits.
    let widths = [125, 112, 106, 96, 88, 72, 41];
    let mut text = row("Narrow");
    for w in widths {
        text += &value("CPU", "cpu.temp", w, "warn = 75\ncrit = 90\n");
    }
    let mut c = layout(None, true);
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let mut e = engine(c, &world, "Narrow");
    out.save("live", "narrow-values", shot(&mut e, &now, 1.0));

    // Warnings on the pages either side of small cards: each flag stands
    // in the end card's padding, clear of its words.
    let mut text = row("Before") + &value("CPU", "cpu.temp", 640, "warn = 75\ncrit = 90\n");
    text += &row("Small");
    text += &value("Memory", "mem.used", 124, "warn = 85\ncrit = 95\n");
    text += "[[page.widget]]\ntype = \"clock\"\nwidth = 392\n";
    text += &value("CPU load", "cpu.load", 124, "");
    text += &row("After");
    text += &value("CPU", "cpu.temp", 640, "warn = 75\ncrit = 90\n");
    let mut c = layout(None, true);
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let mut e = engine(c, &hot(), "Small");
    out.save("live", "flag-small-cards", shot(&mut e, &now, 1.0));

    // Names with a tail ("g", "y", "p"), which stand clear of the bar.
    let mut text = row("Tails");
    text += &value("Living", "cpu.temp", 124, "warn = 75\ncrit = 90\n");
    text += &value("Storage", "mem.used", 140, "warn = 85\ncrit = 95\n");
    text += &value(
        "Package",
        "cpu.temp",
        292,
        "second = \"cpu.load\"\nsecond_label = \"Copying\"\nwarn = 75\ncrit = 90\n",
    );
    text += &value("Living", "gpu.temp", 84, "warn = 75\ncrit = 90\n");
    let mut c = layout(None, true);
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let mut e = engine(c, &world, "Tails");
    out.save("live", "name-tails", shot(&mut e, &now, 1.0));
    // Lost, they stand clear of the word under them too.
    for signal in ["cpu.temp", "gpu.temp", "mem.used"] {
        e.handle(Input::Forget(signal.into()));
    }
    out.save("live", "name-tails-lost", shot(&mut e, &now, 1.0));

    // Every compact card that shows a number, at its worst value, in the
    // zones a layout gives compact cards: nothing may run past its card.
    let widths = [124, 112, 106, 102, 100, 96];
    let worst = World {
        cpu_load: 100.0,
        mem: 100.0,
        down: 999_000_000.0,
        ..world.clone()
    };
    let rate = |w: u32| {
        format!(
            "[[page.widget]]\ntype = \"rate\"\nwidth = {w}\nlabel = \"Network\"\ndown = \"net.down\"\nup = \"net.up\"\n"
        )
    };
    let load = |w: u32| value("CPU load", "cpu.load", w, "");
    let mem = |w: u32| value("Memory", "mem.used", w, "warn = 85\ncrit = 95\n");
    let wx = |w: u32| value("Weather", "weather.temp", w, "");
    let kinds: [(&str, &dyn Fn(u32) -> String); 4] = [
        ("rate", &rate),
        ("load", &load),
        ("memory", &mem),
        ("weather", &wx),
    ];
    for (kind, widget) in kinds {
        let mut text = row("Sweep");
        for w in widths {
            text += &widget(w);
        }
        let mut c = layout(None, true);
        c.pages = Config::parse(&text).expect("a valid layout").pages;
        let mut e = engine(c, &worst, "Sweep");
        if kind == "weather" {
            // 104 °F, the hottest three digits a forecast gives.
            e.handle(Input::Signal(
                "weather.temp".into(),
                Value::Number(f(104.0), Unit::Celsius),
            ));
        }
        out.save(
            "live",
            format!("overflow-sweep-{kind}"),
            shot(&mut e, &now, 1.0),
        );
    }
    // Lost, a rate keeps its last value with its unit, in TEXT3, where it
    // fits beside the mark; else the arrow and why alone, never a number
    // without its unit.
    let mut text = row("Sweep");
    for w in widths {
        text += &rate(w);
    }
    let mut c = layout(None, true);
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let kept = World {
        down: 512_000.0,
        ..world.clone()
    };
    let mut e = engine(c, &kept, "Sweep");
    for signal in ["net.down", "net.up"] {
        e.handle(Input::Forget(signal.into()));
    }
    out.save("live", "overflow-sweep-rate-lost", shot(&mut e, &now, 1.0));
}

fn default_pages(out: &mut Out) {
    let now = demo::sample_time();
    let config = layout(None, true);
    for (i, page) in config.pages.iter().enumerate() {
        let mut e = engine(config.clone(), &music(), &page.name);
        let name = format!("default-p{}-{}", i + 1, page.name.to_lowercase());
        out.save("default", name, shot(&mut e, &now, 1.0));
    }
    // At night the whole frame dims; nothing is redrawn smaller.
    let mut night = layout(None, true);
    night.settings.night = Some(Night {
        from: "22:00".into(),
        to: "11:00".into(),
    });
    let mut e = engine(night.clone(), &idle(), "Desk");
    out.save("default", "default-night-desk", shot(&mut e, &now, 1.0));
    // Dimmed is not lost: at night, the GPU's source gone beside live
    // readings. The lost one keeps its broken link and its time; the live
    // figures stay brighter than it.
    let mut e = engine(night, &idle(), "System");
    e.handle(Input::Forget("gpu.temp".into()));
    out.save(
        "default",
        "default-night-system-lost",
        shot(&mut e, &now, 1.0),
    );
    let mut e = engine(layout(None, true), &idle(), "System");
    e.handle(Input::Forget("gpu.temp".into()));
    out.save(
        "default",
        "default-day-system-lost",
        shot(&mut e, &now, 1.0),
    );
    // System's compact memory and network lost: the same mark as the
    // medium GPU's, at the smallest cards on a default page.
    let mut e = engine(layout(None, true), &idle(), "System");
    for signal in ["mem.used", "net.down", "net.up"] {
        e.handle(Input::Forget(signal.into()));
    }
    out.save(
        "default",
        "default-day-system-compact-lost",
        shot(&mut e, &now, 1.0),
    );
    // Home's compact CPU lost: its tap is the owner's (it shows System),
    // so it has no mark; System's CPU card is the way to the window.
    let mut e = engine(layout(None, true), &idle(), "Home");
    e.handle(Input::Forget("cpu.temp".into()));
    out.save("default", "default-day-home-lost", shot(&mut e, &now, 1.0));
    brightness_and_lock(out);
}

/// The brightness setting on Home at each step the window offers under
/// full; at 60 % by night, a warning beside calm cards (the warning at the
/// setting, the rest at the floor); and the strip while the session is
/// locked, by day and by night.
fn brightness_and_lock(out: &mut Out) {
    let now = demo::sample_time();
    for level in [80, 60, 40] {
        let mut c = layout(None, true);
        c.settings.brightness = level;
        let mut e = engine(c, &music(), "Home");
        out.save(
            "default",
            format!("brightness-{level}-home"),
            shot(&mut e, &now, 1.0),
        );
    }
    let mut c = layout(None, true);
    c.settings.brightness = 60;
    c.settings.night = Some(Night {
        from: "22:00".into(),
        to: "11:00".into(),
    });
    let mut e = engine(c, &hot(), "System");
    out.save(
        "default",
        "brightness-60-night-system-hot",
        shot(&mut e, &now, 1.0),
    );
    let locked = Presence {
        locked: true,
        dark: false,
    };
    let mut e = engine(layout(None, true), &music(), "Home");
    e.handle(Input::Presence(locked));
    out.save("default", "locked", shot(&mut e, &now, 1.0));
    let mut c = layout(None, true);
    c.settings.clock = ClockFormat::H12;
    c.settings.night = Some(Night {
        from: "22:00".into(),
        to: "11:00".into(),
    });
    let mut e = engine(c, &music(), "Home");
    e.handle(Input::Presence(locked));
    out.save("default", "locked-night-12h", shot(&mut e, &now, 1.0));
}

/// The x of the middle of a media widget's key with this command.
fn key_x(left: f32, width: u32, key: impl Fn(&MediaKey) -> bool) -> f32 {
    let k = media_keys(width)
        .into_iter()
        .find(|k| key(k))
        .expect("the key is drawn");
    left + (k.span.start + k.span.end) / 2.0
}

fn takeovers(out: &mut Out) {
    let now = demo::sample_time();
    let show = |e: &mut Engine| {
        e.handle(Input::ShowTakeover {
            name: "Now playing".into(),
            seconds: 5.0,
        });
    };
    // Now playing, over Home.
    let mut e = engine(layout(None, true), &music(), "Home");
    show(&mut e);
    out.save("takeover", "takeover-now-playing", shot(&mut e, &now, 1.0));

    // The same with the player's artwork, playing and paused.
    let mut e = engine(layout(None, true), &music(), "Home");
    with_art(&mut e);
    show(&mut e);
    out.save(
        "takeover",
        "takeover-now-playing-art",
        shot(&mut e, &now, 1.0),
    );
    let paused = World {
        track: Some(false),
        ..music()
    };
    let mut e = engine(layout(None, true), &paused, "Home");
    with_art(&mut e);
    show(&mut e);
    out.save(
        "takeover",
        "takeover-now-playing-art-paused",
        shot(&mut e, &now, 1.0),
    );

    let world = World {
        track: Some(false),
        ..music()
    };
    let mut e = engine(layout(None, true), &world, "Home");
    show(&mut e);
    e.frame(&now, 1.0);
    let x = key_x(0.0, WIDTH, |k| {
        k.command == crate::config::MediaCommand::PlayPause
    });
    e.handle(Input::Touch {
        down: true,
        x,
        at: 1.1,
    });
    out.save(
        "takeover",
        "takeover-now-playing-paused-pressed",
        shot(&mut e, &now, 1.1),
    );

    // Volume over the right half, then the left, held.
    let mut e = volume_up(layout(None, true));
    out.save("takeover", "takeover-volume-right", shot(&mut e, &now, 1.0));
    let mut left = layout(None, true);
    let t = left
        .takeovers
        .iter_mut()
        .find(|t| t.name == "Volume")
        .expect("a volume takeover");
    t.align = Align::Left;
    let mut e = volume_up(left);
    e.frame(&now, 1.0);
    e.handle(Input::Touch {
        down: true,
        x: 200.0,
        at: 1.1,
    });
    out.save(
        "takeover",
        "takeover-volume-left-held",
        shot(&mut e, &now, 1.2),
    );

    // The same 320 px takeover over System, whose cards meet at 192 and
    // 384: 256 px would cramp its slider, so it snaps out to 192 (448 px)
    // rather than cut the GPU card in two.
    let mut e = engine(layout(None, true), &music(), "System");
    e.handle(Input::Signal(
        "volume.level".into(),
        Value::Number(55.0, Unit::Percent),
    ));
    out.save(
        "takeover",
        "takeover-volume-snapped-system",
        shot(&mut e, &now, 1.0),
    );

    // The alarm, and the OK key under a finger, a breath later: the red is
    // back where it started.
    let mut e = alarmed(None);
    out.save("takeover", "takeover-alarm", shot(&mut e, &now, 0.0));
    let at = f64::from(crate::theme::MS_ALARM_BREATHE) / 1000.0;
    e.handle(Input::Touch {
        down: true,
        x: 590.0,
        at,
    });
    out.save(
        "takeover",
        "takeover-alarm-ok-pressed",
        shot(&mut e, &now, at),
    );

    // After OK: the page returns; the GPU card stays critical, its page
    // markers stay red.
    let mut e = alarmed(None);
    e.handle(Input::Acknowledge);
    let system = e.config().page_index("System").expect("System");
    e.handle(Input::ShowPage(system));
    out.save(
        "takeover",
        "takeover-after-ok-system",
        shot(&mut e, &now, 1.0),
    );
    e.handle(Input::ShowPage(0));
    named_already(&mut e, &now);
    out.save(
        "takeover",
        "takeover-after-ok-home",
        shot(&mut e, &now, 1.0),
    );
    alarms(out);
    crit_bands(out);
    crit_names(out);
    page_names(out);
    holds(out);
}

/// The alarm with several readings: two, three, and more than fit, then
/// the rest after OK; two cards of one name; long names; one of them back
/// under its limit; and OK under a finger.
fn alarms(out: &mut Out) {
    let now = demo::sample_time();
    // One page with a card for each: its label, its signal, its number.
    type Card = (&'static str, &'static str, f64);
    let raised = |cards: &[Card]| {
        let mut c = layout(None, true);
        let width = crate::WIDTH / cards.len() as u32;
        let row: String = cards
            .iter()
            .map(|(label, signal, _)| value(label, signal, width, "crit = 90\n"))
            .collect();
        let page = Config::parse(&format!("[[page]]\nname = \"System\"\n{row}"));
        c.pages = page.expect("a valid layout").pages;
        let mut e = Engine::new(c);
        for (_, signal, n) in cards {
            set(&mut e, signal, *n);
        }
        e
    };
    fn set(e: &mut Engine, signal: &str, n: f64) {
        let unit = if signal.ends_with(".temp") {
            Unit::Celsius
        } else {
            Unit::Percent
        };
        e.handle(Input::Signal(signal.into(), Value::Number(n, unit)));
    }
    fn finger(e: &mut Engine, down: bool, at: f64) {
        e.handle(Input::Touch { down, x: 590.0, at });
    }
    const GPU: Card = ("GPU", "gpu.temp", 93.0);
    const CPU: Card = ("CPU", "cpu.temp", 96.0);
    const MEMORY: Card = ("Memory", "mem.used", 97.0);
    // The red's breath, back where it starts: a frame drawn then is the
    // one drawn at 0, but for what is said here.
    let breath = f64::from(crate::theme::MS_ALARM_BREATHE) / 1000.0;

    let mut e = raised(&[GPU, CPU]);
    out.save("takeover", "alarm-two", shot(&mut e, &now, 0.0));
    finger(&mut e, true, breath);
    let pressed = shot(&mut e, &now, breath);
    out.save("takeover", "alarm-two-ok-pressed", pressed);

    let mut e = raised(&[GPU, MEMORY]);
    out.save("takeover", "alarm-two-load", shot(&mut e, &now, 0.0));
    set(&mut e, "gpu.temp", 84.0);
    out.save("takeover", "alarm-two-one-back", shot(&mut e, &now, 0.0));

    let mut e = raised(&[GPU, CPU, MEMORY]);
    out.save("takeover", "alarm-three", shot(&mut e, &now, 0.0));
    set(&mut e, "mem.used", 80.0);
    out.save("takeover", "alarm-three-one-back", shot(&mut e, &now, 0.0));

    // Five: what does not fit is counted, and comes up after OK.
    let loads = [("CPU", "cpu.load", 99.0), ("GPU", "gpu.load", 100.0)];
    let mut e = raised(&[GPU, CPU, MEMORY, loads[0], loads[1]]);
    out.save("takeover", "alarm-five", shot(&mut e, &now, 0.0));
    for i in 0..10 {
        finger(&mut e, true, breath - 0.2 + 0.01 * f64::from(i));
    }
    finger(&mut e, false, breath - 0.1);
    out.save(
        "takeover",
        "alarm-five-after-ok",
        shot(&mut e, &now, breath),
    );

    let mut e = raised(&[GPU, loads[1]]);
    out.save("takeover", "alarm-same-name", shot(&mut e, &now, 0.0));
    let mut e = raised(&[GPU, loads[1], CPU]);
    out.save("takeover", "alarm-same-name-three", shot(&mut e, &now, 0.0));

    let long = [
        ("Living room server", "nas.temp", 95.0),
        ("Scratch storage", "disk.used", 98.0),
        ("Graphics memory", "vram.used", 99.0),
    ];
    let mut e = raised(&long[..2]);
    out.save("takeover", "alarm-two-long-names", shot(&mut e, &now, 0.0));
    let mut e = raised(&long);
    out.save(
        "takeover",
        "alarm-three-long-names",
        shot(&mut e, &now, 0.0),
    );
}

/// Halfway through the stand of a band's reading named on the name card,
/// counted from the frame that put it up at `t`.
fn crit_name_at(t: f64) -> f64 {
    let ms = |m: u32| f64::from(m) / 1000.0;
    t + ms(crate::theme::MS_TAKEOVER_IN) + ms(crate::theme::MS_CRIT_NAME) / 2.0
}

/// A critical band's reading named on the name card for a moment beside
/// it: on Home as the GPU's alarm is answered; with a band at each end,
/// two readings at once, and one of them back under; and memory held
/// after it came back under, named "RAM" as its card is.
fn crit_names(out: &mut Out) {
    let now = demo::sample_time();
    let mut e = engine(layout(None, true), &critical(), "Home");
    e.frame(&now, 1.0);
    out.save(
        "takeover",
        "crit-name-home",
        shot(&mut e, &now, crit_name_at(1.0)),
    );

    // The CPU critical on a page to the left, the GPU on one to the right.
    let mut c = layout(None, true);
    let text = format!(
        "[[page]]\nname = \"Desk\"\n{}[[page]]\nname = \"Keys\"\n{}{}{}{}[[page]]\nname = \"System\"\n{}",
        value("CPU", "cpu.temp", 640, "warn = 75\ncrit = 90\n"),
        "[[page.widget]]\ntype = \"key\"\nwidth = 128\nicon = \"folder-simple\"\nlabel = \"Files\"\ntap = { open = \"~\" }\n",
        "[[page.widget]]\ntype = \"clock\"\nwidth = 196\n",
        value("Weather", "weather.temp", 104, ""),
        "[[page.widget]]\ntype = \"slider\"\nwidth = 212\nlabel = \"Volume\"\ncontrols = \"volume\"\n",
        value("GPU", "gpu.temp", 640, "warn = 80\ncrit = 90\n"),
    );
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let world = World {
        cpu: 199.0,
        ..critical()
    };
    let mut e = engine(c, &world, "Keys");
    e.frame(&now, 1.0);
    out.save(
        "takeover",
        "crit-name-both",
        shot(&mut e, &now, crit_name_at(1.0)),
    );
    // The GPU comes back under while the two are named: its half says so,
    // and the CPU's keeps its red.
    e.handle(Input::Signal(
        "gpu.temp".into(),
        Value::Number(84.0, Unit::Celsius),
    ));
    out.save(
        "takeover",
        "crit-name-both-one-back",
        shot(&mut e, &now, crit_name_at(1.0)),
    );

    // Memory critical on System, in view, its alarm answered, back under
    // at 80 %: held. Shown Home, its band names it, held, as "RAM".
    let world = World { mem: 97.0, ..hot() };
    let mut e = engine(layout(None, true), &world, "System");
    e.frame(&now, 1.0);
    e.handle(Input::Signal(
        "mem.used".into(),
        Value::Number(80.0, Unit::Percent),
    ));
    e.frame(&now, 2.0);
    e.handle(Input::ShowPage(0));
    e.frame(&now, 3.0);
    out.save(
        "takeover",
        "crit-name-memory-held-home",
        shot(&mut e, &now, crit_name_at(3.0)),
    );
}

/// Touches from `from` to `to` over 0.15 s from monotonic `t`, lifted,
/// then frames until the page has landed: the time the page's name has
/// faded in (it fades straight out again).
fn swipe_to_name(e: &mut Engine, now: &Zoned, t: f64, from: f32, to: f32) -> f64 {
    let lift = swipe_lift(e, t, from, to);
    land(e, now, lift)
}

/// Frames until the page stands still; the time the name stands at full.
fn land(e: &mut Engine, now: &Zoned, mut t: f64) -> f64 {
    while e.page_moving() {
        t += 1.0 / 60.0;
        e.frame(now, t);
    }
    t + f64::from(crate::theme::MS_TAKEOVER_IN) / 1000.0
}

/// A quick swipe from `from` to `to`, up to the lift; the lift's time.
fn swipe_lift(e: &mut Engine, mut t: f64, from: f32, to: f32) -> f64 {
    for i in 0..=75 {
        let x = from + (to - from) * i as f32 / 75.0;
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
    t
}

/// The page's name for a moment after a swipe turns to it (Home to
/// Music), and after a tap on a critical band (Desk to System, past
/// Launch, the GPU critical after OK).
fn page_names(out: &mut Out) {
    let now = demo::sample_time();
    let mut e = engine(layout(None, true), &music(), "Home");
    e.frame(&now, 1.0);
    let t = swipe_to_name(&mut e, &now, 2.0, 520.0, 220.0);
    assert_eq!(e.page(), 1, "on Music");
    out.save("takeover", "page-name", shot(&mut e, &now, t));

    // While the owner is learning the pages: the same name, still
    // standing 0.6 s on, where the learned one has faded out.
    let mut e = engine(layout(None, true), &music(), "Home");
    e.handle(Input::Learning(crate::engine::Learning::NEW));
    e.frame(&now, 1.0);
    let t = swipe_to_name(&mut e, &now, 2.0, 520.0, 220.0);
    assert_eq!(e.page(), 1, "on Music");
    out.save(
        "takeover",
        "page-name-learning",
        shot(&mut e, &now, t + 0.6),
    );

    // Launch's Browser key, tapped, and what it opens could not be opened.
    let mut e = engine(layout(None, true), &idle(), "Launch");
    e.frame(&now, 1.0);
    for (down, at) in [(true, 2.0), (true, 2.05), (false, 2.1)] {
        e.handle(Input::Touch { down, x: 190.0, at });
    }
    let effect = e.take_effects().pop().expect("the key acts");
    e.handle(Input::Failed(effect));
    e.frame(&now, 2.2);
    out.save("takeover", "failed-key", shot(&mut e, &now, 3.0));
    // A finger on the key beside the words.
    e.handle(Input::Touch {
        down: true,
        x: 570.0,
        at: 3.1,
    });
    out.save("takeover", "failed-key-pressed", shot(&mut e, &now, 3.3));

    // A long label, cut in the sentence.
    let mut long = layout(None, true);
    for widget in long.pages.iter_mut().flat_map(|p| &mut p.widgets) {
        if let crate::config::Widget::Key { label: Some(l), .. } = widget
            && l == "Browser"
        {
            *l = "Late-night streaming".into();
        }
    }
    let mut e = engine(long, &idle(), "Launch");
    e.frame(&now, 1.0);
    for (down, at) in [(true, 2.0), (true, 2.05), (false, 2.1)] {
        e.handle(Input::Touch { down, x: 190.0, at });
    }
    let effect = e.take_effects().pop().expect("the key acts");
    e.handle(Input::Failed(effect));
    e.frame(&now, 2.2);
    out.save("takeover", "failed-key-long", shot(&mut e, &now, 3.0));

    // A second layout exists and the owner has not been shown how to reach
    // it: a calm moment after a tap, the hint, on the same card. After one
    // on Home's CPU, which goes to System, a hold works anywhere; after one
    // on Home's weather, which does nothing, not on the media card, so the
    // hint names a card that does.
    for (name, x) in [("layout-hint", 390.0), ("layout-hint-home", 260.0)] {
        let mut e = engine(layout(None, true), &idle(), "Home");
        e.handle(Input::Learning(crate::engine::Learning::NEW));
        e.handle(Input::Layouts {
            names: vec!["Default".into(), "Night".into()],
            current: Some(0),
        });
        e.frame(&now, 1.0);
        for i in 0..10 {
            e.handle(Input::Touch {
                down: true,
                x,
                at: 2.0 + 0.01 * f64::from(i),
            });
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: 2.1,
        });
        let wait = e.next_wait(&now, 2.2).expect("a wake for the hint");
        let at = 2.2 + wait.as_secs_f64();
        e.tick(at);
        let full = at + f64::from(crate::theme::MS_TAKEOVER_IN) / 1000.0 + 0.5;
        out.save("takeover", name, shot(&mut e, &now, full));
    }

    let mut e = Engine::new(layout(None, true));
    for (name, value) in critical().signals() {
        e.handle(Input::Signal(name.into(), value));
    }
    e.handle(Input::Acknowledge);
    let desk = e.config().page_index("Desk").expect("Desk");
    e.handle(Input::ShowPage(desk));
    e.frame(&now, 1.0);
    for i in 0..10 {
        e.handle(Input::Touch {
            down: true,
            x: 6.0,
            at: 2.0 + 0.01 * f64::from(i),
        });
    }
    e.handle(Input::Touch {
        down: false,
        x: 0.0,
        at: 2.1,
    });
    let t = land(&mut e, &now, 2.1);
    assert_eq!(e.config().pages[e.page()].name, "System");
    out.save(
        "takeover",
        "page-name-after-band-tap",
        shot(&mut e, &now, t),
    );
}

/// A finger holding a card whose hold does something of its own, as the
/// owner of the default layout meets it: before the words come, as they
/// do, and armed; Home's media card (the finger on the artwork, then on the
/// play key) and Launch's Music key; and by night.
fn holds(out: &mut Out) {
    let day = demo::sample_time();
    let night = day.with().hour(23).build().expect("a valid time");
    let quiet = {
        let mut c = layout(None, true);
        c.settings.night = Some(crate::config::Night {
            from: "22:30".into(),
            to: "07:00".into(),
        });
        c
    };
    for (name, page, x, held, dark) in [
        ("hold-home-media-landed", "Home", 470.0, 0.2, false),
        ("hold-home-media", "Home", 470.0, 0.3, false),
        ("hold-home-media-armed", "Home", 470.0, 0.6, false),
        ("hold-home-media-key", "Home", 600.0, 0.3, false),
        ("hold-home-media-night", "Home", 470.0, 0.3, true),
        ("hold-home-media-night-armed", "Home", 470.0, 0.6, true),
        ("hold-launch-music", "Launch", 576.0, 0.3, false),
        ("hold-launch-music-armed", "Launch", 576.0, 0.6, false),
    ] {
        let now = if dark { &night } else { &day };
        let mut e = engine(quiet.clone(), &idle(), page);
        for (signal, v) in track(true) {
            e.handle(Input::Signal(signal.into(), v));
        }
        e.handle(Input::EndTakeover);
        e.frame(now, 1.0);
        e.handle(Input::Touch {
            down: true,
            x,
            at: 2.0,
        });
        out.save("takeover", name, shot(&mut e, now, 2.0 + held));
    }
}

/// After OK, the GPU still critical on System: the band at the strip's
/// end on System's side of the page shown, the end card narrowed beside
/// it. Music's slider and Launch's clock; a page between two critical
/// ones, a key at one end and a slider at the other; over a volume
/// takeover; at 60 % by night; and locked.
fn crit_bands(out: &mut Out) {
    let now = demo::sample_time();
    let after_ok = |config: Config, page: &str| {
        let index = config.page_index(page).expect("the page exists");
        let mut e = Engine::new(config);
        for (name, value) in critical().signals() {
            e.handle(Input::Signal(name.into(), value));
        }
        e.handle(Input::Acknowledge);
        e.handle(Input::ShowPage(index));
        named_already(&mut e, &now);
        e
    };
    let mut e = after_ok(layout(None, true), "Music");
    out.save("takeover", "crit-band-right-music", shot(&mut e, &now, 1.0));

    // The CPU critical, its alarm answered, on System: its red card is in
    // view, so nothing points at Home, which shows the same reading.
    let mut e = Engine::new(layout(None, true));
    let cpu = World {
        cpu: 199.0,
        ..hot()
    };
    for (name, value) in cpu.signals() {
        e.handle(Input::Signal(name.into(), value));
    }
    e.handle(Input::Acknowledge);
    let system = e.config().page_index("System").expect("System");
    e.handle(Input::ShowPage(system));
    out.save(
        "takeover",
        "crit-cpu-in-view-system",
        shot(&mut e, &now, 1.0),
    );
    let mut e = after_ok(layout(None, true), "Launch");
    out.save("takeover", "crit-band-left-launch", shot(&mut e, &now, 1.0));

    let mut c = layout(None, true);
    let gpu = value("GPU", "gpu.temp", 640, "warn = 80\ncrit = 90\n");
    let text = format!(
        "[[page]]\nname = \"A\"\n{gpu}[[page]]\nname = \"Keys\"\n{}{}{}{}[[page]]\nname = \"C\"\n{gpu}",
        "[[page.widget]]\ntype = \"key\"\nwidth = 128\nicon = \"folder-simple\"\nlabel = \"Files\"\ntap = { open = \"~\" }\n",
        "[[page.widget]]\ntype = \"clock\"\nwidth = 196\n",
        value("CPU", "cpu.temp", 104, "warn = 75\ncrit = 90\n"),
        "[[page.widget]]\ntype = \"slider\"\nwidth = 212\nlabel = \"Volume\"\ncontrols = \"volume\"\n",
    );
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let mut e = after_ok(c, "Keys");
    out.save("takeover", "crit-band-both", shot(&mut e, &now, 1.0));

    let mut e = after_ok(layout(None, true), "Home");
    e.handle(Input::Signal(
        "volume.level".into(),
        Value::Number(55.0, Unit::Percent),
    ));
    assert_eq!(e.takeover(), Some("Volume"));
    out.save("takeover", "crit-band-volume", shot(&mut e, &now, 1.0));

    let mut c = layout(None, true);
    c.settings.brightness = 60;
    c.settings.night = Some(Night {
        from: "22:00".into(),
        to: "11:00".into(),
    });
    let mut e = after_ok(c, "Home");
    out.save(
        "takeover",
        "crit-band-night-60-home",
        shot(&mut e, &now, 1.0),
    );

    let mut e = after_ok(layout(None, true), "Home");
    e.handle(Input::Presence(Presence {
        locked: true,
        dark: false,
    }));
    out.save("takeover", "crit-band-locked", shot(&mut e, &now, 1.0));
}

/// Zone widths of a specimen frame: compact, medium, hero.
pub const SPECIMEN_WIDTHS: [u32; 3] = [128, 200, 312];

/// How a specimen's widgets are touched.
#[derive(Clone, Copy)]
enum Finger {
    None,
    /// On the widget; for media, on its play/pause key.
    On,
    /// Holding its middle, this far to the long press.
    Holding(f32),
}

/// The same widget at the three specimen widths, side by side. `widget`
/// is its TOML with `{w}` for the width. `set_up` says whether the layout
/// gives a weather location and a news feed.
#[allow(clippy::too_many_arguments)]
fn specimen(
    out: &mut Out,
    renderer: &mut Renderer,
    name: &str,
    widget: &str,
    signals: &Signals,
    set_up: bool,
    mono: f64,
    finger: Finger,
    edit: impl Fn(&mut WidgetView),
) {
    let at = (set_up, mono, finger);
    specimen_in(
        out,
        renderer,
        name,
        widget,
        signals,
        at,
        &SPECIMEN_WIDTHS,
        edit,
    );
}

/// A specimen in zones of `widths` (`specimen` draws `SPECIMEN_WIDTHS`).
#[allow(clippy::too_many_arguments)]
fn specimen_in(
    out: &mut Out,
    renderer: &mut Renderer,
    name: &str,
    widget: &str,
    signals: &Signals,
    (set_up, mono, finger): (bool, f64, Finger),
    widths: &[u32],
    edit: impl Fn(&mut WidgetView),
) {
    let mut text = String::from("[[page]]\nname = \"S\"\n");
    for w in widths {
        text += &widget.replace("{w}", &w.to_string());
    }
    let mut config = Config::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
    config.settings.temperature = Temperature::Fahrenheit;
    let now = demo::sample_time();
    let ctx = Bind {
        signals,
        settings: &config.settings,
        weather: set_up,
        news: set_up,
        now: &now,
        mono,
        marquee: None,
        music: config.music_action(),
        art: &[],
    };
    let zones = bind_page(&config.pages[0].widgets, &ctx);
    let mut frame = Canvas::new(WIDTH, HEIGHT, GROUND);
    let mut x = 0;
    for mut zone in zones {
        edit(&mut zone.view);
        let part = media_keys(zone.width)
            .iter()
            .position(|k| k.command == crate::config::MediaCommand::PlayPause)
            .filter(|_| matches!(zone.view, WidgetView::Media(Some(_))));
        let touch = match finger {
            Finger::None => None,
            Finger::On => Some(Touch {
                zone: 0,
                part,
                hold: None,
                at: 0.0,
            }),
            Finger::Holding(p) => Some(Touch {
                zone: 0,
                part: None,
                hold: Some(p),
                at: zone.width as f32 / 2.0,
            }),
        };
        let width = zone.width;
        let card = renderer.render_row(&[zone], touch, width, false);
        frame.copy_shifted(&card, x as i32);
        x += width;
    }
    out.save("specimen", format!("specimen-{name}"), frame);
}

fn specimens(out: &mut Out) {
    let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
    let r = &mut r;
    let signals = |pairs: Vec<(&str, Value)>| {
        let mut s = Signals::new();
        for (name, v) in pairs {
            s.set_at(name, v, 1000.0);
        }
        s
    };
    let world = signals(idle().signals());
    let none = Signals::new();
    let same = |_: &mut WidgetView| {};
    let w = "{w}";

    let clock = format!("[[page.widget]]\ntype = \"clock\"\nwidth = {w}\n");
    specimen(
        out,
        r,
        "clock",
        &clock,
        &world,
        true,
        1000.0,
        Finger::None,
        same,
    );

    // A temperature with limits.
    let cpu =
        value("CPU", "cpu.temp", 0, "warn = 75\ncrit = 90\n").replace("width = 0", "width = {w}");
    let temp = |v: f64| signals(vec![("cpu.temp", Value::Number(f(v), Unit::Celsius))]);
    for (name, v) in [("normal", 115.0), ("warning", 172.0), ("critical", 199.0)] {
        let s = temp(v);
        let n = format!("value-{name}");
        specimen(out, r, &n, &cpu, &s, true, 1000.0, Finger::None, same);
    }
    specimen(
        out,
        r,
        "value-no-data",
        &cpu,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // Lost at 10:41: twelve minutes before the frame's 10:53.
    let mut lost = temp(115.0);
    lost.forget("cpu.temp", 1000.0 - 720.0);
    specimen(
        out,
        r,
        "value-lost",
        &cpu,
        &lost,
        true,
        1000.0,
        Finger::None,
        same,
    );
    let unset = value("CPU", "", 0, "").replace("width = 0", "width = {w}");
    specimen(
        out,
        r,
        "value-not-set-up",
        &unset,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // A card with nothing to show is a key to the settings window: its
    // accent mark says so, and it is pressed and held as any key is. With
    // a tap of the owner's own that does something (more than show a page)
    // it does that instead, and has the mark of any card with a tap.
    specimen(
        out,
        r,
        "value-lost-pressed",
        &cpu,
        &lost,
        true,
        1000.0,
        Finger::On,
        same,
    );
    specimen(
        out,
        r,
        "value-lost-holding",
        &cpu,
        &lost,
        true,
        1000.0,
        Finger::Holding(0.6),
        same,
    );
    let own = cpu.replace("crit = 90\n", "crit = 90\ntap = { run = [\"top\"] }\n");
    specimen(
        out,
        r,
        "value-lost-own-tap",
        &own,
        &lost,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "value-not-set-up-pressed",
        &unset,
        &none,
        true,
        1000.0,
        Finger::On,
        same,
    );

    // A value with a second reading beside it.
    let gpu = value(
        "GPU",
        "gpu.temp",
        0,
        "warn = 80\ncrit = 90\nsecond = \"gpu.load\"\nsecond_label = \"load\"\n",
    )
    .replace("width = 0", "width = {w}");
    let two = |t: f64, load: f64| {
        signals(vec![
            ("gpu.temp", Value::Number(f(t), Unit::Celsius)),
            ("gpu.load", Value::Number(load, Unit::Percent)),
        ])
    };
    for (name, t, load) in [
        ("normal", 106.0, 2.0),
        ("warning", 181.0, 97.0),
        ("critical", 199.0, 97.0),
    ] {
        let s = two(t, load);
        let n = format!("value2-{name}");
        specimen(out, r, &n, &gpu, &s, true, 1000.0, Finger::None, same);
    }
    specimen(
        out,
        r,
        "value2-no-data",
        &gpu,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // From about a 380 px zone the second stands on the numeral's
    // baseline ("load 97%" at 26) beside the limit; 200 px for the
    // medium card beside it.
    specimen_in(
        out,
        r,
        "value2-critical-wide",
        &gpu,
        &two(199.0, 97.0),
        (true, 1000.0, Finger::None),
        &[440, 200],
        same,
    );
    let mut lost2 = two(106.0, 2.0);
    lost2.forget("gpu.temp", 1000.0 - 720.0);
    specimen(
        out,
        r,
        "value2-lost",
        &gpu,
        &lost2,
        true,
        1000.0,
        Finger::None,
        same,
    );

    // Load, with limits the user set (load has none by default).
    let load = value("CPU load", "cpu.load", 0, "warn = 85\ncrit = 95\n")
        .replace("width = 0", "width = {w}");
    for (name, v) in [("normal", 6.0), ("warning", 88.0), ("critical", 98.0)] {
        let s = signals(vec![("cpu.load", Value::Number(v, Unit::Percent))]);
        let n = format!("load-{name}");
        specimen(out, r, &n, &load, &s, true, 1000.0, Finger::None, same);
    }
    let mem = value("Memory", "mem.used", 0, "warn = 85\ncrit = 95\n")
        .replace("width = 0", "width = {w}");
    for (name, v) in [("normal", 31.0), ("warning", 89.0), ("critical", 97.0)] {
        let s = signals(vec![("mem.used", Value::Number(v, Unit::Percent))]);
        let n = format!("memory-{name}");
        specimen(out, r, &n, &mem, &s, true, 1000.0, Finger::None, same);
    }

    let net = format!(
        "[[page.widget]]\ntype = \"rate\"\nwidth = {w}\nlabel = \"Network\"\ndown = \"net.down\"\nup = \"net.up\"\n"
    );
    specimen(
        out,
        r,
        "network-normal",
        &net,
        &world,
        true,
        1000.0,
        Finger::None,
        same,
    );
    let busy = signals(vec![
        (
            "net.down",
            Value::Number(48_200_000.0, Unit::BytesPerSecond),
        ),
        ("net.up", Value::Number(1_300_000.0, Unit::BytesPerSecond)),
    ]);
    specimen(
        out,
        r,
        "network-busy",
        &net,
        &busy,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // Down and up in different units: each keeps its own.
    let mixed = signals(vec![
        (
            "net.down",
            Value::Number(48_200_000.0, Unit::BytesPerSecond),
        ),
        ("net.up", Value::Number(310_000.0, Unit::BytesPerSecond)),
    ]);
    specimen(
        out,
        r,
        "network-mixed-units",
        &net,
        &mixed,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "network-no-data",
        &net,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    let mut net_lost = signals(vec![
        ("net.down", Value::Number(12_000.0, Unit::BytesPerSecond)),
        ("net.up", Value::Number(3_000.0, Unit::BytesPerSecond)),
    ]);
    net_lost.forget("net.down", 1000.0 - 720.0);
    net_lost.forget("net.up", 1000.0 - 720.0);
    specimen(
        out,
        r,
        "network-lost",
        &net,
        &net_lost,
        true,
        1000.0,
        Finger::None,
        same,
    );

    let wx = value("Weather", "weather.temp", 0, "").replace("width = 0", "width = {w}");
    let live = signals(weather_signals());
    specimen(
        out,
        r,
        "weather-normal",
        &wx,
        &live,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "weather-no-data",
        &wx,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // The last forecast came at 9:30, 83 minutes before the frame.
    specimen(
        out,
        r,
        "weather-stale",
        &wx,
        &live,
        true,
        1000.0 + 83.0 * 60.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "weather-not-set-up",
        &wx,
        &none,
        false,
        1000.0,
        Finger::None,
        same,
    );

    let media = format!("[[page.widget]]\ntype = \"media\"\nwidth = {w}\n");
    let playing = signals(track(true));
    let paused = signals(track(false));
    specimen(
        out,
        r,
        "media-playing",
        &media,
        &playing,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "media-paused",
        &media,
        &paused,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "media-pressed",
        &media,
        &playing,
        true,
        1000.0,
        Finger::On,
        same,
    );
    specimen(
        out,
        r,
        "media-nothing-playing",
        &media,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // The same, in a layout that says how to open the music player (here
    // the widget's own tap; a Music key that runs a player does the same):
    // the card is a key that opens it.
    let media_open = format!(
        "[[page.widget]]\ntype = \"media\"\nwidth = {w}\ntap = {{ run = [\"rhythmbox\"] }}\n"
    );
    for (name, finger) in [
        ("media-nothing-playing-opens", Finger::None),
        ("media-nothing-playing-opens-pressed", Finger::On),
    ] {
        specimen(out, r, name, &media_open, &none, true, 1000.0, finger, same);
    }

    let volume = format!(
        "[[page.widget]]\ntype = \"slider\"\nwidth = {w}\nlabel = \"Volume\"\ncontrols = \"volume\"\n"
    );
    let vol = |muted: f64| {
        signals(vec![
            ("volume.level", Value::Number(40.0, Unit::Percent)),
            ("volume.muted", Value::Number(muted, Unit::None)),
        ])
    };
    let rest = vol(0.0);
    specimen(
        out,
        r,
        "slider-rest",
        &volume,
        &rest,
        true,
        1000.0,
        Finger::None,
        same,
    );
    let config = Config::parse(&format!(
        "[[page]]\nname = \"S\"\n{}",
        volume.replace("{w}", "200")
    ))
    .expect("a slider");
    let held = slider(&config.pages[0].widgets[0], &rest, Some(0.62), None, None);
    // A finger on it at 62: the view the engine shows while dragging.
    let drag = move |v: &mut WidgetView| *v = held.clone();
    specimen(
        out,
        r,
        "slider-dragging",
        &volume,
        &rest,
        true,
        1000.0,
        Finger::None,
        drag,
    );
    let muted = vol(1.0);
    specimen(
        out,
        r,
        "slider-muted",
        &volume,
        &muted,
        true,
        1000.0,
        Finger::None,
        same,
    );

    // Times are never cut: "/ 43:12" goes first, then a step smaller,
    // then the time; past an hour too.
    let seek = format!(
        "[[page.widget]]\ntype = \"slider\"\nwidth = {w}\nlabel = \"Seek\"\ncontrols = \"seek\"\n"
    );
    let at = |(pos, len): (f64, f64), playing: bool| {
        let mut t = track(playing);
        t.retain(|(n, _)| !matches!(*n, "media.position" | "media.length"));
        t.push(("media.position", Value::Number(pos, Unit::None)));
        t.push(("media.length", Value::Number(len, Unit::None)));
        signals(t)
    };
    for (name, times) in [
        ("slider-seek", LONG_TRACK),
        ("slider-seek-hours", HOURS_TRACK),
    ] {
        let s = at(times, true);
        specimen(out, r, name, &seek, &s, true, 1000.0, Finger::None, same);
    }
    let hours = at(HOURS_TRACK, true);
    specimen(
        out,
        r,
        "media-hours",
        &media,
        &hours,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // The player's artwork in place of the placeholder (compact cards
    // show none), playing and paused.
    let art = test_art();
    let with_art = |v: &mut WidgetView| {
        if let WidgetView::Media(Some(t)) = v {
            t.art = Some(Arc::clone(&art));
        }
    };
    for (name, s) in [
        ("media-art-playing", &playing),
        ("media-art-paused", &paused),
    ] {
        specimen(
            out,
            r,
            name,
            &media,
            s,
            true,
            1000.0,
            Finger::None,
            with_art,
        );
    }

    let key = format!(
        "[[page.widget]]\ntype = \"key\"\nwidth = {w}\nicon = \"globe-simple\"\nlabel = \"Browser\"\nsub = \"Hold for a new window\"\ntap = {{ open = \"https://duckduckgo.com\" }}\nhold = {{ run = [\"xdg-open\", \"https://duckduckgo.com\"] }}\n"
    );
    specimen(
        out,
        r,
        "key-rest",
        &key,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "key-pressed",
        &key,
        &none,
        true,
        1000.0,
        Finger::On,
        same,
    );
    specimen(
        out,
        r,
        "key-holding",
        &key,
        &none,
        true,
        1000.0,
        Finger::Holding(0.6),
        same,
    );
    news_specimens(out, r, &signals);
    mark_specimens(out, r, &cpu, &temp);

    let bare = format!(
        "[[page.widget]]\ntype = \"key\"\nwidth = {w}\nicon = \"globe-simple\"\nlabel = \"Browser\"\n"
    );
    specimen(
        out,
        r,
        "key-not-set-up",
        &bare,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
}

/// The marks on a card that takes a tap, a hold or both, at each size:
/// at rest, pressed (or held), at a warning and critical; and at night.
fn mark_specimens(out: &mut Out, r: &mut Renderer, cpu: &str, temp: &dyn Fn(f64) -> Signals) {
    let same = |_: &mut WidgetView| {};
    let tap = "tap = { page = \"S\" }\n";
    let hold = "hold = { page = \"next\" }\n";
    let held = Finger::Holding(0.6);
    for (name, actions, v, finger) in [
        ("tap", tap.to_string(), 115.0, Finger::None),
        ("tap-pressed", tap.to_string(), 115.0, Finger::On),
        ("hold", hold.to_string(), 115.0, Finger::None),
        ("hold-holding", hold.to_string(), 115.0, held),
        ("both", format!("{tap}{hold}"), 115.0, Finger::None),
        ("both-warning", format!("{tap}{hold}"), 172.0, Finger::None),
        ("both-critical", format!("{tap}{hold}"), 199.0, Finger::None),
        ("hold-landed", hold.to_string(), 115.0, Finger::Holding(0.4)),
        (
            "hold-landed-warning",
            hold.to_string(),
            172.0,
            Finger::Holding(0.4),
        ),
        (
            "hold-landed-critical",
            hold.to_string(),
            199.0,
            Finger::Holding(0.4),
        ),
        (
            "hold-warning-armed",
            hold.to_string(),
            172.0,
            Finger::Holding(1.0),
        ),
        (
            "hold-critical-armed",
            hold.to_string(),
            199.0,
            Finger::Holding(1.0),
        ),
    ] {
        let card = format!("{cpu}{actions}");
        let name = format!("mark-{name}");
        specimen(out, r, &name, &card, &temp(v), true, 1000.0, finger, same);
    }
    // What the hold will do, in words, once it is no tap: the transport's
    // and an app's, on the way and armed.
    let playing = {
        let mut s = Signals::new();
        for (name, v) in track(true) {
            s.set_at(name, v, 1000.0);
        }
        s
    };
    let media = "[[page.widget]]\ntype = \"media\"\nwidth = {w}\nhold = { media = \"next\" }\n";
    let key = "[[page.widget]]\ntype = \"key\"\nwidth = {w}\nicon = \"game-controller\"\n\
        label = \"Games\"\ntap = { run = [\"steam\"] }\nhold = { run = [\"/usr/bin/lutris\"] }\n";
    for (name, card, finger) in [
        ("hold-words-media", media, held),
        ("hold-words-media-armed", media, Finger::Holding(1.0)),
        ("hold-words-key", key, held),
        ("hold-words-key-armed", key, Finger::Holding(1.0)),
    ] {
        specimen(out, r, name, card, &playing, true, 1000.0, finger, same);
    }
    let widgets = [
        value("CPU", "cpu.temp", 128, tap),
        value("GPU", "gpu.temp", 200, &format!("{tap}{hold}")),
        format!("[[page.widget]]\ntype = \"clock\"\nwidth = 312\n{hold}"),
    ]
    .concat();
    let text = format!(
        "[settings]\nnight = {{ from = \"22:00\", to = \"07:00\" }}\n\
         [[page]]\nname = \"S\"\n{widgets}"
    );
    let config = Config::parse(&text).expect("the marks at night");
    let night = demo::sample_time()
        .with()
        .hour(23)
        .build()
        .expect("a valid time");
    let mut e = engine(config, &idle(), "S");
    let f = shot(&mut e, &night, 2.0);
    out.save("specimen", "specimen-mark-night", f);
}

/// Turns readings into the signals a specimen shows.
type ToSignals = dyn Fn(Vec<(&str, Value)>) -> Signals;

/// The news widget in each of its states, at the three widths.
fn news_specimens(out: &mut Out, r: &mut Renderer, signals: &ToSignals) {
    let same = |_: &mut WidgetView| {};
    let news = "[[page.widget]]\ntype = \"news\"\nwidth = {w}\n";
    let live = signals(news_signals(HEADLINE, 12.0 * 60.0, false));
    for (name, finger) in [
        ("news-live", Finger::None),
        ("news-pressed", Finger::On),
        ("news-holding", Finger::Holding(0.6)),
    ] {
        specimen(out, r, name, news, &live, true, 1000.0, finger, same);
    }
    // A short headline that fits, published under a minute ago.
    let short = signals(news_signals("Ferry back in service", 20.0, false));
    specimen(
        out,
        r,
        "news-short",
        news,
        &short,
        true,
        1000.0,
        Finger::None,
        same,
    );
    let none = Signals::new();
    specimen(
        out,
        r,
        "news-no-data",
        news,
        &none,
        true,
        1000.0,
        Finger::None,
        same,
    );
    // Every feed failing, and the headline kept is two days old.
    let lost = signals(news_signals(HEADLINE, 2.0 * 86_400.0 + 600.0, true));
    specimen(
        out,
        r,
        "news-lost",
        news,
        &lost,
        true,
        1000.0,
        Finger::None,
        same,
    );
    specimen(
        out,
        r,
        "news-not-set-up",
        news,
        &none,
        false,
        1000.0,
        Finger::None,
        same,
    );
}

// ---------------------------------------------------------------- forecast

/// One generated forecast: the weather now, eight three-hour columns,
/// five days and the next change, with the units and clock it is shown
/// in. Never a live fetch.
pub struct Outlook {
    pub name: &'static str,
    /// The hour and minute it is drawn at, on the sample day; `None` is
    /// the sample time, 10:53.
    at: Option<(i8, i8)>,
    temperature: Temperature,
    clock: crate::config::ClockFormat,
    /// °C, WMO code, condition, high, low.
    now: (f64, f64, &'static str, f64, f64),
    /// Hour of the day, °C, WMO code, chance of rain, day.
    hours: [(u8, f64, f64, f64, bool); 8],
    /// Day key, high and low °C, WMO code, chance of rain.
    days: [(&'static str, f64, f64, f64, f64); 5],
    next: crate::forecast::Change,
    /// The deciding hour's WMO code and day flag: the next change's icon.
    next_icon: (f64, bool),
    /// The parts of the day for the hour it is drawn at
    /// (`forecast::parts`): the part, °C (its high, or by night its low),
    /// WMO code, chance of rain.
    parts: [(crate::forecast::Part, f64, f64, f64); 3],
}

impl Outlook {
    /// Its readings, as the weather source would publish them: the
    /// settings window draws its example forecast with them.
    pub fn signals(&self) -> Vec<(&'static str, Value)> {
        use crate::forecast::{self, DAYS, HOURS};
        let n = |v: f64| Value::Number(v, Unit::None);
        let c = |v: f64| Value::Number(v, Unit::Celsius);
        let p = |v: f64| Value::Number(v, Unit::Percent);
        let b = |v: bool| n(f64::from(u8::from(v)));
        let (temp, code, cond, high, low) = self.now;
        let mut s = vec![
            ("weather.temp", c(temp)),
            ("weather.code", n(code)),
            ("weather.condition", Value::Text(cond.into())),
            ("weather.high", c(high)),
            ("weather.low", c(low)),
            ("weather.day", n(1.0)),
            (forecast::NEXT, Value::Text(self.next.key())),
            (forecast::NEXT_CODE, n(self.next_icon.0)),
            (forecast::NEXT_DAY, b(self.next_icon.1)),
        ];
        if let Some(at) = self.next.at() {
            s.push((forecast::NEXT_AT, n(at.into())));
        }
        for (names, (hour, t, code, rain, day)) in HOURS.iter().zip(self.hours) {
            s.extend([
                (names.hour, n(hour.into())),
                (names.temp, c(t)),
                (names.code, n(code)),
                (names.rain, p(rain)),
                (names.day, b(day)),
            ]);
        }
        for (names, (key, hi, lo, code, rain)) in DAYS.iter().zip(self.days) {
            s.extend([
                (names.day, Value::Text(key.into())),
                (names.high, c(hi)),
                (names.low, c(lo)),
                (names.code, n(code)),
                (names.rain, p(rain)),
            ]);
        }
        for (names, (part, t, code, rain)) in forecast::PARTS.iter().zip(self.parts) {
            s.extend([
                (names.part, Value::Text(part.key().into())),
                (names.temp, c(t)),
                (names.code, n(code)),
                (names.rain, p(rain)),
            ]);
        }
        s
    }
}

/// The generated forecasts the variants are drawn with, for a Sunday at
/// 10:53: a dry day (°F, 12 h), a rainy afternoon (°C, 24 h), a cold week
/// with snow tonight (°C, 12 h), and rain now that clears (°F, 24 h).
pub fn outlooks() -> Vec<Outlook> {
    use crate::config::ClockFormat::{H12, H24};
    use crate::forecast::{Change, Part, Wet};
    // At 10:53: the morning's last hours, the afternoon, the evening.
    const MORNING: Part = Part::Morning { tomorrow: false };
    const AFTERNOON: Part = Part::Afternoon { tomorrow: false };
    vec![
        Outlook {
            name: "dry-day",
            at: None,
            temperature: Temperature::Fahrenheit,
            clock: H12,
            now: (f(52.0), 1.0, "Mostly clear", f(57.0), f(41.0)),
            hours: [
                (12, f(56.0), 1.0, 0.0, true),
                (15, f(57.0), 2.0, 5.0, true),
                (18, f(50.0), 1.0, 0.0, false),
                (21, f(46.0), 0.0, 0.0, false),
                (0, f(44.0), 0.0, 0.0, false),
                (3, f(42.0), 0.0, 0.0, false),
                (6, f(41.0), 1.0, 0.0, false),
                (9, f(47.0), 0.0, 0.0, true),
            ],
            days: [
                ("mon", f(58.0), f(43.0), 2.0, 10.0),
                ("tue", f(61.0), f(47.0), 3.0, 20.0),
                ("wed", f(55.0), f(44.0), 61.0, 45.0),
                ("thu", f(49.0), f(38.0), 3.0, 20.0),
                ("fri", f(52.0), f(40.0), 1.0, 0.0),
            ],
            next: Change::Dry { night: false },
            next_icon: (1.0, true),
            parts: [
                (MORNING, f(54.0), 1.0, 0.0),
                (AFTERNOON, f(57.0), 2.0, 5.0),
                (Part::Evening, f(46.0), 1.0, 0.0),
            ],
        },
        Outlook {
            name: "rainy-afternoon",
            at: None,
            temperature: Temperature::Celsius,
            clock: H24,
            now: (12.0, 3.0, "Cloudy", 14.0, 7.0),
            hours: [
                (12, 13.0, 3.0, 25.0, true),
                (15, 12.0, 63.0, 85.0, true),
                (18, 10.0, 61.0, 60.0, false),
                (21, 9.0, 3.0, 20.0, false),
                (0, 8.0, 2.0, 10.0, false),
                (3, 7.0, 1.0, 0.0, false),
                (6, 6.0, 2.0, 5.0, false),
                (9, 9.0, 3.0, 15.0, true),
            ],
            days: [
                ("mon", 11.0, 5.0, 3.0, 20.0),
                ("tue", 9.0, 4.0, 61.0, 65.0),
                ("wed", 7.0, 2.0, 80.0, 40.0),
                ("thu", 8.0, 3.0, 2.0, 10.0),
                ("fri", 10.0, 4.0, 3.0, 20.0),
            ],
            next: Change::Starts {
                wet: Wet::Rain,
                at: 15,
            },
            next_icon: (63.0, true),
            parts: [
                (MORNING, 12.0, 3.0, 15.0),
                (AFTERNOON, 13.0, 63.0, 85.0),
                (Part::Evening, 9.0, 61.0, 60.0),
            ],
        },
        Outlook {
            name: "snow-week",
            at: None,
            temperature: Temperature::Celsius,
            clock: H12,
            now: (-3.0, 3.0, "Cloudy", -1.0, -7.0),
            hours: [
                (12, -2.0, 3.0, 20.0, true),
                (15, -2.0, 3.0, 30.0, true),
                (18, -4.0, 71.0, 60.0, false),
                (21, -5.0, 73.0, 80.0, false),
                (0, -6.0, 75.0, 85.0, false),
                (3, -7.0, 73.0, 70.0, false),
                (6, -8.0, 71.0, 40.0, false),
                (9, -6.0, 3.0, 20.0, true),
            ],
            days: [
                ("mon", -4.0, -11.0, 73.0, 80.0),
                ("tue", -6.0, -14.0, 3.0, 20.0),
                ("wed", -9.0, -17.0, 0.0, 0.0),
                ("thu", -5.0, -12.0, 71.0, 55.0),
                ("fri", -1.0, -8.0, 85.0, 60.0),
            ],
            next: Change::Tonight {
                wet: Wet::Snow,
                at: 18,
            },
            next_icon: (71.0, false),
            parts: [
                (MORNING, -2.0, 3.0, 20.0),
                (AFTERNOON, -2.0, 3.0, 25.0),
                (Part::Evening, -5.0, 73.0, 80.0),
            ],
        },
        Outlook {
            name: "rain-now",
            at: None,
            temperature: Temperature::Fahrenheit,
            clock: H24,
            now: (f(47.0), 63.0, "Rain", f(50.0), f(41.0)),
            hours: [
                (12, f(48.0), 63.0, 90.0, true),
                (15, f(49.0), 61.0, 70.0, true),
                (18, f(46.0), 2.0, 20.0, false),
                (21, f(44.0), 1.0, 10.0, false),
                (0, f(43.0), 0.0, 0.0, false),
                (3, f(42.0), 0.0, 0.0, false),
                (6, f(41.0), 1.0, 0.0, false),
                (9, f(45.0), 2.0, 10.0, true),
            ],
            days: [
                ("mon", f(52.0), f(40.0), 2.0, 10.0),
                ("tue", f(55.0), f(43.0), 3.0, 15.0),
                ("wed", f(50.0), f(39.0), 95.0, 70.0),
                ("thu", f(45.0), f(34.0), 45.0, 10.0),
                ("fri", f(44.0), f(33.0), 1.0, 0.0),
            ],
            next: Change::Clears { at: 17 },
            next_icon: (2.0, false),
            parts: [
                (MORNING, f(48.0), 63.0, 90.0),
                (AFTERNOON, f(48.0), 63.0, 85.0),
                (Part::Evening, f(44.0), 2.0, 20.0),
            ],
        },
    ]
}

/// The `next-parts` forecast at each time of day, as `forecast::parts`
/// picks the columns: at 07:00 (°C, 24 h: "Morning", "Evening",
/// "Tomorrow"), at 13:00 (°F, 12 h: "Afternoon" and a three-figure high,
/// the widest words and figures) and at 19:00 (°C, 12 h: "Tonight",
/// "Morning", "Afternoon").
pub fn part_outlooks() -> Vec<Outlook> {
    use crate::config::ClockFormat::H12;
    use crate::forecast::{Change, Part, Wet};
    let mut all = outlooks().into_iter().skip(1);
    let (rainy, snow, rain_now) = (
        all.next().expect("rainy"),
        all.next().expect("snow"),
        all.next().expect("rain now"),
    );
    vec![
        Outlook {
            name: "morning",
            at: Some((7, 0)),
            parts: [
                (Part::Morning { tomorrow: false }, 9.0, 2.0, 5.0),
                (Part::Afternoon { tomorrow: false }, 13.0, 63.0, 85.0),
                (Part::Evening, 8.0, 61.0, 60.0),
            ],
            ..rainy
        },
        Outlook {
            name: "afternoon",
            at: Some((13, 0)),
            clock: H12,
            next: Change::Clears { at: 16 },
            next_icon: (2.0, true),
            parts: [
                (Part::Afternoon { tomorrow: false }, f(104.0), 63.0, 85.0),
                (Part::Evening, f(41.0), 2.0, 10.0),
                (Part::Tomorrow, f(58.0), 1.0, 0.0),
            ],
            ..rain_now
        },
        Outlook {
            name: "evening",
            at: Some((19, 0)),
            next: Change::Starts {
                wet: Wet::Snow,
                at: 21,
            },
            next_icon: (73.0, false),
            parts: [
                (Part::Tonight, -7.0, 75.0, 85.0),
                (Part::Morning { tomorrow: true }, -6.0, 73.0, 70.0),
                (Part::Afternoon { tomorrow: true }, -3.0, 3.0, 20.0),
            ],
            ..snow
        },
    ]
}

/// The ways a forecast widget shows.
pub const FORECAST_SHOWS: [&str; 4] = ["hours", "days", "next", "next-parts"];

/// A forecast widget's TOML.
fn forecast_widget(show: &str, width: u32) -> String {
    format!("[[page.widget]]\ntype = \"forecast\"\nwidth = {width}\nshow = \"{show}\"\n")
}

/// A page of `widgets` (TOML) on the default layout, in the outlook's
/// units and clock, with its readings in: drawn by the engine, as the
/// strip would draw it.
fn outlook_frame(o: &Outlook, widgets: &str, set_up: bool) -> Canvas {
    let mut now = demo::sample_time();
    if let Some((hour, minute)) = o.at {
        now = now
            .with()
            .hour(hour)
            .minute(minute)
            .build()
            .expect("a valid time");
    }
    let mut c = layout(None, set_up);
    c.settings.temperature = o.temperature;
    c.settings.clock = o.clock;
    let text = format!("[[page]]\nname = \"F\"\n{widgets}");
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let world = World {
        weather: false,
        ..idle()
    };
    let mut e = engine(c, &world, "F");
    if set_up {
        for (name, value) in o.signals() {
            e.handle(Input::Signal(name.into(), value));
        }
    }
    shot(&mut e, &now, 1.0)
}

/// The rows the variants are drawn in: every medium and hero width a
/// layout is likely to give (200, 320, 440, 640) and the compact one.
const VARIANT_ROWS: [&[u32]; 3] = [&[200, 440], &[320, 128, 192], &[640]];

/// Every variant in every outlook at 200, 320, 440 and 640 px (and a
/// compact 128 and a medium 192), for the comparison sheet; and each
/// variant on a Home page beside the clock and the weather now.
pub fn forecast_sheets() -> (Vec<Frame>, Vec<Frame>) {
    let mut variants = Vec::new();
    let mut home = Vec::new();
    for show in FORECAST_SHOWS {
        for o in outlooks() {
            for widths in VARIANT_ROWS {
                let widgets: String = widths.iter().map(|w| forecast_widget(show, *w)).collect();
                let label: Vec<String> = widths.iter().map(u32::to_string).collect();
                variants.push(Frame {
                    group: "forecast-variants",
                    name: format!("{show} · {} · {}", o.name, label.join(" + ")),
                    canvas: outlook_frame(&o, &widgets, true),
                });
            }
            home.push(Frame {
                group: "forecast-home",
                name: format!("home · {show} · {}", o.name),
                canvas: outlook_frame(&o, &home_page(show), true),
            });
        }
    }
    (variants, home)
}

/// The `next-parts` forecast at each time of day (`part_outlooks`), at
/// each of its steps: across the strip (640 px: the sentence at `TITLE`,
/// names at `LABEL`), beside a 128 px clock (512: names at 14 px) and
/// beside Home's clock (444: names at 12 px); then the fallbacks, the
/// sentence alone at 420 and 320 px and the compact form at 128 and 88.
pub fn forecast_part_sheet() -> Vec<Frame> {
    let clock = |w: u32| format!("[[page.widget]]\ntype = \"clock\"\nwidth = {w}\n");
    let parts = |w: u32| forecast_widget("next-parts", w);
    let rows: [(&str, String); 5] = [
        ("640", parts(640)),
        ("clock 128 + 512", clock(128) + &parts(512)),
        ("clock 196 + 444 (Home)", PARTS_HOME.to_string()),
        ("420 + 128 + 88", parts(420) + &parts(128) + &parts(88)),
        ("320 + 200 + 112", parts(320) + &parts(200) + &parts(112)),
    ];
    let mut out = Vec::new();
    for o in part_outlooks() {
        for (label, widgets) in &rows {
            out.push(Frame {
                group: "forecast-parts",
                name: format!("next-parts · {} · {label}", o.name),
                canvas: outlook_frame(&o, widgets, true),
            });
        }
    }
    out
}

/// Home with a forecast: the clock, the weather now, and the forecast in
/// the 320 px the CPU and media cards had.
fn home_page(show: &str) -> String {
    let (_, widgets) = FORECAST_PAGE.split_once("\n\n").expect("a page");
    widgets.replace("show = \"next\"", &format!("show = \"{show}\""))
}

/// Home's clock beside a forecast that names no `show`: the next change
/// and the parts, in the 444 px the weather, CPU and media cards had.
pub const PARTS_HOME: &str = r#"[[page.widget]]
type = "clock"
width = 196

[[page.widget]]
type = "forecast"
width = 444
"#;

/// The example forecast page in docs/LAYOUT.md: the forecast beside the
/// clock and the weather now, as `forecast-home-next` draws it.
pub const FORECAST_PAGE: &str = r#"[[page]]
name = "Weather"

[[page.widget]]
type = "clock"
width = 196

[[page.widget]]
type = "value"
label = "Weather"
signal = "weather.temp"
width = 124

[[page.widget]]
type = "forecast"
show = "next"
width = 320
"#;

/// The forecast's checked-in frames: each variant at the specimen widths
/// (its compact form in the 128 px zone) and across the strip, the compact
/// form down to the narrowest zones, the states the weather card shares,
/// and each variant on Home.
fn forecast_frames(out: &mut Out) {
    let all = outlooks();
    let rainy = &all[1];
    let snow = &all[2];
    let specimen_row = |show: &str| -> String {
        SPECIMEN_WIDTHS
            .iter()
            .map(|w| forecast_widget(show, *w))
            .collect()
    };
    for show in FORECAST_SHOWS {
        let name = format!("forecast-{show}");
        out.save(
            "forecast",
            &name,
            outlook_frame(rainy, &specimen_row(show), true),
        );
        let wide = forecast_widget(show, 640);
        out.save(
            "forecast",
            format!("{name}-wide"),
            outlook_frame(snow, &wide, true),
        );
        let home = format!("forecast-home-{show}");
        out.save(
            "forecast",
            home,
            outlook_frame(rainy, &home_page(show), true),
        );
    }
    // The sentence and the parts at each time of day, beside the clock
    // as on Home (444 px) and across the strip; and narrower than they
    // fit, the sentence alone (420 px), then the compact form.
    for o in part_outlooks() {
        out.save(
            "forecast",
            format!("forecast-parts-{}-home", o.name),
            outlook_frame(&o, PARTS_HOME, true),
        );
        out.save(
            "forecast",
            format!("forecast-parts-{}-wide", o.name),
            outlook_frame(&o, &forecast_widget("next-parts", 640), true),
        );
    }
    let narrow: String = [420, 128, 88]
        .iter()
        .map(|w| forecast_widget("next-parts", *w))
        .collect();
    let afternoon = &part_outlooks()[1];
    out.save(
        "forecast",
        "forecast-parts-narrow",
        outlook_frame(afternoon, &narrow, true),
    );
    // The compact form in every zone a layout may give it, widest first.
    let compact: String = [128, 112, 106, 96, 72, 64, 62]
        .iter()
        .map(|w| forecast_widget("hours", *w))
        .collect();
    out.save(
        "forecast",
        "forecast-compact",
        outlook_frame(rainy, &compact, true),
    );
    out.save(
        "forecast",
        "forecast-compact-12h",
        outlook_frame(snow, &compact, true),
    );
    // The weather card's states: not set up, no forecast yet, and lost.
    let row = specimen_row("next");
    out.save(
        "forecast",
        "forecast-not-set-up",
        outlook_frame(rainy, &row, false),
    );
    let now = demo::sample_time();
    let mut c = layout(None, true);
    let text = format!("[[page]]\nname = \"F\"\n{row}");
    c.pages = Config::parse(&text).expect("a valid layout").pages;
    let world = World {
        weather: false,
        ..idle()
    };
    let mut e = engine(c.clone(), &world, "F");
    out.save("forecast", "forecast-no-data", shot(&mut e, &now, 1.0));
    let mut e = engine(c, &world, "F");
    for (name, value) in rainy.signals() {
        e.handle(Input::Signal(name.into(), value));
    }
    // Twelve minutes after the last forecast came, the source stopped.
    e.handle(Input::Forget("weather.temp".into()));
    out.save("forecast", "forecast-lost", shot(&mut e, &now, 1.0));
}

/// A still finger at `from` past the long press, then a slide to `to` and
/// a rest there, from monotonic time `t`, with the finger still down.
/// Returns the time after the last sample.
fn hold_slide(e: &mut Engine, mut t: f64, from: f32, to: f32) -> f64 {
    let mut touch = |x: f32, t: &mut f64| {
        e.handle(Input::Touch {
            down: true,
            x,
            at: *t,
        });
        *t += 0.01;
    };
    for _ in 0..70 {
        touch(from, &mut t);
    }
    for i in 1..=30 {
        touch(from + (to - from) * i as f32 / 30.0, &mut t);
    }
    for _ in 0..40 {
        touch(to, &mut t);
    }
    t
}

/// The layout picker (`DESIGN.md`, Layout picker) and the new layout's
/// name after a switch from the strip.
fn layout_switch(out: &mut Out) {
    const GROUP: &str = "layout-switch";
    let now = demo::sample_time();
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let on_home = |list: &[String], current: usize| {
        let mut e = engine(layout(None, true), &idle(), "Home");
        e.handle(Input::Layouts {
            names: list.to_vec(),
            current: Some(current),
        });
        e
    };

    // Opening: held on Home, slid just past the threshold.
    let three = names(&["Desk", "Gaming", "Night"]);
    let mut e = on_home(&three, 1);
    let t = hold_slide(&mut e, 10.0, 300.0, 270.0);
    out.save(GROUP, "picker-open", shot(&mut e, &now, t));

    // Armed: held still on a spot with no hold of its own (Home's CPU
    // reading), the row up before the finger moves.
    let ms = |ms: u32| f64::from(ms) / 1000.0;
    let (settle, confirm) = (
        ms(crate::theme::MS_PICKER_SETTLE),
        ms(crate::theme::MS_PICKER_CONFIRM),
    );
    let five = names(&["Desk", "Gaming", "Movies", "Night", "Work"]);
    let mut e = on_home(&five, 2);
    let mut t = 10.0;
    for _ in 0..60 {
        e.handle(Input::Touch {
            down: true,
            x: 300.0,
            at: t,
        });
        t += 0.01;
    }
    assert!(e.picker().is_some(), "open as it arms");
    out.save(GROUP, "picker-armed", shot(&mut e, &now, t));

    // Lifted mid-flick, as Matt did: 150 px left at 1,000 px/s, which
    // carried the row nearly two cards on, though a flick moves one. The
    // row eases back to Night, a quarter of the way in, and stays open on
    // it with no finger on the strip, waiting for a tap.
    for i in 1..=15 {
        e.handle(Input::Touch {
            down: true,
            x: 300.0 - 10.0 * i as f32,
            at: t,
        });
        t += 0.01;
    }
    e.handle(Input::Touch {
        down: false,
        x: 0.0,
        at: t,
    });
    assert_eq!(e.picker().map(|p| p.selected), Some(3), "one on");
    out.save(
        GROUP,
        "picker-settling",
        shot(&mut e, &now, t + settle / 4.0),
    );
    let lifted = t + settle + 0.5;
    out.save(GROUP, "picker-lifted", shot(&mut e, &now, lifted));
    assert!(
        e.picker().is_some_and(|p| p.lifted()),
        "open after the lift"
    );
    assert!(e.take_effects().is_empty(), "the lift switches nothing");

    // A tap on Work, the last card: highlighted where it stands, the
    // switch 150 ms later.
    let tap = lifted + 0.3;
    for i in 0..10 {
        e.handle(Input::Touch {
            down: true,
            x: 510.0,
            at: tap + 0.01 * f64::from(i),
        });
    }
    e.handle(Input::Touch {
        down: false,
        x: 0.0,
        at: tap + 0.1,
    });
    assert!(
        e.picker()
            .is_some_and(|p| p.confirming() && p.selected == 4)
    );
    out.save(
        GROUP,
        "picker-tapped",
        shot(&mut e, &now, tap + 0.1 + confirm / 2.0),
    );
    assert!(e.take_effects().is_empty(), "not switched yet");

    // Three layouts, opened by a still hold and lifted without a slide:
    // the row waits for a tap, no card lit, the title saying what to do,
    // and the layout in use (Gaming) marked by its bar alone.
    let mut e = on_home(&three, 1);
    let mut t = 10.0;
    for _ in 0..60 {
        e.handle(Input::Touch {
            down: true,
            x: 300.0,
            at: t,
        });
        t += 0.01;
    }
    e.handle(Input::Touch {
        down: false,
        x: 0.0,
        at: t,
    });
    assert!(e.picker().is_some_and(|p| p.lifted()), "open, waiting");
    out.save(GROUP, "picker-waiting", shot(&mut e, &now, t + 0.5));
    // A finger resting on Night (a tap there would switch to it): lit
    // under the finger, before it lifts.
    let p = e.picker().expect("open");
    let night = crate::widget::picker_lefts(p.names.len(), p.position)[2]
        + crate::theme::PICKER_CARD_W / 2.0;
    e.handle(Input::Touch {
        down: true,
        x: night,
        at: t + 1.0,
    });
    e.handle(Input::Touch {
        down: true,
        x: night,
        at: t + 1.04,
    });
    out.save(GROUP, "picker-finger-on-card", shot(&mut e, &now, t + 1.05));

    // Each card of five under a sliding finger, the row home for it:
    // five do not fit, so it scrolls just far enough to show the
    // highlight, and no further than the ends.
    let home = crate::widget::picker_home;
    let mut r = Renderer::new(Theme::default(), crate::fonts::FontChoice::default().load());
    for selected in 0..five.len() {
        let canvas = r.render_picker(&five, 2, Some(selected), home(five.len(), selected));
        out.save(GROUP, format!("picker-select-{selected}"), canvas);
    }
    // Between two cards: the finger 43 px left of where it opened, the
    // row with it, and the highlight already on the card nearer the
    // centre.
    out.save(
        GROUP,
        "picker-sliding",
        r.render_picker(&five, 2, Some(3), 2.6),
    );
    out.save(
        GROUP,
        "picker-two",
        r.render_picker(&names(&["Desk", "Gaming"]), 0, Some(1), home(2, 1)),
    );
    let long = names(&["Desk", "Late-night streaming with chat", "Night"]);
    out.save(
        GROUP,
        "picker-long-name",
        r.render_picker(&long, 0, Some(1), home(3, 1)),
    );
    // The long one in use, no finger on the strip: too long to name under the
    // title, which stands alone; its card's bar says it.
    out.save(
        GROUP,
        "picker-long-name-in-use",
        r.render_picker(&long, 1, None, home(3, 1)),
    );
    // Nine layouts: more than fit, so the row scrolls to show the highlight.
    let nine = names(&[
        "Coding", "Desk", "Focus", "Gaming", "Home", "Movies", "Music", "Night", "Work",
    ]);
    for (name, selected) in [("many", 4), ("many-scrolled", 7), ("many-end", 8)] {
        out.save(
            GROUP,
            format!("picker-{name}"),
            r.render_picker(&nine, 4, Some(selected), home(nine.len(), selected)),
        );
    }

    // After the switch: the new layout's name, standing (put up at full
    // as the row closed), and fading out over the new layout's first page.
    let stay = f64::from(crate::theme::MS_LAYOUT_NAME) / 1000.0;
    let fade_out = f64::from(crate::theme::MS_TAKEOVER_OUT) / 1000.0;
    for (name, list, to, at) in [
        ("layout-name", three.clone(), 2, 0.4),
        (
            "layout-name-fading-out",
            three.clone(),
            2,
            stay + fade_out / 2.0,
        ),
        ("layout-name-long", long.clone(), 1, 0.4),
    ] {
        let mut e = on_home(&list, 0);
        e.handle(Input::ShowPage(2));
        // Finger left brings the next layout: one card per 72 px.
        let x = 300.0 - 24.0 - 72.0 * to as f32 - 6.0;
        let t = hold_slide(&mut e, 10.0, 300.0, x);
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: t,
        });
        // The row settles home and stays open; a tap on the chosen card,
        // where it stands, switches once it has shown.
        let t = t + settle + 0.1;
        e.tick(t);
        let p = e.picker().expect("open");
        let x = crate::widget::picker_lefts(p.names.len(), p.position)[to]
            + crate::theme::PICKER_CARD_W / 2.0;
        for i in 0..10 {
            e.handle(Input::Touch {
                down: true,
                x,
                at: t + 0.01 * f64::from(i),
            });
        }
        e.handle(Input::Touch {
            down: false,
            x: 0.0,
            at: t + 0.1,
        });
        let t = t + 0.1 + confirm;
        e.tick(t);
        let asked = e.take_effects();
        assert_eq!(
            asked,
            [crate::engine::Effect::SwitchLayout(list[to].clone())],
            "{name}"
        );
        // What the daemon does: the new layout, then the list.
        e.handle(Input::Config(Box::new(layout(None, true))));
        e.handle(Input::Layouts {
            names: list.clone(),
            current: Some(to),
        });
        e.frame(&now, t);
        out.save(GROUP, name, shot(&mut e, &now, t + at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Temperature, Widget};
    use crate::text::drawn;
    use crate::theme::{BASE_COMPACT, BASE_MEDIUM, CARD_INSET, NUM_MEDIUM};

    /// The numbers a page's reading cards show stand on one baseline, and
    /// so does a small weather's; a weather at `NUM_MEDIUM`, with no bar
    /// under it, stands on the medium clock's. A rate too narrow for its
    /// unit beside its number has the unit on that baseline instead.
    #[test]
    fn numerals_on_one_page_share_a_baseline() {
        let now = demo::sample_time();
        let live = "[[page]]\nname = \"Glance\"\n".to_string()
            + "[[page.widget]]\ntype = \"clock\"\nwidth = 107\n"
            + "[[page.widget]]\ntype = \"media\"\nwidth = 107\n"
            + &value("Weather", "weather.temp", 107, "")
            + &value("CPU", "cpu.temp", 107, "warn = 75\ncrit = 90\n")
            + &value("GPU", "gpu.temp", 106, "warn = 80\ncrit = 90\n")
            + "[[page.widget]]\ntype = \"rate\"\nwidth = 106\nlabel = \"Network\"\ndown = \"net.down\"\nup = \"net.up\"\n";
        let mut base = layout(None, true);
        base.pages
            .extend(Config::parse(&live).expect("a valid layout").pages);
        let mut checked = 0;
        for unit in [Temperature::Fahrenheit, Temperature::Celsius] {
            for world in [idle(), hot(), critical()] {
                for page in ["Home", "System", "Glance"] {
                    let mut config = base.clone();
                    config.settings.temperature = unit;
                    let widgets = config.pages[config.page_index(page).unwrap()]
                        .widgets
                        .clone();
                    let mut e = engine(config, &world, page);
                    named_already(&mut e, &now);
                    drawn::take();
                    shot(&mut e, &now, 1.0);
                    let texts = drawn::take();
                    let mut left = 0.0;
                    for w in &widgets {
                        let span = left..left + w.width() as f32;
                        left = span.end;
                        let weather =
                            matches!(w, Widget::Value { signal, .. } if signal == "weather.temp");
                        if !matches!(w, Widget::Value { .. } | Widget::Rate { .. }) {
                            continue;
                        }
                        let nums: Vec<_> = texts
                            .iter()
                            .filter(|t| span.contains(&(t.x - CARD_INSET)))
                            .filter(|t| t.text.starts_with(|c: char| c.is_ascii_digit()))
                            .collect();
                        assert!(!nums.is_empty(), "{page}: {w:?}: {texts:?}");
                        let stacked = matches!(w, Widget::Rate { .. })
                            && texts.iter().any(|t| {
                                span.contains(&t.x)
                                    && t.base == BASE_COMPACT
                                    && t.text.ends_with("/s")
                                    && nums.iter().all(|n| n.base != t.base)
                            });
                        for n in nums.into_iter().filter(|_| !stacked) {
                            let large = weather && n.size == NUM_MEDIUM.size;
                            let want = if large { BASE_MEDIUM } else { BASE_COMPACT };
                            assert_eq!(n.base, want, "{page}: {n:?}");
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked >= 60, "{checked}");
    }

    /// The scenes' parts are written out by hand: they are the ones the
    /// source would give at the hour each is drawn at.
    #[test]
    fn the_outlooks_show_the_parts_of_their_hour() {
        for o in outlooks().into_iter().chain(part_outlooks()) {
            let hour = o.at.map_or(10, |(h, _)| h as u8);
            assert_eq!(
                o.parts.map(|p| p.0),
                crate::forecast::parts(hour),
                "{}",
                o.name
            );
        }
    }
}
