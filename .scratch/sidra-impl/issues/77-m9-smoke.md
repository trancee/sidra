# Add the headless Chrome smoke test to verify

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [75-m9-window-api.md](75-m9-window-api.md)

## What

Run a headless Chrome smoke test through `window.sidra` from `cargo xtask verify`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The test loads a tune, plays, switches subtune and reads `state()`.
- [ ] It runs in `verify` and is cancellable.

## Spec references

- [spec §4.7 Verification entry point](../../sid-emulation/spec.md#47-verification-entry-point)
- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
