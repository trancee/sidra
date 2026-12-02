# Pin the Songlengths.md5 and VICE dump format copies in docs/

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: none

## What

Add pinned normative copies of the Songlengths.md5 format (from the HVSC `DOCUMENTS/Songlengths` description) and of the VICE sound-dump format (from the VICE 3.10 manual's sound-dump section). Each copy carries its source URL and version, like `docs/SID_file_format_v5.txt`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `docs/` contains both copies, each with its source URL, version or date, and retrieval date.
- [ ] The VICE copy matches the VICE version pinned in `oracles.toml`.
- [ ] `AGENTS.md` "Domain docs" lists the two new files.

## Spec references

- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
