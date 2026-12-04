# Run the VICE SID testprogs for the 6581

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M4
Blocked by: [37-m4-readback.md](37-m4-readback.md)

## What

Add the SID exitcode testprogs to the T1 runner for the 6581 and make them pass.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every 6581 SID exitcode test passes in `cargo xtask verify` T1, apart from the `suites.toml` exclusions.
- [x] Values taken from the testprog tables are tagged `documented` and cite the testprog README and revision (U9).
- [x] Any in-scope exemption is listed with its reason and left for user approval.

## Resolution

- **T1 wiring:** the runner's machine is `Machine<Vic, Cia, Cia, SidBank>`, so `SID/` rows are in scope. `sid-old`/`sid-new` choose the model (default 6581), and the label gains the model. 8580 rows report `deferred (the 8580 gate is M7)`.
- **Fixes**, test-first at the `sidra_sid::Sid` seam:
  - The accumulator powers on at `$555555` (`SID/oscinit` README).
  - The LFSR powers on at `$7FFFFE`, so noise reads `$FE` (`SID/oscinit/noise_init_value.asm`).
  - A long test-bit hold drives the LFSR **cells** high, and the latch shifts them from the next cycle. Release therefore loads all ones shifted once (`SID/waveforms` `$80` reference, `SID/resid-test/noisetest`).
  - Triangle XOR `TriXOR = !Saw & ((!V3 & Ring) ^ bit23)` (`SID/ringmod` README). Ring inversion now happens while the source MSB is **clear**, and a selected saw disables the fold.
  - Attack steps land 2 cycles after their prescaler match, sampling the direction when they land. This is the registry param `attack_step_delay`, `fitted` to `SID/env_test` `ra_0000`/`adra_2`.
  - All values cite VICE testprogs r46460.
- **Exclusion (user-approved):** `SID/noiselfsrinit/simple-6581.prg` is listed in the r46460 testlist but missing from the revision. `[vice-testprogs.excluded]` now also takes program paths.
- **Known failures (user-approved deferrals):**
  - `SID/env_test` `ra_0100`, `ar_1`, `ar_2`, `ar_3`, `adra_1`. No coherent pipeline model was found; see [86-m5-envelope-pipeline.md](86-m5-envelope-pipeline.md).
  - `SID/wb_testsuite` (62 programs), `SID/noisewriteback/noise_writeback_test1-old` and `SID/wf12nsr` (timeout). These depend on fitted 6581 combined waveforms and are deferred to the M5 fit ([46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)).
- **`verify t1`:** passes rise from 840 to 864: detect-1-old, oscinit ×3, ringmod, osc_topbit triangle, env_test `ra_0000`/`adra_2`, noisetest, oscsample0/1-6581 and waveforms-80, each on both CIAs. No non-SID row regressed.
- **Triage prototypes** (throwaway `option_env!` probes and the `sidrows`/`envdump`/`envtrace`/`wavedump` examples) are on the branch `prototype/m4-t1-sid-triage`. Rejected there: setting `up` one cycle after the gate edge, delaying release steps, and delaying all steps.
- Mutation testing on `envelope.rs` and `lib.rs`: all mutants caught.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
