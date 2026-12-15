# Add the play keys, display, seeking and subtune advance

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [55-m6-realtime.md](55-m6-realtime.md), [53-m6-songlengths.md](53-m6-songlengths.md)

## What

Add the terminal keys and display of spec §3.14 (only when attached to a terminal), seeking with snapshot restore and muted fast-forward, `--loop`, `--quiet` and subtune advance.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each key has a test through an injected input source.
- [x] Seeking back restores the subtune's start snapshot and fast-forwards with audio muted; the result is bit-identical to playing from the start (test).
- [x] At the end of a subtune, `play` advances and stops after the last; `--loop` repeats.
- [x] The header and status line show the fields in spec §3.14; `--quiet` hides them.

## Progress

- `Player::seek`/`position` (sidra-player): seeking back restores the session cloned at load, reapplies the mutes, then renders and discards up to the frame; forward renders and discards. Tests compare against a continuous render, bit for bit (`tests/seek.rs`).
- `keys::Deck` maps each key to a jukebox command or display state (tests per key, fed from a key sequence). `jukebox::Jukebox` applies the commands over a `Tune` trait on the emulation thread: advance, stop after the last, loop, wrap, restart, seek clamp and past-the-end, mutes across subtunes (tests with a fake tune). `display` renders the header and status line (golden-text tests).
- The audio callback plays silence while paused, and does not count running short while seeking or loading, or until the ring has refilled after one.
- Checked by hand on the MacBook Pro speakers through a pty: every key, the help, Ctrl-C (exit 0), the header kept on exit, `--quiet`, and subtune advance without a terminal.
- A 10 s seek takes a few seconds at the current emulation speed (about 2× real time); speeding that up is issue 59.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
