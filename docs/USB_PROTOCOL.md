# USB Protocol: Corsair iCUE Nexus

Corsair publishes no Linux SDK and no protocol documentation for the iCUE Nexus
(VID `0x1b1c`, PID `0x1b8e`). This document is the result of reverse engineering
the protocol from usbmon captures: with the `usbmon` kernel module loaded,
Wireshark captures raw URBs on the device's bus. The device generates enough
traffic on plug-in to reveal the frame and touch protocols without needing a
reference implementation or disassembly.

nexusd implements it in `crates/nexus-device`: the wire format in
`protocol.rs` (pure functions, unit-tested without hardware) and Linux
device access in `hidraw.rs`.

## Transport

The device exposes two interrupt endpoints on interface 0:

| Endpoint | Direction | Use |
|---|---|---|
| `0x02` | OUT | Frame data |
| `0x81` | IN | Touch HID reports |

Interface 1 is a keyboard; nexusd leaves it alone.

nexusd reaches interface 0 through the kernel's `usbhid` driver, by its
hidraw node: no USB library, no detaching the driver. It finds the node by
scanning `/sys/class/hidraw` for a uevent with `HID_ID=0003:00001B1C:00001B8E`
on interface `00`, then opens `/dev/hidrawN` read-write. Writing to the node
sends one output report (its first byte is the report ID); each read
returns one input report. The udev rule `70-nexus-open.rules` gives the user
at the seat access to that node and nothing else.

The device only accepts writes on EP `0x02` after its touch endpoint has
been read. Code that claims the interface through usbfs must prime EP
`0x81` with a short read first; with hidraw, `usbhid` polls that endpoint
all the time, so nothing more is needed.

The node exists only while `usbhid` is bound. A program that drives the
strip through libusb or usbfs detaches it, and the node goes too (the old
Go app did this). `hidraw.rs` tells the cases apart from sysfs and
`/proc`: unplugged, node not there yet, held by a named program, or left
without a driver (only a replug fixes that).

## Frame Format

The display is 640×48 pixels, RGBA, 4 bytes per pixel:

```
FrameSize = 640 × 48 × 4 = 122,880 bytes
```

Frames are delivered in **1024-byte packets** over EP `0x02`. Each packet
has an 8-byte header followed by up to 1016 bytes of pixel data:

```
Offset  Size  Value      Meaning
──────  ────  ─────      ───────
0       1     0x02       Fixed — identifies this as a display write command
1       1     0x05       Fixed — "send image" sub-command
2       1     0x40       Fixed
3       1     0 or 1     End-of-frame flag: 1 on the last chunk, 0 otherwise
4       1     chunk & 0xFF    Chunk index, low byte
5       1     chunk >> 8      Chunk index, high byte (always 0 for this frame size)
6       1     payloadLen & 0xFF   Bytes of pixel data in this packet, low byte
7       1     payloadLen >> 8     Bytes of pixel data in this packet, high byte
8+      ≤1016 pixel data    BGR-swapped RGBA (see below)
```

A full frame requires `⌈122880 / 1016⌉ = 121` packets (chunks 0–120).
The final chunk carries the remaining `122880 - 120 × 1016 = 960` bytes.

### Pixel byte order

The host renders frames as RGBA. The device expects **BGR** with the alpha
channel preserved in position. Each 4-byte pixel is reordered on the way out:

```
RGBA source:  [R][G][B][A]
USB packet:   [B][G][R][A]
```

On hidraw, byte 0 of each packet (`0x02`) doubles as the HID report ID, and
the 1023 bytes after it are the report the descriptor declares, so the
packet is written to the node unchanged. `encode_packet` does the swap as
it assembles each packet into one reused buffer. A frame takes the device
15 to 17 ms to accept, so about 60 frames a second is the most it sustains.

## Brightness Control

The backlight is set with a **HID SET_REPORT** control transfer, feature
report 3:

```
bmRequestType  0x21   Class | Interface | Host→Device
bRequest       0x09   SET_REPORT
wValue         0x0303  type=Feature (3<<8), report_id=3
wIndex         0       Interface 0
wLength        3
Data           [0x03, 0x01, brightness]
```

`brightness` is a raw byte in the range `0–100`. `0` turns the backlight off.
nexusd does not use it today: it dims by drawing darker frames.

## Touch Input

Touch events arrive as HID input reports on EP `0x81` (wMaxPacketSize=512;
the device fills only the first few bytes). `parse_touch` reads:

```
Byte  Meaning
────  ───────
0     Report ID (0x01)
1     Report type (0x02)
2     Touch marker (0x21 when touch data is present)
3–4   Always 0x00 0x00 (measured; see below)
5     Touch state: 0 = not touching, non-zero = finger down
6     X position, low byte  (raw range 0 to at least 618)
7     X position, high byte
8–9   A copy of bytes 6–7
10–   Zero
```

**There is no vertical axis.** Measured on 2026-11-22 by recording every
raw report (read-only, beside the daemon) while a finger swiped up and
down, rested at the top and bottom edges, and swiped left and right.
Across 665 reports, bytes 3–4 were always zero, bytes 8–9 always equalled
bytes 6–7, and bytes 10–31 were always zero. A vertical swipe arrives as a
contact of about 0.1 s at one X, the same as a tap, so up and down cannot be
told apart and a vertical swipe over a key presses it.

The raw X coordinate runs from 0 to at least 618: a fingertip on the very
right edge read 618, and on the left edge 0 (2026-12-05). The Go app assumed 486, which was too low. nexusd
scales it to screen pixels (0–639) with `TouchCalibration`, starting from
`TOUCH_RAW_MAX` (618) and rising if it ever sees a higher reading. Since it
only rises, the starting value must not exceed what the strip really
reports. Starting at 486 put every touch about 31% right of the finger
after each restart, until a touch reached past 486.

A thread blocks reading the hidraw node and hands each report to the
daemon with the time it arrived. A failed read is how an unplug is noticed.
`crates/nexus-core/src/gesture.rs` turns the samples into taps, long
presses, drags and swipes; its thresholds were tuned on the hardware, and
it replays recorded traces (`nexusd trace`,
`crates/nexus-core/tests/traces/`) in tests.

## Reconnection

When a write or read fails with the device gone, nexusd closes the node
and looks for it again every 250 ms (every second while another program
holds it), and draws the current frame as soon as it is back. After a
resume the strip returns within about 3 s, and on the way its node is
briefly missing and then briefly without the seat's access, so nexusd only
logs why it cannot open the strip once that has lasted 10 s. The settings
window shows the same state.
