# M0: Workspace, xtask and oracle tooling

Type: milestone
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md), [03-m0-quality-gate.md](03-m0-quality-gate.md), [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md), [06-m0-rerun-tolerance.md](06-m0-rerun-tolerance.md), [07-m0-format-copies.md](07-m0-format-copies.md), [08-m0-verify-skeleton.md](08-m0-verify-skeleton.md)

## What

Milestone issue for M0. It closes when its gate passes. Its slices set up the Cargo workspace, the quality gate, the pinned oracles and the `verify` skeleton.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [x] The workspace builds for native and `wasm32-unknown-unknown`.
- [x] fmt, clippy and the coverage job pass.
- [x] The installer verifies `verification/oracles.toml`, reruns the oracles 3 times and recomputes `spread-*.csv`. Every row's metrics are within twice the largest rerun-to-rerun delta.
- [x] Required output: the rerun tolerance is recorded ([06-m0-rerun-tolerance.md](06-m0-rerun-tolerance.md)).
- [x] Required output: the Songlengths.md5 and VICE dump format copies are pinned in `docs/` ([07-m0-format-copies.md](07-m0-format-copies.md)).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)

## Resolution

The gate passed on `main` at `f4f0e20` (2026-12-03). All slices 02–08 are resolved.

- **Builds:** `cargo build --workspace` passes natively and for `wasm32-unknown-unknown` (excluding `xtask` and `sidra-cli`). `cargo xtask check` passes, which includes building the core crates for wasm32 and thumbv7em.
- **Quality:** `cargo xtask quality` passes: fmt, clippy `-D warnings`, and 100 % line and region coverage on the core crates.
- **Oracles:** `cargo xtask oracles` re-verified every pin in `verification/oracles.toml`.
- **Reruns:** the 3× rerun from issue 06 (31 min 53 s, same oracle pins) is the rerun evidence, as agreed with the user. `cargo xtask spread check` passes: every committed `spread-*.csv` row is within the recorded tolerance (`verification/spread-tolerance.toml`, 2 × the largest spread, with the committed baseline pooled as a 4th sample).
- **Required outputs:** the rerun tolerance is recorded (issue 06). The format copies are `docs/Songlengths_format.txt` and `docs/VICE_sound_dump_format.txt` (issue 07).
- `cargo xtask verify` passes its preflight, and every tier reports when it will be implemented.
