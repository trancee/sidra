# PROTOTYPE: issue 89 filter-fit diagnosis (throwaway)

Question: what keeps the 6581 filter stage at 2.24 log_psd_db, and which structure closes it?

- `xtask/examples/filtgrid.rs`: evaluates the filter-stage loss for parameter vectors read
  from stdin (`vt kp n fc_volts res_fb res_fixed binres filter_amp_gain filter_amp_swing
  voice_scale fc_ratio terminated`); `DUMP=1` writes the PAL output.
- `xtask/examples/filtdiag.rs`, `noisediag.rs`: oracle vs sidra dumps (filtered, and the
  filter stimulus routed direct).
- `nm*.py`: Nelder–Mead drivers; `*.log`: their traces. `split.py`, `brkb.py`, `hf.py`,
  `leak.py`, `direct.py`: loss breakdowns.

Verdicts:
- A separate filter op-amp (gain ~6.6, swing ~4) and a ~0.6× voice input resistor carry most
  of the gain (2.24 → 0.76); fc_volts ~7.5, res feedback ~31 kΩ, FC 2R/R ~2.07 the rest.
- Binary RES ladder, fixed resonance: no gain.
- The oracle's filter steps per cycle (NTSC cutoffs scale with φ2); its board filter is in Hz.
- Best: 0.706. Left: LP stopband floor at low FC (oracle +3–5 dB above 13 kHz), RES 14–15.
