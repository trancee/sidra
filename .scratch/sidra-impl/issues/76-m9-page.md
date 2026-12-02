# Build the minimum web page

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [75-m9-window-api.md](75-m9-window-api.md), [64-m7-presets.md](64-m7-presets.md)

## What

Build the minimum page as a client of `window.sidra`: tune info, subtune selector, transport, preset dropdowns, a headroom/underrun readout, and a one-click Fast suggestion when underruns are measured.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The page never switches to Fast on its own (test).
- [ ] The cost figure appears only in debug builds.
- [ ] Preset dropdowns list only presets without `placeholder` stages.

## Spec references

- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
- [Chip variation presets](../../sid-emulation/issues/22-chip-variation-presets.md)
