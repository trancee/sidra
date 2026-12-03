# Pin the Songlengths.md5 and VICE dump format copies in docs/

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: none

## What

Add pinned normative copies of the Songlengths.md5 format (from the HVSC `DOCUMENTS/Songlengths` description) and of the VICE sound-dump format (from the VICE 3.10 manual's sound-dump section). Each copy carries its source URL and version, like `docs/SID_file_format_v5.txt`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `docs/` contains both copies, each with its source URL, version or date, and retrieval date.
- [x] The VICE copy matches the VICE version pinned in `oracles.toml`.
- [x] `AGENTS.md` "Domain docs" lists the two new files.

## Spec references

- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)

## Resolution

- `docs/Songlengths_format.txt`: the full HVSC `Songlengths.faq` verbatim (CRLF stripped), release HVSC #85 (from `/api/v1/version/7z`; the FAQ itself is undated).
- `docs/VICE_sound_dump_format.txt`: the VICE 3.10 manual sentence verbatim (§6.9, generated 2025-12-24) plus a marked "Observed (vsid 3.10)" section, because the manual does not define the line format: `<delta_cycles> <register> <value>` in decimal, register 0–24, multi-SID writes folded with no chip id, output identical with and without `-warp`.
- `xtask::docs::source` parses the `Source:` header; `xtask/tests/format_copies.rs` (4 tests) checks the URLs, HVSC #85, the fetch date, the VICE version against `oracles.toml`, a malformed header, and the `AGENTS.md` Domain docs line. Mutation check: changing the doc to VICE 3.9 turns the test red.
- Spec §5 (M0) notes the observed section.
