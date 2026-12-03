# Add the power-on state, KERNAL cold boot and post-boot snapshot

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [18-m2-bus-pla.md](18-m2-bus-pla.md), [19-m2-cia-timers.md](19-m2-cia-timers.md), [21-m2-vic-timing.md](21-m2-vic-timing.md)

## What

Apply the documented VICE x64sc power-on defaults (RAM pattern, `$01` fade, CIA/VIC reset state) as overridable parameters. Cold-boot KERNAL rev 3 to `READY.` and take a snapshot that can be restored bit-identically.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] A cold boot with the ROMs in `files/ROM/` reaches the BASIC idle loop and shows `READY.` in screen RAM (test).
- [x] RAM is randomized only when an explicit seed is given.
- [x] KERNAL rev 1 is not the default.
- [x] Restoring the post-boot snapshot and running N cycles is bit-identical to a fresh cold boot followed by the same N cycles (test).
- [x] Missing or malformed ROMs give a clear error (S2).

## Spec references

- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

- `Machine::new` fills RAM with `RamInit`, VICE x64sc's C64 pattern (`ram.c`, `testprogs/c64/raminitpattern`): `00 00 FF FF FF FF 00 00 …`, inverted every 16K. Every parameter is overridable. With `seed: Some(_)` each bit also flips with probability 0.1 % (VICE's `RAMInitRandomChance` 10) from a SplitMix64 PRNG; without a seed RAM is the bare pattern. The `$01` fade and the CIA/VIC reset state already followed VICE. VICE's colour-RAM dump is not copied; the KERNAL rewrites colour RAM when it clears the screen.
- `Cpu::reset()` runs the real 7-cycle RESET sequence: two PC reads, three stack reads with S counting down, I set, then the vector at `$FFFC`. It also restarts a jammed CPU.
- `Machine::cold_boot(limit)` checks the KERNAL revision, pulls RESET and runs until the first opcode fetch at `$E5CD` (the key-wait loop, identical in revs 1–3), or returns `BootError::Timeout`. `Roms::kernal_revision()` reads `$FF80` (`$AA`/`$00`/`$03`). Rev 1 and unknown KERNALs need `Config::any_kernal`.
- `Machine: Clone` is the snapshot: assigning a clone back restores the machine exactly.
- `RomError`, `BootError` and `KernalRevision` implement `Display` with actionable messages. Reading the ROM files, and reporting missing ones, belongs to the CLI's ROM lookup (issue 52).
- `tests/boot.rs`:
  - CI: the RAM pattern, overrides and seeding; boot timing, the instruction-boundary stop, the timeout and the revision opt-in, all with synthetic KERNALs; the error messages.
  - `#[ignore]`d because they need `files/ROM/`: the real ROMs reach the banner and `READY.`, and a restored snapshot plus 1M cycles matches a fresh boot (I/O trace, RAM, registers, cycle) with seeded RAM.
- `crates/sidra-cpu`: a reset test on the scripted bus; robustness pulls RESET randomly and checks that RESET restarts a jammed CPU.
- Mutation sweep: 12/12 killed, after adding the instruction-boundary test.
