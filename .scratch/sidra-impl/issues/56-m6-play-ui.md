# Add the play keys, display, seeking and subtune advance

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [55-m6-realtime.md](55-m6-realtime.md), [53-m6-songlengths.md](53-m6-songlengths.md)

## What

Add the terminal keys and display of spec §3.14 (only when attached to a terminal), seeking with snapshot restore and muted fast-forward, `--loop`, `--quiet` and subtune advance.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each key has a test through an injected input source.
- [ ] Seeking back restores the subtune's start snapshot and fast-forwards with audio muted; the result is bit-identical to playing from the start (test).
- [ ] At the end of a subtune, `play` advances and stops after the last; `--loop` repeats.
- [ ] The header and status line show the fields in spec §3.14; `--quiet` hides them.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
