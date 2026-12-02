# M9: WASM, AudioWorklet and window.sidra

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [73-m9-wasm-exports.md](73-m9-wasm-exports.md), [74-m9-worklet.md](74-m9-worklet.md), [75-m9-window-api.md](75-m9-window-api.md), [76-m9-page.md](76-m9-page.md), [77-m9-smoke.md](77-m9-smoke.md), [78-m9-budget.md](78-m9-budget.md), [79-m9-manual-checks.md](79-m9-manual-checks.md)

## What

Milestone issue for M9. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] Hashes are bit-identical across native and WASM for the same tune, settings and seed, at Full and at Fast.
- [ ] The worklet budget holds: ≥ 2× real time on average and p99 per 128-frame render call < 2.67 ms in the throttled Worker, plus the manual no-underrun check.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
