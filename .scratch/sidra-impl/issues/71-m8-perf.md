# Reach the 3-SID native budget

Type: slice
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [67-m8-multi-sid.md](67-m8-multi-sid.md), [59-m6-perf.md](59-m6-perf.md)

## What

Share analog tables per model and preset and tune lock-step clocking until 3 SIDs reach the native budget.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] 3 SIDs reach ≥ 10× real time on the Apple M4 Max in the retained benchmark.
- [ ] Analog tables are shared per model and preset (test).

## Spec references

- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
