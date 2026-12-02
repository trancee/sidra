# Add real-time playback and sidra devices

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Implement the native real-time path: `cpal` output at the device's rate, an `rtrb` ring (100–200 ms capacity, ~50 ms target fill) fed by the emulation thread, and `crossbeam-channel` control. Add `sidra devices` and `--device`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The callback only copies: it never allocates, locks, blocks or does I/O (P-rules; test with an allocation-counting allocator).
- [ ] Underrun outputs silence or a fade and increments an atomic counter (test with a starved ring).
- [ ] `sidra devices` lists output devices, and `--device NAME|INDEX` selects one.

## Spec references

- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Rust audio stack and resampling from the SID clock](../../sid-emulation/issues/04-rust-audio-and-resampling.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
