# Measure the worklet budget in a throttled Worker

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [73-m9-wasm-exports.md](73-m9-wasm-exports.md), [67-m8-multi-sid.md](67-m8-multi-sid.md)

## What

Run the wasm module in a Worker under 6× CDP CPU throttling, time each 128-frame render call, and gate the budget for 1 and 3 SIDs.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The benchmark records each 128-frame render-call time and the machine (U11).
- [ ] p99 < 2.67 ms and average ≥ 2× real time for 1 SID and for 3 SIDs at Full, or the failing case is reported.
- [ ] The result is reproducible from one command (P1).

## Spec references

- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
