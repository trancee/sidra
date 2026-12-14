# Complete the sidra render flags

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Add the remaining `render` flags of spec §3.14: `-s N|all` with `<name>-NN.wav`, `--out-dir`, `-o -` (stdout), `--duration`, `--fade`, `--rate`, `--format s16|s24|f32`, `--model`, `--clock`, `--mono`, `--filter`, `--combined` (default only until M7) and `--roms`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each flag has a CLI test, including invalid values (exit 2) and invalid inputs (exit 3).
- [x] `--fade` is applied after the song length and is off by default.
- [x] `--mono` writes (L+R)/2.

## Progress note

- `--clock pal|ntsc` landed early with [NTSC corpus tunes](91-ntsc-corpus-tunes.md): `verify t2` needs it to render NTSC tunes as PAL, like the references' `-vpf`. Its test (`clock_picks_the_video_standard_and_so_the_pitch` in `crates/sidra-cli/tests/render.rs`) covers the default, both values and an invalid value (exit 2). `--mono`, `-o -`, `--duration` and `--roms` were already in place.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

## Progress (2026-12)

Resolved. Decisions (user):
- **Output selection:** exactly one of `-o` / `--out-dir`. `--out-dir` writes `<name>.wav`, or `<name>-NN.wav` for `-s all`; `-s all` with `-o` and a subtune beyond the tune's count are usage errors (exit 2).
- **`--fade <ms>`:** appended after the duration (total = duration + fade), with a linear gain to 0; off by default.
- **`--rate`:** 8000–96000 Hz. The resampler's ÷8 first stage needs the rate below clock/8 (123.2 kHz PAL), so 176.4/192 kHz are out of scope.
- **`--format`:** TPDF dither on `s16` only (spec §3.13); `s24` rounds; `f32` is IEEE float and keeps the overshoot past full scale. `s16` output stays byte-identical to before.
- **`--model [chip=]`:** chips 1–3 parse. A chip the tune lacks is exit 2, and so is chip 2/3 until multi-SID (M8) emulates it.
- **`--filter` / `--combined`:** these parse per chip. Only `default` / `average` are accepted until the presets are fitted ([64](64-m7-presets.md)); other presets exit 2.

Tests: `crates/sidra-cli/tests/render.rs`
- rate and format header and signal
- fade
- out-dir and `-s all`
- output and subtune usage errors
- model
- presets
