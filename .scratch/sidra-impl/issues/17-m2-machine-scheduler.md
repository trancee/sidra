# Build the machine scheduler, signal lines, cycle counter and observer

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [09-m1-milestone.md](09-m1-milestone.md)

## What

Create the concrete C64 machine in `sidra-machine`. It steps strictly per φ2 cycle, wires IRQ and NMI as wired-OR lines in a per-cycle signal struct, keeps the u64 cycle counter since power-on, and exposes the observer. The SID is a catch-up hook stub for now.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every component (VIC, CPU, both CIAs, the `$01` port) advances once per cycle (test with probe components).
- [ ] IRQ is the OR of VIC and CIA1; NMI is the OR of CIA2 and RESTORE, edge-triggered (tests).
- [ ] BA from the VIC stalls the CPU on its next read cycle (test).
- [ ] The observer emits `(cycle, addr, value)` for SID writes and optionally all I/O. With the observer disabled, there is no observer cost (benchmark with environment metadata, U11).
- [ ] The SID catch-up hook is called before every SID access and at buffer boundaries.

## Spec references

- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
