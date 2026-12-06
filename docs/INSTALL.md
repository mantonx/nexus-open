# Installing Nexus Open

Nexus Open is available for Linux today. Versions for macOS and Windows
are planned.

On Linux you need a 64-bit PC (x86_64) and a desktop that uses systemd.
Every distribution on this page does.

> **Using the old Nexus Open** (0.3.8 or earlier, the one with a tray
> icon)? Read [Coming from the old Nexus Open](#coming-from-the-old-nexus-open)
> before you install.

## What you get

- **A small service, `nexusd`**, that draws the strip. It runs as you,
  starts when you log in, and keeps working with every window closed.
- **Nexus Open Settings**, in your app menu, where you choose what the
  strip shows. Every change shows on the strip at once.
- **`nexusctl`**, the same things from a terminal, for those who like
  one. You never need it.

## Download

Get the file for your system from the
[releases page](https://github.com/mantonx/nexus-open/releases/latest).
In the commands below, replace `VERSION` with the version you downloaded.

| Your system | The file to download |
| --- | --- |
| Arch Linux | `nexus-open-VERSION-1-x86_64.pkg.tar.zst` |
| Debian 13 or newer, Ubuntu 24.04 or newer | `nexus-open_VERSION_amd64.deb` |
| Fedora 40 or newer | `nexus-open-VERSION-1.x86_64.rpm` |
| Any other distribution | `nexus-open-VERSION-x86_64-linux.tar.gz` |

## Arch Linux

```
sudo pacman -U nexus-open-VERSION-1-x86_64.pkg.tar.zst
```

An AUR package is on its way. The AUR's `nexus-open` is still the old app
for now, and will be updated to this one.

To build the package yourself, run `packaging/nexusd/arch/build-local.sh`
in a checkout of the source (no root needed), then install the package it
writes to `target/dist/`.

## Debian and Ubuntu

Open the `.deb` file in your software centre and choose Install. Or, from
a terminal:

```
sudo apt install ./nexus-open_VERSION_amd64.deb
```

Type the `./`: it tells apt this is a file, so apt also installs what the
package needs.

## Fedora

Open the `.rpm` file in GNOME Software (or Discover) and choose Install.
Or, from a terminal:

```
sudo dnf install ./nexus-open-VERSION-1.x86_64.rpm
```

## Any other distribution

The tarball installs Nexus Open for you alone, in your home folder. Only
one step needs root.

```
tar -xzf nexus-open-VERSION-x86_64-linux.tar.gz
cd nexus-open-VERSION-x86_64-linux
./install.sh
```

`install.sh` puts `nexusd` and `nexusctl` in `~/.local/bin`, the service
in `~/.config/systemd/user`, and the menu entry and icon in
`~/.local/share`. Then it starts the service and sets it to start when
you log in.

The step that needs root is the udev rule, which lets you use the strip.
If the rule is not installed yet, `install.sh` prints the command for it.
It is this one:

```
sudo install -m 644 ~/.local/share/nexusd/70-nexus-open.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw
```

To update, run `./install.sh` again from a newer tarball.

## Checking that it works

Within a few seconds of the install, the strip shows the time and your
computer's readings. There is no need to log out or replug the strip.

Open **Nexus Open Settings** from your app menu. At the top of the
window it says "Strip connected". If something is wrong, it says what,
and how to fix it. From a terminal, `nexusctl doctor` runs the same
checks; [TROUBLESHOOTING.md](TROUBLESHOOTING.md) explains each one.

## Coming from the old Nexus Open

The new app replaces the old one (0.3.8 and earlier). Both packages are
called `nexus-open`, so installing the new one replaces the old.

1. **Quit the old app before you install.** Click its tray icon and
   choose Quit. The new package also stops the old app's service.
2. **If the strip goes dark and stays dark**, unplug it and plug it back
   in once. The old app takes the strip from the system's driver and
   does not give it back when it quits. The package tries to give it
   back for you, so usually you will not need to.
3. **Bring your old layout across**, if you want it. It is not moved by
   itself. To see what it would look like first, without changing
   anything:

   ```
   nexusctl import-legacy --print
   ```

   Then, to add it and put it on the strip:

   ```
   nexusctl import-legacy --activate
   ```

   Either way it tells you anything it could not carry over.

## What the package does

The Arch, Debian and Fedora packages install the same files:

| File | What it is for |
| --- | --- |
| `/usr/bin/nexusd`, `/usr/bin/nexusctl` | The service and the settings window; the command line |
| `/usr/lib/udev/rules.d/70-nexus-open.rules` | Lets the person sitting at the computer use the strip, with no group to join |
| `/usr/lib/systemd/user/nexusd.service` | The service, run as each user, never as root |
| `/usr/lib/systemd/user-preset/80-nexus-open.preset` | Says the service starts for everyone who logs in |
| `/usr/share/applications/io.nexus.open.desktop`, the icon, `/usr/share/metainfo/io.nexus.open.metainfo.xml` | Nexus Open Settings in the app menu and in software centres |
| `/usr/lib/nexus-open/package-hook` | What the install and removal steps below run |

When it is installed, the package:

1. **Loads the udev rule and applies it to a strip that is already
   plugged in**, so you do not need to unplug it.
2. **Turns the service on for every user**, so it starts whenever anyone
   logs in. The login screen's own accounts are left out.
3. **Stops the old app's service** if it is running, and gives the strip
   back to the system's driver if the old app left it without one.
4. **Starts the service for everyone who is logged in now**, so the strip
   lights up a few seconds after the install, without logging out.

If the strip is still dark after that, open Nexus Open Settings. When
the service is not running, the window says so and offers a **Start the
service** button; for anything else, it names the problem and what to
do. Logging out and back in also starts the service.

## Turning the service off

The package turns the service on for every user, so `systemctl --user
disable` does not keep it off. To keep it off for yourself:

```
systemctl --user mask --now nexusd.service
```

To have it back:

```
systemctl --user unmask nexusd.service
```

## Uninstalling

Removing the package stops the service for everyone logged in, turns it
off and removes the udev rule. Your layouts stay in
`~/.local/state/nexusd`; delete that folder to remove them too.

- Arch: `sudo pacman -R nexus-open`
- Debian and Ubuntu: `sudo apt remove nexus-open`
- Fedora: `sudo dnf remove nexus-open`
- Tarball: run `./install.sh --uninstall` from the unpacked folder. If
  you installed the udev rule, it prints the command that removes it:
  `sudo rm /etc/udev/rules.d/70-nexus-open.rules && sudo udevadm control --reload`

After removing it you keep access to the strip until you unplug it or
log out, but nothing uses it once the service has stopped.
