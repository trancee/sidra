# Reproduce the T2 spread baselines and record the rerun tolerance

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md)

## What

Using `scripts/t2-calibrate/`, rerun the installed oracles 3 times and recompute `spread-6581.csv`, `spread-8580.csv` and `spread-multisid.csv`. Derive the tolerance as twice the largest rerun-to-rerun delta per metric, commit it as a recorded M0 output, and check that the committed rows are within it.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] One command reruns the oracles 3 times and recomputes all three spread files.
- [x] The tolerance (2 × the largest rerun-to-rerun delta) is written to a committed file, together with the machine and oracle versions.
- [x] The check passes on the committed `spread-*.csv` and fails when a committed row is perturbed beyond the tolerance (test).
- [x] The check is cancellable (Q11).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- ../../../scripts/t2-calibrate/README.md

## Resolution

- `cargo xtask spread rerun` (`xtask/src/spread.rs`) runs 3× {clear `.cache/t2/render`, `render.sh`, `metrics.py --out .cache/t2/rerun-<i>`}. It then writes `verification/spread-tolerance.toml` and checks the committed `spread-*.csv` against every rerun. `spread record` does the last two steps from the cached reruns, and `spread check` re-checks with the committed tolerance.
- Tolerance: per metric, 2 × the largest spread of any row. The committed baseline is pooled with the reruns as a 4th sample (user decision). The first real run (2026-12-02, Apple M4 Max, 14 cores, macOS 26.7.3, sidplayfp 2.16.2/libsidplayfp 2.16.1, VICE 3.10; 32 min) took 3 reruns. Its rerun-only tolerance flagged one of 208 rows: Wizball#6 `env_p95_max_db`/`env_act_p95_max_db` were 10.35 in the committed baseline and 10.58–10.64 in the reruns. The metrics are deterministic on identical renders, so this is reSIDfp render nondeterminism, and 3 reruns underestimate it. Pooled tolerance: `env_p95_max_db` 0.58, `snr_db` 0.24, `lsd_db` 0.3, `drift_ppm` 0.2, `rerun_snr_db` 34.44.
- The classification columns (`format`, `model`, `sids`, `drift_fit`, `degenerate`) and empty cells (voices a 2SID row doesn't have) must match exactly.
- Cancellation (Q11): each step runs in its own process group. Ctrl-C (`ctrlc`) kills the group and writes nothing. Verified end to end with SIGINT: no sidplayfp/xargs left, tolerance unchanged. `render.sh` now writes `.part-<name>` and renames it, so an interrupted render never leaves a truncated WAV that the next run would skip.
- Tests: `xtask/tests/spread.rs` (10): tolerance, check within/beyond, classification mismatch, empty cells, cancellation kills grandchildren (mutation: killing only the child goes red), recorded provenance, pooling, record without steps, and recorded check on a perturbed row.
