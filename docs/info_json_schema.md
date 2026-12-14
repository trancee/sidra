# `sidra info --json` schema, version 1

`sidra info --json TUNE` prints one JSON object followed by a newline. The `schema` field
gives its version (Constitution C6). Any change to a field's name, type or meaning bumps the
version, and the golden test in `crates/sidra-cli/tests/info.rs` guards it.

Addresses and lengths are integers. Enumerations are lowercase strings. `null` means the
value does not apply or is not known.

## Top level

| Field | Type | Meaning |
|---|---|---|
| `schema` | integer | `1` |
| `file` | string | the tune's path as given |
| `md5` | string | lowercase hex MD5 of the whole file, the `Songlengths.md5` key |
| `format` | `"psid"` \| `"rsid"` | the file's magic |
| `version` | integer | the header version, 1–5 |
| `name`, `author`, `released` | string | the header's metadata |
| `load` | range | the C64 bytes loaded, without the load-address prefix or song length table |
| `init` | integer \| null | the init address; `null` for an RSID that runs its BASIC program |
| `play` | integer | the play address; `0` when the tune installs its own interrupt handler |
| `driver` | range \| null | the page the PSID driver occupies; `null` for RSID |
| `relocation` | object | where a player may put its driver (below) |
| `video_standard` | `"unknown"` \| `"pal"` \| `"ntsc"` \| `"both"` | the header's video standard |
| `pan` | object \| null | the v5 stereo hint (below); `null` before v5 |
| `chips` | array of chip | SID 1 at `$D400` first, then the extra SIDs |
| `songs` | integer | the number of subtunes |
| `start_song` | integer | the 1-based subtune played first |
| `subtunes` | array of subtune | one per subtune, in order |
| `warnings` | array of string | things that may go wrong, in words |

## Objects

| Object | Field | Type | Meaning |
|---|---|---|---|
| range | `first`, `last` | integer | inclusive addresses |
| `relocation` | `mode` | `"clean"` \| `"no_free_page"` \| `"pages"` | `clean`: any page outside the tune is free |
| | `start`, `count` | integer \| null | the free pages, for `pages` only |
| `pan` | `layout` | `"standard"` \| `"lcr"` \| `"center_first"` \| `"fully_centered"` | the arrangement |
| | `mode` | `"direct"` \| `"reverse"` \| `"group"` \| `"spread"` | how it is applied |
| chip | `address` | integer | the chip's base address |
| | `model` | `"unknown"` \| `"6581"` \| `"8580"` \| `"both"` | the header's model |
| | `pan` | number | the effective pan, -1 (left) to 1 (right); `0.0` for every chip until M8 |
| subtune | `song` | integer | 1-based |
| | `speed` | `"vbi"` \| `"cia"` | how the play routine is called |
| | `length_ms` | integer \| null | the length in milliseconds; `null` when unknown |
| | `source` | `"embedded"` \| `"database"` \| `"default"` | where the length came from; `default` when unknown |

`info` takes no `--duration`, so `source` is never `"override"` in version 1.
