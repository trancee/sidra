# Run the manual worklet and browser checks

Type: slice
Status: open
Label: ready-for-human
Milestone: M9
Blocked by: [76-m9-page.md](76-m9-page.md), [78-m9-budget.md](78-m9-budget.md)

## What

A human plays tunes in the real AudioWorklet and checks there are no underruns, and checks Firefox and Safari by hand.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] No underruns in the real worklet for 1-SID and 3-SID tunes on the slowest available device, at Full (or Fast where the budget requires it).
- [ ] Firefox and Safari play, pause, switch subtunes and load ROMs.
- [ ] Results are recorded with device, browser versions and date.

## Spec references

- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
