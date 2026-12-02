# Export sidra-player to WASM and compare hashes

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [50-m6-milestone.md](50-m6-milestone.md)

## What

Build `sidra-player` for `wasm32-unknown-unknown` with plain C-ABI exports that render into a buffer in wasm memory. Add a harness that renders the same input natively and in wasm and compares hashes.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The exports need no wasm-bindgen glue, `TextDecoder`, `fetch` or `performance`.
- [ ] Native and wasm hashes match for a set of corpus tunes at Full and Fast (test in `verify`).

## Spec references

- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [ADR 0002](../../../docs/adr/0002-bit-identical-output-across-targets.md)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
