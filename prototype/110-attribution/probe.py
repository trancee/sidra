"""PROTOTYPE (issue 110): high-resolution scores of each build on the low-FC resonance probe
(xtask/tests/proto_110_probe.rs), against T2's filtered-subset lsd."""
import csv, statistics
from pathlib import Path
import numpy as np
from scipy.signal import welch

here = Path(__file__).parent
cache = here.parent.parent / ".cache/proto110"
CLOCK, SEG, TRANSIENT = 985_248, 985_248 * 100 // 1000, 4096
RES, FCS = [15, 12, 8], [0, 32, 64, 96, 128, 160, 192, 256, 320, 384, 512, 640, 768, 1024, 1280, 1536, 1792, 2047]
BUILDS = {"main": "m_105_main", "103": "m_105_103", "106+103": "m_106_103", "108vt": "m_108vt", "109alt": "m_109alt", "108": None}
ref = np.fromfile(cache / "reference.f32", dtype=np.float32).astype(float)

def spectra(x):
    out = []
    for i in range(len(RES) * len(FCS)):
        s = CLOCK + i * SEG
        f, p = welch(x[s + TRANSIENT: s + SEG], fs=CLOCK, nperseg=16384)
        keep = (f >= 30) & (f <= 20000)
        out.append((f[keep], p[keep]))
    return out

def score(model):
    """The high-res log-PSD error per segment, the offset removed across all segments."""
    r, m = spectra(ref), spectra(model)
    peak, peakm = max(p.max() for _, p in r), max(p.max() for _, p in m)
    d = [10 * np.log10(rp + 1e-10 * peak) - 10 * np.log10(mp + 1e-10 * peakm) for (_, rp), (_, mp) in zip(r, m)]
    offset = np.mean(np.concatenate(d))
    return [np.sqrt(np.mean((x - offset) ** 2)) for x in d]

BANDS = {"all": lambda r, f: True, "r15 fc<256": lambda r, f: r == 15 and f < 256,
         "r15 256-767": lambda r, f: r == 15 and 256 <= f < 768, "r15 >=768": lambda r, f: r == 15 and f >= 768,
         "r12": lambda r, f: r == 12, "r8": lambda r, f: r == 8}
SETTINGS = [(r, f) for r in RES for f in FCS]

filtered = {(r["tune"], r["subtune"]) for r in csv.DictReader(open(here / "deltas.csv"))}
use = {}
for line in (here / "filter_use.txt").read_text().splitlines():
    p = line.split()
    if "dlsd" in p and "filt" in p:
        use[(line[:24].strip(), p[p.index("dlsd") - 1].lstrip("#"))] = float(p[p.index("filt") + 1])
def t2(name):
    judge = {(r["tune"], r["subtune"]): r["ref"] for r in csv.DictReader(open(here / "deltas.csv"))}
    vals = []
    for r in csv.DictReader(open(here / f"{name}.csv")):
        key = (r["tune"], r["subtune"])
        if key in judge and use.get(key, 0) > 0.2:
            vals.append(float(r["vice_lsd_db" if judge[key] == "vsid" else "lsd_db"]))
    return statistics.median(vals), len(vals)

print("build    " + " ".join(f"{b:>12}" for b in BANDS) + "  T2_filtered_lsd")
for build, csvname in BUILDS.items():
    seg = score(np.fromfile(cache / f"{build}.f32", dtype=np.float32).astype(float))
    cols = [np.mean([e for e, (r, f) in zip(seg, SETTINGS) if keep(r, f)]) for keep in BANDS.values()]
    med, n = t2(csvname) if csvname else (float("nan"), 0)
    print(f"{build:8} " + " ".join(f"{c:12.3f}" for c in cols) + f"  {med:8.3f} (n={n})")
