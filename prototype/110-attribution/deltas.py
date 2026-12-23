"""PROTOTYPE (issue 110): per-subtune T2 metric deltas of each losing build against main."""
import csv, re, statistics, sys
from pathlib import Path

here = Path(__file__).parent
judge = {}
for line in (here / "t2_main.log").read_text().splitlines():
    m = re.match(r"verify t2: (\S+) #(\d+) \((vsid|reSIDfp)\)", line)
    if m:
        judge[(m[1], m[2])] = m[3]

def load(name):
    rows = {}
    for r in csv.DictReader(open(here / f"m_{name}.csv")):
        key = (r["tune"], r["subtune"])
        if key not in judge:
            continue
        p = "vice_" if judge[key] == "vsid" else ""
        rows[key] = {m: float(r[p + m]) for m in ("snr_db", "lsd_db", "env_act_max_db", "env_act_p95_max_db")}
    return rows

builds = ["105_103", "106_103", "108vt", "109alt"]
main = load("105_main")
data = {b: load(b) for b in builds}
print(f"{len(main)} judged subtunes")
for b in builds:
    d = data[b]
    print(f"{b:8} median snr {statistics.median(v['snr_db'] for v in d.values()):.2f} "
          f"lsd {statistics.median(v['lsd_db'] for v in d.values()):.2f}")
print(f"{'main':8} median snr {statistics.median(v['snr_db'] for v in main.values()):.2f} "
      f"lsd {statistics.median(v['lsd_db'] for v in main.values()):.2f}")

rows = []
for key in main:
    dl = [data[b][key]["lsd_db"] - main[key]["lsd_db"] for b in builds]
    ds = [data[b][key]["snr_db"] - main[key]["snr_db"] for b in builds]
    rows.append((key, dl, ds))
consistent = [r for r in rows if all(x > 0.05 for x in r[1])]
improved = [r for r in rows if all(x < -0.05 for x in r[1])]
print(f"\nlsd worse in all 4: {len(consistent)}; better in all 4: {len(improved)}")
print("\nsubtune                          dlsd per build (103, 106+103, 108vt, 109alt)  | dsnr")
for key, dl, ds in sorted(rows, key=lambda r: -statistics.mean(r[1]))[:25]:
    print(f"{key[0][:26]:26} #{key[1]:>2} {judge[key]:7} " + " ".join(f"{x:+5.2f}" for x in dl)
          + " | " + " ".join(f"{x:+6.2f}" for x in ds))
print("...\nbest:")
for key, dl, ds in sorted(rows, key=lambda r: statistics.mean(r[1]))[:8]:
    print(f"{key[0][:26]:26} #{key[1]:>2} {judge[key]:7} " + " ".join(f"{x:+5.2f}" for x in dl)
          + " | " + " ".join(f"{x:+6.2f}" for x in ds))

with open(here / "deltas.csv", "w") as f:
    f.write("tune,subtune,ref,dlsd_mean,dsnr_mean,lsd_main\n")
    for key, dl, ds in rows:
        f.write(f"{key[0]},{key[1]},{judge[key]},{statistics.mean(dl):.4f},{statistics.mean(ds):.4f},{main[key]['lsd_db']}\n")
