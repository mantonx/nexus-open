<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/brand/lockup-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/media/brand/lockup-light.png">
    <img alt="Nexus Open" src="docs/media/brand/lockup-light.png" width="440">
  </picture>
</p>

<p align="center">
  <strong>A home screen and control surface for the Corsair iCUE Nexus touch strip</strong>
</p>

<p align="center">
  <a href="https://github.com/mantonx/nexus-open/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/mantonx/nexus-open?label=release&color=b6a2ff"></a>
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-b6a2ff"></a>
</p>

<p align="center">
  <img alt="The strip's home page: the time and date, the weather, and the song playing with a pause key" src="docs/media/strip/strip-home@3x.png" width="100%">
</p>

The iCUE Nexus is the 640×48 touch strip that sits above a keyboard.
Nexus Open makes it a small companion for your desk: the time, the
weather and how your computer is doing at a glance, and your music,
volume and favourite apps under a finger. You arrange it as pages and
swipe between them, in a friendly settings window where every change
shows on the strip at once.

It is free and open source (MIT), with no account and no cloud service.
It is not made or endorsed by Corsair.

<!-- CLIP: a short clip of the strip on a desk goes here (Matt records it):
     a swipe between pages, a tap on a media control, and a takeover when
     the volume changes. Keep it under 10 seconds and a few MB, e.g.
     docs/media/strip.webm, embedded as a link to the file. -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/window-editor-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/screens/window-editor-light.png">
  <img alt="The settings window: every page of the layout as a live picture of the strip, with the selected widget's settings beside them" src="docs/media/screens/window-editor-light.png" width="100%">
</picture>

## What it does

### At a glance, and under a finger

The strip reads out what you want to know from your seat: the time, the
weather now and later, your processor's and graphics card's temperature
and load, memory, network speed, what's playing, and the latest news
headlines. It's a control surface too: play, pause and skip, set the
volume with a slider, and open your favourite apps with a tap.

<img alt="The System page: processor and graphics temperatures with their load, memory and network speed, each over a bar" src="docs/media/strip/strip-system@3x.png" width="100%">
<img alt="The Launch page: Terminal, Browser, Steam and Focus keys" src="docs/media/strip/strip-launch@3x.png" width="100%">

What can be pressed looks like a key, in your accent colour. Readings
stay calm and cream-coloured until something needs your attention.

### Pages you arrange

Put widgets side by side on as many pages as you like, and swipe along
the strip to move between them. Each widget grows as you give it more
room, from a single number to the full picture. Choose °C or °F, a 12-
or 24-hour clock, the accent colour, the lettering, and whether the
strip dims at night.

<img alt="A Weather page: the clock, &quot;Dry tonight&quot;, and the morning, evening and tomorrow with their temperatures" src="docs/media/strip/strip-forecast@3x.png" width="100%">

Keep several layouts, one for work and one for games, say. Hold a
finger still, then slide, and the strip shows your layouts to choose
from.

<img alt="The layout picker: Default, Desk and Gaming as a row of keys, with Gaming highlighted" src="docs/media/strip/strip-layout-picker-settled@3x.png" width="100%">

### Takeovers, for a moment

When the song changes or you turn the volume up, a takeover covers the
page for a few seconds to show it, then steps aside. You choose which
takeovers you want and how long they stay.

<img alt="The now-playing takeover: the artist, the song title, its progress, and previous, pause and next keys" src="docs/media/strip/strip-now-playing@3x.png" width="100%">
<img alt="The volume takeover: 72 percent, up 8, on a slider" src="docs/media/strip/strip-volume@3x.png" width="100%">

### An alarm you can't miss

Set a limit on a reading, and if it goes past it, the whole strip turns
red and says what's wrong and what to check. Tap OK, and that reading's
card stays red until it cools down.

<img alt="The alarm: the whole strip red, &quot;CPU is too hot, over its 95° limit, check the fans&quot;, 97°, and an OK key" src="docs/media/strip/strip-alarm@3x.png" width="100%">

### Set up in a window, not a text file

**Nexus Open Settings** shows every page as a live picture of the strip.
Click a widget to change it, drag to move or resize it, and add new ones
from a gallery that shows your real readings. Every change shows on the
strip at once, and Ctrl+Z takes it back. **Try it** turns your clicks on
the pictures into touches, so you can test a page without reaching for
the strip.

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/window-add-dark.png">
        <source media="(prefers-color-scheme: light)" srcset="docs/media/screens/window-add-light.png">
        <img alt="Add to the strip: a gallery of readings, controls, time and weather, each previewed with live values" src="docs/media/screens/window-add-light.png">
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/window-settings-dark.png">
        <source media="(prefers-color-scheme: light)" srcset="docs/media/screens/window-settings-light.png">
        <img alt="Settings: temperature unit, clock, accent colour, weather town, lettering and dimming" src="docs/media/screens/window-settings-light.png">
      </picture>
    </td>
  </tr>
</table>

Prefer text? Every setting can also be written by hand: see
[docs/LAYOUT.md](docs/LAYOUT.md). Your own programs and scripts can show
their readings on the strip too: see
[docs/EXTERNAL_SOURCES.md](docs/EXTERNAL_SOURCES.md).

## Install

Nexus Open is available for Linux today, on a 64-bit PC (x86_64) with
systemd. Versions for macOS and Windows are planned.

Download the file for your system from the
[releases page](https://github.com/mantonx/nexus-open/releases/latest),
then open it in your software centre, or install it from a terminal
(put the version you downloaded in place of `VERSION`):

**Debian 13 or newer, Ubuntu 24.04 or newer**

```
sudo apt install ./nexus-open_VERSION_amd64.deb
```

**Fedora 40 or newer**

```
sudo dnf install ./nexus-open-VERSION-1.x86_64.rpm
```

**Arch Linux**

```
sudo pacman -U nexus-open-VERSION-1-x86_64.pkg.tar.zst
```

**Any other distribution**

```
tar -xzf nexus-open-VERSION-x86_64-linux.tar.gz
cd nexus-open-VERSION-x86_64-linux
./install.sh
```

The tarball installs in your home folder and prints the one `sudo`
command it needs, for the rule that lets you use the strip.

[docs/INSTALL.md](docs/INSTALL.md) has more on each one: what the
package installs, how to turn the service off, and how to uninstall.

## First run

1. **Plug in the strip**, before or after installing. Within a few
   seconds of the install it shows the time and your computer's
   readings. There is no need to log out or replug it.
2. **Open Nexus Open Settings** from your app menu. The first time, it
   offers a few layouts to start from (Everything, Monitor, Music and
   Minimal), or you can keep the one on the strip. At the top of the
   window it says "Strip connected".
3. **Make it yours.** Click a page to edit it. Each change shows on the
   strip at once, and Ctrl+Z undoes it.
4. **On the strip**, swipe left and right to change page. Tap a widget to
   use it (play and pause, open an app), or hold it for its second
   action.

If the strip stays dark, the settings window says why and how to fix it,
often with a button that does it for you.
[docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) goes through each
check.

## Questions

**Which systems does it run on?**
Linux today. Versions for macOS and Windows are planned.

**Is this from Corsair?**
No. Nexus Open is an independent, open source project. It is not made,
endorsed or supported by Corsair, and it contains nothing from Corsair's
software. Corsair and iCUE are trademarks of Corsair.

**Does it work with my other Corsair devices?**
Not yet: today it is for the iCUE Nexus strip. Support for other Corsair
devices is planned, so that Nexus Open can grow into an open alternative
to iCUE ([docs/DEVICES_PLAN.md](docs/DEVICES_PLAN.md)). To see what it
finds plugged in, run `nexusctl devices`.

**Do I need the terminal?**
No. You install it from a package and set it up in the settings window.
The command line, `nexusctl`, is there for people who like one.

**Does it send anything over the internet?**
Only to show what you ask for. For the weather it sends your town (or
coordinates) to [Open-Meteo](https://open-meteo.com), and nothing else.
It reads the news feeds you add. It fetches album covers from where your
music player got them, which you can limit to covers on your computer,
or turn off, in Settings. There is no account, and nothing is collected.

**I used the old Nexus Open (0.3.8 or earlier).**
The new package replaces it and stops its service. Quit the old app
before you install, and run `nexusctl import-legacy` to bring your old
layout across. [docs/INSTALL.md](docs/INSTALL.md#coming-from-the-old-nexus-open)
has the steps.

**Is there an AUR package?**
Coming soon. The AUR's `nexus-open` is still the old app, and will be
updated to this one. Until then, use the Arch package from the releases
page.

## Contributing

Bug reports, ideas and pull requests are all welcome. If something does
not work, the settings window's **Copy diagnostics** gives you what to
paste into an [issue](https://github.com/mantonx/nexus-open/issues).
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to send a change.

### How it is built

A small daemon, `nexusd`, runs as a systemd user service, never as root.
It reads the machine's sensors, the media player (MPRIS) and the
weather, draws the strip with its own renderer, and talks to the strip
over hidraw; a udev rule gives the person at the computer access. Your
layouts live in one SQLite database, and the daemon is the only program
that writes to it. The settings window (`nexusd ui`, built with Slint)
and the command line (`nexusctl`) send it edits over a socket in your
runtime folder. The window's preview is the daemon's own frames, the
same pixels the strip shows.

### Build from source

You need Rust 1.100 (pinned in `rust-toolchain.toml`) and, on Linux, the
fontconfig headers (`libfontconfig-dev` or `fontconfig-devel`).

```
cargo build --release --locked -p nexusd -p nexusctl
scripts/nexusd-dev-install.sh   # installs under ~/.local and runs the service
```

`nexusd run --no-device --demo` runs without the strip, with made-up
readings; the settings window's preview shows what it would draw.
[DEVELOPMENT.md](DEVELOPMENT.md) covers the code, the tests and the
development loop. Packaging lives in `packaging/`.

## Licence

MIT: see [LICENSE](LICENSE). The fonts built into the app are under the
OFL, MIT and Bitstream Vera licences; see
`crates/nexus-core/assets/fonts/licenses/`. The licences of the Rust
crates it is built from come with each package, in `THIRD-PARTY.txt` (in
the deb, in its `copyright` file).
