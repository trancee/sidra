# Songlength handling: where tune durations come from

Type: grilling
Status: resolved
Blocked by: 

## Question

How does sidra decide how long each **Subtune** plays? Precedence between HVSC v5 embedded song lengths (stripped from the payload but parsed), an HVSC `Songlengths.md5` database (where it is found: CLI flag, `$SIDRA_SONGLENGTHS`, next to the tune, browser upload/IndexedDB; old vs new MD5 variant and which bytes are hashed), the default duration when none is known, millisecond precision, fade-out, and loop/repeat behaviour in `play` vs `render`.

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted.

1. **Precedence:** `--duration` or API override, then the tune's embedded v5 song-length table (flags bit 10), then `Songlengths.md5`, then the default.
2. **Finding the database:** look in this order and never fetch from the network.
   - the `--songlengths PATH` flag
   - `$SIDRA_SONGLENGTHS`
   - walking up from the tune's folder to find `DOCUMENTS/Songlengths.md5` (the HVSC layout)
   
   In the browser, the user uploads the database once and it is cached in IndexedDB.
3. **MD5 variant:** only the new format (HVSC #68 and later), which takes the MD5 of the whole file byte for byte, including any v5 length table. The old partial-header MD5 and `.ssl` files are not supported.
4. **Unknown length:** `render` defaults to 3:00 and prints a warning. `play` runs until the user stops it or skips.
5. **Precision:** lengths are in milliseconds and convert to an exact cycle count at the tune's clock; the output ends at that cycle, rounded to the nearest sample. An entry of `00:00.000` means unknown.
6. **Fade-out:** none by default, which keeps renders comparable with the oracles and identical across targets (ADR 0002). `--fade <ms>` is opt-in and applied after the song length rather than inside it.
7. **Loop and advance:** at the end of a subtune, `play` moves to the next one and stops after the last; `--loop` repeats the current subtune. `render` never loops.
8. **Malformed v5 table** (bad BCD, or the file is too short for the table): strip it anyway, mark the entry unknown and warn. The file is still accepted.
9. **Reporting:** `sidra info` and `window.sidra.state` show each subtune's length and where it came from (override, embedded, database or default). `window.sidra.loadSonglengths(bytes)` loads a database.
10. **Glossary:** added "Song length".

Spec reference: HVSC SID file format v5, "BIT 10: EMBEDDED SONG LENGTHS" (each entry is 4 BCD bytes, `MM SS 0m mm`, at the end of the file).
