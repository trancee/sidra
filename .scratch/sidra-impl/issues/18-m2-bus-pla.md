# Add the bus, PLA banking, the $01 port and I/O dispatch

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the one static-dispatch C64 bus with PLA banking from `$01` (EXROM/GAME high), I/O dispatch by page in `$D000–$DFFF`, and the SID mapping table. Add the config-enabled `$D7FF` exit-code register and the `$01` power-on and fade behavior.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every `$01` value maps to the documented memory configuration (table test from `docs/C64PRG10.txt`).
- [x] The SID mapping table covers the `$D400–$D7FF` mirrors and every `$Dxx0` address allowed by v3/v4/v5, including `$D500` and `$DE00–$DFE0`.
- [x] `$01` powers on with DDR = DATA = 0 and reads `$17`; bits 6–7 fade over time (test with the documented timing).
- [x] `$D7FF` exists only when enabled by config.
- [x] ROM images are validated at the boundary: wrong size is an error, never a panic (S2).

## Spec references

- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)

## Resolution

- **Construction:** `Machine::new(cpu, roms, config, chips, observer) -> Result<_, ConfigError>`.
  - `Chips { vic, cia1, cia2, sid }` keeps the argument count within clippy's limit.
  - `Roms::new(basic, kernal, chargen)` returns `RomError { rom, len }` on a wrong size; it never panics.
  - `Config { exit_register, extra_sids, fade_cycles }`, where the default is no exit register, one SID and a 350000-cycle fade.
- **PLA:** `(!DDR | DATA) & 7` selects BASIC (L ∧ H), KERNAL (H) and `$D000` (RAM when neither L nor H is set, otherwise I/O or the character ROM by CHAREN), as in C64PRG10 p. 264 with GAME = EXROM = 1. Writes under ROM reach RAM; I/O writes never do. The table test runs all 8 LHC values, reading and writing each region.
- **`$01` port:** this follows VICE's `c64pla.c` and `c64memsc.c`, with no cassette connected.
  - **At power-on**, DDR = DATA = 0, so it reads `$17`.
  - **Inputs:** the pull-ups are on bits 0–2 and 4. Bit 5 reads 0 as an input, and bit 3 keeps the level it last drove.
  - **Fade:** a bit 6 or 7 that goes from output to input keeps the level it drove through cycle `write + fade_cycles`, then reads 0.
  - **No per-cycle tick:** the port is evaluated lazily at read time, so it needed no scheduler slot.
  - **Fade timing:** VICE's random extra of 0–70000 cycles is omitted, so output stays deterministic; `fade_cycles` overrides the base.
  - **Write latency:** the PLA changes in the same cycle as the write; issue 24's testprogs will settle the real latency (spec §3.2).
- **SID mapping:** `Sid` and `Observer::sid_write` are now keyed by `(chip, reg)`.
  - The map has 48 slots of 32 bytes each: 32 in `$D400–$D7FF` and 16 in `$DE00–$DFFF`.
  - Every `$D4–$D7` slot mirrors chip 0 unless an extra SID claims it.
  - Extra SIDs become chips 1, 2, … and must sit on a `$20` boundary in `$D420–$D7E0` or `$DE00–$DFE0` (PSID v3+); duplicates are rejected.
  - Unclaimed `$DE`/`$DF` slots are open bus.
- **Open bus and colour RAM:** a new `Lines.phi1` (default `$FF`) carries the VIC-II's φ1 byte.
  - Unmapped I/O reads return it.
  - Colour RAM stores a nibble, and its upper bits read from `phi1`.
  - VICE's copy of φ1 into the RAM under `$00`/`$01` moves to issue 21 (VIC timing), since only the VIC can read that RAM.
- **`$D7FF`:** only with `exit_register`, and only while I/O is mapped, a write sets `exit_code()` and doesn't reach the SID. Reads still go to the SID, and `run` keeps going.
- **Tests:** `tests/bus.rs` holds S1–S6. The fade test checks its own alignment: a CIA1 probe read three cycles earlier confirms the `$01` read lands exactly on `W + 350000` and `W + 350001`. `io_is_dispatched_by_page` moved here from `scheduler.rs`, widened to read and write every chip, so a single test binary covers every dispatch arm.
- **Verification:**
  - **Mutation sweep:** 35 hand mutants of the PLA, port, SID map, exit register, colour RAM and ROM checks are all killed.
  - **Gates:** 100 % line and region coverage, and quality, check and workspace tests are all green.
  - **U11:** 170–190 M φ2 cycles/s, within the earlier range.
