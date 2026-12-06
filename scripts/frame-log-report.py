#!/usr/bin/env python3
"""Reads a `nexusd run --frame-log FILE` log and reports what the 9/10 bar
asks of the strip: frames dropped while the strip animates (a swipe, a
takeover fading), and the time from a finger landing to the next frame
on the strip.

    scripts/frame-log-report.py ~/frames.log

Frames are paced at 16 ms while the strip animates (FRAME_INTERVAL in
crates/nexusd/src/run.rs). A gap of more than 1.5 intervals between two
animating frames counts as dropped frames: round(gap / 16.67) - 1 of them.
Touch to frame: from a touch report that puts a finger down to the end of
sending the first frame drawn after it.
"""

import statistics
import sys

PACE_MS = 1000 / 60
LATE_MS = 1.5 * PACE_MS
TOUCH_TARGET_MS = 50.0


def pct(values, p):
    if not values:
        return float("nan")
    s = sorted(values)
    return s[min(len(s) - 1, int(round(p / 100 * (len(s) - 1))))]


def summary(name, values, unit="ms"):
    if not values:
        return f"{name}: none"
    return (
        f"{name}: n={len(values)}  median {statistics.median(values):.1f} {unit}"
        f"  p95 {pct(values, 95):.1f}  max {max(values):.1f}"
    )


def main(path):
    touches, frames = [], []
    with open(path) as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            parts = line.rstrip("\n").split("\t")
            if parts[0] == "touch":
                touches.append((float(parts[1]), parts[2] == "1", float(parts[3])))
            elif parts[0] == "frame":
                t, draw_us, send_us, anim = parts[1:5]
                frames.append((float(t), int(draw_us) / 1000, int(send_us) / 1000, anim == "1"))

    print(f"{path}: {len(touches)} touch reports, {len(frames)} frames")
    if not frames:
        return

    # Runs of animating frames: the frame that ends a run (the first still
    # one) closes it, as it is the motion's last picture.
    runs, run = [], []
    for fr in frames:
        if fr[3]:
            run.append(fr)
        elif run:
            run.append(fr)
            runs.append(run)
            run = []
    if run:
        runs.append(run)

    gaps, dropped, frames_in_runs = [], 0, 0
    for r in runs:
        frames_in_runs += len(r)
        for a, b in zip(r, r[1:]):
            gap = b[0] - a[0]
            gaps.append(gap)
            if gap > LATE_MS:
                dropped += max(1, round(gap / PACE_MS) - 1)
    print()
    print(f"Animation: {len(runs)} runs, {frames_in_runs} frames")
    print("  " + summary("frame to frame", gaps))
    late = sum(1 for g in gaps if g > LATE_MS)
    print(f"  late gaps (> {LATE_MS:.1f} ms): {late}; dropped frames, estimated: {dropped}")
    sends = [fr[2] for fr in frames if fr[2] > 0]
    draws = [fr[1] for fr in frames]
    print("  " + summary("send", sends))
    print("  " + summary("draw", draws))

    # Touch to frame: each finger landing (down after up, or the first).
    landings, was_down = [], False
    for t, down, _x in touches:
        if down and not was_down:
            landings.append(t)
        was_down = down
    latencies, i = [], 0
    for t in landings:
        while i < len(frames) and frames[i][0] < t:
            i += 1
        if i == len(frames):
            break
        start, draw, send, _ = frames[i]
        latencies.append(start + draw + send - t)
    print()
    print(f"Touch to frame: {len(landings)} landings")
    print("  " + summary("latency", latencies))
    over = sum(1 for v in latencies if v > TOUCH_TARGET_MS)
    print(f"  over {TOUCH_TARGET_MS:.0f} ms: {over}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: frame-log-report.py FRAME_LOG")
    main(sys.argv[1])
