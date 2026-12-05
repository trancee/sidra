# Add the Player API, WAV writer and basic sidra render

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [47-m5-resampler.md](47-m5-resampler.md), [44-m5-board.md](44-m5-board.md)

## What

Implement `Player::new / load / render` for one SID with interleaved stereo output, the offline path (emulation → resampler → `hound`) with seeded TPDF dither for 16-bit, and a basic `sidra render`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `render` writes interleaved stereo; one SID is centered and plays at the same level as the T2 reference (test).
- [x] 16-bit output uses TPDF dither from a seeded PRNG, so two renders with the same seed are byte-identical (test).
- [x] `sidra render TUNE -o out.wav` renders the start song for 3:00 by default.
- [x] The WAV writer has U10 boundary tests.

## Spec references

- [spec §2.2 Public API](../../sid-emulation/spec.md#22-public-api)
- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

- **API:** `sidra_player::Player::new(roms, Config { rate, seed, overrides })`, `load(&SidFile, song)`, `render(&mut [f32]) -> frames` (interleaved L, R; always fills), and `render_s16(&mut [i16])` with the seeded dither. Stems, seek and presets come later (M6–M8).
- **Pipeline:** after the boot, `Player::load` calls `SidBank::start_audio(clock, rate)`. From then on, every φ2 cycle runs `Sid::clock(1)` → `Board` → × `registry::OUTPUT_GAIN` → `Resampler` for each chip and queues stereo frames, so the boot is never resampled. Every chip is centered, each channel divided by the chip count, until panning (M8). `Player::render` drains the frames with `SidBank::take_frames` through the new `Machine::sid_mut`, running the machine for just enough cycles. `Sid::model()` is new.
- **Level:** `registry::OUTPUT_GAIN` is the dac_dc fit's least-squares `OUTPUT_GAIN` / 32768. It is used regardless of provenance, because a level fit stays meaningful while the waveform fit misses; the 8580 shares it until M7.
- **Dither:** `sidra_player::Dither`: SplitMix64(seed), TPDF as the difference of two uniform draws (±1 LSB), x·32768 rounded half away from zero and saturated to i16; NaN → 0.
- **CLI:** `sidra render TUNE -o FILE|- [-s N] [--duration SECONDS] [--roms DIR]`, 48 kHz s16 stereo through `hound`, 3:00 by default. Other flags are in issue 51.
- **Tests:**
  - render seam: L == R and an audible saw (PAL 6581 and NTSC 8580), chunking-invariant output, silence before a tune, a refused song, `render_s16` seed determinism;
  - bank seam: frames start with `start_audio`, exact ⌊N·rate/clock⌋ count;
  - dither: seed determinism, ±1.5 LSB error, zero mean, variance 1/4 LSB², clamping;
  - CLI U10: WAV spec, frames = round(duration·rate), zero length, `-o -` identical to file, exit 3 for invalid tune/ROMs;
  - ignored, `--release`: default 3:00 frame count; level vs `spread-6581.csv`.
  - The det-probe hash now also covers the dither and a 6581/8580 `SidBank` audio run (native == wasm32).
- **Measured:**
  - Level: the median over the 16 non-degenerate single-6581 PSID start songs is −0.62 dB against the reference, but the per-tune spread is −3.8 to +3.4 dB. That spread follows the filter-fit miss (issue 89), and T2 (issue 49) gates it.
  - Speed: a 3:00 render takes 67 s in release (~2.7× real time). Performance is tracked in issue 59.

