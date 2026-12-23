"""PROTOTYPE (issue 110): the FC-register distribution of routed low-pass time per filtered subtune."""
import csv, subprocess
from pathlib import Path
here = Path(__file__).parent
root = here.parent.parent
paths = {r["tune"]: r["path"] for r in csv.DictReader(open(root / ".cache/t2/corpus.csv"))}
EDGES = [0, 128, 256, 384, 512, 768, 1024, 2048]
print("tune                      sub   dlsd  " + " ".join(f"<{e:4}" for e in EDGES[1:]) + "  res15")
for r in csv.DictReader(open(here / "deltas.csv")):
    out = subprocess.run([root / "target/release/sidra", "dump", "-s", r["subtune"], "--duration", "60",
                          root / paths[r["tune"]]], capture_output=True, text=True, check=True).stdout.splitlines()[1:]
    regs, last, hist, total, res15 = [0] * 32, 0, [0.0] * (len(EDGES) - 1), 0.0, 0.0
    def add(dt):
        global total, res15
        routed = bin(regs[0x17] & 7).count("1") * bool(regs[0x18] & 0x10)
        if not routed:
            return
        fc = (regs[0x16] << 3) | (regs[0x15] & 7)
        for i in range(len(hist)):
            if fc < EDGES[i + 1]:
                hist[i] += dt * routed
                break
        total += dt * routed
        res15 += dt * routed * ((regs[0x17] >> 4) >= 12)
    for line in out:
        cycle, _, reg, value = line.split()
        add(int(cycle) - last)
        last, regs[int(reg, 0) & 0x1F] = int(cycle), int(value, 0)
    if total < 0.2 * 3 * last:
        continue
    print(f"{r['tune'][:24]:24} #{r['subtune']:>2} {float(r['dlsd_mean']):+5.2f}  "
          + " ".join(f"{h / total:5.2f}" for h in hist) + f"  {res15 / total:5.2f}", flush=True)
