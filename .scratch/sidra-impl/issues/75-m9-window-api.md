# Add the main-thread wrapper and window.sidra

Type: slice
Status: open
Label: ready-for-agent
Milestone: M9
Blocked by: [74-m9-worklet.md](74-m9-worklet.md)

## What

Add the wasm-bindgen + TypeScript main-thread wrapper and the `window.sidra` API of spec §3.15, with loading by file picker, drag-and-drop and `?sid=<url>`, and IndexedDB caching of the ROMs and the Songlengths database.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every `window.sidra` method works with no GUI (Playwright test).
- [ ] `state()` includes per-subtune lengths and their sources.
- [ ] Config concepts and validation match the CLI and API (C3); browser input is validated (S2).
- [ ] ROMs are supplied by the user, never bundled (L2).

## Spec references

- [spec §3.15 Web player (sidra-web)](../../sid-emulation/spec.md#315-web-player-sidra-web)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Browser player shape](../../sid-emulation/issues/15-browser-player-shape.md)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
