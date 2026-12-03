# Write the clean-room PSID driver

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md)

## What

Write our own ~1-page 6502 driver and its placement. It sets up the vectors, the IRQ handler, the `$01` rule, the init call and the VBI/CIA triggers, as listed in spec §3.7. Implement psidSpecific speed and clock semantics.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Placement follows `startPage`/`pageLength`, including the `0` (highest free page in `$0400–$CFFF`) and `$FF` (page `$0400` plus a warning) cases (tests).
- [x] Both `$0314/5` and `$FFFE/F` point to the IRQ handler, and both NMI vectors point to an RTI.
- [x] `$01` follows the spec §3.7 table before every init and play call (test per range).
- [x] Init runs with SEI, A = song−1 and X = Y = 0 and no timeout; play IRQs are armed only after it returns; a diagnostic is logged after 1 s; play = 0 leaves the tune's own IRQ setup alone.
- [x] VBI uses raster line 0, and CIA uses timer A at `$4025` (PAL) or `$4295` (NTSC), with the other timers stopped at `$FFFF` and `$02A6` set from the clock.
- [x] No VICE driver bytes are used (ADR 0001).

## Resolution

`Machine::start_psid(&tune, song, standard) -> Result<Psid, DriverError>` is called at `READY.`. It copies the payload, assembles the driver into its page, installs the vectors and points the PC at the driver's entry. Tests sit at the `start_psid` + `run` seam on a stub KERNAL built in the test (reset, `$FF48`, `$FE43`), so coverage needs no ROMs. An ignored smoke test plays every top-level PSID in `files/` on the real KERNAL.

- **Placement**: `SidFile::relocation` is `Clean`, `NoFreePage` or `Pages { start, count }`. Clean takes the highest page in `$04–$CF` outside the image and outside the BASIC ROM `$A0–$BF` (the driver runs with `$01 = $37`; the v2NG relocation rule excludes ROM too). `$FF`, or a clean tune with no free page, goes to `$04` with `Warning::NoFreePage` in `Psid::warnings`.
- **Entry**: SEI; mask and acknowledge CIA1; CIA1 timer A latch (`$4025` PAL / `$4295` NTSC) running; CIA1 TB and CIA2 TA/TB stopped at `$FFFF`; `$02A6` from the standard; raster compare line 0; `$01` from init's address; A = song−1, X = Y = 0; `JSR init`; mark init returned; arm the play source with I/O mapped briefly, leaving `$01` as init left it; CLI; `JMP *`.
- **Vectors**: `$0314` points to the handler and RAM `$FFFE` points to a prologue that pushes A, X and Y the way `$FF48` does. `$0318` and RAM `$FFFA` point to an RTI. The handler maps I/O, acknowledges the source, sets `$01` from play's address, calls play and restores `$01`.
- **play = 0**: no IRQ vectors and no handler; the source is armed before init so the tune's own handler gets interrupts from the start.
- **Cross-standard VBI**: an NTSC-only VBI tune on PAL plays from CIA1 at `$3FFB`; a PAL-only one on NTSC at `$5021`.
- **Diagnostics**: `Psid::init_overdue(&machine)` is true once init has run 1 s of emulated time without returning; the caller logs it. `DriverError::Rsid` and `DriverError::NoSuchSong` refuse what the driver cannot run.
- **ADR 0001**: the driver is our own code, assembled by a small `Asm` helper in `psid.rs`. No VICE or sidplay driver bytes.

Play cadence is checked against a grid, allowing 3 cycles of idle-loop IRQ latency, plus 43 cycles of badline DMA for CIA timing. Coverage is 100 % for lines and regions. Mutants: `psid.rs` 60 caught, 4 unviable, 0 missed; `sidra-sidfile` 178 caught, 4 missed (the equivalent ones from issue 28).

## Spec references

- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [spec §2.5 Clean-room rule (ADR 0001)](../../sid-emulation/spec.md#25-clean-room-rule-adr-0001)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [ADR 0001](../../../docs/adr/0001-clean-room-sid-implementation.md)
