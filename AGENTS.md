# AGENTS

R full [`CONSTITUTION.md`](CONSTITUTION.md) before mutation; summary != source. R/X/D/O/priority defined there.

## START

1. Load governing `AGENTS.md`, `GLOSSARY.md`, task specs/ADRs (`docs/adr/`), and the hand-off spec [`.scratch/sid-emulation/spec.md`](.scratch/sid-emulation/spec.md) with the tickets it links.
2. Same-priority instructions: narrower path refines broader; unresolved same-scope conflict => ASK. Lower priority X weaken higher.
3. Inspect worktree; preserve user/concurrent changes. Derive commands from `Cargo.toml`/`xtask`/scripts/CI; missing facts => unverified, X invent.
4. Map affected contracts/callers/tests/targets (native, wasm32)/docs/gates.
5. Non-trivial => short ordered plan + checkable completion + exactly one active implementation step.

START done iff behavior authority + proof commands known.

## PROJECT PROFILE

- Product: `sidra`, a cycle-exact C64 host machine + reSID-class SID 6581/8580 emulator playing PSID/RSID tunes; Rust library + CLI + browser (AudioWorklet) build. Authority: `spec.md`, decisions in `.scratch/sid-emulation/issues/`.
- Toolchain: Rust stable, edition 2024, pinned via `rust-toolchain.toml`; targets native + `wasm32-unknown-unknown`.
- Crates (under `crates/`): `sidra-cpu`, `sidra-sid`, `sidra-sidfile`, `sidra-machine`, `sidra-player` (`no_std`+`alloc`, platform-free); adapters `sidra-cli`, `sidra-web`; tooling `xtask`.
- Verification tiers (not Constitution IDs): T0 SID register-write stream vs VICE `vsid`; T1 VICE/Lorenz testprog exit codes; T2 audio vs reSIDfp within the calibrated spread (`scripts/t2-calibrate/`, per-model baselines `spread-*.csv`); T3 optional real hardware.
- Commands (verified): `cargo build --workspace`; `cargo test --workspace`; `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo xtask check` (= `check-toolchain` + `check-core` (core crates build for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`, proving `no_std`) + `check-licenses` (needs `cargo install --locked cargo-deny`; policy `deny.toml`) + `check-determinism` (no `libm`-style dependency in a core crate, no std float-math or `mul_add` call outside `sidra-sid/src/math.rs`; ADR 0002)); `cargo xtask quality` (fmt check + clippy `-D warnings` + `cargo llvm-cov` 100 % lines/regions on the core crates, U3; needs `cargo install --locked cargo-llvm-cov`). `cargo xtask oracles` (or `scripts/t2-calibrate/install.sh`): verifies every tarball against `verification/oracles.toml` (SHA-256) before building sidplayfp 2.16.2 + libsidplayfp 2.16.1 and VICE 3.10 (headless, reSID only) into `.tools/`; exports the pinned VICE testprogs subset (tree hash) into `.cache/vice-testprogs-r46460/` and fetches nestest into `.cache/suites/nestest/`; macOS installs missing build tools with brew, other systems must have them on `PATH`. `cargo xtask spread rerun` (~32 min: 3 oracle renders + metrics, records `verification/spread-tolerance.toml`, checks the committed `spread-*.csv`; Ctrl-C cancels), `cargo xtask spread record` (tolerance from the cached reruns, no rendering) and `cargo xtask spread check` (re-checks against the cached reruns with the committed tolerance). `cargo xtask verify [t0|t1|t2|browser]` (preflight: re-checks the oracle tarballs, testprogs tree, suite files, committed suites against git and the installed tool versions, never builds; then each tier, recorded in `.cache/verify/<tier>.txt`; unimplemented tiers report `skipped (not implemented until Mn)`; Ctrl-C cancels without partial results). `verify t2` (~16 min) renders every non-degenerate PSID subtune of `spread-6581.csv` with the release CLI (mono mix + `--mute` solo stems, `.cache/t2/sidra/`), runs `render.sh` for missing references, scores with `metrics.py --sidra` and gates per spec §4.3; known failures, each tied to an issue, live in `verification/t2-known.toml` (a listed entry that passes fails the tier), as do `[[excluded]]` tunes the reference cannot judge (neither rendered nor judged). Subtunes listed in `verification/t2-replay.toml` are rendered by replaying vsid's PAL write stream (dumped into `.cache/t2/vsid-dump/`) into sidra's chip instead (spec §4.3). `cargo xtask params --provisional` lists every `placeholder` registry value of both SID models with its source. `cargo xtask fit` (~3 h; needs the fit-oracle harness and its captures, `cargo xtask fit-capture`) regenerates `sidra-sid/src/params/fitted.rs` (X hand-edit), then scores the compiled parameters (`fit --score`, ~10 s) and records each stage's loss as shipped and at its stage; it restores the previous file and fails when the shipped LP resonance 12–15 loss exceeds `[guard] filter_high_res_max` in `verification/fit-targets.toml`, which `fit --score --check` and `fit --check` also enforce; `fit --score --check` re-scores the committed parameters against the recorded shipped losses (1e-6) and `fit --check` re-fits in memory (at-stage losses within 0.1, then the score check); `fit --score --record` (~10 s) rewrites `fitted.rs` without refitting: same values and at-stage losses, the compiled parameters' shipped losses and the current stimuli hash, refused on a met/missed change or a guard failure. Local gates only, run whenever `fitted.rs` changes; never run by `verify` or CI. Slow or ROM-dependent tests (`#[ignore]`d): `cargo test -p xtask --test oracles -- --ignored` (clean install, then the offline cached rerun); `cargo test --release -p sidra-machine --test irqdma -- --ignored` (VICE irqdma, needs the testprogs cache, ~20 s); `cargo test --release -p sidra-machine --test boot -- --ignored` (KERNAL cold boot and snapshot, needs `files/ROM/`); `cargo test --release -p xtask --test lorenz -- --ignored` (Lorenz harness verdicts, needs `files/ROM/`; suite committed in `verification/suites/lorenz`). `cargo test --release -p xtask --test vice -- --ignored` (VICE runner on real rows, needs `files/ROM/` and the testprogs cache). `cargo test --release -p xtask --test t2 -- --ignored` (a replay of sidra's own dump reproduces `sidra render` bit for bit, needs `files/ROM/` and `files/Last_Ninja_2.sid`). `verify t1` runs Dormann, nestest, the Lorenz 2.15 suite and the VICE CPU/CIA/interrupts exitcode testprogs from `testbench/x64sc-testlist.txt` on each named CIA model (each PRG after a cold boot; needs `files/ROM/` and the testprogs cache; mounted images are excluded in `suites.toml`). `cargo run -p sidra-cli -- test PRG [--limit N] [--cia old|new] [--clock pal|ntsc|ntsc-old] [--roms DIR]` runs one testprog: exit 0 pass, 1 fail, 4 cycle limit, 3 invalid input, 2 usage. `.tools/venv/bin/python -m unittest discover scripts/t2-calibrate` runs the `metrics.py` unit tests (needs the oracle venv; not in CI). `cargo test -p xtask --test determinism` also builds `xtask/det-probe` for wasm32 and checks its `sidra_sid::math` hash under `node` equals the native one. CI (`.github/workflows/ci.yml`) runs `check`, `quality` and `cargo test --workspace`; coverage excludes `xtask`, `sidra-cli` and `sidra-web` (U3).
- Commands (planned): `verify` tier browser (M9).
- Corpus: `files/**/*.sid` (tunes), `files/ROM/` (System ROMs, KERNAL `kernal.901227-03.bin`); `files/v5/` holds derived test files. ROMs and tunes are gitignored (L2): supply them locally and verify against `files/corpus.sha256`. Caches: `.tools/`, `.cache/` (gitignored; never commit audio).
- Clean room (Constitution L1, ADR 0001): oracles (VICE, sidplayfp/reSIDfp) are run as binaries or via public API only; X open, read, search or quote their source, even to debug a mismatch.
- Determinism (ADR 0002, D10): identical input+settings+seed => bit-identical output native vs wasm.

## PATH

- feature|fix => U1: one behavior test red for intended reason -> smallest complete implementation -> green -> refactor green -> repeat; R `tdd` skill. Pre-change pass/setup-failure != red.
- emulation-accuracy fix => reproduce first as a failing tier check (T0 diff, T1 testprog, T2 metric) or unit test derived from `docs/` hardware references; cite the reference in the test.
- refactor => green baseline; preserve behavior (T0 stream + output hashes unchanged); migrate all callers; delete obsolete path. Alias/dead path only for Q7 deprecation.
- performance => committed baseline before/after (P3/P4); real-time path rules P7.
- docs-only => source/config/command-backed claims + O6 checks; X unrelated suite unless executable/generated content affected.
- review|investigate|explain => read-only unless edits requested; findings R path/lines + limitations.
- format|parser|determinism|public-API shape => applicable ADR + O3 update/create + U10 cases.
- planning (`.scratch/`) => R `wayfinder` skill conventions; refer to tickets by title.

## ASK

Unclear requirement/constraint/outcome/material tradeoff or human-only input => R ask tool; first exhaust repo/docs/config/tools.
Payload R self-contained `{objective,current_behavior/state,exact_unknown,why,distinct_options,cost/risk/compatibility/irreversibility_each}`.
O recommendation with constraint-backed reason. Ask minimum blocker; finish independent work first.
X ask tool-answerable facts or confirmation already determined by policy/convention.

## IMPLEMENT

- R existing compliant structure/naming + root-cause fix + requested scope; X parallel conventions/unrelated cleanup/error suppression/fixture special-cases/tolerance or gate weakening/speculative retry/fallback/config/abstraction.
- Hardware constants R named + cited (`docs/` file/section or ticket); fitted values R come from `xtask fit` with provenance tag.
- Contract cutover => O1/O2: migrate all consumers/artifacts; delete obsolete paths, subject to Q7.
- R repo formatter; generated files => E6 owning command; X manual formatter workaround.
- Materially different compliant accuracy/compat/performance choices => ASK.

Done iff zero repository-controlled consumer needs old behavior, except Q7 deprecation.

## VERIFY

1. Narrow changed behavior/test/program path.
2. All applicable fmt/clippy/build (native + wasm32)/test/coverage/tier/benchmark gates.
3. Clean/forced execution where supported; cache-only != proof.
4. Performance-sensitive => committed-baseline comparison.
5. Check applicable Constitution IDs.

Failure => incomplete: fix cause + rerun. External prerequisite (oracle tool, ROMs) => finish reachable work; report exact command/failure/missing prerequisite.

## GIT/EXTERNAL

- No remote yet: planning-only changes O commit directly to `main`; code R feature branch (G1). Once a remote exists: every change => PR to `main`, squash merge, Conventional Commit title.
- GitHub Actions (when added): latest stable official release, immutable commit-SHA pins + matching version comments.
- `ready-for-agent` ticket => agent O branch/commit/push feature branch/open PR without asking. Otherwise commit/push/open PR R prior explicit user approval.
- Merge PR/release/publish/settings or external-service change R prior explicit user approval, every time.
- X discard unrelated work/rewrite history/force-push/destructive cleanup without explicit approval.
- Commits R Conventional Commits (G6) + trailer `Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>`.
- X commit ROM/tune additions without the user's request (L2); X commit `.tools/`, `.cache/`, rendered audio.

## DONE

R acceptance complete + applicable TDD red/green + O1/O2 agreement + applicable local/CI-equivalent gates pass or exact external blocker + no temporary/placeholder/disabled/stale/unjustified suppression/`TODO` state + Constitution compliance.
Report R `{changed_files/behavior,exact_commands/results,docs/API/compat/performance/accuracy_impact,blockers/unverified,skills/specialized_instructions_used}`; X unobserved claims.

## Agent skills

### Issue tracker

Local markdown under `.scratch/<feature>/`: map `map.md`, tickets `issues/NN-slug.md` with `Type:`/`Status: open|claimed|resolved`/`Blocked by:` lines and an `## Answer` section. Planning map: `.scratch/sid-emulation/`; implementation backlog: `.scratch/sidra-impl/issues/`.

### Triage labels

`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix` (implementation backlog only; wayfinder tickets carry only their type).

### Domain docs

Single context: root `GLOSSARY.md` and `docs/adr/`. Hardware references: `docs/64doc.txt`, `docs/65xx_ins.txt`, `docs/65xx_ill.txt`, `docs/C64PRG10.txt`, `docs/vic-ii.txt`, `docs/SID_file_format_v5.txt` (normative; `docs/SID_file_format.txt` is the superseded v4 copy). Pinned format copies (normative): `docs/Songlengths_format.txt` (HVSC #85 Songlengths.md5 format), `docs/VICE_sound_dump_format.txt` (VICE 3.10 `-sounddev dump`, manual plus observed line format).

### Skills

Planning: `wayfinder`, `grilling`, `domain-modeling`, `research`, `prototype`. Implementation: `tdd`, `arrange-act-assert`, `diagnosing-bugs`, `code-review`. Docs: `diataxis`.
