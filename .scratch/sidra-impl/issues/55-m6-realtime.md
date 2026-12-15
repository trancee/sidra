# Add real-time playback and sidra devices

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Implement the native real-time path: `cpal` output at the device's rate, an `rtrb` ring (100–200 ms capacity, ~50 ms target fill) fed by the emulation thread, and `crossbeam-channel` control. Add `sidra devices` and `--device`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The callback only copies: it never allocates, locks, blocks or does I/O (P-rules; test with an allocation-counting allocator).
- [x] Underrun outputs silence or a fade and increments an atomic counter (test with a starved ring).
- [x] `sidra devices` lists output devices, and `--device NAME|INDEX` selects one.

## Spec references

- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Rust audio stack and resampling from the SID clock](../../sid-emulation/issues/04-rust-audio-and-resampling.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

## Progress

- **Design decisions (grilled 2026-12-15):**
  - Scope: `sidra play TUNE` plays one subtune to its length, or until interrupted when the length is unknown. The keys, display, `--loop` and `--quiet` are left to issue 56.
  - The core lives in `sidra-cli/src/realtime.rs`. It is device-free: `Output::fill` for the callback, `produce` for the emulation thread, and `list`, `select` and `nearest_rate`. A thin cpal adapter (`devices`, `stream_config`, `play`) sits on top.
  - Underrun: a 64-frame linear fade, then silence; `Status::underruns` counts once per short callback.
  - Ring: 150 ms capacity, 50 ms target fill, 256-frame chunks, a 2 ms idle; playback starts after prefilling to the target.
  - The device's default config is used, with format and channel conversion in the callback and a nearest-48-kHz fallback.
  - `crossbeam-channel` is deferred to issue 56, its first real use. The song ends when the producer finishes and the ring drains.
- **Seams tested:**
  - (a) Callback copies: stereo, mono, more than two channels, and a counting `#[global_allocator]` showing zero allocations across f32/i16/u16 and the underrun path. A mutation check confirmed it catches an allocation.
  - (b) A starved ring fades, then falls silent, with a counter of 1; a finished producer ends the song without an underrun.
  - (c) Device listing, selection (index, exact name, default) and errors; the rate fallback.
  - (d) The producer renders exactly the song's frames and then ends, keeps the ring at or below the target while it drains, and stops on request.
- **Manual check:** live output on CoreAudio (MacBook Pro Speakers; a mono Teams device) had no underruns. CI has no audio device; it installs `libasound2-dev` so cpal builds.
- **Config:** the key `device` takes a string, or an integer from 1.
