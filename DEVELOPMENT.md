# Development

Nexus Open is one Cargo workspace. Cargo is the only build system; the
Makefile is a few shortcuts over it.

## Architecture

```text
 sensors, MPRIS, weather,        ┌───────────────────────────────┐
 news, your own programs ──────► │ nexusd run (systemd user unit)│
                                 │  engine: layout → 640×48 RGBA │ ── hidraw ──► the strip
 the strip's touches ──────────► │  store: SQLite, sole writer   │ ◄── touches ─
                                 └──────────────┬────────────────┘
                                                │ control socket
                                                │ ($XDG_RUNTIME_DIR/nexus-open.sock)
                                  ┌─────────────┴─────────────┐
                                  │                           │
                        nexusd ui (settings window)      nexusctl
                        edits + the live frame stream    edits, status, doctor
```

The daemon draws every frame and is the only process that writes the
store. The settings window and `nexusctl` send it edits over the control
socket; the window's preview is the daemon's own frame stream, the exact
bytes going to the strip, not a second renderer.

| Crate | What it holds |
| --- | --- |
| `crates/nexus-core` | The layout model, the engine, the renderer and the gesture recognizer. Pure: no USB, sockets or threads, so all of it is tested without hardware |
| `crates/nexus-device` | The wire protocol, Linux hidraw access, an in-memory simulator, and the catalog of Corsair devices |
| `crates/nexus-sources` | Built-in sources: this machine's readings, the weather, news headlines, and the session (screen lock, display and system sleep) |
| `crates/nexus-store` | The SQLite store: layouts, settings, sources, undo history ([docs/STORAGE.md](docs/STORAGE.md)) |
| `crates/nexus-control` | The control protocol between the daemon and its clients |
| `crates/nexus-doctor` | The checks behind `nexusctl doctor` and the window's onboarding |
| `crates/nexus-ui` | The settings window, built with Slint |
| `crates/nexusd` | The daemon binary: `run`, `ui`, `trace`, `preview` |
| `crates/nexusctl` | The command line |

The strip's protocol is in [docs/USB_PROTOCOL.md](docs/USB_PROTOCOL.md);
the design system, with its tokens and reference frames, in
[DESIGN.md](DESIGN.md).

## Prerequisites

- Rust 1.100. `rust-toolchain.toml` pins it, so rustup picks it up.
- On Linux, the fontconfig headers: `libfontconfig-dev` (Debian, Ubuntu)
  or `fontconfig-devel` (Fedora); Arch has them in `fontconfig`.

Cap cargo's parallel jobs at 6 (`-j 6`, or `CARGO_BUILD_JOBS=6`).
Unlimited parallel builds of this workspace have run out of memory. The
Makefile and the pre-push hook do this for you.

## Build, test, lint

```
cargo build -j 6 --workspace --locked
cargo test -j 6 --workspace --locked
cargo fmt --all --check
cargo clippy -j 6 --workspace --all-targets --locked -- -D warnings
```

or `make build`, `make test`, `make lint`. CI (`.github/workflows/rust.yml`)
runs the same on Linux, macOS and Windows, plus a render-cost check on
Linux:

```
cargo run --release --locked -p nexus-core --example render_cost
```

Turn on the pre-push hook once per clone, so a push runs fmt, clippy and
the tests first:

```
make hooks    # git config core.hooksPath scripts/hooks
```

## Running it

Without the strip, with made-up readings:

```
cargo run -j 6 -p nexusd -- run --no-device --demo
cargo run -j 6 -p nexusd -- ui     # in another terminal
```

`--no-device` never opens the strip. A second daemon refuses to start
while one already listens on the socket, so beside your service give it
its own runtime folder and store (`XDG_RUNTIME_DIR=... nexusd run
--no-device --db PATH`, and the same `XDG_RUNTIME_DIR` for `nexusd ui`),
as the UI rig below does.

To use your build every day, as your user service:

```
scripts/nexusd-dev-install.sh     # or: make dev-install
```

It builds a release, installs `nexusd` and `nexusctl` to `~/.local/bin`,
the unit to `~/.config/systemd/user`, the menu entry under
`~/.local/share`, and restarts the service. Rerun it after every change.
Undo it with `systemctl --user disable --now nexusd` and deleting those
files.

## Golden frames

`crates/nexus-core/tests/frames.rs` draws every scene, default page,
takeover and widget specimen with the shipped renderer and compares each
with the PNG checked in under `crates/nexus-core/tests/frames/`. After a
deliberate change to the drawing, look at the new frames, then rewrite
the checked-in ones and review the diff:

```
cargo run -j 6 -p nexus-core --example design_system -- OUT_DIR [EARLIER_DIR]
NEXUS_UPDATE_FRAMES=1 cargo test -j 6 -p nexus-core --test frames    # or: make frames
```

## Touch

The strip senses one axis. `nexusd trace FILE` records raw touches beside
a running daemon; `cargo run -p nexus-core --example replay -- FILE`
prints what each touch was read as. Recordings that must keep being read
the same way live in `crates/nexus-core/tests/traces/`, named by the
gesture they must produce (`tap-*`, `hold-*`, `swipe-*`, `pick-*`,
`menu-*`), and `tests/traces.rs` replays them.

`nexusctl tap X`, `hold X` and `drag X1 X2` act on the strip as a finger
would, through the daemon.

## Frame timing

`nexusd run --frame-log FILE` writes a line per touch report read from
the strip and per frame drawn, on the daemon's clock: when drawing began,
how long drawing and sending took, and whether the strip was animating.
`scripts/frame-log-report.py FILE` reads it: frame-to-frame gaps while
animating (a gap over 1.5 × 16 ms counts as dropped frames) and the time
from a finger landing to the end of sending the next frame. Touches sent
with `nexusctl` are not logged (they come through the socket, not the
strip). Measure a release build on the strip: a debug build draws a
frame in up to ~10 ms and drops frames of its own. To time the user's
own daemon: `systemctl --user stop nexusd`, run
`nexusd run --frame-log ~/frames.log` in a terminal for the session,
stop it, `systemctl --user start nexusd`.

## Testing the settings window

`scripts/ui-rig/rig.sh` runs a throwaway daemon (no device, its own store,
runtime folder and session bus) and the window in a headless KWin session,
and takes screenshots and clicks. It never touches the real strip, your
daemon, your layout or your desktop. Run `rig.sh` with no arguments for its
commands, and `rig.sh down` when done.

Test-only environment variables, for the rig and the tests:
`NEXUS_UI_SCHEME` (light or dark), `NEXUS_UI_FAKE_DEVICE` (pretend a
device problem), `NEXUS_UI_SERVICE_STUB` (run a stub in place of
`systemctl`) and `NEXUS_UI_FIRST_RUN`.

## Translation

Every word a person reads is marked for translation, in one gettext
catalogue, the domain `nexus-ui`:

- In the window's `.slint` files, with `@tr("…")`. Each string has its
  component's name as its context.
- In Rust, with the macros in `crates/nexus-core/src/i18n.rs`:
  `tr!("Lost")`, `tr!("Lost {time}", time = t)` (a sentence with values is
  one string with named placeholders, never pieces joined), `trc!("forecast",
  "Dry")` with a context, `trn!("{n} page", "{n} pages", n, n = n)` for a
  count, and `tr_noop!` for text stored or compared in English and
  translated where it is shown (`nexus-ui`'s `i18n::shown`). Write them
  bare, after `use nexus_core::tr;`, never `nexus_core::tr!`, or the
  extractor misses them (`crates/nexus-core/tests/i18n.rs` checks). A
  comment starting `Translators:` just before a string goes into the
  catalogue with it; when the string starts a line of its own, put the
  comment inside the macro, on the line just before it.

There are no translations yet: the macros give the English as written,
at no cost. Log lines, `nexusd preview` and `trace`, and the command-line
help that clap builds from doc comments stay in English.

Never decide by matching shown words, or they cannot be translated. Why
the daemon has no strip travels with `status` as an id
(`nexus_control::DeviceProblem`); clients decide by it and word it with
`DeviceProblem::words`. nexus-device's `DeviceError` text is the
daemon's English log line, also sent as `device_error` for windows older
than the id, so it is never marked.

To extract every marked string into one template:

```
cargo install --locked slint-tr-extractor@1.18.1   # once; the same version as Slint
scripts/i18n/extract.sh                             # writes target/i18n/nexus-ui.pot
```

It needs GNU gettext 0.24 or later (`xgettext` reads Rust from then on)
and takes another output path as its argument.

## Locale

A new store takes its clock (12 or 24 hour) and temperature (°C or °F)
from the regional settings, through `locale::regional()` in
`crates/nexusd/src/locale.rs`: the POSIX variables `LC_ALL`, then
`LC_TIME` or `LC_MEASUREMENT`, then `LANG`, mapped by region from the
Unicode CLDR data. It applies only when the store is first filled, and
only to a setting nobody has written; a store that already holds a layout
is never changed by it. Another system supplies its own reading in
`regional()`.

## Fuzzing

`fuzz/` holds cargo-fuzz targets for every parser that takes outside
input: layout text, touch reports, source lines and control requests.
`.github/workflows/fuzz.yml` runs them weekly. Locally:

```
cd fuzz && RUSTC_BOOTSTRAP=1 cargo fuzz run config -- -max_total_time=60
```

## Packaging

`packaging/nexusd/stage.sh` is the one list of files the package
installs; the Arch, deb and rpm packages and the tarball all pack it.

```
MAKEPKG_FLAGS=--nodeps packaging/nexusd/arch/build-local.sh   # or: make package
```

builds the Arch package from `git archive HEAD` (committed files only)
into `target/dist/`. [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md)
has the rest: the deb, rpm and tarball, the container installs, and the
release itself.

| Path | What it is |
| --- | --- |
| `packaging/nexusd/` | the build scripts per format, the package hook, the install test |
| `packaging/systemd/` | the user unit and its preset |
| `packaging/udev/70-nexus-open.rules` | the packaged rule: the strip only |
| `packaging/udev/70-nexus.rules` | the development rule, not packaged: also opens the devices still being built |
| `packaging/desktop/` | the menu entry and the AppStream metainfo |

## Layout

```text
crates/           the workspace (see the table above)
docs/             user and design docs, the plans, protocol notes
examples/sources/ example external sources
fuzz/             cargo-fuzz targets
packaging/        everything the packages install, and how they are built
scripts/          nexusd-dev-install.sh, the pre-push hook, the UI rig, the soak recorder,
                  the translation extractor (i18n/extract.sh)
```
