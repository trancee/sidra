# PROTOTYPE — throwaway triage tools for issue 38 (T1 SID testprogs, 6581)

Not for main. These examples were run on `feat/m4-t1-sid` with throwaway `option_env!`
switches in `crates/sidra-sid/src/envelope.rs` (ATK/EXD/XU/UPD/RD/ALL/DV1/OLDUP) to probe
the envelope pipeline, and they need that branch's T1 SID wiring to compile.

- `sidrows` — runs the 6581/6526 `SID/` rows of the testlist in parallel; optional filter arg.
- `envdump` — prints an env_test grid: measured (left) vs reference (right).
- `envtrace` — logs the first 400 SID I/O accesses of a testprog with cycle stamps.
- `wavedump` — prints waveforms-80 samples vs the 6581 reference.

Verdicts (folded into issue 38):
- Power-on accumulator $555555, power-on LFSR $7FFFFE, settle drives the cells (not the latch),
  ringmod `TriXOR = !Saw & ((!V3 & Ring) ^ bit23)`.
- Attack steps 2 cycles after the prescaler match (fitted) passes env_test ra_0000/adra_2.
- "up set one cycle after gate edge" (OLDUP) made things worse: rejected.
- ra_0100, ar_1..3, adra_1 still unexplained → follow-up issue.
