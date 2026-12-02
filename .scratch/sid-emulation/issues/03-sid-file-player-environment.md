# SID file player environment: how PSID and RSID tunes are set up and driven

Type: research
Status: resolved
Blocked by:

## Question

Exactly how must the **Host machine** be prepared and driven for each kind of **SID file**, per `docs/SID_file_format.txt` and the conventions real players follow? Cover: PSID load/init/play calling convention, speed flags (VBI vs CIA 60 Hz, per-**Subtune** bits, the 32-subtune wrap), what the PSID driver code looks like and where it lives (relocation info, free pages), bank switching expectations (`$01` from load address), RSID boot (KERNAL reset, `$0315/$0314`, init via BASIC `SYS`, BASIC flag tunes), multi-SID addresses in v3/v4 headers, PAL/NTSC/model flags and fallbacks, and how the six tunes in `roms/` exercise these (RoboCop is RSID, Wizball is CIA-timed).

## Answer

- **PSID**:
  - The driver writes `$01` before *every* call, computed from the called address (init and play separately, not the load address): `<$A000`→`$37`, `<$D000`→`$36`, `$D000–$DFFF`→`$34`, `≥$E000`→`$35`.
  - It calls init with A = song−1, then calls play from an IRQ:
    - Speed bit 0: VIC raster IRQ (line `<$100`). CIA1 TA keeps running with its IRQ masked.
    - Speed bit 1: CIA1 TA IRQ, latch `$4025` (PAL) / `$4295` (NTSC).
  - Other timers are stopped with latches at `$FFFF`. `$02A6` is set from the clock flag.
- **Speed bit index**: `min(s−1,31)` for v2+ with psidSpecific clear; `(s−1) mod 32` for v1 or psidSpecific set.
- **Driver placement**: the driver lives in `startPage`/`pageLength` free pages. 0 = "clean", meaning free space is computed around the image. "Driver ranges" is undefined in the spec; the note assumes `$0400–$9FFF` + `$C000–$CFFF`.
  - Use real 6502 code of about 1 page, with both `$0314` and RAM `$FFFE` vectors (KERNAL is banked out under `$34`/`$35`).
- **RSID**:
  - The spec's environment is exactly the KERNAL rev 2/3 cold-reset state (verified by disassembly): raster `$137` not enabled (`$D011=$9B`, `$D012=$37`), CIA1 TA 60 Hz with IRQ on, `$01=$37`, `$0314=$EA31`, `$02A6` from VIC detection.
  - KERNAL rev 1 differs (TA `$411B`, no detection), so use rev 3.
  - Boot the real KERNAL, then load the image. Start via `SYS`-style entry (`$030C` = song−1, `$01=$37`).
  - BASIC tunes: set the BASIC pointers, set `$030C`, then `RUN`.
  - Reject RSIDs with load, play or speed ≠ 0.
- **Multi-SID**: v3/v4 bytes `+7A`/`+7B` map to `$Dxx0` (even `$42–$7E` or `$E0–$FE`). An unknown model falls back to SID1's model. Upstream v5 (HVSC, 2026-10-09) redefines these bytes (multiSidConfig) and adds embedded song lengths, which must be stripped.
- **Spec fixes**: the repo spec is out of date; v5 fixes errata: the speed-wrap off-by-one, cross-standard CIA substitution applying to VBI tunes, and swapped NTSC 17045/17095 numbers.
- **Tunes** (all v2, PAL, 6581):
  - Ikari: trivial VBI.
  - Hawkeye: VBI, 12 subtunes, table-swapping init.
  - Cybernoid I/II: code under BASIC ROM, so they need `$36`.
  - Wizball: CIA, start song 4, header free range `$0600–$44FF`. Play rewrites the CIA1 TA latch 4×/frame (periods sum to 19656 = one PAL frame), so the driver needs a real CIA interrupt with exact latch semantics.
  - RoboCop (RSID): songs 1–5 install a raster IRQ via `$0314` that exits through KERNAL `$EA7E`. Songs 6–7 are busy-loop `$D418` 4-bit samples inside init, while the KERNAL 60 Hz IRQ still runs.
- **Open**: driver-range definition; unspecified PSID init/IRQ details (I flag, ack order, raster line) that set the cycle placement of SID writes; RSID boot cost vs snapshot; BASIC RUN mechanics; MUS/psidSpecific handling.

Full findings: branch `research/player-env`, file `research/player-env.md`.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.
