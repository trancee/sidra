"""PROTOTYPE (issue 110): where reSIDfp's 6581 low-pass resonance peak sits at low FC, against the
fit's log-PSD band (bins 1..=42 of a 2048-cycle Welch, ≈481 Hz to ≈20 kHz)."""
import subprocess
import numpy as np
from scipy.signal import welch

CLOCK = 985_248
FCS = [0, 16, 32, 64, 96, 128, 192, 256, 384, 512, 640, 768, 1024]
SEG = CLOCK * 300 // 1000
lines = ["c %d" % CLOCK, "w 05 00", "w 06 f0", "w 00 ff", "w 01 ff", "w 04 81", "w 18 1f", "w 17 f1"]
for fc in FCS:
    lines += ["w 15 %02x" % (fc & 7), "w 16 %02x" % (fc >> 3), "c %d" % SEG]
out = subprocess.run([".tools/fit-oracle/fit-oracle", "6581", str(CLOCK)],
                     input=("\n".join(lines) + "\n").encode(), capture_output=True, check=True).stdout
rec = np.frombuffer(out, dtype=np.uint8).reshape(-1, 4)
pcm = (rec[:, 0].astype(np.uint16) | (rec[:, 1].astype(np.uint16) << 8)).view(np.int16).astype(np.float64)
print(f"fit PSD bin spacing {CLOCK / 2048:.0f} Hz; compared bins 1..=42")
print("  fc  peak_Hz  peak_over_median_dB  fit_bin1_minus_bin3_dB")
for i, fc in enumerate(FCS):
    x = pcm[CLOCK + i * SEG + 20_000: CLOCK + (i + 1) * SEG]
    f, p = welch(x, fs=CLOCK, nperseg=1 << 16)
    band = (f > 30) & (f < 8000)
    k = np.argmax(np.where(band, p, 0))
    floor = np.median(p[(f > 30) & (f < 20000)])
    _, pw = welch(x, fs=CLOCK, nperseg=2048, noverlap=1024, window="hann")
    print(f"{fc:4} {f[k]:8.0f} {10*np.log10(p[k]/floor):12.1f} {10*np.log10(pw[1]/pw[3]):14.1f}")
