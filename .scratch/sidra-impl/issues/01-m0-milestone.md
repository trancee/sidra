# M0: Workspace, xtask and oracle tooling

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md), [03-m0-quality-gate.md](03-m0-quality-gate.md), [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md), [06-m0-rerun-tolerance.md](06-m0-rerun-tolerance.md), [07-m0-format-copies.md](07-m0-format-copies.md), [08-m0-verify-skeleton.md](08-m0-verify-skeleton.md)

## What

Milestone issue for M0. It closes when its gate passes. Its slices set up the Cargo workspace, the quality gate, the pinned oracles and the `verify` skeleton.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] The workspace builds for native and `wasm32-unknown-unknown`.
- [ ] fmt, clippy and the coverage job pass.
- [ ] The installer verifies `verification/oracles.toml`, reruns the oracles 3 times and recomputes `spread-*.csv`. Every row's metrics are within twice the largest rerun-to-rerun delta.
- [ ] Required output: the rerun tolerance is recorded ([06-m0-rerun-tolerance.md](06-m0-rerun-tolerance.md)).
- [ ] Required output: the Songlengths.md5 and VICE dump format copies are pinned in `docs/` ([07-m0-format-copies.md](07-m0-format-copies.md)).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
