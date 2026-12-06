# Corsair iCUE Nexus: device access

This page is about Linux, where Nexus Open is available today; versions
for macOS and Windows are planned. If you installed a package, there is
nothing here you need to do.

nexusd runs as you, not as root, and talks to the strip through its hidraw
node (`/dev/hidrawN`). A udev rule gives the person sitting at the
computer access to that node. No group to join, no `sudo` to run the app,
no mode 0666.

## With a package: nothing to do

The Arch, Debian/Ubuntu and Fedora packages install the rule to
`/usr/lib/udev/rules.d/70-nexus-open.rules` and apply it to a strip that
is already plugged in, so the strip lights a few seconds after the install
with no replug. Removing the package removes the rule.

## With the tarball

`install.sh` leaves a copy of the rule in `~/.local/share/nexusd/` and
prints the one command that needs root:

```
sudo install -m 644 ~/.local/share/nexusd/70-nexus-open.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw
```

## From a source checkout

```
sudo install -m 644 packaging/udev/70-nexus-open.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw
```

`packaging/udev/70-nexus.rules` is the wider development rule: it also
opens the other Corsair devices whose support is still being built
(`nexusctl devices` lists them). Install it the same way only if you work
on those.

## How the rule works

```
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1b1c", ATTRS{idProduct}=="1b8e", TAG+="uaccess"
```

`uaccess` asks systemd-logind to give the user of the active local session
an ACL on the node, and to take it away when the session ends or another
user switches in. logind applies it in `73-seat-late.rules`, which only
sees devices tagged before it runs, so the rule's file name must sort
before 73. An older rule numbered 99 (`99-corsair-nexus.rules`, from Nexus
Open 0.3.8 and earlier) never granted anything; `nexusctl doctor` reports
it and says how to remove it.

The same holds on every systemd distribution (Arch, Debian, Ubuntu,
Fedora, openSUSE and others), with SELinux enforcing or not. Because
access follows the seat, a session over SSH does not get it, and nor does
a machine with nobody logged in at the desktop.

## Checking access

```
nexusctl doctor
```

checks the device, the rule, access and anything else holding the strip,
and prints the fix for each failure. [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)
explains every line.

By hand:

```
# The Nexus's hidraw nodes: two, one per interface (0 carries frames and
# touch, 1 is a keyboard)
grep -l 'HID_ID=0003:00001B1C:00001B8E' /sys/class/hidraw/*/device/uevent

getfacl /dev/hidrawN     # expect a user:YOU:rw- entry
```

If the rule is installed but the entry is missing, unplug the strip and
plug it back in, or run the `udevadm trigger` command above.

## Device information

| Field     | Value                            |
|-----------|----------------------------------|
| Vendor    | Corsair (1b1c)                   |
| Product   | iCUE Nexus (1b8e)                |
| Display   | 640×48 px touch screen           |
| Interface | USB HID (hidraw)                 |

The protocol is in [docs/USB_PROTOCOL.md](docs/USB_PROTOCOL.md).
