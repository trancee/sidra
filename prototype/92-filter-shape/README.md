# PROTOTYPE: issue 92 filter shape (throwaway)

Question: what structure closes the 6581 filter stage from ~0.70 to the 0.6 log_psd_db target?

Tools:
- `xtask/examples/shape92.rs`: dumps oracle/sidra filter outputs (`.cache/diag92s`); `NODUMP=1`
  with `LEAK`, `BPLEAK`, `LPLEAK`, `GATE`, `LEAKV`, `LEAKHP`, `LEAKBP` scans fixed-fit variants.
- `xtask/examples/refit92.rs`: refits the filter stage alone; `EXTRA=bpleak,lpleak,gate0,gate1,
  hplp,hpres,hpfb` frees die-resistor scales (hack in `stage.rs`); `LEAK*` add mixer leak paths
  (hack in `filter.rs`, `PROTO_LEAKS`).
- `brk.py` (breakdown by mode/RES/FC/bin), `gain.py` (loss ceilings), `lpfloor.py`, `f0*.py`.

Findings (base 0.707 with the committed fit):
- Level errors alone: removing them → 0.538. Per-(mode,FC) mean residual removed → 0.461;
  per-(mode,RES) → 0.680. The error is FC/mode-structured, not RES-structured.
- LP FC ≤ 512 is the largest block (0.16): the oracle's stopband flattens ~65–70 dB down above
  13 kHz where sidra keeps falling. HP/BP levels rise +0.9/+1.5 dB at FC 2047.

Refits (filter stage alone):

| variant | loss |
|---|---|
| control | 0.698 |
| leak resistors free (bp ×1.21, lp ×0.80) | 0.676 |
| gate dividers free | 0.699 |
| leaks + HP summer resistors free | 0.670 |
| … + voice→mixer leak −80 dB | 0.674 |

Fixed-fit scans: a voice→mixer leak gains ≤0.009; HP/BP mode-switch leaks hurt.

Verdict: freeing die resistors plateaus at ~0.67; the low-FC LP floor is not a simple leak path.
