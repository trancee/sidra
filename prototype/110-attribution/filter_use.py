"""PROTOTYPE (issue 110): per-subtune filter use from sidra's SID-write streams, against the
lsd deltas of the four losing builds (deltas.py)."""
import csv, re, statistics, subprocess
from pathlib import Path

here = Path(__file__).parent
root = here.parent.parent
cli = root / "target/release/sidra"
paths = {r["tune"]: r["path"] for r in csv.DictReader(open(root / ".cache/t2/corpus.csv"))}
judge = {}
for line in (here / "t2_main.log").read_text().splitlines():
    m = re.match(r"verify t2: (\S+) #(\d+) \((vsid|reSIDfp)\)", line)
    if m:
        judge[(m[1], m[2])] = m[3]

def use(tune, song, seconds=60):
    out = subprocess.run([cli, "dump", "-s", song, "--duration", str(seconds), root / paths[tune]],
                         capture_output=True, text=True, check=True).stdout.splitlines()[1:]
    regs, last, acc = [0] * 32, 0, {"filt": 0.0, "res": 0.0, "fc": 0.0, "lp": 0.0, "bp": 0.0, "hp": 0.0}
    total = 0
    def add(dt):
        routed = bin(regs[0x17] & 7).count("1") / 3
        acc["filt"] += dt * routed
        acc["res"] += dt * routed * (regs[0x17] >> 4) / 15
        acc["fc"] += dt * routed * ((regs[0x16] << 3) | (regs[0x15] & 7)) / 2047
        for bit, k in ((0x10, "lp"), (0x20, "bp"), (0x40, "hp")):
            acc[k] += dt * routed * bool(regs[0x18] & bit)
    for line in out:
        cycle, chip, reg, value = line.split()
        cycle, reg, value = int(cycle), int(reg, 0) & 0x1F, int(value, 0)
        add(cycle - last)
        total += cycle - last
        last = cycle
        regs[reg] = value
    return {k: v / total for k, v in acc.items()} if total else None

rows = list(csv.DictReader(open(here / "deltas.csv")))
out = []
for r in rows:
    u = use(r["tune"], r["subtune"])
    if u is None:
        continue
    out.append((r, u))
    print(f"{r['tune'][:24]:24} #{r['subtune']:>2} dlsd {float(r['dlsd_mean']):+5.2f} "
          + " ".join(f"{k} {v:.2f}" for k, v in u.items()), flush=True)

def corr(xs, ys):
    mx, my = statistics.mean(xs), statistics.mean(ys)
    sx = sum((x - mx) ** 2 for x in xs) ** 0.5
    sy = sum((y - my) ** 2 for y in ys) ** 0.5
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / (sx * sy) if sx and sy else float("nan")

d = [float(r["dlsd_mean"]) for r, _ in out]
print(f"\n{len(out)} subtunes; correlation of the mean lsd delta with:")
for k in out[0][1]:
    print(f"  {k:5} {corr([u[k] for _, u in out], d):+.2f}")
for name, keep in (("filtered (filt > 0.2)", lambda u: u["filt"] > 0.2), ("unfiltered (filt <= 0.2)", lambda u: u["filt"] <= 0.2)):
    sel = [float(r["dlsd_mean"]) for r, u in out if keep(u)]
    worse = sum(x > 0.05 for x in sel)
    print(f"{name}: {len(sel)} subtunes, median dlsd {statistics.median(sel):+.2f}, {worse} worse > 0.05")
