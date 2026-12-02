# Add the Player API, WAV writer and basic sidra render

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [47-m5-resampler.md](47-m5-resampler.md), [44-m5-board.md](44-m5-board.md)

## What

Implement `Player::new / load / render` for one SID with interleaved stereo output, the offline path (emulation → resampler → `hound`) with seeded TPDF dither for 16-bit, and a basic `sidra render`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `render` writes interleaved stereo; one SID is centered and plays at the same level as the T2 reference (test).
- [ ] 16-bit output uses TPDF dither from a seeded PRNG, so two renders with the same seed are byte-identical (test).
- [ ] `sidra render TUNE -o out.wav` renders the start song for 3:00 by default.
- [ ] The WAV writer has U10 boundary tests.

## Spec references

- [spec §2.2 Public API](../../sid-emulation/spec.md#22-public-api)
- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
