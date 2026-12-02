# Implement song-length lookup

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Parse `Songlengths.md5` (new format only) following the pinned `docs/` copy, find it in the spec §3.12 search order, and apply the precedence override > embedded v5 > database > default. Lengths become exact cycle counts.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The MD5 is of the whole file, including any v5 table (test).
- [ ] `00:00.000` means unknown; `render` then uses 3:00 and warns.
- [ ] Output ends at the exact cycle, rounded to the nearest sample (test).
- [ ] Old-format and `.ssl` files are rejected, and malformed databases never panic (U10, S2).
- [ ] Each length carries its source (override, embedded, database, default).

## Spec references

- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
