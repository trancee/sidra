# Add the T2 harness and gate the 6581 PSID baseline

Type: slice
Status: done
Label: ready-for-agent
Milestone: M5
Blocked by: [48-m5-player-render.md](48-m5-player-render.md), [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

Render with sidra, compare against the cached pinned reSIDfp render using the metric pipeline of `scripts/t2-calibrate/`, and apply the per-model gates. Skip degenerate subtunes.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] T2 uses the drift warp, never a hash comparison.
- [x] Per-subtune relative gates and the 6581 corpus floors and medians are applied; degenerate subtunes are excluded from every gate.
- [x] T2 runs in `cargo xtask verify` and is cancellable.
- [ ] All non-degenerate PSID subtunes of `spread-6581.csv` pass. Deferred, by decision, to the fit issues 87–90 and the M5 milestone (issue 39): the harness records today's failures in `verification/t2-known.toml`.

## Spec references

- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

- **Harness:** `cargo xtask verify t2` (`xtask/src/t2.rs`):
  1. builds the release CLI;
  2. runs `scripts/t2-calibrate/render.sh` when `corpus.csv` or any reSIDfp reference is missing;
  3. renders each gated subtune fresh into `.cache/t2/sidra/` (`--mono --duration 60`): the mix, plus one solo stem per voice with the other voices `--mute`d, as render.sh does with `-u`. Renders run in parallel, each to a `.part` file renamed when complete;
  4. scores them with `metrics.py --sidra DIR --out CSV`, the same drift-warp pipeline as the spread (no hash), with sidra's own median drift as the prior;
  5. judges the CSV in Rust: relative gates per subtune, the 6581 floors, and the corpus medians, over the non-degenerate PSID rows of `spread-6581.csv`. It writes one report line per subtune and per median.
- **Known failures:** `verification/t2-known.toml` lists `[[known]]` entries, each either `tune` + `subtune` or `median`, plus an `issue`. A listed failure passes; a listed entry that passes fails the gate, so the list shrinks as the fits close. A missing field is rejected.
- **Cancel:** Ctrl-C kills the render, render.sh and metrics process groups (`spread::run_cancellable`), removes the `.part` renders and returns `cancelled`.
- **Polarity:** sidplayfp's reSIDfp renders have the opposite sign to the fit oracle's raw `clock()` samples: a rising saw ramps up. `registry::OUTPUT_GAIN` is now negated, so sidra's player output matches the T2 reference. Before the fix, every subtune scored SNR ≈ 0 and the warp locked onto false correlation peaks.
- **Voice mute:** `Sid::set_muted(voice, muted)` mixes a muted voice as if its envelope were 0, while it still syncs and ring-modulates. It is exposed as `SidBank::set_muted`, `Player::set_muted(chip, voice, muted)` and `sidra render --mute N` (repeatable, sidplayfp `-u` numbering; out of range exits 2). `sidra render --mono` writes (L+R)/2. Spec §3.14 is updated.
- **Tests:**
  - gates (`xtask/tests/t2.rs`): margins at the edge pass; each relative gate and each floor fails just past its limit; medians fail the tier; degenerate and RSID rows need no metrics; a missing metrics row fails; known failures pass until fixed (subtune and median); known entries missing a field are rejected;
  - cancel: a hanging fake `sidra` is killed within 10 s and leaves nothing in `.cache/t2/sidra/`;
  - mute: muted output is bit-identical to a never-gated voice that still modulates (6581 and 8580); the player mute silences the saw until unmuted; CLI `--mono` and `--mute`, with out-of-range voices exiting 2;
  - polarity: a rising saw renders as a rising ramp (> 90 % rising steps; reSIDfp 94 %).
- **Measured** (one full run takes 16 min on this machine): 0 of 102 gated subtunes pass. Median SNR 6.84 dB (gate ≥ 10.7) and median LSD 5.19 dB (gate ≤ 2.75), against the reSID spread's 15.2 dB and 2.1 dB. The least-squares gains are about 1.5 (sidra is about 3.5 dB quiet). Every miss traces to the open 6581 analog fit gaps (issues 87–90), and all 104 entries in `t2-known.toml` cite them.
