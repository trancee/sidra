# Run the core inside an AudioWorkletProcessor

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [73-m9-wasm-exports.md](73-m9-wasm-exports.md)

## What

Send the module bytes over the port, instantiate them asynchronously in the worklet, and render 128-frame quanta.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `process` never allocates, locks or builds tables (P-rules).
- [ ] Underruns are counted and reported to the main thread.
- [ ] Control messages (load, subtune, pause) round-trip over the port.

## Spec references

- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
