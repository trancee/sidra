# PROTOTYPE, issue 113 B/C (throwaway)

- `xtask/tests/proto113.rs`: replays a VICE-format SID dump into `SidBank` (chip, board, resampler, dither) and writes a 48 kHz mono WAV. `DUMP=… OUT=… [MUTE=0,1] [TRACE=1] [SECONDS=60]`, absolute paths.
- `hybrid.py VSID_DUMP SIDRA_DUMP REGS OUT`: vsid's stream with sidra's timing on the listed registers.
- `score.py REF WAV…`: `metrics.py` warp/gain/snr/lsd.
- `intlag.py`, `fraclag.py NAME…`: T2 mix metrics with the metric's warp against a zero-drift whole-sample or fractional shift.

Results are in `.scratch/sidra-impl/issues/113-m5-last-ninja-2-t2.md` (Result B, Result C2).
