# Research: Rust audio stack and resampling from the SID clock

Ticket: `.scratch/sid-emulation/issues/04-rust-audio-and-resampling.md` (map: cycle-exact C64 SID emulation).
Researched 2026-12-01. Crate metadata comes from the crates.io API (`/api/v1/crates/<name>`) and the GitHub API (`pushed_at`). Behavioural claims come from each crate's docs.rs page or source, as cited.

## 1. Input signal

- The SID is clocked by the system clock φ2: **985 248.6 Hz on PAL** (17.734475 MHz / 18) and **1 022 727.1 Hz on NTSC** (14.318181 MHz / 14). See `docs/vic-ii.txt:135` ("1022.7 kHz (NTSC) or 985.248 kHz (PAL)") and `docs/C64PRG10.txt:16865`.
- A cycle-exact SID produces one output value per φ2 cycle. That is a decimation ratio of **22.34 (PAL→44.1k)**, **20.53 (PAL→48k)**, **23.19 (NTSC→44.1k)** and **21.31 (NTSC→48k)**. None of these ratios is an integer, and the PAL clock is not an integer number of Hz, so a strictly rational FFT resampler can't be used without approximating the ratio.
- Clean-room constraint (`docs/adr/0001-clean-room-sid-implementation.md`): reSID(fp)'s resampler source must not be read. The design below therefore relies only on public DSP literature (J. O. Smith, *Digital Audio Resampling Home Page*, https://ccrma.stanford.edu/~jos/resample/) and on the crate docs and source. Those crates are MIT/Apache, not GPL, so reading them is allowed.

## 2. Crate comparison

Versions, licences and dates were checked on 2026-12-01. "Last push" is the date of the most recent push to the GitHub repo.

### Audio output

| Crate | Version (released) | Licence | Maintenance | Notes |
|---|---|---|---|---|
| **cpal** | 0.18.2 (2026-08-16), MSRV 1.85 | **Apache-2.0** (only) | RustAudio org; last push 2026-11-28; ~31.7 M downloads | Low-level callback API. Default backends: CoreAudio (macOS ≥ 14.2 for 0.18), ALSA (Linux; needs `libasound2-dev` even when using JACK/PipeWire/Pulse), WASAPI (Windows 10+). Optional backends: JACK, PipeWire, PulseAudio, ASIO. A `realtime` feature raises the callback thread priority. Source: cpal README (https://github.com/RustAudio/cpal) and https://docs.rs/cpal. |
| rodio | 0.23.0 (2026-10-11) | MIT OR Apache-2.0 | RustAudio; active | High-level playback built on cpal (the cpal docs recommend it for "higher-level playback"). Its mixer/source model is unnecessary for one emulator stream. |
| tinyaudio | 2.0.0 (2025-11-15) | MIT | single maintainer, small (~168 k downloads) | Minimal callback-based output. A possible fallback if cpal's Apache-only licence or its API churn is a problem. |
| sdl2 | 0.39.0 (2026-11-18) | MIT | active | Requires the native SDL2 library. Too heavy for a CLI. |
| portaudio | 0.8.0 (2024-10-13) | MIT | stale | C dependency, little activity. Not recommended. |
| audio_thread_priority | 0.38.0 (2026-09-17) | MPL-2.0 | Mozilla | Optional: promote the emulation thread (cpal's `realtime` feature only covers the callback thread). |

### WAV writing

| Crate | Version (released) | Licence | Maintenance | Notes |
|---|---|---|---|---|
| **hound** | 3.5.1 (2023-09-25) | **Apache-2.0** | Feature-complete and quiet. Last push 2026-08-09, 41 open issues, ~24.6 M downloads | `WavWriter` writes integer PCM or IEEE float (`SampleFormat::Float`). Streaming writes plus `finalize()`. Classic RIFF has a 4 GiB size limit, which is ample for song renders. Source: https://docs.rs/hound. Rubato's docs name hound as the usual companion. |
| wavers | 1.5.1 (2024-12-29) | MIT | small | Alternative. No need for it. |
| (hand-rolled) | — | — | — | A canonical PCM WAV header is 44 bytes. Hand-rolling it is trivial if we want zero dependencies. |

### Resampling

| Crate | Version (released) | Licence | Maintenance | Fit for about 22:1 decimation from about 1 MHz |
|---|---|---|---|---|
| **rubato** | 5.1.0 (2026-11-12), MSRV 1.87 | **MIT OR Apache-2.0** | very active; last push 2026-11-12; 2 open issues; ~17 M downloads | Offers `Async::new_sinc` (arbitrary ratio that can be changed while running, SIMD via AVX/SSE3/Neon), `Async::new_poly` (no anti-alias filter), `Fft` (fixed rational ratio) and `Slip` (ppm drift only). `process_into_buffer` doesn't allocate, so it is real-time safe. **Caveat:** when downsampling, the cutoff is multiplied by the ratio (`resolve_cutoff` in `src/asynchro_sinc.rs`) while `sinc_len` stays in *input* samples. At 1/22 the recommended `sinc_len` of 256 therefore spans only about 11.6 output samples, which gives a very wide transition band. Cubic mode also evaluates **4** sinc phases per output frame (`get_nearest_times_4` in the same file). A good single-stage 22:1 conversion would need `sinc_len` ≈ 1500–3000, costing about 4 × that in MACs per output sample, which is too expensive. It works well as the **second stage** at a ratio of about 2.8:1. Uses the `audioadapter` 5.0.0 crate (MIT/Apache) for buffers. Sources: https://docs.rs/rubato; https://docs.rs/rubato/latest/rubato/struct.SincInterpolationParameters.html; https://github.com/HEnquist/rubato/blob/master/src/asynchro_sinc.rs |
| fixed-resample | 0.13.0 (2026-08-28) | MIT | Meadowlark (Codeberg) | A convenience wrapper over rubato. Adds nothing for our case. |
| samplerate / libsamplerate-sys | 0.2.4 (2021) / 0.1.12 (2022) | BSD-2-Clause | stale | Bindings to libsamplerate (Secret Rabbit Code, C). Good quality, but requires a C build and the crates are stale. |
| speexdsp-resampler | 0.1.0 (2020) | BSD-3-Clause | dormant | A pure-Rust port of the Speex resampler. Stale. |
| soxr | 0.6.0 (2024) | **LGPL-2.1** | low | Bindings to libsoxr, which has excellent quality, but LGPL and a C dependency. Avoid. |
| r8brain-rs | 0.3.5 (2023) | MIT | very small | C++ bindings. Avoid. |
| blip_buf | 0.2.1 (2026-07-26) | MIT (declared) | small | A Rust port of Blargg's blip_buf, which band-limits *amplitude steps* with BLEP. It suits chips whose output is piecewise-constant. SID output after the filter is not a step signal, and the crate clamps output to 16 bits. **Licence provenance is unclear:** it calls itself a "very thin wrapper on the original C library", and the upstream C licence must be checked before any use. Not recommended. Source: https://docs.rs/blip_buf; Cargo.toml in https://github.com/mvdnes/blip_buf-rs |
| dasp | 0.11.0 (2020-05-29) | MIT OR Apache-2.0 | dormant | Has a simple sinc/linear interpolation module. Unmaintained since 2020. |

### Ring buffers and channels between threads

| Crate | Version (released) | Licence | Notes |
|---|---|---|---|
| **rtrb** | 0.4.1 (2026-10-25), MSRV 1.38 | **MIT OR Apache-2.0** | A real-time-safe SPSC ring buffer. Lock-free and wait-free, fixed capacity allocated once, never blocks. Slice and chunk APIs `push_partial_slice`, `pop_partial_slice`, `write_chunk_uninit` and `read_chunk` avoid per-sample overhead. The docs say there is no built-in way to wait, so the producer must poll. Source: https://docs.rs/rtrb |
| ringbuf | 0.6.0 (2026-10-30) | MIT OR Apache-2.0 | An equivalent SPSC buffer, with optional blocking wrappers. Rubato's docs mention it. |
| crossbeam-channel | 0.5.17 (2026-09) | MIT OR Apache-2.0 | MPMC and may park, so it doesn't belong in the audio callback. Fine for control messages (stop, subtune, seek) sent to the emulation thread. |

**Licence summary:** the recommended set (cpal, rubato + audioadapter, rtrb, hound, crossbeam-channel) is entirely MIT or Apache-2.0. Only soxr is LGPL, and blip_buf's provenance is unclear. Both are avoided.

## 3. Resampling design and cost estimate

### Quality target

- Passband 0–20 kHz.
- Stopband attenuation of 96 dB (16-bit) to 120 dB (24-bit or float output).
- The relaxed criterion is used: aliases may land only above 20 kHz. Under it, the stopband edge is `f_out − 20 kHz`, which is 24.1 kHz for 44.1 kHz output and 28 kHz for 48 kHz.
- The strict criterion puts the stopband edge at `f_out/2`.

### Tap estimate

The Kaiser estimate is N ≈ (A − 8) / (14.36 · Δf/fs). This is the formula behind `scipy.signal.kaiserord` (https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.kaiserord.html).

Results are in MMAC/s (millions of multiply-accumulates per second) per output channel, for a polyphase decimator that only computes the output samples it keeps:

| Case | Single stage (relaxed) | Single stage (strict) | Two-stage: ÷8 FIR, then fractional sinc |
|---|---|---|---|
| PAL → 44.1k, 96 dB | 1472 taps → **65** | 2945 taps → 130 | 72 taps at 123 kHz (8.9) + 184 taps at 44.1 kHz (8.1) → **≈17** |
| PAL → 44.1k, 120 dB | 1874 → 83 | 3748 → 165 | 92 (11.4) + 234 (10.3) → **≈22** |
| PAL → 48k, 96 dB | 754 → 36 | 1509 → 72 | 72 (8.9) + 94 (4.5) → **≈13** |
| NTSC → 44.1k, 96 dB | 1528 → 67 | 3057 → 135 | 71 (9.1) + 191 (8.4) → **≈18** |
| NTSC → 48k, 120 dB | 997 → 48 | 1994 → 96 | 90 (11.6) + 124 (6.0) → **≈18** |

Notes on the cost figures:

- A fractional ratio roughly doubles the fractional stage. Either two adjacent polyphase phases are interpolated linearly, or the coefficients are interpolated once per output sample (J. O. Smith, bandlimited interpolation with table lookup and linear interpolation: https://ccrma.stanford.edu/~jos/resample/).
- A symmetric integer-ratio FIR can fold its taps, which halves its MACs.
- 2SID or 3SID tunes multiply the cost by the number of output channels: ×2 for stereo, or ×1 if the chips are mixed to mono before resampling.

### What the costs mean in practice

- One modern core sustains several GMAC/s of f32 with SIMD. Even the single stage at about 65–165 MMAC/s is a few percent of a core.
- The two-stage design (≈15–25 MMAC/s) is cheap next to the emulation itself, which steps a 6510, 2 CIAs, VIC-II timing and 1–3 SIDs about 1 M times per second.
- **Resampling is not the bottleneck in either design.** The main drivers for choosing between them are quality and simplicity.
- These are paper estimates. A benchmark spike should confirm them.

### Recommended approach

1. **Stage 1: hand-rolled fixed decimator, from φ2 down by an integer factor M.** Choose M = 8 for about 123/128 kHz, or M = 4 for about 246/256 kHz.
   - Use a linear-phase FIR of about 70–90 taps, designed offline and stored as constants.
   - Push each cycle's sample into a circular history and compute one output every M cycles.
   - It is deterministic and easy to unit-test: impulse response, DC gain = 1, measured stopband.
   - Alternatively, use a cascade of half-band filters (÷2 three times), where about half of the coefficients are zero.
2. **Stage 2: `rubato::Async::new_sinc`** from about 123 kHz to 44.1 or 48 kHz (ratio about 2.6–2.9).
   - Use `sinc_len` 128–256, a Blackman-Harris window, automatic `f_cutoff`, oversampling 128–256 and linear or cubic interpolation.
   - Set the ratio from the exact clock (`985 248.611 / M / f_out`).
   - The ratio can be adjusted while running if drift correction is ever wanted (§4).
   - For offline renders, `process_all()` trims the startup delay.
3. **Fallback with zero dependencies:** a hand-rolled single-stage polyphase windowed-sinc with a precomputed phase table and linear phase interpolation, at about 1500–3000 taps and ≈65–165 MMAC/s. It is simpler to reason about but about 4–8× costlier. Still affordable.

Whichever is chosen, keep the internal format **f32** end-to-end. Apply TPDF dither only when writing 16-bit integer WAV.

The SID's own analogue output stage (DC offset, external RC filter) belongs to the SID model ticket, not the resampler. The resampler only has to be linear and transparent below 20 kHz.

## 4. Threading and buffering pattern

The pattern follows R. Bencina, *Real-time audio programming 101: time waits for nothing* (http://www.rossbencina.com/code/real-time-audio-programming-101-time-waits-for-nothing), the rtrb docs, and the rubato docs' section on "Resampling a stream", which says: "No heavy processing such as resampling should be performed here [in the callback] … store the audio data to a shared buffer … such as ringbuf".

```
emulation thread                                            cpal callback thread (RT)
  loop {                                                    |  fill(out: &mut [f32]) {
    handle control msgs (crossbeam-channel)                 |    n = consumer.pop_partial_slice(out)
    run Host machine ~1 ms of cycles → per-cycle SID output |    if n < out.len() {
    stage-1 decimate → stage-2 rubato (process_into_buffer) |      fill rest with silence/fade
    producer.push_partial_slice(frames) ──── rtrb SPSC ────▶|      underruns.fetch_add(1, Relaxed)
    while producer.slots() < chunk { sleep(~1 ms) }         |    }
  }                                                         |  } // no alloc, no locks, no syscalls
```

### Emulation pacing and clock drift

- For a player with no video, **the audio device is the master clock**. The emulation thread runs ahead until the ring is full, then sleeps. It is paced purely by back-pressure.
- There is no second clock to reconcile, so **no drift correction is needed in v1**. The emulated machine simply runs at the rate the DAC consumes, which differs from nominal by ppm and is inaudible.
- Ratio servoing only becomes necessary if something else must stay locked to wall-clock time, such as a future video output or a sync to an external timeline. That would be a PI controller on the ring fill level calling rubato's `set_resample_ratio_relative`, or rubato's `Slip`.

### Buffer sizing

- Use a ring capacity of about 100–200 ms (for example 8192 frames at 44.1 kHz) and a target fill of about 50 ms.
- Callback buffers are typically 256–1024 frames. `cpal::BufferSize::Fixed` is a request, so the actual size must be queried rather than assumed.
- Before `play()`, prefill the ring to the target fill.

### Underrun handling

- Never block in the callback.
- Output silence, ideally with a short fade from the last sample to avoid a click, and count the event in an atomic counter.
- The CLI reports underruns in verbose mode.
- Overruns can't happen, because the producer waits.

### Seek, fast-forward and subtune change

Run the emulation with audio discarded (resampler bypassed), then flush. A generation counter or "flush" flag tells the callback to drop stale frames.

### Offline WAV rendering

- Use **no threads and no ring**: emulation → stage 1 → stage 2 → `hound::WavWriter`, running as fast as possible.
- This path is deterministic, which makes it the natural path for golden-file and Reference-oracle comparisons in the verification plan.

### Priority

- cpal's `realtime` feature promotes the callback thread on Linux, Windows and Android.
- On macOS the CoreAudio IO thread is already real-time.
- The emulation thread can stay at normal priority given about 50 ms of buffer. If needed, use `audio_thread_priority` (MPL-2.0, a file-level copyleft that can be used as an unmodified dependency).

## 5. Recommendation (short)

| Concern | Choice |
|---|---|
| Real-time output | `cpal` 0.18 (Apache-2.0) |
| WAV | `hound` 3.5 (Apache-2.0), f32 or 16-bit with TPDF dither |
| Resampling | Hand-rolled integer FIR decimator (÷8 or ÷4), then `rubato` 5.1 `Async::new_sinc` (MIT/Apache) |
| Thread hand-off | `rtrb` 0.4 SPSC of f32 frames (MIT/Apache); `crossbeam-channel` for control |
| Clocking | Audio-paced emulation via back-pressure; no drift servo in v1 |

## 6. Open questions

1. **Quality target:** 96 dB with a 20 kHz passband, or 120 dB? This should be fixed in the verification plan alongside the Reference-oracle tolerance. The choice changes tap counts, not the architecture.
2. **Stage-1 factor:** M = 8 or M = 4, and half-band cascade or single FIR? Decide with a throwaway benchmark spike that measures CPU and stopband against an f64 reference.
3. **Whether to depend on rubato at all.** It is well maintained, but its API changes across major versions (the 0.16 → 5.x jump reworked buffers onto `audioadapter`). A hand-rolled stage 2 (about 150 lines) removes the dependency and keeps offline renders bit-stable across upgrades. Bit-stability matters if golden WAVs are compared exactly rather than with a tolerance.
4. **cpal 0.18 on macOS:** its CoreAudio backend requires macOS ≥ 14.2. Is that minimum acceptable, or is an older cpal or tinyaudio needed as a fallback?
5. **Multi-SID channel layout** (from map "Not yet specified") decides whether we resample 1, 2 or 3 channels.
6. **Output rate policy:** always prefer 48 kHz when the device offers it (slightly cheaper, and commonly the device default), or let the user choose? Output rate selection is a CLI UX item.
7. **blip_buf licence provenance.** Only relevant if anyone proposes BLEP synthesis. It is not recommended.
