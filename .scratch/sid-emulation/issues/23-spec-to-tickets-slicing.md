# Spec-to-tickets slicing: milestones and acceptance gates

Type: grilling
Status: resolved
Blocked by: 20, 21, 22

## Question

How is `.scratch/sid-emulation/spec.md` written and split into implementation milestones (e.g. CPU → bus/PLA → CIA → VIC timing → PSID driver → SID digital → SID analog + fit → player/resampler → CLI → RSID boot → multi-SID → web), what acceptance gate (T0/T1/T2 subset, performance budget) closes each milestone, and in what form the spec is handed off (single doc + issue backlog)? This is the last ticket before the destination.

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted.

1. **Spec form:** a single `.scratch/sid-emulation/spec.md` with these sections:
   1. goals and non-goals
   2. architecture and crates
   3. per-subsystem requirements
   4. verification
   5. milestones
   
   It links to tickets and ADRs rather than copying them. The implementation backlog lives in `.scratch/sidra-impl/issues/`, separate from the map, with one issue per milestone slice.
2. **Milestones** (vertical slices that can each be shown working):
   - M0: workspace, `xtask`, oracle tooling, `verify` skeleton.
   - M1: 6510 CPU, including illegal opcodes.
   - M2: bus, PLA, CIAs and VIC timing (no video), plus cold boot to `READY.`
   - M3: PSID driver and `sidra dump`.
   - M4: digital part of the SID (oscillators, envelopes, OSC3/ENV3).
   - M5: analog part of the 6581 (DAC, filter, distortion) and the fit pipeline; `render` produces WAVs.
   - M6: player, resampler and the CLI (`play`/`render`/`info`) with Songlengths.
   - M7: RSID, 8580 and chip presets.
   - M8: multi-SID (panning, stems, v5).
   - M9: WASM, AudioWorklet and `window.sidra`.
3. **Gates:**

   | Milestone | Gate |
   |---|---|
   | M1 | T1 Lorenz and VICE CPU tests |
   | M2 | T1 CIA and interrupt tests, plus boot reaches `READY.` |
   | M3 | T0 on all single-SID PSIDs |
   | M4 | T1 SID testprogs (6581) |
   | M5 | T2 6581 baseline and `fit --check` |
   | M6 | CLI acceptance tests and native performance ≥ 20× |
   | M7 | T0 and T2 for RSID and 8580, plus T1 SID tests (8580) |
   | M8 | T0 and T2 multi-SID, and performance ≥ 10× with 3 SIDs |
   | M9 | Bit-identical hashes across native and WASM, plus the worklet budget |
4. **Order:** M0–M5 strictly in sequence. After that, M6, M7 and M8 can run in parallel; M9 depends only on M6.
5. **Granularity:** each milestone splits into backlog issues sized for one agent session, labeled `ready-for-agent` or `needs-human`, and built with the `tdd` skill. The milestone issue is closed by its gate.
6. **Hand-off:** once the user has reviewed `spec.md`, close the map with a final Decisions line pointing to the spec, then generate the backlog.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.

**Amendment (2026-12-02):** backlog issues use `ready-for-human`, not `needs-human`, and the M0 oracle check uses a rerun tolerance; see [Spec consistency follow-ups](26-spec-consistency-follow-ups.md).

**Amendment (2026-12-02):** Lorenz moves from the M1 gate to M2; M1 gates on Dormann and nestest. See [Bundled CPU test suites](27-bundled-cpu-test-suites.md).
