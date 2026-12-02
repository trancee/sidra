#!/usr/bin/env python3
"""Lists the T2 calibration corpus: every files/*.sid and files/*/*.sid with its header facts and the
subtunes to render. Writes .cache/t2/corpus.csv; render.sh, render-vice.sh and metrics.py read it.

- model: from the SID 1 model bits (flags 4-5); "unknown"/"any" fall back to 6581 (noted).
- clock: from flags 2-3; "unknown" is rendered as PAL (noted); all renders force PAL anyway.
- sids: 1 + the v3/v4 2nd/3rd SID address bytes, or the v5 multiSidConfig count.
- group: 6581 / 8580 for single-SID tunes, multisid otherwise (mono mixdown, issue 19).
- subtunes: all of them up to MAX_SUBTUNES (default 20, so the only single-SID 8580 tune keeps all subtunes); above that the start song plus an evenly
  spaced deterministic sample.
- renderable: sidplayfp 2.16 rejects PSID/RSID v5 ("Unsupported PSID version"), so v5 files are listed
  but not rendered.
"""
import csv
import glob
import os

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, ".cache", "t2", "corpus.csv")
MAX_SUBTUNES = int(os.environ.get("MAX_SUBTUNES", "20"))
MODELS = {0: "unknown", 1: "6581", 2: "8580", 3: "any"}
CLOCKS = {0: "unknown", 1: "PAL", 2: "NTSC", 3: "any"}


def header(path):
    d = open(path, "rb").read(0x7C)
    be = lambda o, n: int.from_bytes(d[o: o + n], "big")
    ver = be(4, 2)
    flags = be(0x76, 2) if ver >= 2 else 0
    if ver >= 5:  # +7A low nibble = SID count (files/v5/README.md)
        sids = max(1, d[0x7A] & 0x0F)
    else:
        sids = 1 + (ver >= 3 and d[0x7A] != 0) + (ver >= 4 and d[0x7B] != 0)
    return {"format": d[:4].decode(), "version": ver, "songs": be(14, 2), "start": be(16, 2),
            "model_hdr": MODELS[(flags >> 4) & 3], "clock_hdr": CLOCKS[(flags >> 2) & 3], "sids": sids}


def pick(songs, start, cap):
    if songs <= cap:
        return list(range(1, songs + 1))
    picked = [1 + round(i * (songs - 1) / (cap - 1)) for i in range(cap)]
    if start not in picked:
        picked[min(range(cap), key=lambda i: abs(picked[i] - start))] = start
    return sorted(set(picked))


def main():
    rows = []
    for path in sorted(glob.glob(os.path.join(ROOT, "files", "*.sid")) + glob.glob(os.path.join(ROOT, "files", "*", "*.sid"))):
        h = header(path)
        model = h["model_hdr"] if h["model_hdr"] in ("6581", "8580") else "6581"
        notes = []
        if h["model_hdr"] not in ("6581", "8580"):
            notes.append(f"model {h['model_hdr']} -> 6581")
        if h["clock_hdr"] != "PAL":
            notes.append(f"clock {h['clock_hdr']} -> PAL")
        renderable = h["version"] <= 4
        if not renderable:
            notes.append(f"{h['format']} v{h['version']} rejected by sidplayfp 2.16")
        subtunes = pick(h["songs"], h["start"], MAX_SUBTUNES)
        if len(subtunes) < h["songs"]:
            notes.append(f"{len(subtunes)} of {h['songs']} subtunes")
        rows.append({"tune": os.path.basename(path)[:-4], "path": os.path.relpath(path, ROOT), **h, "model": model,
                     "group": model if h["sids"] == 1 else "multisid", "renderable": renderable,
                     "subtunes": " ".join(map(str, subtunes)), "notes": "; ".join(notes)})
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    for r in rows:
        print(f"{r['tune']:30} {r['format']} v{r['version']} {r['model']} x{r['sids']} {r['group']:8} "
              f"[{r['subtunes']}] {r['notes']}")


if __name__ == "__main__":
    main()
