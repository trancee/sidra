# Rust audio stack and resampling from the SID clock

Type: research
Status: resolved
Blocked by:

## Question

Which Rust crates and techniques fit real-time playback and WAV rendering of a ~985 kHz (PAL) / ~1.023 MHz (NTSC) per-cycle SID output: audio output (cpal and alternatives on macOS/Linux/Windows), WAV writing (hound etc.), high-quality band-limited resampling to 44.1/48 kHz (polyphase sinc FIR, existing crates like rubato vs hand-rolled, cost per sample), and the threading/buffering pattern between an emulation thread and the audio callback (lock-free ring buffers, underrun handling, clock drift)? Include license of each candidate crate.

## Answer

Recommended stack (all MIT and/or Apache-2.0, versions as of 2026-12-01):
- **Real-time output:** `cpal` 0.18.2 (Apache-2.0). Backends: CoreAudio (macOS ≥ 14.2), ALSA (needs `libasound2-dev`), WASAPI. Optional backends: JACK, PipeWire, PulseAudio. `rodio`, `tinyaudio`, `sdl2` and `portaudio` were rejected as heavier or staler.
- **WAV:** `hound` 3.5.1 (Apache-2.0). Stable and quiet; writes int or f32 PCM. Apply TPDF dither when writing 16-bit.
- **Resampling:** a two-stage design.
  1. A hand-rolled fixed FIR decimator from φ2 by M = 8 (or 4), about 70–90 taps.
  2. `rubato` 5.1.0 (MIT/Apache) `Async::new_sinc` from about 123 kHz to 44.1/48 kHz.
- **Why not rubato alone:** at about 22:1 it scales the cutoff but keeps `sinc_len` in input samples, so a single stage would need about 1.5–3 k taps × 4 phases. soxr (LGPL), the stale libsamplerate/speex bindings and blip_buf (BLEP, unclear provenance) were all rejected.
- **Cost (Kaiser estimate, per channel):**
  - Single stage: about 36–165 MMAC/s, depending on the stopband criterion (96–120 dB).
  - Two stage: about 13–22 MMAC/s.
  - Both are small next to about 1 M emulated cycles/s, so the choice is about quality and simplicity, not speed.
- **Threading:** the emulation thread produces f32 frames into an `rtrb` 0.4.1 SPSC ring (lock- and wait-free, about 100–200 ms capacity, about 50 ms target fill). The cpal callback only copies and never blocks. On underrun it outputs silence or a fade and increments an atomic counter. Control messages go via `crossbeam-channel`.
- **Clock drift:** the audio device is the master clock and the emulation is paced by ring back-pressure, so v1 needs no drift servo. If a second clock appears later, rubato's adjustable ratio or `Slip` can absorb it.
- **Offline WAV:** a single thread runs emulation → stage 1 → stage 2 → hound. It is deterministic, so it serves as the verification path.
- **Open questions:**
  - Quality target (96 vs 120 dB).
  - M = 8 vs 4 (benchmark spike).
  - Hand-rolled stage 2 for bit-stable goldens vs depending on rubato.
  - Whether a macOS ≥ 14.2 minimum is acceptable.
  - Multi-SID channel count.
  - Output-rate policy.

Full findings: branch `research/rust-audio`, file `research/rust-audio.md`.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.
