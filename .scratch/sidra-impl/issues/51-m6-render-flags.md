# Complete the sidra render flags

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Add the remaining `render` flags of spec §3.14: `-s N|all` with `<name>-NN.wav`, `--out-dir`, `-o -` (stdout), `--duration`, `--fade`, `--rate`, `--format s16|s24|f32`, `--model`, `--clock`, `--mono`, `--filter`, `--combined` (default only until M7) and `--roms`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each flag has a CLI test, including invalid values (exit 2) and invalid inputs (exit 3).
- [ ] `--fade` is applied after the song length and is off by default.
- [ ] `--mono` writes (L+R)/2.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
