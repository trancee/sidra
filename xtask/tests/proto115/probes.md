# PROTOTYPE (issue 115) — filter probes, Result 2

Synthetic dumps (voice-1 noise, routed to the filter, LP, vol 15) were generated inline in python:
- `probe-lp`: res 15 then 12, FC 0–1984 step 64, 0.4 s each.
- `probe-lp0`: res 0 and 8, FC step 128.
- `probe-res`: FC 256/384/640/1024 × res 0–15, 1 s each.
- `probe-lvl`: sustain F/6/2 × FC 256/384/640 × res 0/8/15.
Each runs full and `NOFILT=1` through `run.sh`; H = filtered / unfiltered PSD per chip (`hprobe.py`).
`opamp_tau = 0` was also tried on `probe-lp` (registry edit, reverted): f0 ratios unchanged.
