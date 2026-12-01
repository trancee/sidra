---
name: bend
description: "Installs, writes, checks, proves, and compiles Bend 2 programs from bend-lang.com. Use for .bend modules, affine dependent types, LAWS.bend/PROOF.bend, proof diagnostics, CPU/GPU parallel calls, native or JavaScript builds, and C/JS FFI. Don't use for legacy HVM-based Bend syntax, BendDAO, Lean-only proofs, or claims that checked laws eliminate every bug."
compatibility: "Baseline: Bend 2.0.40 on Linux/glibc or macOS, arm64/x64; Windows through WSL. Native builds need clang 14+ (LLVM 19+ for GPU; Apple clang 17+), CUDA 12/13 on Linux or Metal on macOS. JavaScript effects may require Bun. BendTT verdict needs Lean 4.34.0 or a trusted built kernel. Proof-gate helper: Python 3.9+."
metadata:
  category: "formal-methods"
  source: "https://bend-lang.com/"
  sourceVersion: "bendlang/bend v2.0.40@624dd9f4607cd29b0871a9b96d413bfb11e92f52; installer and official site inspected 2026-11-17"
  createdBy: "github-copilot/gpt-6.1-sol"
  createdAt: "2026-11-17T20:59:14+01:00"
  updatedBy: "github-copilot/gpt-6.1-sol"
  updatedAt: "2026-11-17T20:59:14+01:00"
---

# Bend 2 development and proofs

Resolve bundled resources from the skill root; run Bend from the consumer's project root. Use the installed `bend guide` and `bend base` before borrowing syntax from other releases.

## Step 1: Establish the version, task, and trust boundary

1. Inspect project instructions, imports, existing laws, and toolchain pins. Record `bend version` and `bend --help`; `--version` is not the 2.0.40 version command. Preserve an existing pin unless migration is requested.
2. Select installation, programming, proof, native/GPU execution, or host interop. Bend 1/HVM programs require an explicit migration, not syntax patches to this workflow.
3. For proof work, identify the exact proposition, definitions, hypotheses, and human intent. Treat existing `LAWS.bend` as the contract: implement code and `PROOF.bend` against it. Draft laws only when requested, then make the proposed contract explicit before treating it as authoritative.
4. Review executable code and imports before running them. `--check-only` prevents running `main`; it is not an OS sandbox or a guarantee of no network fetches. Keep untrusted projects away from secrets and privileged resources.

Gate: exact Bend version, target lane, law ownership, and executable trust are known.

## Step 2: Establish a working environment

1. Missing or incompatible Bend, or first BendTT verdict -> read [installation](references/install.md). Use the official release layout and checksum, keep `bin/bend`, `bend2/`, and `guide/` together, and verify `bend version` plus `bend guide`. `--verdict` additionally needs exactly Lean 4.34.0 to build its kernel, or a trusted matching `BENDTT` executable.
2. Read `bend guide` before writing code. Query the actual library with `bend base --types` and `bend base Nat` (substitute the required type). Prefer existing Base definitions over guessed APIs.
3. New disposable smoke project -> copy [math.bend](assets/math.bend), [main.bend](assets/main.bend), [LAWS.bend](assets/LAWS.bend), and [PROOF.bend](assets/PROOF.bend) into one fresh directory. Preserve the filenames and import aliases. Do not overwrite an existing project's laws with these fixtures.
4. From that directory, check without executing the app, then run the proof gate:
   ```bash
   bend main.bend --check-only
   bend PROOF.bend --verdict
   ```
   Require the completed `ALL PROOFS CHECK` verdict, not merely a parsed file or a checked subset. The fixture proves right identity for its own `Math.add` implementation.
5. Runtime task -> run `bend main.bend`, then compile `bend main.bend -o app` and execute `./app`; the fixture must print `sum=42`. Use [runtime and interop](references/runtime.md) for lane prerequisites and explicit JavaScript output.

Gate: the selected compiler checks real code; requested runtime/proof paths have observable results.

## Step 3: Implement the requested branch

1. Programming/type/termination issue -> read [language rules](references/language.md). Design shrinking recursion, ownership, explicit annotations, and matches together; computed matches, ordinary Python `if`, freely reusable closures, and HVM constructs do not belong to this version.
2. Laws or proof diagnostics -> read [proof development](references/proofs.md). Preserve the proposition, prove every branch, and recheck all imported laws. Keep foreign effects and `@unsafe` out of the verified dependency graph rather than weakening a law to admit them.
3. Parallel/GPU work -> read [runtime and interop](references/runtime.md), then `bend guide shaders` before designing the algorithm. Use balanced independent recursive calls; benchmark native code rather than checker normalization or sequential JavaScript.
4. Custom effects, JS imports, graphics, or deployment -> read [runtime and interop](references/runtime.md). Read `bend guide effects` before writing either host implementation; its internal ABI tracks the compiler version.
5. Hub publication -> follow the publication branch in the runtime reference only when explicitly requested. Checking or building locally does not authorize uploading code, accepting terms, or logging in.

Gate: the implementation meets the unchanged requested contract in the selected execution lane.

## Step 4: Verify and report the actual claim

1. Check every changed entry point/import graph explicitly with `bend entry.bend --check-only`. An unrelated file's verdict does not cover omitted modules or laws.
2. For a law-bearing project, run the proof entry after code changes. For an automated, bounded gate that never runs `main`, use:
   ```bash
   python3 scripts/check-proofs.py path/to/project/PROOF.bend --bend /path/to/bend --timeout 120
   ```
   The helper requires successful execution and the completed verdict; read `--help` for scope. Use the installed Bend command directly when debugging its diagnostic.
3. For runtime changes, build and exercise the requested native/JS path with representative, boundary, and error inputs. Check effects separately: proofs of pure definitions do not certify IO, FFI, compiler backends, deployment, or performance.
4. Copy [validation report](assets/validation-report.md). Record the exact law statements and imports, checker/kernel output and exits, executed lane/input/output, and remaining assumptions. Explain that `--verdict` rechecks translated terms with BendTT; its parser/translation and the runtime backends are not proven by that result.

Gate: all requested laws close, relevant runtime cases pass, and the report distinguishes checked semantics from observed execution and unverified correspondence.

## Error Handling

- Missing Base/guide or wrong Bend -> check PATH and the complete release layout; use the installation reference before upgrading or moving just the executable.
- Used-twice/type error -> inspect quantities and kinds; add `+` only to Data values that really need copying. Move reusable behavior to a top-level def or closed template.
- Termination/match error -> put the shrinking parameter first, preserve earlier recursive arguments, and match parameters in binder order. Split a computed scrutinee into a helper; keep `@unsafe` an explicit loss of proof coverage, not a proof fix.
- Open/false law, `?TODO`, or failed verdict -> inspect the first goal and its dependency chain; follow the proof reference without changing the claim or hiding the failure.
- Missing clang/CUDA/Metal or native sidecar -> follow the target prerequisites; a JS or CPU fallback is not evidence that the requested GPU path worked.
- Compiler crash/checker disagreement -> retain a minimal source/import reproducer and exact version/output. Report the failed check and reachable results; do not call it a proven law or silently switch toolchains.
