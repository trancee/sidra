# Replace the derived v5 test file with a genuine HVSC v5 tune

Type: slice
Status: open
Label: ready-for-human
Milestone: none (backlog, not gated)
Blocked by: none

## What

Not gated. When HVSC publishes a genuine v5 tune, choose one and add it to the corpus in place of, or next to, the derived file.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] A genuine v5 tune is chosen and added under `files/`, with its source noted.
- [ ] Its T0 and T2 references are generated; the corpus docs are updated.

## Spec references

- [spec §1.3 Non-goals and out of scope](../../sid-emulation/spec.md#13-non-goals-and-out-of-scope)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- ../../../files/v5/README.md
