# Constitution

```text
R=MUST; X=MUST_NOT; D=SHOULD (deviation=>written task-specific reason); O=MAY; A=>B=if A then B
scope=code|tests|docs|config|automation|release|review
priority=CONSTITUTION>AGENTS>scoped_docs/ADRs>config/templates/comments
```

Lower priority may refine, X weaken; conflict=>higher+report, X invented exception.
Version-controlled project commands/platforms/budgets/artifacts refine policy.
IDs are stable; gaps are retired rules (see fork note). Verification tiers T0–T3 (`GLOSSARY.md`) are not Constitution IDs; test rules use prefix U.

## S: security/trust

- S1 X secrets/credentials/keys/tokens/PII in logs/errors/crashes/tests/fixtures/artifacts; R redacted IDs+non-sensitive diagnostics.
- S2 SID files/Songlengths databases/ROMs/config/env/CLI/browser input=untrusted; R boundary validation; invalid=>typed+redacted error/result; X uncontrolled panic/crash/partial mutation/out-of-bounds emulated memory access. Emulated 6510 code is untrusted too: any opcode sequence/memory access R defined behavior, X host panic.
- S8 Pre-merge secret scan R pass; found secret=>revoke+remove reachable history; current-line deletion insufficient.
- S9 Disclosed vulnerability R merge <=5 business days; CVSS>=9 equivalent <=48h.

## L: licensing/clean room

- L1 Clean room per ADR 0001: X read/copy/translate source of reSID/reSIDfp/VICE/libsidplayfp/other SID emulators; oracles R black-box only (binaries, documented CLI/public API). Every fitted/measured constant R recorded provenance tag (`die`/`measured`/`documented`/`fitted`/`placeholder`) + source.
- L2 System ROMs (KERNAL/BASIC/character) and third-party tunes X embedded/bundled/redistributed in any build artifact/package/web deploy; R supplied by the caller at runtime.
- L3 Project license `MIT OR Apache-2.0`; every dependency R compatible license (E3).

## Q: quality

- Q1 Repo formatter+static analysis (`cargo fmt`, `cargo clippy -D warnings`) R pass pre-merge.
- Q2 X production formatter/compiler/lint suppressions; test-only R local applicability reason.
- Q3 Names R full+descriptive; domain terms/acronyms (`GLOSSARY.md`, chip register names) O; X invented abbreviations/ambiguous contractions/unexplained single letters except trivial local indices.
- Q4 Public declarations R explicit types; visibility R narrowest that works (`pub(crate)` over `pub`).
- Q5 Public interfaces R repo compatibility tracking; every diff R release-impact explanation.
- Q6 Released public/serialized semver: breaking=>MINOR if major=0 else MAJOR; additive=>MINOR; compatible fix=>PATCH.
- Q7 Public API removal R documented deprecation >=1 MINOR; immediate only security incident.
- Q8 Merged code X placeholders/disabled implementations/`TODO`/`todo!()`/`unimplemented!()`; future work=>issue tracker. Fitted-parameter `placeholder` tags are provenance, not this.
- Q9 Comments R intent/constraint/tradeoff/hardware reference only; names+structure explain behavior.
- Q10 Closed sets R exhaustive `match`; X wildcard arm hiding new state/variant/enum.
- Q11 Long-running work (render, fit, verify) R cancellable; X unbounded polling/busy-waiting.
- Q12 Preconditions D idiomatic validator; custom error/result only caller-visible semantic distinction.

## U: tests

- U1 Feature/fix R intended-behavior red->smallest complete implementation->green->refactor green.
- U2 Default CI R deterministic+isolated+repeatable+self-validating; X workstation/retained-process/hardware/manual-inspection/network dependency beyond pinned, hash-checked caches.
- U3 Maintained production `no_std` core crates R 100% line+region coverage via `cargo llvm-cov` on stable; branch coverage not required (nightly-only). `xtask`, scripts, benchmarks and thin CLI/web adapters O excluded only if CI-named; adapter logic R live in measured core crates; all tests R pass.
- U4 Coverage != behavior proof; R observable behavior/boundaries/invariants/transitions/precedence/real-error tests.
- U5 One primary Act/test; visually distinct Arrange/Act/Assert; unrelated Acts=>split.
- U6 Assertions D failure context; structural equality only for tested structure.
- U7 R public/stable-internal contracts; X source text/incidental order/private detail/wall-clock time/shared-state dependence unless tested behavior itself.
- U9 Oracle agreement != real-hardware proof. Accuracy claims R name their evidence: verification tier + oracle + pinned version; real-chip claims R evidence record {chip model/revision, board, capture method, commit, raw results, date}; missing record=>claim labeled "vs <oracle>" or unverified.
- U10 Parsers/serializers (SID file, Songlengths, WAV, dump, config, `info --json`) R malformed/truncated/boundary/oversized/incompatible-version tests.
- U11 Performance-critical R retained representative benchmarks+comparison-environment metadata.

## C: public/platform contracts

- C1 Public behavior R same across supported targets (native, wasm32) unless public spec documents difference; audio output for identical inputs+settings+seed R bit-identical (ADR 0002).
- C2 Platform code R adapters (`sidra-cli`, `sidra-web`); core crates `no_std`+`alloc`, platform-independent.
- C3 Config concepts/defaults/validation/diagnostics R consistent across CLI, config file, API and `window.sidra`; X public-config branching per platform.
- C4 X platform errors/types leaking shared API; R documented-error-model translation.
- C5 Diagnostic names/severity/payload shape R stable+documented; payload S1.
- C6 Emitted formats (`info --json`, dump, config) R explicit versioned schema; released field IDs X reinterpreted/reused.
- C7 Breaking emitted/persisted format R MAJOR+migration+compatibility tests.
- C8 Public API change R same-change reference docs+examples for every affected target.
- C9 Browser API above minimum supported browser R feature detection or supported fallback.
- C10 Consumed external formats (PSID/RSID per HVSC SID file format, Songlengths.md5, VICE dump) R pinned normative spec copy in `docs/` with source URL; spec=authority; divergence from spec=defect; deliberate oracle divergence R recorded exemption.

## P: performance

- P1 Performance-sensitive R numeric resource budgets `{workload,environment,method,threshold}`.
- P2 Every budget R automated benchmark or reproducible measurement.
- P3 Budgeted-path change R current benchmark evidence.
- P4 Regression >10% vs committed baseline blocks merge unless approved budget+rationale update.
- P5 Hot paths (per-cycle emulation, SID clocking, resampler) R avoid unnecessary allocation/copy/parse/recompute; optimization R correctness+measurement.
- P6 Unmeasured performance claim=no evidence.
- P7 Real-time audio path (cpal callback, AudioWorklet `process`) X allocation/locks/blocking/I/O/table building; heavy work R off the audio path with lock-free hand-off.

## D: design

- D1 R simplest approved-requirement design; X speculative extension/framework/config/retry/fallback.
- D2 Module/type/file D one reason to change.
- D3 Abstraction only demonstrated duplication|known hotspot|stable protected contract; one-use/future guess insufficient.
- D4 R low coupling+high cohesion+small stable contracts; X deep traversal/foreign internals.
- D5 D composition/traits/generics over dynamic dispatch hierarchies; trait objects only where variance is runtime.
- D6 R volatile details behind internal boundaries.
- D7 Command/query R distinct names+contracts; mutating return O if mutation explicit.
- D8 Touched code/tests/docs R no less clear; added complexity R reason.
- D9 Maintained source/test file D <=300 lines, R <=500; split responsibility/layer/platform; generated/vendor exempt.
- D10 Determinism: emulation core X wall-clock/OS randomness/thread timing/HashMap iteration order/platform-dependent math; randomness R seeded; floating point R plain IEEE ops reproducible on every target (ADR 0002).
- Review: God object=>split; shotgun surgery=>centralize boundary; feature envy=>move beside data; premature abstraction=>remove; copy/paste=>extract variance; magic value=>name/document with hardware reference; long method=>extract stages; excessive/restating/dead comments=>names+delete.

## O: documentation/completeness

- O1 Same change set R code/tests/public docs/specs/ADRs/examples/generated artifacts/release metadata agree.
- O2 Incomplete if affected caller/target/test/compat record/API docs/example/doc retains old contract.
- O3 Emulation-accuracy tradeoff/oracle choice/determinism/format/public-API-shape change R versioned ADR `{context,decision,alternatives,risks,migration}`.
- O4 Docs D separate tutorial/how-to/reference/explanation; each R one dominant purpose.
- O5 Checkable examples R compile/execute (doctests).
- O6 Docs-only R repo link/spelling/format/markup checks. Spelling R American English.
- O7 Day-to-day conventions R narrow scoped docs; X Constitution duplication.

## E: dependencies/tooling

- E1 Build/release R reproducible; dependency/tool versions R ecosystem-standard pin/lock (`Cargo.lock`, `rust-toolchain.toml`, pinned oracle versions+hashes).
- E2 Dependencies/tools R mutually compatible stable releases; hold R blocker+removal condition.
- E3 New runtime dependency R rationale `{need,maintenance,license,security,size,transitives,why_stdlib/existing_fails}`.
- E4 Production artifact X undeclared/unreviewed runtime dependencies.
- E5 Platform/test/benchmark/docs/build/oracle deps X production artifact unless runtime contract requires.
- E6 Generated files (e.g. `fitted.rs`) R owning-tool regeneration (`cargo xtask …`); X hand-edit.
- E7 CI=authoritative automated gates; local hooks != CI proof.

## G: merge/release

Pre-merge, all applicable:

- G1 R feature branch+PR once a remote exists; until then planning-only changes (`.scratch/`, `docs/`, `GLOSSARY.md`, agent docs) O direct to `main`; code X direct to `main`.
- G2 R clean-checkout authoritative CI pass including S/L/Q/U/C/P/D/O/E+repo validators.
- G3 Config/workflows R format+schema validation.
- G4 Public change R docs+examples+compat artifacts+semver impact.
- G5 PR R Constitution Check S-L-Q-U-C-P-D-O-E-G; violation=>approved amendment, X silent exception.
- G6 Commits R Conventional Commits or stricter repo format.

## V: governance

- V1 Constitution outranks repo policy.
- V2 Change R written `{rationale,impact,migration,approval}`.
- V3 Document semver: removed/incompatible principle=>MAJOR; new/material expansion=>MINOR; obligation-neutral clarification=>PATCH.
- V4 Policy change R same-change automation/templates/hooks/checklists.
- V5 Ownership D designated review for Constitution/licensing/release/CI/format/determinism paths.
- V6 Lower convention R narrowest relevant doc; X duplication here.

`version=1.0.1; ratified=2026-12-02; amended=2026-12-02`
Fork: sidra 1.0.0 forked from MeshLink Constitution 5.0.0; rationale=adopt shared policy for a Rust C64/SID emulator; impact=retired S3–S7 (auth/crypto), Q2 Android exception, T8, O8; test section renamed T=>U (avoids clash with verification tiers T0–T3); U3 coverage line+region on stable (branch needs nightly); added L1–L3, P7, D10; C1/C2/C10/U9 rewritten for native+wasm targets, external formats and oracle evidence; US English; migration=none (no code yet); approval=user 2026-12-02.
1.0.1 (PATCH): L1 provenance tags gain `die` (die/schematic-derived structure); rationale=align with parameter registry; impact=none (no code yet); approval=user 2026-12-02.
