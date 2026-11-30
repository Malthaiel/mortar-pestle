#!/usr/bin/env python3
"""The self-drive's frame times (src/drive.rs): per step, per surface size, the pictures,
their rate inside the motion (its first 700 ms, gaps under 100 ms), how many came later than 1.5 vblanks,
the longest gap, and the most `present` took (sheets, paint). Usage:

    systemctl --user set-environment MP_FRAME_TIMES=1 && systemctl --user restart mp-shell
    pkill -RTMIN+6 -x mp-shell        # ~65 s with two screens, hands off
    journalctl --user -u mp-shell --since -2min -o cat > drive.log
    python3 apps/shell/drive_times.py drive.log
    systemctl --user unset-environment MP_FRAME_TIMES && systemctl --user restart mp-shell

The 15 x h, 430 x 15 and w x 48 sizes are the edge zones and the bars. "ALL <message> xN"
leads a step where one kind of message built every surface again more than 9 times."""
import sys, statistics as st
VBLANK = {'DP-2': 1000/240, 'DP-1': 1000/144}
steps, frames, alls = [], [], []
for line in open(sys.argv[1]):
    f = line.split()
    if not f: continue
    if f[0] == 'mpmsg':
        # A message that built every surface again (main.rs `redraws`), its kind only.
        alls.append((float(f[1]), f[2].split('(')[0] + '(' + f[2].split('(')[1] if '(' in f[2] else f[2]))
    elif f[0] == 'mpdrive':
        steps.append((float(f[1]), f[2], f[3]))
    elif f[0] == 'mpframe':
        frames.append((float(f[1]), f[2], float(f[4]), float(f[7]), int(f[9]), int(f[11]), float(f[14])))
# The journal drops lines past its rate limit (10,000 a 30 s here): a drive with extra
# probe lines lost whole steps and ~60% of its pictures, and the gaps read as late
# pictures (2026-11-29). Steps missing = numbers not to trust.
screens = {s for _, s, _ in steps if s != '-'}
if len(steps) != 27 * len(screens) + 1 or steps[-1][2] != 'end':
    print(f"WARNING: {len(steps)} drive lines, {27 * len(screens) + 1} expected: the journal dropped lines "
          "(journalctl | grep Suppressed); these numbers are not to be trusted.")
for i, (t0, scr, name) in enumerate(steps[:-1]):
    t1 = steps[i+1][0]
    inside = [x for x in frames if t0 <= x[0] < t1]
    by = {}
    for x in inside:
        by.setdefault(x[1], []).append(x)
    vb = VBLANK.get(scr, 4.17)
    out = []
    for size, xs in sorted(by.items(), key=lambda kv: -len(kv[1])):
        # The motion only (none is longer than 650 ms): after it, a part may redraw at
        # its own pace (the music box's turning cover at 60/s while a song plays), which
        # is not a late picture.
        xs = [x for x in xs if x[0] < xs[0][0] + 700]
        if len(xs) < 3: continue
        gaps = [b[0]-a[0] for a, b in zip(xs, xs[1:])]
        # a motion's run: gaps under 100 ms
        run = [g for g in gaps if g < 100]
        late = sum(1 for g in run if g > 1.5*vb)
        span = sum(run)
        rate = len(run)/span*1000 if span else 0
        took = max(x[2] for x in xs)
        draw = max(x[6] for x in xs)
        sheet = max(x[3] for x in xs)
        out.append(f"{size} n{len(xs)} {rate:.0f}/s late{late} maxgap{max(run) if run else 0:.1f} took<={took:.2f} sheet<={sheet:.2f} draw<={draw:.2f}")
    # Many in one step = a message sent every picture that repaints every edge zone and
    # bar on both screens: give it a `Scope` in main.rs `redraws` (2026-11-29).
    kinds = {}
    for t, k in alls:
        if t0 <= t < t1: kinds[k] = kinds.get(k, 0) + 1
    many = [f"ALL {k} x{n}" for k, n in sorted(kinds.items(), key=lambda kv: -kv[1]) if n > 9]
    print(f"{scr} {name:18} " + (" | ".join(many + out[:4]) or "-"))
