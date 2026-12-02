# Add the bus, PLA banking, the $01 port and I/O dispatch

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the one static-dispatch C64 bus with PLA banking from `$01` (EXROM/GAME high), I/O dispatch by page in `$D000–$DFFF`, and the SID mapping table. Add the config-enabled `$D7FF` exit-code register and the `$01` power-on and fade behavior.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every `$01` value maps to the documented memory configuration (table test from `docs/C64PRG10.txt`).
- [ ] The SID mapping table covers the `$D400–$D7FF` mirrors and every `$Dxx0` address allowed by v3/v4/v5, including `$D500` and `$DE00–$DFE0`.
- [ ] `$01` powers on with DDR = DATA = 0 and reads `$17`; bits 6–7 fade over time (test with the documented timing).
- [ ] `$D7FF` exists only when enabled by config.
- [ ] ROM images are validated at the boundary: wrong size is an error, never a panic (S2).

## Spec references

- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
