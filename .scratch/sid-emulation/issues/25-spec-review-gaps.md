# Spec review gaps: decisions left open by the draft spec

Type: grilling
Status: resolved
Blocked by:

## Question

The draft [hand-off spec](../spec.md), section 7 "Spec review notes", lists contradictions and gaps that need a decision before hand-off:
- snapshots vs cold boot;
- the M0 and M5 gates, and RSIDs in the M5 baseline;
- testprogs that need a D64 disk image;
- default CIA/VIC revisions and the open host-timing details;
- dither vs bit-identical output;
- how `RUN` is started for BASIC-flag RSIDs;
- which reference machine and worklet measurement the performance budget uses;
- T0 exemptions, the T0 subtune sample, and T0 for the v5 file;
- whether the library API keeps a custom pan list;
- the relative envelope gates and `env_act`;
- whether a genuine v5 tune still needs pinning;
- the fit-stage and Fast-mode T2 targets.

Notes 2–5, 23 and 24 (stale amendments, the v5 spec copy) are housekeeping and are done without a decision.

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted. Each item below names the review note it answers and the ticket it amends.

1. **Snapshots** (note 1): [PSID driver timing contract](14-psid-driver-timing-contract.md) overrides "no snapshots" in [Emulation scheduling architecture](06-emulation-scheduling-architecture.md).
   - Each tune gets one real cold boot when it loads.
   - Changing subtune or seeking back restores the snapshot taken after that boot.
   - A test checks the restore is bit-identical to a fresh cold boot.
2. **M0 gate** (note 11): the workspace builds for native and wasm32, and fmt, clippy and the coverage job pass. The oracle installer runs and reproduces the committed `spread-*.csv` baselines within the self-regression bounds (SNR ≥ 40 dB, LSD ≤ 0.6 dB).
3. **M5 and M6 scope** (note 10):
   - The basic offline render path (resampler and WAV writer) moves into M5.
   - M6 keeps real-time `play`, `info`, Songlengths and the rest of the CLI.
   - M5's T2 gate covers only the PSID subtunes of the 6581 baseline; the RSID subtunes join M7's gate.
4. **Testprogs that need a D64** (note 12): excluded from T1 and listed in a committed file with the reason "needs disk; disk emulation out of scope". T1 means 100% of the remaining testprogs.
5. **Default chip revisions** (note 13):
   - VIC: 6569 for PAL, 6567R8 for NTSC.
   - CIA: follows the SID model, 6526 with a 6581 and 6526A with an 8580.
   - Everything can be overridden; there is no per-tune STIL lookup.
6. **Host-timing details** (note 14): the T1 testprogs are the authority for the CIA pipeline, the ANE/LXA constant and the `$01` latency. Whatever behavior passes them is chosen and cited in code. The crystal clocks are fixed: PAL 17.734475 MHz ÷ 18, NTSC 14.31818 MHz ÷ 14.
7. **Dither** (note 16): 16-bit TPDF dither uses a seeded deterministic PRNG, so output stays bit-identical (ADR 0002). Hash checks fix the seed.
8. **BASIC-flag RSIDs** (note 17): after the cold boot reaches `READY.`:
   1. load the payload;
   2. set the BASIC program-end pointers to the end of the load;
   3. write the song number minus one to `$030C` (as the HVSC v5 spec requires);
   4. type `RUN` plus Return into the keyboard buffer (`$0277`, count at `$C6`).
9. **Performance reference** (note 20):
   - Native budgets are measured on an Apple M4 Max, and every benchmark baseline records its machine.
   - The worklet budget is approximated by wasm throughput in a Worker under 6× CDP throttling, plus a manual check that the real worklet has no underruns.
10. **T0 exemptions** (note 21): kept in `verification/t0-exemptions.toml`, one entry per tune and subtune: `{reason, spec section, start offset}`.
11. **T0 subtune coverage** (note 22): uses the same deterministic sample as T2, at most 20 subtunes per tune.
12. **T0 for the v5 file** (note 9): its merged write stream must equal sidra's own stream for the v4 original. Panning is checked by unit tests against the spec tables.
13. **Panning in the library API** (note 7): v1 offers only the file's own panning or mono. The custom list is dropped, which amends [Multi-SID mixing and output channel layout](19-multi-sid-mixing-and-output-layout.md).
14. **Envelope gates** (note 6): the relative and absolute envelope gates both use `env_act_*`. Degenerate subtunes are excluded from every T2 gate.
15. **Genuine v5 tune** (note 8): not a v1 requirement. Swapping it in later is a backlog item, not a gate.
16. **Deferred targets** (notes 18 and 19): these are required outputs of milestones, not open questions now.
    - The fit-stage targets are set in M5's first backlog issue, derived from the T2 spread.
    - The Fast-mode T2 bound is set from measurements before M6 closes.

Notes 2–5, 23 and 24 were housekeeping, committed as `6c2a0e5`.

**Amendment (2026-12-02):** item 2's SNR/LSD bounds are replaced by a rerun tolerance; see [Spec consistency follow-ups](26-spec-consistency-follow-ups.md).
