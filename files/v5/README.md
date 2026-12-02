# v5 test files (made by us, not from HVSC)

When these were made, HVSC #85 contained no v5 tunes, so these files were derived by hand to exercise the HVSC SID file format v5 (2026-10-09) header handling.

| File | Derived from | Header changes | Expected |
|---|---|---|---|
| `Devils_ReSIDence_3SID_v5_LCR.sid` | `../3SID/Devils_ReSIDence_3SID.sid` (HVSC `DEMOS/A-F/`, v4, SHA-256 `66301ba7…472345`) | version 4→5; flags `0x0154`→`0x0054` (6581, PAL; panning layout L/C/R, mode Direct); `+7A` `0x42`→`0x03` (3 SIDs, address config 0); `+7B` `0x44`→`0x00` | SIDs at `$D400`/`$D420`/`$D440`, all 6581; panning L-C-R |

Song data is unchanged. Replace these with genuine HVSC v5 tunes once they exist.
