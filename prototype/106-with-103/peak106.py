"""PROTOTYPE (issue 106): 1/6-octave spectra of a stem, level-normalised, sidra builds vs reSIDfp."""
import sys, numpy as np
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M
from scipy import signal
edges=50*2**(np.arange(0,43)/6)  # 50 Hz .. ~6.4 kHz
def spec(x):
    f,p=signal.welch(x,fs=M.FS,nperseg=16384)
    s=np.array([p[(f>=a)&(f<b)].sum() for a,b in zip(edges[:-1],edges[1:])])
    return 10*np.log10(s/s.sum()+1e-20)
tune,song,part=sys.argv[1].split(":")
ref=spec(M.load(f".cache/t2/render/{tune}-{song}-residfp-{part}.wav"))
rows={b:spec(M.load(f"/tmp/stems106/{tune}-{song}-{b}-{part}.wav")) for b in ["main","combo"]}
print(f"{tune} {song} {part}: band(Hz) ref  main-ref combo-ref")
for i,(a,b) in enumerate(zip(edges[:-1],edges[1:])):
    if ref[i]>-45: print(f"  {a:6.0f}-{b:6.0f} {ref[i]:6.1f} {rows['main'][i]-ref[i]:+6.1f} {rows['combo'][i]-ref[i]:+6.1f}")
print("  peak ref %.0f Hz main %.0f combo %.0f" % tuple(edges[np.argmax(x)] for x in [ref,rows['main'],rows['combo']]))
