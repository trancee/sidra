# PROTOTYPE (issue 113 B): vsid's dump with sidra's relative timing applied to writes whose register is in REGS.
import sys
def load(p, skip):
    t, out = 0, []
    for i, l in enumerate(open(p)):
        d, r, v = map(int, l.split()); t += d
        if i >= skip: out.append((t, r, v))
    return out
vs, sd = load(sys.argv[1], 1), load(sys.argv[2], 0)
assert [(r, v) for _, r, v in vs] == [(r, v) for _, r, v in sd]
off = sd[0][0] - vs[0][0]
regs = {int(x) for x in sys.argv[3].split(",") if x} if sys.argv[3] else set()
ev = sorted((st - off if r in regs else vt, i, r, v) for i, ((vt, r, v), (st, _, _)) in enumerate(zip(vs, sd)))
prev = 0
with open(sys.argv[4], "w") as f:
    for t, _, r, v in ev:
        f.write(f"{t - prev} {r} {v}\n"); prev = t
