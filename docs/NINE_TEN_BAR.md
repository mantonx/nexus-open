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

**50 items: 36 pass, 2 fail, 11 unverified, 1 waived** (fuzzing, the
dependency audit, source restarts and keyboard access fixed 2026-12-06;
the screen lock, display sleep and brightness built the same day, to be
seen on the strip; translation readiness and the locale defaults passed
the same day).

The two fails:

- the README has no clip (Matt's);
- the strip critique scored under its 28/36 target: four rounds, eight
  isolated reviewers, 25–26. The remaining P1s are legibility at the
  seat, which waits on Matt's read of the panel (U0).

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
| Gestures: rubber-band at both ends, reversible swipe, velocity from a trailing window | P2 | Pass | `engine::tests::the_first_page_rubber_bands_and_stays`. `rubber_band()` applies past the first **or last** page (`engine.rs`), both tested (`the_first_page_rubber_bands_and_stays`, `the_last_page_rubber_bands_and_stays`). Reversal: `gesture::tests::commit_rules` ("flicked back: reversed") and RP log 2026-11-14 (300 px/s back cancels). Velocity: `VelocityWindow` in `gesture.rs` and `swipe_drags_then_releases_with_signed_velocity`. | — |
| A config reload does not flicker or reset the current page | P2 | Pass | `engine::tests::reload_keeps_the_page_by_name`, `reload_without_the_page_stays_in_range`, `a_takeover_stays_through_a_reload_that_keeps_it`, `a_reload_keeps_the_alarm_state_of_readings_still_watched`. The engine draws only on change (`draws_once_then_only_on_change`). `a_reload_never_sends_a_blank_frame` (the same layout, its page moved, its page gone). | — |
| Accidental touches do nothing; thresholds set from recorded traces, kept as tests | P3 | Unverified | The 30 ms brush guard was checked against Matt's 53 recorded touches, including 6 lift bounces (RP log 2026-11-14). Traces: `tap-matt`, `swipe-matt`, `brush-lift-bounce` and others, replayed by `recorded_touches_mean_what_they_are_named`. Sliders ignore brushes: `engine::tests::a_brush_on_a_slider_changes_nothing`, `a_lift_bounce_on_a_slider_sets_nothing`. **Missing:** a brush while typing, the case the item is about. RP log 2026-11-14: "Still wanted: a `brush-typing` trace"; none is in `tests/traces/`. | Matt: run `nexusd trace FILE` while typing normally for 5 minutes, brushing the strip as happens naturally. An agent then adds the trace as a test. |
| Every source failure has a calm, designed state; no repeating log lines | P3 | Pass | Frames: `specimen-value-lost`, `specimen-weather-stale`, `specimen-news-lost`, `forecast-lost`, `default-day-system-lost`, `default-night-system-lost`. Tests: `layout::tests::nothing_lost_and_not_set_up_are_told_apart`, `signal::tests::a_lost_source_keeps_its_last_value_until_it_returns`, `run::tests::a_device_error_is_logged_once_and_only_if_it_lasts`. Soak: "nothing logged but device reconnects" (RP log 2026-11-21). | — |
| Follows the PC: dims or blanks on screen lock or display sleep, back within 2 s of resume; brightness setting with night schedule | P3 | Unverified | **Built 2026-12-06** (67295c5 to 43ee002), not yet seen on the strip. Locked: the time alone, dimmed, touch does nothing but the alarm's OK; displays asleep or the machine sleeping: black; the alarm shows at full either way (DESIGN.md "Locked and dark"; frames `locked`, `locked-night-12h`; `engine::tests::locked_*`, `dark_the_strip_is_black_until_the_displays_wake`, `locked_or_dark_the_alarm_still_shows_and_ok_answers_it`). Read from logind `LockedHint` and `PrepareForSleep` (with a delay inhibitor, so the black frame goes out first), the desktop's screen saver `ActiveChanged`, and DRM connector DPMS in sysfs (`nexus-sources/src/session.rs`; tested on a private dbus-daemon, `follows_the_lock_sleep_and_displays_on_a_private_bus`). Brightness: 40–100 % in Settings, idle and night dim below it down to a 25 % legibility floor (`brightness_sets_the_level_and_idle_and_night_dim_below_it`, `theme::tests::the_dimmest_frame_still_reads`; frames `brightness-*`). Resume: about 2.3 s of the 2.6–3.2 s is the kernel and the strip's reset after the xHCI loses power in S3, not ours; nexusd's share (up to 0.9 s, a 1 s back-off on the strip's driverless moment) is fixed (docs/USB_PROTOCOL.md "Reconnection"). **2 s is not reachable on this machine** while the controller loses power. | Matt at the strip: lock and unlock (KDE), let the displays sleep and wake, suspend and resume (time it from the journal), try 40/60/80 % by day and at night. Then decide whether 2.3–2.5 s after resume passes. |

## Settings app

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Window visible in under 1 s from a cold start | P4 | Unverified | **Warm start re-measured 2026-12-06 on the rig:** median 169 ms (157–173 ms, five runs) from launch to a mapped window whose first frame already holds the whole window and the strip. That is about 3× the 49–77 ms of 2026-11-21 (before the U4/U5 rebuild), not profiled. A cold start (after a reboot, nothing cached) has not been measured. | Matt: after the next reboot, does Settings open from the menu in under a second? |
| Every edit shows on the strip at once; undo and redo cover every edit; a disconnect loses nothing | P4 | Pass | Every store edit has an undo label (`Edit` in `crates/nexus-store/src/edit.rs`, including news, album art and layout switches). Tests: `edits_apply_and_undo_redo_restore_exactly`, `news_is_its_own_edit_and_undoes`, `edits_to_the_new_keys_undo_and_redo`, `a_refused_edit_changes_nothing`, `editor::tests::only_changes_that_cannot_happen_twice_are_sent_again`. Disconnect: RP log 2026-11-15 step 12. Since U5, editing is locked while the service is down (DP log 2026-11-25), so nothing can be typed and lost. Matt used edit and undo on 0.4.0 (DP log 2026-12-05). | — |
| Fully usable from the keyboard, with screen-reader labels | P4 | Pass | Re-audited 2026-12-06 on the rig and failed (menus, sheets, other pages); fixed the same day (3831f09). Menus open on their first row with Up/Down, Enter and Escape; page and takeover rows are Tab stops; Alt+Up/Down reorders pages; the Readings list and the reading picker work with arrows; every sheet traps Tab, closes on Escape from anywhere and gives focus back to its opener (checked on the rig: 25 Tabs stay in Settings, Escape then Enter reopens it). Screen reader: segmented controls read as radio groups, accent swatches as named radios, hidden toasts are out of the tree, the decorative logo is hidden, names start with the visible words. Slint 1.18.1 limits, worked around where possible: its AT-SPI bridge reports disabled buttons as enabled (they now carry "unavailable"); focus is dropped when a focused control is scrolled out of view (avoided in the Readings list only); buttons always report focusable. Nobody has listened with Orca. | Matt: listen with Orca for 5 minutes, or waive the listening part. |
| Follows system light and dark, scales right at fractional scaling, remembers its size | P4 | Pass | Light and dark: Match the system, Light or Dark, following the desktop portal, checked both ways on the rig (DP log 2026-11-22). Window size: `window_size::tests::sizes_round_trip_and_nonsense_is_ignored`. **Fractional scaling re-checked 2026-12-06 on the current window** at 1.0, 1.25 and 1.5, default size and 1024×640: nothing clipped or overlapping, text crisp, and the strip preview matches the daemon's frame byte for byte at 2× (every 2×2 block one colour). One flaw: at 1.5 and default size the Pages hint ends in an ellipsis (`app.slint:1531`). Rig caveat: X11 under Xwayland with `SLINT_SCALE_FACTOR`, not native Wayland fractional scaling. | — |
| Starter layouts; import and export of a layout as a file | P4 | Pass | Starters Everything, Monitor, Music and Minimal (RP log 2026-11-15 step 8). Tests: `config::tests::every_starter_is_valid_and_fills_its_pages`, `layouts::tests::every_choice_gives_a_layout_that_parses`, `files::tests::*`. The current window has "Import from a file…" and "Export to a file…" (`crates/nexus-ui/ui/app.slint`). | — |
| Errors say what happened and what to do; no test or debug widgets | P4 | Pass | `status::tests::no_shell_command_is_ever_the_body`, `inspector::tests::bad_values_say_why`, `news::tests::names_and_problems_are_plain_words`. Window critiques 30/40 dark and 31/40 light (DP log 2026-12-05). | — |
| Locale-aware: 12 or 24 hour, °C or °F, strings ready to translate | P4 | Pass | **Built 2026-12-06** (branch `i18n-locale-defaults`). (1) **Clock and units follow the locale on a new store.** `locale::regional()` in `crates/nexusd/src/locale.rs` reads `LC_ALL`, then `LC_TIME` or `LC_MEASUREMENT`, then `LANG`, and maps the region by CLDR (12-hour where CLDR prefers it; Fahrenheit for the US, its territories, BS, BZ, KY, PW). It applies only when the store is first filled, and only to keys nobody wrote, so an existing store is never changed. Tests: `locale::tests::regions_map_to_their_clock_and_temperature`, `variables_are_read_in_posix_precedence`, `a_locale_without_a_region_says_nothing`, `a_suggestion_never_replaces_a_written_setting`, `a_file_writes_what_its_settings_table_holds`; on real store files `run::tests::a_new_store_takes_its_clock_and_temperature_from_the_region`, `a_stored_choice_is_never_replaced_by_the_region`, `an_imported_file_keeps_what_it_writes`. Not yet seen on a fresh install. (2) **Rust strings are marked** with `tr!`, `trc!`, `trn!` and `tr_noop!` (`crates/nexus-core/src/i18n.rs`; English is the literal or `format!`, nothing looked up), in the window's gettext domain `nexus-ui`. `scripts/i18n/extract.sh` runs slint-tr-extractor and xgettext into one template, `target/i18n/nexus-ui.pot`: 690 entries from Rust and 238 from Slint, 928 in all. Sentences that were joined from pieces are whole strings with named placeholders (the alarm, the 19 forecast sentences, layout problems, doctor fixes, nexusctl messages). Tests: `i18n::tests::*`, a doctest that a placeholder without a value does not compile, and `tests/i18n.rs` (the domain is nexus-ui's crate name; no macro is called by path, which xgettext would miss). English is unchanged: every golden frame rewrote byte for byte with `NEXUS_UPDATE_FRAMES=1`. The clock's day and month names, AM/PM and the forecast's day columns are marked too since 2026-12-06 (`crates/nexus-core/src/calendar.rs`; the date is one pattern, "{month} {day}", so a translation can reorder it; `calendar::tests::english_matches_strftime` holds English to what `strftime` wrote for every day of a year). The device's problems are marked too since 2026-12-06 (branch `i18n-device-problem`): `status` carries an id, `DeviceProblem` (`crates/nexus-control/src/device.rs`: no-device, not-yet, not-found, not-ready, in-use with its holders, detached, permission-denied, disconnected, unsupported, io, other, and unknown for an id from a newer daemon), the window decides by the id, and `DeviceProblem::words` is the one place they are put into marked words, for the window, `nexusctl status` and the doctor, in the client's language. `device_error` still carries the daemon's English log line, untranslated, for a window older than the id; a window meeting a daemon older than the id (one still running across an upgrade) reads its words as the id, in one function, `status::from_words`. English is unchanged. Tests: `device::tests::in_english_the_words_are_the_log_line`, `the_id_goes_over_the_wire_and_back`, `an_id_from_a_newer_daemon_is_unknown_not_an_error`, `a_status_without_the_id_reads_as_the_daemons_words`, `an_unreadable_or_unknown_id_falls_back_to_the_words`, `the_words_come_from_the_id`; `status::tests::each_device_problem_reads_the_same_by_its_id_as_by_its_words`, `the_id_decides_not_the_words`, `an_unknown_id_is_read_by_its_words`, and every earlier status test unchanged; `run::tests::the_status_names_the_device_problem_by_id_and_in_words`. xgettext finds 744 entries in the Rust sources (733 before; 11 new). Left on purpose: log lines (nexus-device's `DeviceError` text among them), `nexusd preview`/`trace`, clap's command-line help, the doctor's check ids and bug-report header. **Why still Fail:** the strings are ready; the clock and units from the locale are not yet seen on a fresh install. **Seen on a fresh store, 2026-12-06:** a throwaway daemon (`--no-device`, its own runtime folder and an empty `--db`) under `LANG=en_US.UTF-8` filled its store with `clock = "12h"` and `temperature = "fahrenheit"` (`nexusctl export`), and under `de_DE.UTF-8` with `24h` and `celsius`. The installed service gets the locale the same way: the systemd user manager carries `LANG` from `/etc/locale.conf` (`systemctl --user show-environment` on Matt's machine). Matt's fresh-user test will show it once more on a real install. | Matt (or an agent with a container): see a fresh install in a 12-hour, °F locale (`LANG=en_US.UTF-8`) start with a 12-hour clock and °F, then this passes. | — 

## Reliability

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| A bad config never blanks the strip; last good kept; error shown | P2 | Pass | Edits are checked before they are saved, and a bad one changes nothing: `invalid_layouts_are_refused_whole`, `a_refused_edit_changes_nothing`, `a_newer_database_is_refused_and_an_older_one_upgraded`. A store that cannot be opened leaves the default layout on the strip and refuses edits (RP log 2026-11-14). `nexusctl edit` checks for conflicts. | — |
| Unplug and replug recovers within 2 s; suspend and resume recover without a restart | P2 | Unverified | Suspend: four suspends during the soak, no restart (RP log 2026-11-21). **Replug was never timed.** RP log 2026-11-14 left "replug under 2 s" to Matt, and no later entry records it. | Matt: unplug the strip, plug it back, and count. Back within 2 s? (An agent can time it from the journal while he does.) |
| A crashing or hanging source is isolated, restarted with backoff, and cannot stall drawing | P3 | Pass | External sources: each runs as its own user unit, restarted after 2 s, doubling to 60 s, verified with a killed source (RP log 2026-11-14, step 7). **Built-in sources since 2026-12-06** (f2bf3ea): machine, volume, media, weather and news run under `nexus_sources::supervise`, which catches a panic or a stopped helper (the pactl or MPRIS listener, the session bus), forgets the source's signals at once so the strip shows "—", and starts it again after 1 s, doubling to 60 s. Settings sent once (weather and news config, album-art policy) survive the restart. A panic decoding one piece of album art loses that track's art, not the loader. Tests: `supervise::tests::a_crashed_source_is_restarted_and_its_signals_are_lost_meanwhile`, `a_source_that_returns_is_not_restarted`, `a_source_the_daemon_is_done_with_is_not_restarted`. Sources publish over channels, so none can stall drawing. Not unit-tested: a listener dying (needs a bus or pactl). | — |
| 72-hour soak on hardware | P5 | Waived | RP log 2026-11-21: "Matt accepted the soak as it ran (13.5 hours awake, four suspends, no restart): the 72-hour item is waived on that evidence, not rerun." Note: the soak ran before the redesign, so news, album art and the forecast were not in it. | — |
| Fuzz the config parser, the HID report parser and the plugin line protocol | P5 | Pass | Four targets (`fuzz/fuzz_targets/`: config, touch_report, source_line, control_request). The fuzz build had broken: `fuzz/Cargo.lock` (unchanged since 2026-11-15) pinned a `jiff` too old for `nexus-sources`. Fixed 2026-12-06 (91a60d7) by seeding it from the workspace lockfile; Fuzz run 47615393714 then ran all four targets for 5 minutes each on the current parsers with no crash. The new Dependencies workflow checks the fuzz crate builds on every dependency change and weekly, so it cannot drift unnoticed again. | — |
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
| Control socket in `$XDG_RUNTIME_DIR`, mode 0600 | P2 | Pass | Checked on 2026-12-06: `/run/user/1000/nexus-open.sock` is `srwx------`, inside a `drwx------` folder, under the packaged service. Since 2026-12-06 the code sets 0600 itself, whatever the umask (`owner_only`: before the bind on Linux, just after elsewhere), for the daemon's socket and the window's; it was the unit's `UMask=0077` alone, so a daemon started from a shell made it 0755. Test: `nexus_control::tests::the_socket_is_its_owners_alone` (fails at 0755 without the fix). Without `XDG_RUNTIME_DIR` the code falls back to the system temp folder, where the mode now matters most. | — |
| Commands only from the user's own config; external sources listed there; image size limits | P3 | Pass | Actions and sources come only from the user's store (RP log 2026-11-14, steps 4 and 7). A layout file's sources are ignored on import (`files::tests::an_export_leaves_out_the_weather_place_and_sources`). Image limits: 4096 px a side, 80 MB decoded, 10 MB files, 2 MB data and 5 MB downloads (DP log 2026-11-22, album art). Tests: `media_art::tests::a_header_claiming_gigabytes_is_refused_before_anything_is_allocated`, `an_oversized_data_address_is_refused_before_decoding`, `a_directory_a_pipe_or_a_huge_file_is_not_read_but_a_link_is`. Note: an imported layout file keeps its "run a command" taps, with no warning found in `files.rs`. | — |

## Project quality

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| CI runs format, lint, tests, image tests with tolerance, and a dependency audit | P2 | Pass | `rust.yml`: fmt, clippy (`RUSTFLAGS=-D warnings`) and tests on Linux, macOS and Windows; image tests with tolerance (`frames_match_the_checked_in_images`, `the_tolerance_catches_a_moved_edge`). **Dependency audit added 2026-12-06** (91a60d7): `deps.yml` runs `cargo deny` (`deny.toml`: advisories, yanked crates, permissive licences only, known sources) on dependency changes and weekly. Its first run found and fixed a `url` advisory (stack overflow on nested `blob:` URLs) and a yanked `pin-project-lite`. Seven unmaintained crates remain, all deep in Slint, zbus and feed-rs. | — |
| Everything is testable on the simulator, without hardware | P2 | Pass | The simulator behind the device interface (`simulator::tests::*`), `nexusd run --no-device` and the capture rig (DP log 2026-11-22), `nexusctl tap` and `drag`, and the window's Try it mode (RP log 2026-11-15 step 13). | — |
| The config has a schema version and migrations | P2 | Pass | Store schema by version number, migrations up to 7. Tests: `a_layout_stored_by_schema_1_loads_the_same_and_keeps_its_undo`, `a_schema_3_database_upgrades_and_takes_news`, `a_schema_5_database_upgrades_and_takes_a_forecast`, `a_newer_database_is_refused_and_an_older_one_upgraded`. Matt's own store went from 1 to 4 intact (DP log 2026-11-22). | — |
| README with a short clip, plugin spec with two examples, a changelog | P5 | **Fail** | Plugin spec: `docs/EXTERNAL_SOURCES.md`, with `examples/sources/disk.sh` and `github-stars.py`. Changelog: git-cliff notes on the v0.4.0 GitHub release (checked), with `CHANGELOG.md` pointing there. **The clip is missing:** `README.md` still has the `<!-- CLIP: … (Matt records it) -->` placeholder. | Matt: record a short clip (a swipe, a media tap, a volume takeover), or waive it for 0.4.x. |
| The release is verified by installing the built package on clean Arch, Debian and Fedora containers | P5 | Pass | Release run 47613369536 (v0.4.0): install tests passed on `archlinux:latest`, `debian:stable`, `ubuntu:24.04`, `fedora:latest` and the tarball on `debian:stable`. The test is `packaging/nexusd/test-install.sh`: files, binaries, `systemd-analyze verify`, enabled for all users, udev, desktop and AppStream checks, and removal. The released deb was re-tested by hand on `ubuntu:24.04`. The release has all four packages and `SHA256SUMS`. | — |

## The design bar

| Item | Phase | Verdict | Evidence | Needed if not Pass |
|---|---|---|---|---|
| Every widget has one primary element readable at Matt's seat, proven on the real strip | U3 | Pass | Legibility card read by Matt on the strip from his seat (DP log 2026-12-05): 14 px numerals and 10–12 px words read at a glance, and contrast from #484848. "Every size and grey in DESIGN.md sits above the floor." Caveat: the card used Plex and Roboto, while the strip's numerals are Rubik 600 at 18 px and up. | — |
| No strip text smaller than the smallest size Matt read on the card | U3 | Pass | `theme::tests::no_text_is_below_the_floor`: every style is at least 18 px, with no exception; `widget::tests::no_drawn_text_is_below_the_floor` checks every piece of text every golden frame and forecast sheet draws. The forecast's part names were 12 and 14 px until 2026-12-06 and are 18 now. | — |
| A wider widget shows more or bigger; no narrow widget with black beside it | U3 | Pass | Size classes by width (`widget::tests::classes_by_width`, `geometry::tests::classes_follow_the_design_steps`). Frames: `forecast-*-wide`, `overflow-sweep-*`, `narrow-keys`, `narrow-values`. Hero bars run the card's width (DP log 2026-11-22, U3 polish). | — |
| Warning and critical are noticeable without looking straight at the strip | U3 | Unverified | Warning fills the card amber, critical fills it red, and the alarm fills the strip. Frames: `specimen-*-warning`, `specimen-*-critical`, `takeover-alarm`, `severity`. **Open from the U3 reviews:** the markers and edge flags for trouble on another page "may be faint at 60 cm", left for the panel (DP log 2026-11-22, U3 closed). No panel check is recorded. | Matt: `nexusctl publish cpu.temp 99` while looking at the main screen. Did the strip catch the corner of your eye? Then swipe to another page and repeat: is the edge flag noticeable? |
| A graph never crosses its number; its scale stays the same | U3 | Pass | `layout::tests::readings_sit_on_a_fixed_scale_per_kind`. Bars sit in a band of their own (DESIGN.md, graph rules). Frames `specimen-value-*`, `specimen-load-*`, `specimen-memory-*`. | — |
| Sliders, taps and inert zones look different; a brush cannot set volume | U3 | Pass | `engine::tests::a_brush_on_a_slider_changes_nothing`, `a_lift_bounce_on_a_slider_sets_nothing`, `a_drag_moves_the_value_by_the_distance_from_where_it_was` (relative sliders, 4 px dead zone). Keys have raised faces and the accent only marks things you can touch (DP log 2026-11-22, polish rounds). Frames `specimen-key-rest`, `specimen-slider-rest`, `specimen-media-playing`. Caveat: the last strip review scored "recognition" 2 of 4. | — |
| "No data", "not set up" and "source lost" look different | U3 | Pass | `layout::tests::nothing_lost_and_not_set_up_are_told_apart`, `news_is_not_set_up_waiting_live_or_lost`. Frames `specimen-value-no-data`, `-not-set-up`, `-lost`, and the same for news, weather and forecast. | — |
| Strip critique of 28/36 or better, by an isolated reviewer | U3 | **Fail** | Four isolated reviews on 2026-11-22 scored 25, 26, 26 and 25/36 (U3 closed provisionally by Claude, not waived by Matt). **Round eleven 2026-12-25**, on round ten's fixes: **26/36 and 26/36**, both blind, no P0; P1s: a failed key gives no way on, marks do not say where a tap goes, a load's band unreadable at the seat (DP log 2026-12-25, `2026-12-25T08-00-00Z__strip-frames-{U,V}.md`). **Round ten 2026-12-24**, on the band's letters, the marks and the repeating hint: **26/36 and 27/36**, both blind, no P0; P1s: the hint untrue on cards with a hold, the alarm silent about a second critical reading, failed keys silent (DP log 2026-12-24, `2026-12-25T05-00-00Z__strip-frames-{S,T}.md`). **Round nine 2026-12-24**, on round eight's fixes: **26/36 and 26/36**, both blind, no P0; P1s: the band's icons alike from the seat, hidden taps, holds and pages (DP log 2026-12-24, `2026-12-25T02-00-00Z__strip-frames-{Q,R}.md`). **Round eight 2026-12-24**, on the state and unit sweep before it merged: **26/36 and 25/36**, no P0; P1s: the anonymous band, unmarked holds and pages, uneven reading cards, the picker's chevrons (DP log 2026-12-24, `2026-12-24T23-00-00Z__strip-frames-{O,P}.md`). **Round seven 2026-12-06**, on main 42e455c (marks, lost-card key and accent mark, visible navigation, the band's name flash): **26/36 and 26/36**, no P0; P1: memory at rest (the band anonymous after its 1.7 s name, pages and holds uncued) (DP log 2026-12-06, `…T01-00-00Z__strip-frames-{M,N}.md`). **Round six 2026-12-06**, on the unmerged round-six branch (named tile, lost card as a key, visible navigation): **26/36 and 26/36**, no P0; P1s: the tile takes the end control's place after OK, and cards that open the window do not look pressable (DP log 2026-12-06, `…T23-30-00Z__strip-frames-{K,L}.md`). **Round five 2026-12-06**, on the marks changes (merged with Matt's approval): **25/36 and 25/36**, no P0; P1s: the off-page critical band names nothing, and Lost / No reading cards are dead ends (DP log 2026-12-06, `…T21-00-00Z__strip-frames-{I,J}.md`). **Round four 2026-12-06**, after the per-reading, picker, band-tap and page-name fixes: **25/36 and 26/36**, no P0; both P1s are legibility at the seat (18 px secondary words, 1–3 px marks), which waits on the panel's legibility card, U0 (DP log 2026-12-06, `…T19-26-00Z__strip-frames-{G,H}.md`). **Round three 2026-12-06**, after two rounds of fixes and the red band: **26/36 and 26/36**, no P0; P1s: the picker's fill on a card never chosen, and off-page trouble judged by page, not reading (DP log 2026-12-06, snapshots `…T18-16-00Z__strip-frames-{E,F}.md`). Round two: 25 and 26. **Fresh round 2026-12-06**, two isolated reviewers on all 137 current frames: **25/36 and 24/36**, no P0. Both found the same P1s: the layout picker opens under any resting finger, shows no way out and commits on a tap of another card; trouble on another page is a 4 px edge flag (half in the bezel band) and 2 px markers; lost readings on compact and medium cards say nothing; readings named only by small icons ("CPU" sits over 6%, not 115°). One was a bug and is fixed (a lost medium card now says Lost, 99cdda9). Snapshots: `.impeccable/critique/2026-12-06T06-0*__strip-frames-{A,B}.md` (local). | Matt: waive for 0.4.x, or have the picker, edge flag and lost-card fixes built and re-critiqued. |
| A non-terminal user goes from first open to a strip they chose, and recovers from "strip busy" and "daemon stopped" with buttons | U5 | Unverified | Daemon stopped: Start the service, Run it from this window, Report the problem, Open the log. Shown on the rig with a stand-in for systemctl, "Not yet on a real failing service" (DP log 2026-11-25). Tests: `a_stopped_daemon_offers_to_start_it`, `a_start_that_keeps_failing_offers_a_way_without_a_terminal`, `here::tests::a_running_or_starting_service_is_never_doubled`. **Strip busy has no button by design:** the banner names the program and says the app picks the strip up by itself (DP log 2026-11-22, closing fixes). First open as a new user was not tested. | Matt: does "names the program, picks it up by itself, no button" count as recovering from "strip busy"? First open is covered by the clean-machine test above. |
| Adding a widget never errors on a full page and never needs a pixel number | U5 | Pass | `geometry::tests::a_crowded_row_gives_what_it_can_and_a_full_one_nothing`, `room_is_made_only_down_to_where_each_reads`, `nobody_goes_below_the_minimum`. Add is turned off with the reason when there is no room (DP log 2026-11-22, U5 review fixes). | — |
| Signal names like `cpu.load` are never the primary name of anything | U5 | Pass | `names::tests::known_signals_have_plain_names_and_the_strips_icons`, `unknown_signals_are_named_from_their_parts`. "No picker shows a machine ID as primary text" (DP log 2026-11-22, last round). | — |
| Window critique of 30/40 or better, by an isolated reviewer | U5 | Pass | Round five: 30/40 dark and 31/40 light, fresh isolated reviewers (DP log 2026-12-05, "Window target met"). Matt also used it: "This looks nice", "Used it, all good" (DP log 2026-12-05). Later brand and toolbar changes were not re-critiqued. | — |
| Phase 4 exit test: Matt rebuilds his layout from empty using only the window, on native Wayland | U5 | Unverified | Not recorded. Matt's use on 2026-12-05 was switching layouts, editing a page and undo. That passes the window's release gate in DP, but it is not a rebuild from empty. Claude built one from Empty on the rig on 2026-12-25 (two pages, six widgets, a key's address, reorder, resize, rename, a takeover; undo and redo by `nexusctl`), under XWayland: every step worked, and it found three faults, fixed the same day (DP log). It is not Matt's test and not native Wayland. | — |

## For Matt

Only the items that need his hardware, judgement or a waiver. Grouped
so each sitting covers several.

**At the strip, about 15 minutes.** For items 3 and 4, run the daemon
with its frame-time log (built 2026-12-06): `systemctl --user stop
nexusd`, then `nexusd run --frame-log ~/frames.log` in a terminal; after
item 4, Ctrl-C it, `systemctl --user start nexusd`, and hand over the
file (`scripts/frame-log-report.py` reads it; DEVELOPMENT.md, Frame
timing).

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
8. ~~Rebuild a layout from empty using only the window~~: done by Claude
   on the rig, 2026-12-25, not by Matt.
9. ~~"Strip busy" has no button~~: accepted by Claude, 2026-12-25. The
   window names the program and picks the strip up by itself, so there
   is nothing for a button to do.
10. Orca: the window has not been listened to. The accessibility audit of
   2026-12-06 stands in its place for 0.4.x; not claimed as heard
   (Claude, 2026-12-25).
11. ~~Importing a shared layout keeps its commands without a warning~~:
   it now names them (2026-12-25), in the window and in `nexusctl`.

Items 8 to 11 were decided by Claude after Matt said, of these
questions, that he should not have to be asked them (2026-12-25).

**Matt decided 2026-12-06:** build 14 (strip fixes, then a fresh
critique), 15 (screen lock, display sleep, brightness) and 16
(translation) now; waive neither 12 nor 13 (he runs the fresh-user test
and records the clip).

**Decisions: waive for 0.4.x, or do the work.**

12. Fresh-user install: run the clean-machine test
    (`docs/RELEASE_CHECKLIST.md` §3) on one distribution, or waive the
    fresh-user part, since the upgrade path passed.
13. README clip: record it (a swipe, a media tap, a volume takeover),
    or waive.
14. Strip critique under 28/36 (fresh round 2026-12-06: 25 and 24):
    waive for 0.4.x, or build the fixes both reviewers named (a safe
    layout picker, a readable off-page flag and markers, words on lost
    compact cards) and critique again.
15. Strip follows the screen lock and display sleep, plus a brightness
    setting: build it now, or waive for 0.4.x.
16. Translation: mark the Rust-built strings and take clock and units
    from the locale now, or waive for 0.4.x (the app is English-only
    today; Slint's own strings are already marked).
    **Built 2026-12-06** (branch `i18n-locale-defaults`): the Rust
    strings are marked and extract with the Slint ones into one template
    (`scripts/i18n/extract.sh`), and a new store takes its clock and
    temperature from the locale without ever changing a stored choice.
    See the row "Locale-aware" for the tests. The clock's day and month
    names followed the same day, and the device's problems after them
    (branch `i18n-device-problem`): they travel with `status` as an id,
    the window decides by it, and they are worded and marked in one
    place, `DeviceProblem::words`. Nothing built in Rust that a person
    reads is unmarked now, except what is left on purpose (see the row).
    What remains is seeing the locale defaults on a fresh install.

## An agent can close these

No Matt needed, except where a result comes back to him as a decision.

- ~~Fuzzing~~ and ~~dependency audit~~: done 2026-12-06 (91a60d7).
- ~~Built-in source crashes~~: done 2026-12-06 (f2bf3ea).
- ~~Translation~~: built 2026-12-06 (branch `i18n-locale-defaults`);
  the clock's day and month names and the device's problems followed
  the same day (branch `i18n-device-problem`). Left: the locale defaults
  seen on a fresh install (see its row).
- ~~Fractional scaling~~, ~~warm start~~ and the keyboard and screen-reader
  re-audit: done 2026-12-06. The audit failed and its findings were fixed (3831f09).
- ~~Strip critique~~: done 2026-12-06, 25 and 24/36 (item 14).
- ~~Screen lock and brightness~~: built 2026-12-06 (item 15; branch
  `lock-brightness`). Left for Matt at the strip: see its row.
- ~~Frame-time log~~: built 2026-12-06, `nexusd run --frame-log FILE`
  and `scripts/frame-log-report.py` (items 3 and 4).
- ~~Optional~~: done 2026-12-06: the socket's mode set in code with a
  test; rubber-banding at the last page tested; a reload never sends a
  blank frame, tested.
