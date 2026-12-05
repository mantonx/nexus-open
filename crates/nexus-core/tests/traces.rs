//! Replays recorded touches (from `nexusd trace`) through the gesture
//! recognizer. Each file in `tests/traces/` holds one kind of touch, named
//! by the file's first word, and must produce exactly that:
//!
//! - `tap-*`: one tap and nothing else
//! - `hold-*`: a hold that arms and fires once, on the lift
//! - `swipe-*`: drags ending in one release, and no tap, no hold and
//!   no hold-then-slide (a swipe never holds still for half a second)
//! - `pick-*`: a hold-then-slide (the layout picker): armed, then
//!   slid, then lifted, and never a long press, a tap or a swipe
//! - `menu-*`: the layout picker used as a menu, with the real time kept
//!   between touches: a hold that arms (slid or not), then taps, each
//!   coming soon after the lift before it. Replayed as the engine does
//!   with the picker open (`Recognizer::expect_tap` after each lift), so
//!   only chatter is ignored and none of the taps is lost
//! - `brush-*`: nothing at all (an accidental touch while typing)
//!
//! A file may hold several touches of its kind; each must match. Files
//! whose header says "synthesised" were written by hand for the layout
//! picker (2026-11-22 and 2026-12-05); the others are Matt's recordings,
//! `pick-matt-flick` among them (his tries at the picker, converted from
//! the raw reports). The engine replays the picker's traces too
//! (`engine.rs`, the layout picker).

use std::fs;
use std::path::Path;

use nexus_core::gesture::{Gesture, Recognizer};

fn load(path: &Path) -> Vec<(f64, bool, f32)> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f[0].parse().unwrap(), f[1] == "1", f[2].parse().unwrap())
        })
        .collect()
}

/// The gestures of each touch in the trace, one list per touch. With
/// `menu`, each lift is followed by `expect_tap`, as the engine does while
/// the layout picker is open.
fn touches(samples: &[(f64, bool, f32)], menu: bool) -> Vec<Vec<Gesture>> {
    let mut r = Recognizer::new();
    let mut out: Vec<Vec<Gesture>> = Vec::new();
    let mut was_down = false;
    for &(t, down, x) in samples {
        if down && !was_down {
            out.push(Vec::new());
        }
        if let (Some(g), Some(current)) = (r.update(down, x, t), out.last_mut()) {
            current.push(g);
        }
        if menu && was_down && !down {
            r.expect_tap(t);
        }
        was_down = down;
    }
    out
}

#[test]
fn recorded_touches_mean_what_they_are_named() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces");
    let mut failures = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "trace") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let kind = name
            .split(['-', '.'])
            .next()
            .unwrap_or_default()
            .to_string();
        for (i, gestures) in touches(&load(&path), kind == "menu").iter().enumerate() {
            let ok = match kind.as_str() {
                "tap" => matches!(gestures[..], [Gesture::Tap { .. }]),
                "hold" => matches!(
                    gestures[..],
                    [Gesture::Armed { .. }, Gesture::LongPress { .. }]
                        | [Gesture::LongPress { .. }]
                ),
                "swipe" => {
                    matches!(gestures.last(), Some(Gesture::Release { .. }))
                        && !gestures.iter().any(|g| {
                            matches!(
                                g,
                                Gesture::Tap { .. }
                                    | Gesture::Armed { .. }
                                    | Gesture::LongPress { .. }
                                    | Gesture::HoldDrag { .. }
                                    | Gesture::HoldRelease { .. }
                            )
                        })
                }
                "pick" => match &gestures[..] {
                    [
                        Gesture::Armed { .. },
                        slid @ ..,
                        Gesture::HoldRelease { .. },
                    ] => {
                        !slid.is_empty()
                            && slid.iter().all(|g| matches!(g, Gesture::HoldDrag { .. }))
                    }
                    _ => false,
                },
                "menu" if i == 0 => match &gestures[..] {
                    [Gesture::Armed { .. }, Gesture::LongPress { .. }] => true,
                    [
                        Gesture::Armed { .. },
                        slid @ ..,
                        Gesture::HoldRelease { .. },
                    ] => {
                        !slid.is_empty()
                            && slid.iter().all(|g| matches!(g, Gesture::HoldDrag { .. }))
                    }
                    _ => false,
                },
                "menu" => matches!(gestures[..], [Gesture::Tap { .. }]),
                "brush" => gestures.is_empty(),
                other => panic!("{name}: unknown kind {other:?}"),
            };
            if !ok {
                failures.push(format!("{name}, touch {}: {gestures:?}", i + 1));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
