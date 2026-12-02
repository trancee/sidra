# Implement v5 panning and mono

Type: slice
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [67-m8-multi-sid.md](67-m8-multi-sid.md)

## What

Implement the v5 layouts and modes exactly as in the spec tables. v3/v4 multi-SID tunes use Standard/Direct. The only choices are the file's panning or mono.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every layout × mode combination matches the `docs/SID_file_format_v5.txt` tables (table test).
- [ ] L is left only, R right only, C full level to both.
- [ ] No custom pan list exists in the API or CLI.

## Spec references

- [spec §3.11 Multi-SID mixing and output layout (sidra-player)](../../sid-emulation/spec.md#311-multi-sid-mixing-and-output-layout-sidra-player)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
