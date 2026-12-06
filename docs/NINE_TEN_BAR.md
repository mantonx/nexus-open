# The 9/10 bar: evidence scorecard

This scores every item of "The 9/10 bar" (`docs/REDESIGN_PLAN.md`) and
"The design bar" (`docs/DESIGN_PLAN.md`) against the evidence that
exists, as of **v0.4.0, released 2026-12-06**. Phase 5 cannot finish
until every item passes or Matt waives it.

How each item is scored:

- **Pass:** there is concrete evidence: a decision-log entry, a test, a
  CI run, a measurement or a file. A plan saying something "should" work
  does not count.
- **Fail:** the evidence shows the item is not met.
- **Unverified:** it may well be true, but nothing proves it yet. The
  last column says what check would settle it, and who can do it.
- **Waived:** a decision log records Matt waiving it.

"Log" below means a decision-log entry, cited by plan and date: RP is
`REDESIGN_PLAN.md`, DP is `DESIGN_PLAN.md`. Test names are Rust tests
(`cargo test --workspace -- --list`). Frames are the checked-in images
in `crates/nexus-core/tests/frames/`. They are compared with a
per-channel tolerance of 6 by `frames_match_the_checked_in_images`.

Evidence from before the redesign (before 2026-11-22) is marked **stale**
where the thing it measured has since been rebuilt.

## Summary

**50 items: 30 pass, 7 fail, 12 unverified, 1 waived.**

The seven fails:

- the strip does not follow the screen lock or display sleep, and has no
  brightness setting;
- strings made in Rust are not ready to translate;
- a crashing built-in source is not restarted;
- the fuzz job no longer builds;
- CI has no dependency audit;
- the README has no clip;
- the strip critique scored under its 28/36 target.

## First run

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Package install to a lit strip: no terminal, replug, reboot or group | P5 | Unverified | Passed as an **upgrade** over the Go app's 0.3.8 on Matt's machine. The strip was connected by the time pacman finished, with no replug. `nexusctl doctor` said "Everything looks right", and access came from the package's own `70-nexus-open.rules` (DP log 2026-12-05, "install check on the strip (short form)"). **Not covered:** a fresh user's first login, because Matt declined the full clean-machine test, and the old access grant outlived the hand-made rule. The install went through a script and pacman in a terminal, not a software centre. | Matt: run the clean-machine test (`docs/RELEASE_CHECKLIST.md` §3) on one distribution, or waive the fresh-user part. |
| Onboarding appears only when something is wrong, names the fix, uses the doctor's checks | P4 | Pass | The window and `nexusctl doctor` share the `nexus-doctor` crate (RP log 2026-11-15, Phase 4 step 7). The window shows its status and in-app fixes: Start the service, Run it from this window, Report the problem (DP log 2026-11-25). Tests: `status::tests::all_well_is_quiet`, `a_stopped_daemon_offers_to_start_it`, `a_start_that_keeps_failing_offers_a_way_without_a_terminal`, `a_strip_in_use_names_the_program_in_plain_words`, `no_shell_command_is_ever_the_body`. Caveat: the failure paths were shown on the capture rig with a stand-in for systemctl, never on a real failing service. | — |
| Default layout looks designed and is complete; widgets needing setup show "set this up" | P3 | Pass | Tests: `config::tests::default_layout_is_valid`, `every_starter_is_valid_and_fills_its_pages`. Frames: `default-p1-home` … `default-p5-desk`, `6-first-run`, `specimen-weather-not-set-up`, `specimen-value-not-set-up`, `specimen-key-not-set-up`. The default's widths were redone by Matt's Q17 decision (DP log 2026-12-05). Whether it "looks designed" depends on the strip critique, which is under target (see the design bar). | — |

## The strip

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Text is crisp at every size; one type scale, spacing and baseline rule | P2 | Unverified | The scale is one set of constants in `crates/nexus-core/src/theme.rs` (`NUM_*`, `TITLE`, `LABEL`, `BODY`, `TEXT_FLOOR`, `PAD`). The test `theme::tests::no_text_is_below_the_floor` holds every style to it. **Crispness on the panel was never judged for the strip's own face.** The legibility card (DP log 2026-12-05) is drawn in IBM Plex Sans and Roboto (`crates/nexus-core/src/card.rs`). The strip's default face is Rubik (`fonts::tests::default_is_rubik`), which has no hinting (DP log 2026-11-22, U3 closing). | Matt: one look at the strip. Does the Rubik text look crisp, with no fuzzy edges? |
| Swipes and transitions hold the frame rate, no dropped frames; highest rate measured | P2 | Unverified | Frames are paced at 16 ms, "about 60 fps" (`FRAME_INTERVAL`, `crates/nexusd/src/run.rs`). The device takes 15–17 ms per frame, so that pacing sits right at the limit. Drawing costs 5 µs per swipe frame (RP log 2026-11-15, render-cost benchmark). The device's rate is an estimate from transfer time (RP log 2026-11-14). Dropped frames during a real swipe were never counted, and the picker and takeover animations came later. | Agent adds a frame-time log to `nexusd`; then Matt swipes about 20 times and the agent reads the gaps. Needs the strip. |
| Touch to visible feedback in under 50 ms (HID report to frame sent) | P2 | Unverified | Never measured. The parts add up to roughly 10 ms per report, under 1 ms to draw and about 15 ms to send, which suggests it passes. That is arithmetic, not a measurement. | Same session as above: the log stamps the touch report and the frame sent; Matt taps 10 times. |
| Gestures: rubber-band at both ends, reversible swipe, velocity from a trailing window | P2 | Pass | `engine::tests::the_first_page_rubber_bands_and_stays`. `rubber_band()` applies past the first **or last** page (`engine.rs`), though only the first is tested. Reversal: `gesture::tests::commit_rules` ("flicked back: reversed") and RP log 2026-11-14 (300 px/s back cancels). Velocity: `VelocityWindow` in `gesture.rs` and `swipe_drags_then_releases_with_signed_velocity`. | — |
| A config reload does not flicker or reset the current page | P2 | Pass | `engine::tests::reload_keeps_the_page_by_name`, `reload_without_the_page_stays_in_range`, `a_takeover_stays_through_a_reload_that_keeps_it`, `a_reload_keeps_the_alarm_state_of_readings_still_watched`. The engine draws only on change (`draws_once_then_only_on_change`). No test looks for a blank frame during a reload. | — |
| Accidental touches do nothing; thresholds set from recorded traces, kept as tests | P3 | Unverified | The 30 ms brush guard was checked against Matt's 53 recorded touches, including 6 lift bounces (RP log 2026-11-14). Traces: `tap-matt`, `swipe-matt`, `brush-lift-bounce` and others, replayed by `recorded_touches_mean_what_they_are_named`. Sliders ignore brushes: `engine::tests::a_brush_on_a_slider_changes_nothing`, `a_lift_bounce_on_a_slider_sets_nothing`. **Missing:** a brush while typing, the case the item is about. RP log 2026-11-14: "Still wanted: a `brush-typing` trace"; none is in `tests/traces/`. | Matt: run `nexusd trace FILE` while typing normally for 5 minutes, brushing the strip as happens naturally. An agent then adds the trace as a test. |
| Every source failure has a calm, designed state; no repeating log lines | P3 | Pass | Frames: `specimen-value-lost`, `specimen-weather-stale`, `specimen-news-lost`, `forecast-lost`, `default-day-system-lost`, `default-night-system-lost`. Tests: `layout::tests::nothing_lost_and_not_set_up_are_told_apart`, `signal::tests::a_lost_source_keeps_its_last_value_until_it_returns`, `run::tests::a_device_error_is_logged_once_and_only_if_it_lasts`. Soak: "nothing logged but device reconnects" (RP log 2026-11-21). | — |
| Follows the PC: dims or blanks on screen lock or display sleep, back within 2 s of resume; brightness setting with night schedule | P3 | **Fail** | The code has nothing that watches the screen lock or display sleep: no logind, screensaver or lock-signal handling in `crates/`. There is no brightness setting, only a fixed idle dim (60 % after 5 minutes, `theme::IDLE_DIM`) and a night schedule (`settings.night`; `engine::tests::the_strip_dims_when_idle_and_at_night_but_not_over_trouble`). After resume the strip comes back "within about 3 s", over the 2 s target (RP log 2026-11-21 soak; comment at `DEVICE_ERROR_GRACE` in `run.rs`). | Agent can build: follow the session's lock and idle state (logind `LockedHint`, or the desktop's screensaver signal), add a brightness setting, and find what takes about 3 s after resume. Or Matt waives it for 0.4.x. |

## Settings app

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Window visible in under 1 s from a cold start | P4 | Unverified | Warm start 49–77 ms to a mapped window with live data (RP log 2026-11-21). That was before the U4/U5 rebuild, so it is **stale**. A cold start (caches dropped) was never measured; it needs sudo. | Matt: after the next reboot, open Nexus Open Settings from the menu. Does it appear in under a second? An agent can re-measure the warm start on the rig. |
| Every edit shows on the strip at once; undo and redo cover every edit; a disconnect loses nothing | P4 | Pass | Every store edit has an undo label (`Edit` in `crates/nexus-store/src/edit.rs`, including news, album art and layout switches). Tests: `edits_apply_and_undo_redo_restore_exactly`, `news_is_its_own_edit_and_undoes`, `edits_to_the_new_keys_undo_and_redo`, `a_refused_edit_changes_nothing`, `editor::tests::only_changes_that_cannot_happen_twice_are_sent_again`. Disconnect: RP log 2026-11-15 step 12. Since U5, editing is locked while the service is down (DP log 2026-11-25), so nothing can be typed and lost. Matt used edit and undo on 0.4.0 (DP log 2026-12-05). | — |
| Fully usable from the keyboard, with screen-reader labels | P4 | Unverified | Screen-reader check (AT-SPI): every control named, Tab in reading order (RP log 2026-11-15). That audit is **stale**: the window was rebuilt in U4/U5 (DP logs 2026-11-22 to 2026-12-05), and no audit has been run since. Nobody has listened with Orca. | An agent can re-run the screen-reader and Tab audit on the capture rig. Matt: listen with Orca for 5 minutes, or waive the listening part. |
| Follows system light and dark, scales right at fractional scaling, remembers its size | P4 | Unverified | Light and dark: Match the system, Light or Dark, following the desktop portal, checked both ways on the rig (DP log 2026-11-22), and critiqued in both modes. Window size: `window_size::tests::sizes_round_trip_and_nonsense_is_ignored` and RP log 2026-11-15 step 10. **Fractional scaling** was checked only on the Phase 2 shell (`SLINT_SCALE_FACTOR=1.25`, RP log 2026-11-14), which is **stale**. | An agent can capture the current window on the rig at 1.25 and 1.5 scale and check the preview stays pixel-sharp and nothing is cut off. |
| Starter layouts; import and export of a layout as a file | P4 | Pass | Starters Everything, Monitor, Music and Minimal (RP log 2026-11-15 step 8). Tests: `config::tests::every_starter_is_valid_and_fills_its_pages`, `layouts::tests::every_choice_gives_a_layout_that_parses`, `files::tests::*`. The current window has "Import from a file…" and "Export to a file…" (`crates/nexus-ui/ui/app.slint`). | — |
| Errors say what happened and what to do; no test or debug widgets | P4 | Pass | `status::tests::no_shell_command_is_ever_the_body`, `inspector::tests::bad_values_say_why`, `news::tests::names_and_problems_are_plain_words`. Window critiques 30/40 dark and 31/40 light (DP log 2026-12-05). | — |
| Locale-aware: 12 or 24 hour, °C or °F, strings ready to translate | P4 | **Fail** | The choices exist (`settings::tests::units_and_clock_follow_the_choices`). But: (1) the defaults ignore the user's locale; `default.toml` says `celsius`, and nothing in `crates/` reads the locale. (2) Only the Slint strings are marked for translation (207 `@tr()` calls). The strings built in Rust are not: captions, problems, status text and the doctor. RP log 2026-11-15 step 16: "Left for translation: strings built with `format!` in Rust". | An agent can mark the Rust strings for extraction and take the defaults for clock and units from the locale. |

## Reliability

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| A bad config never blanks the strip; last good kept; error shown | P2 | Pass | Edits are checked before they are saved, and a bad one changes nothing: `invalid_layouts_are_refused_whole`, `a_refused_edit_changes_nothing`, `a_newer_database_is_refused_and_an_older_one_upgraded`. A store that cannot be opened leaves the default layout on the strip and refuses edits (RP log 2026-11-14). `nexusctl edit` checks for conflicts. | — |
| Unplug and replug recovers within 2 s; suspend and resume recover without a restart | P2 | Unverified | Suspend: four suspends during the soak, no restart (RP log 2026-11-21). **Replug was never timed.** RP log 2026-11-14 left "replug under 2 s" to Matt, and no later entry records it. | Matt: unplug the strip, plug it back, and count. Back within 2 s? (An agent can time it from the journal while he does.) |
| A crashing or hanging source is isolated, restarted with backoff, and cannot stall drawing | P3 | **Fail** | External sources pass: each runs as its own user unit, restarted after 2 s, doubling to 60 s, and verified with a killed source (RP log 2026-11-14, step 7). News has its own backoff (`news::tests::backoff_doubles_up_to_the_cap`). Every source feeds the daemon by messages, so a hang cannot stall drawing. **Built-in sources are not restarted:** machine, media, volume, weather and news start as plain threads (`run.rs`, `spawn_*` calls), and nothing catches a panic. One crash ends that source until the daemon restarts. | An agent can supervise the built-in threads (catch the panic, restart with backoff, mark the readings lost meanwhile) and add a test. |
| 72-hour soak on hardware | P5 | Waived | RP log 2026-11-21: "Matt accepted the soak as it ran (13.5 hours awake, four suspends, no restart): the 72-hour item is waived on that evidence, not rerun." Note: the soak ran before the redesign, so news, album art and the forecast were not in it. | — |
| Fuzz the config parser, the HID report parser and the plugin line protocol | P5 | **Fail** | Four targets exist (`fuzz/fuzz_targets/`: config, touch_report, source_line, control_request). They ran clean for 2 minutes each, about 109 million inputs (RP log 2026-11-15), and passed in CI on 2026-11-16. **The only CI run since failed to build all four** (Fuzz run 47539938894, main, 2026-12-05): `nexus-sources` does not compile against the fuzz crate's own lockfile. `fuzz/Cargo.lock` was last changed on 2026-11-15; it pins `jiff` 0.2.46 where the workspace has 0.2.43, and needs new crates added. The weekly schedule has not run yet. The parsers have changed a lot since 2026-11-16 (news, forecast, store schema 2 to 7). | An agent can bring `fuzz/Cargo.lock` in line with the workspace, run each target, and check a green CI run. |
| The systemd unit restarts on failure, uses a watchdog, hardening tested with the UI running | P5 | Pass | `packaging/systemd/nexusd.service`: `Type=notify`, `WatchdogSec=20s`, `Restart=on-failure`. Stopping the daemon (SIGSTOP) gave "Failed with result 'watchdog'" and the strip came back 2 s later. Hardening was tested with the window running (RP log 2026-11-21). The 0.4.0 install check found no sandbox or denied lines in the journal (DP log 2026-12-05). `notify::tests::*`. The unit itself says the case where Ubuntu 24.04 restricts user namespaces is untested on a real machine. | — |

## Performance budget

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Daemon idle CPU under 2 %, memory under 40 MB plus NVIDIA's own, first frame within 500 ms | P2 | Pass | **Fresh, 2026-12-06:** the installed 0.4.0 daemon (`/usr/bin/nexusd run`, running since 2026-12-05 21:09), read from `/proc` over 60 s, with the strip open (`/dev/hidraw15`) and the NVIDIA driver loaded: 0.30 % CPU, 20.6 MB resident (7.1 MB its own, 13.6 MB mapped files), 17 threads. The memory target was amended to 40 MB plus NVML's allocations (RP log 2026-11-14). First frame 18 ms after start (RP log 2026-11-14; old, but drawing still costs under 1 ms). | — |
| A closed UI costs nothing: no preview frames without a viewer | P4 | Pass | With no strip and no viewer the daemon draws nothing (`show()` in `crates/nexusd/src/run.rs`). Frames go to viewers only while a window streams. A hidden window drops its stream and stops polling (RP log 2026-11-15 step 14; from before the U5 rebuild). | — |
| A simulator benchmark in CI fails the build on a render-cost regression | P5 | Pass | `.github/workflows/rust.yml` runs `cargo run --release -p nexus-core --example render_cost` on Linux, which exits with an error over budget (RP log 2026-11-15). It ran and passed on main at `aabab75` (Rust run 47611253921). Caveat: it judges medians, so only a slowdown of several times is caught. | — |

## Supportability

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| `nexusctl doctor`: device, access, holder, config, versions; `nexusctl status` live | P2 | Pass | `nexus-doctor` checks the daemon, device, access, holders and store. The report has versions (RP log 2026-11-15 step 7). Holders by name (DP log 2026-11-22). Tests: `hidraw::tests::claimed_through_usbfs_names_the_program_holding_it`, `left_without_a_driver_says_to_replug`, `unplugged_is_not_found` and others. On 0.4.0: "Everything looks right" (DP log 2026-12-05). | — |
| A "copy diagnostics" button in the UI | P4 | Pass | RP log 2026-11-15 step 7. Kept in the U5 window's status popover and in Report the problem (DP log 2026-11-25). `tests::the_report_hides_the_home_directory`. | — |
| A troubleshooting page keyed by `doctor` output | P5 | Pass | `docs/TROUBLESHOOTING.md`. `troubleshooting::every_check_has_a_section` fails if a check has no section (RP log 2026-11-15). | — |

## Safety

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Control socket in `$XDG_RUNTIME_DIR`, mode 0600 | P2 | Pass | Checked on 2026-12-06: `/run/user/1000/nexus-open.sock` is `srwx------`, inside a `drwx------` folder, under the packaged service. Caveats: the mode comes from the unit's `UMask=0077`, not from the code (`nexus_control::listen` sets none). Without `XDG_RUNTIME_DIR` the code falls back to the system temp folder. No test covers it. | (Optional, agent: set the mode in code and add a test.) |
| Commands only from the user's own config; external sources listed there; image size limits | P3 | Pass | Actions and sources come only from the user's store (RP log 2026-11-14, steps 4 and 7). A layout file's sources are ignored on import (`files::tests::an_export_leaves_out_the_weather_place_and_sources`). Image limits: 4096 px a side, 80 MB decoded, 10 MB files, 2 MB data and 5 MB downloads (DP log 2026-11-22, album art). Tests: `media_art::tests::a_header_claiming_gigabytes_is_refused_before_anything_is_allocated`, `an_oversized_data_address_is_refused_before_decoding`, `a_directory_a_pipe_or_a_huge_file_is_not_read_but_a_link_is`. Note: an imported layout file keeps its "run a command" taps, with no warning found in `files.rs`. | — |

## Project quality

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| CI runs format, lint, tests, image tests with tolerance, and a dependency audit | P2 | **Fail** | `rust.yml` runs fmt, clippy (`RUSTFLAGS=-D warnings`) and tests on Linux, macOS and Windows. The image tests use a tolerance (`frames_match_the_checked_in_images`, `the_tolerance_catches_a_moved_edge`). **No dependency audit:** no `cargo audit` or `cargo deny` in any workflow, and no `deny.toml`. Also, Rust CI was red on `redesign` for most pushes from 2026-11-23 to 2026-12-06; it has been green on main since `aabab75`. | An agent can add a `cargo deny` (advisories and licences) or `cargo audit` job. |
| Everything is testable on the simulator, without hardware | P2 | Pass | The simulator behind the device interface (`simulator::tests::*`), `nexusd run --no-device` and the capture rig (DP log 2026-11-22), `nexusctl tap` and `drag`, and the window's Try it mode (RP log 2026-11-15 step 13). | — |
| The config has a schema version and migrations | P2 | Pass | Store schema by version number, migrations up to 7. Tests: `a_layout_stored_by_schema_1_loads_the_same_and_keeps_its_undo`, `a_schema_3_database_upgrades_and_takes_news`, `a_schema_5_database_upgrades_and_takes_a_forecast`, `a_newer_database_is_refused_and_an_older_one_upgraded`. Matt's own store went from 1 to 4 intact (DP log 2026-11-22). | — |
| README with a short clip, plugin spec with two examples, a changelog | P5 | **Fail** | Plugin spec: `docs/EXTERNAL_SOURCES.md`, with `examples/sources/disk.sh` and `github-stars.py`. Changelog: git-cliff notes on the v0.4.0 GitHub release (checked), with `CHANGELOG.md` pointing there. **The clip is missing:** `README.md` still has the `<!-- CLIP: … (Matt records it) -->` placeholder. | Matt: record a short clip (a swipe, a media tap, a volume takeover), or waive it for 0.4.x. |
| The release is verified by installing the built package on clean Arch, Debian and Fedora containers | P5 | Pass | Release run 47613369536 (v0.4.0): install tests passed on `archlinux:latest`, `debian:stable`, `ubuntu:24.04`, `fedora:latest` and the tarball on `debian:stable`. The test is `packaging/nexusd/test-install.sh`: files, binaries, `systemd-analyze verify`, enabled for all users, udev, desktop and AppStream checks, and removal. The released deb was re-tested by hand on `ubuntu:24.04`. The release has all four packages and `SHA256SUMS`. | — |

## The design bar

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Every widget has one primary element readable at Matt's seat, proven on the real strip | U3 | Pass | Legibility card read by Matt on the strip from his seat (DP log 2026-12-05): 14 px numerals and 10–12 px words read at a glance, and contrast from #484848. "Every size and grey in DESIGN.md sits above the floor." Caveat: the card used Plex and Roboto, while the strip's numerals are Rubik 600 at 18 px and up. | — |
| No strip text smaller than the smallest size Matt read on the card | U3 | Pass | `theme::tests::no_text_is_below_the_floor`: every style is at least 18 px. The forecast's part names (12 and 14 px) are the only exception, held at or above the card's words-read size (`WORDS_READ`). | — |
| A wider widget shows more or bigger; no narrow widget with black beside it | U3 | Pass | Size classes by width (`widget::tests::classes_by_width`, `geometry::tests::classes_follow_the_design_steps`). Frames: `forecast-*-wide`, `overflow-sweep-*`, `narrow-keys`, `narrow-values`. Hero bars run the card's width (DP log 2026-11-22, U3 polish). | — |
| Warning and critical are noticeable without looking straight at the strip | U3 | Unverified | Warning fills the card amber, critical fills it red, and the alarm fills the strip. Frames: `specimen-*-warning`, `specimen-*-critical`, `takeover-alarm`, `severity`. **Open from the U3 reviews:** the markers and edge flags for trouble on another page "may be faint at 60 cm", left for the panel (DP log 2026-11-22, U3 closed). No panel check is recorded. | Matt: `nexusctl publish cpu.temp 99` while looking at the main screen. Did the strip catch the corner of your eye? Then swipe to another page and repeat: is the edge flag noticeable? |
| A graph never crosses its number; its scale stays the same | U3 | Pass | `layout::tests::readings_sit_on_a_fixed_scale_per_kind`. Bars sit in a band of their own (DESIGN.md, graph rules). Frames `specimen-value-*`, `specimen-load-*`, `specimen-memory-*`. | — |
| Sliders, taps and inert zones look different; a brush cannot set volume | U3 | Pass | `engine::tests::a_brush_on_a_slider_changes_nothing`, `a_lift_bounce_on_a_slider_sets_nothing`, `a_drag_moves_the_value_by_the_distance_from_where_it_was` (relative sliders, 4 px dead zone). Keys have raised faces and the accent only marks things you can touch (DP log 2026-11-22, polish rounds). Frames `specimen-key-rest`, `specimen-slider-rest`, `specimen-media-playing`. Caveat: the last strip review scored "recognition" 2 of 4. | — |
| "No data", "not set up" and "source lost" look different | U3 | Pass | `layout::tests::nothing_lost_and_not_set_up_are_told_apart`, `news_is_not_set_up_waiting_live_or_lost`. Frames `specimen-value-no-data`, `-not-set-up`, `-lost`, and the same for news, weather and forecast. | — |
| Strip critique of 28/36 or better, by an isolated reviewer | U3 | **Fail** | Four isolated reviews on 2026-11-22 scored 25, 26, 26 and 25/36 (U3 closed provisionally by Claude, not waived by Matt). **Fresh round 2026-12-06**, two isolated reviewers on all 137 current frames: **25/36 and 24/36**, no P0. Both found the same P1s: the layout picker opens under any resting finger, shows no way out and commits on a tap of another card; trouble on another page is a 4 px edge flag (half in the bezel band) and 2 px markers; lost readings on compact and medium cards say nothing; readings named only by small icons ("CPU" sits over 6%, not 115°). One was a bug and is fixed (a lost medium card now says Lost, 99cdda9). Snapshots: `.impeccable/critique/2026-12-06T06-0*__strip-frames-{A,B}.md` (local). | Matt: waive for 0.4.x, or have the picker, edge flag and lost-card fixes built and re-critiqued. |
| A non-terminal user goes from first open to a strip they chose, and recovers from "strip busy" and "daemon stopped" with buttons | U5 | Unverified | Daemon stopped: Start the service, Run it from this window, Report the problem, Open the log. Shown on the rig with a stand-in for systemctl, "Not yet on a real failing service" (DP log 2026-11-25). Tests: `a_stopped_daemon_offers_to_start_it`, `a_start_that_keeps_failing_offers_a_way_without_a_terminal`, `here::tests::a_running_or_starting_service_is_never_doubled`. **Strip busy has no button by design:** the banner names the program and says the app picks the strip up by itself (DP log 2026-11-22, closing fixes). First open as a new user was not tested. | Matt: does "names the program, picks it up by itself, no button" count as recovering from "strip busy"? First open is covered by the clean-machine test above. |
| Adding a widget never errors on a full page and never needs a pixel number | U5 | Pass | `geometry::tests::a_crowded_row_gives_what_it_can_and_a_full_one_nothing`, `room_is_made_only_down_to_where_each_reads`, `nobody_goes_below_the_minimum`. Add is turned off with the reason when there is no room (DP log 2026-11-22, U5 review fixes). | — |
| Signal names like `cpu.load` are never the primary name of anything | U5 | Pass | `names::tests::known_signals_have_plain_names_and_the_strips_icons`, `unknown_signals_are_named_from_their_parts`. "No picker shows a machine ID as primary text" (DP log 2026-11-22, last round). | — |
| Window critique of 30/40 or better, by an isolated reviewer | U5 | Pass | Round five: 30/40 dark and 31/40 light, fresh isolated reviewers (DP log 2026-12-05, "Window target met"). Matt also used it: "This looks nice", "Used it, all good" (DP log 2026-12-05). Later brand and toolbar changes were not re-critiqued. | — |
| Phase 4 exit test: Matt rebuilds his layout from empty using only the window, on native Wayland | U5 | Unverified | Not recorded. Matt's use on 2026-12-05 was switching layouts, editing a page and undo. That passes the window's release gate in DP, but it is not a rebuild from empty. | Matt: rebuild a layout from an empty one in the window (about 15 minutes), or waive this test. |

## For Matt

Only the items that need his hardware, judgement or a waiver. Grouped
so each sitting covers several.

**At the strip, about 15 minutes.** An agent first adds a frame-time
log to `nexusd`, needed for items 3 and 4.

1. Look at the strip: does the Rubik text look crisp at every size?
   (yes/no)
2. Unplug the strip and plug it back in: is it lit again within 2 s?
   (yes/no)
3. Swipe between pages about 20 times, so the agent can count dropped
   frames from the log.
4. Tap a key 10 times, so the agent can read touch-to-frame times from
   the log.
5. Run `nexusctl publish cpu.temp 99` while looking at your main
   screen: did the strip catch your eye? Swipe away and repeat: is the
   edge flag noticeable? (yes/no each)
6. Start `nexusd trace ~/brush-typing.trace`, then type normally for 5
   minutes. Hand over the file.

**At the desk, no strip needed.**

7. After your next reboot, open Nexus Open Settings from the menu: does
   it appear in under a second? (yes/no)
8. Rebuild a layout from empty using only the window (about 15
   minutes), or waive this test. (do it / waive)
9. "Strip busy" has no button: the window names the program and picks
   the strip up by itself. Does that count as recovering with buttons?
   (yes/no)
10. Listen to the window with Orca for 5 minutes, or waive the
    listening part. (do it / waive)
11. Importing a shared layout file keeps its "run a command" taps
    without a warning. OK as it is? (yes/no)

**Decisions: waive for 0.4.x, or do the work.**

12. Fresh-user install: run the clean-machine test
    (`docs/RELEASE_CHECKLIST.md` §3) on one distribution, or waive the
    fresh-user part, since the upgrade path passed.
13. README clip: record it (a swipe, a media tap, a volume takeover),
    or waive.
14. Strip critique under 28/36: waive, or wait for the agent's fresh
    critique (below) and decide then.
15. Strip follows the screen lock and display sleep, plus a brightness
    setting: build it now, or waive for 0.4.x.

## An agent can close these

No Matt needed, except where a result comes back to him as a decision.

- **Fuzzing:** bring `fuzz/Cargo.lock` in line with the workspace, run
  all four targets, and get the Fuzz workflow green.
- **Dependency audit:** add a `cargo deny` or `cargo audit` job to
  `rust.yml`.
- **Built-in source crashes:** supervise the built-in source threads
  (catch the panic, restart with backoff, show the readings as lost
  meanwhile), with a test.
- **Translation:** mark the Rust-built strings for extraction, and take
  the clock and temperature defaults from the locale.
- **Fractional scaling:** capture the current window on the rig at 1.25
  and 1.5 scale.
- **Keyboard and screen reader:** re-run the Tab and screen-reader audit
  on the rig against the current window.
- **Warm start:** re-measure the window's warm start on the rig.
- **Strip critique:** run a fresh isolated critique of the current frames
  (the result goes to Matt as item 14).
- **Screen lock and brightness:** if Matt chooses to build them (item
  15), follow the session's lock and idle state, add a brightness
  setting, and find what takes about 3 s after resume.
- **Frame-time log:** add the timing log for the strip session (items 3
  and 4).
- **Optional:** set the socket's mode in code with a test; test
  rubber-banding at the last page; add a test that a reload never sends
  a blank frame.
