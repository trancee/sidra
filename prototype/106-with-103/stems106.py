"""PROTOTYPE (issue 105): per-stem, per-band lsd of sidra builds against reSIDfp's stems.
usage: .tools/venv/bin/python stems.py OUTDIR TUNE:SONG...   (expects /tmp/sidra_{main,103})"""
import os, subprocess, sys
import numpy as np
from scipy import signal
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M

BUILDS = os.environ.get("BUILDS", "main 103").split()
BANDS = [(0, 200), (200, 2000), (2000, 24000)]
REF = ".cache/t2/render"

def render(build, tune, song, part, out):
    path = f"{out}/{tune}-{song}-{build}-{part}.wav"
    if not os.path.exists(path):
        mute = [] if part == "mix" else sum((["--mute", str(o)] for o in (1, 2, 3) if f"v{o}" != part), [])
        subprocess.run([f"/tmp/sidra_{build}", "render", f"files/{tune}.sid", "-s", song, "--duration", "60",
                        "--clock", "pal", "--mono", "--rate", "48000", "--roms", "files/ROM", "-o", path, *mute],
                       check=True, stdin=subprocess.DEVNULL)
    return path

def band_lsd(ref, test):
    f, _, r = signal.stft(ref, fs=M.FS, nperseg=M.NFFT, noverlap=M.NFFT - M.HOP)
    _, _, t = signal.stft(test, fs=M.FS, nperseg=M.NFFT, noverlap=M.NFFT - M.HOP)
    pr, pt = np.abs(r) ** 2, np.abs(t) ** 2
    eps = pr.max() * 1e-8
    d = 10 * np.log10(pr + eps) - 10 * np.log10(pt + eps)
    active = pr.sum(axis=0) > eps * pr.shape[0]
    out = []
    for lo, hi in BANDS:
        b = (f >= lo) & (f < hi)
        out.append(float(np.mean(np.sqrt(np.mean(d[b][:, active] ** 2, axis=0)))) if active.any() else 0.0)
        # signed mean: positive = sidra quieter than the reference in this band
        out.append(float(np.mean(d[b][:, active])) if active.any() else 0.0)
    return out

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
print("tune song build part | gain(own/mix) | lsd | lsd<200 bias | lsd200-2k bias | lsd>2k bias")
for arg in sys.argv[2:]:
    tune, song = arg.split(":")
    refmix = M.load(f"{REF}/{tune}-{song}-residfp-mix.wav")
    for build in BUILDS:
        mix = M.load(render(build, tune, song, "mix", out))
        w = M.fit_warp(refmix, mix)
        r, t = M.align(refmix, mix, w)
        g = M.ls_gain(r, t)
        for part in ["mix", "v1", "v2", "v3"]:
            ref = M.load(f"{REF}/{tune}-{song}-residfp-{part}.wav")
            test = M.load(render(build, tune, song, part, out))
            r, t = M.align(ref, test, w)
            own = M.ls_gain(r, t)
            b = band_lsd(r, g * t)
            print(f"{tune} {song} {build:4} {part:3} | {own / g:5.2f} | {M.lsd_db(r, g * t):5.2f} | "
                  + " | ".join(f"{b[i]:5.2f} {b[i+1]:+6.2f}" for i in (0, 2, 4)), flush=True)
