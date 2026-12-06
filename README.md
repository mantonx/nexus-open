# Nexus Open

Linux software for the Corsair iCUE Nexus, the 640×48 touch strip that sits
above a keyboard. Corsair makes no Linux software for it; Nexus Open is an
open source (MIT) alternative. It is not made or endorsed by Corsair.

<!-- CLIP: a short clip of the strip on a desk goes here (Matt records it):
     a swipe between pages, a tap on a media control, and a takeover when
     the volume changes. Keep it under 10 seconds and a few MB, e.g.
     docs/media/strip.webm, embedded as a link to the file. -->

[![Release](https://img.shields.io/github/v/release/mantonx/nexus-open)](https://github.com/mantonx/nexus-open/releases/latest)
[![Rust](https://github.com/mantonx/nexus-open/actions/workflows/rust.yml/badge.svg)](https://github.com/mantonx/nexus-open/actions/workflows/rust.yml)
![License](https://img.shields.io/badge/license-MIT-blue)

## What it is

The strip becomes a glance display and a control surface: the time,
temperatures and load, network, the weather and what is playing, at a
glance; media, volume and launchers under a finger. You arrange it as pages
of widgets and swipe between them. When something changes, such as the
track or the volume, a takeover covers the page for a moment.

You set it up in a native settings window with a live preview. Every edit
shows on the strip at once and can be undone. There is no account, no cloud
service, and no root once it is installed.

## How it is built

A small daemon, `nexusd`, runs as a systemd user service. It reads the
machine's sensors, the media player (MPRIS) and the weather, draws the strip
with its own renderer, and talks to the strip over hidraw; a udev rule gives
the user at the computer access. Its layouts live in one SQLite database,
and the daemon is the only program that writes to it. The settings window
(`nexusd ui`, built with Slint) and the command line (`nexusctl`) send it
edits over a socket in your runtime folder. Your own programs can feed the
strip too, by printing lines the daemon reads.

## Install

You need a 64-bit PC (x86_64) running desktop Linux with systemd. Download
the file for your distribution from the
[releases page](https://github.com/mantonx/nexus-open/releases/latest)
(replace `VERSION` below with the one you downloaded):

| Distribution | Install |
| --- | --- |
| Arch Linux | `sudo pacman -U nexus-open-VERSION-1-x86_64.pkg.tar.zst` |
| Debian 13+, Ubuntu 24.04+ | `sudo apt install ./nexus-open_VERSION_amd64.deb`, or open the file in your software centre |
| Fedora | `sudo dnf install ./nexus-open-VERSION-1.x86_64.rpm`, or open the file in GNOME Software |
| Anything else | unpack `nexus-open-VERSION-x86_64-linux.tar.gz` and run `./install.sh` (installs under your home folder; it prints the one `sudo` command for the udev rule) |

An AUR package is coming: the AUR's `nexus-open` is still the old app, and
will be updated to this one. Until then, use the Arch package from the
releases page, or build it from a checkout with
`packaging/nexusd/arch/build-local.sh`.

[docs/INSTALL.md](docs/INSTALL.md) has the details for each distribution,
what the package installs, how to turn the service off, and how to
uninstall.

## First run

1. Plug in the strip, before or after installing. The package gives the
   person at the computer access to it and starts the service, so within a
   few seconds of the install the strip shows the time and your
   computer's readings. No logout and no replug.
2. Open **Nexus Open Settings** from your app menu. The header says "Strip
   connected", and the window shows every page of the layout. Click one to
   edit it; each change shows on the strip at once, and Ctrl+Z undoes it.
3. On the strip, swipe left and right to change page; tap a widget to run
   its action (play and pause, a launcher), or hold it for its second one.

If the strip stays dark, the settings window names the problem and the
fix. From a terminal, `nexusctl doctor` does the same.

**Coming from the old Nexus Open** (0.3.8 and earlier): the new package
replaces it and stops its service. To bring your old layout across, run
`nexusctl import-legacy`.

## Set it up

- [docs/LAYOUT.md](docs/LAYOUT.md): every setting of a layout, for editing
  it as text with `nexusctl edit`, or sharing it with `export` and `import`.
- [docs/EXTERNAL_SOURCES.md](docs/EXTERNAL_SOURCES.md): show readings from
  your own programs and scripts on the strip.

## When something is wrong

`nexusctl doctor` checks everything the strip needs and says how to fix
what is wrong. The settings window runs the same checks and shows a
problem in its header. [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)
explains each check.

## Build from source

Rust 1.100 (the version is pinned in `rust-toolchain.toml`) and, on Linux,
the fontconfig headers (`libfontconfig-dev` or `fontconfig-devel`).

```
cargo build --release --locked -p nexusd -p nexusctl
scripts/nexusd-dev-install.sh   # installs under ~/.local and runs the service
```

`nexusd run --no-device --demo` runs without the strip, with made-up
readings; the settings window's preview shows what it would draw.
[DEVELOPMENT.md](DEVELOPMENT.md) covers the code, the tests and the
development loop; [CONTRIBUTING.md](CONTRIBUTING.md) how to send a change.
Packaging lives in `packaging/`.

## License

MIT. See [LICENSE](LICENSE). The fonts compiled into the app are under the
OFL, MIT and Bitstream Vera licences; see
`crates/nexus-core/assets/fonts/licenses/`.
