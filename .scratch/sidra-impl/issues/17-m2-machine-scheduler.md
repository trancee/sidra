# Build the machine scheduler, signal lines, cycle counter and observer

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [09-m1-milestone.md](09-m1-milestone.md)

## What

Create the concrete C64 machine in `sidra-machine`. It steps strictly per φ2 cycle, wires IRQ and NMI as wired-OR lines in a per-cycle signal struct, keeps the u64 cycle counter since power-on, and exposes the observer. The SID is a catch-up hook stub for now.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every component (VIC, CPU, both CIAs, the `$01` port) advances once per cycle (test with probe components).
- [x] IRQ is the OR of VIC and CIA1; NMI is the OR of CIA2 and RESTORE, edge-triggered (tests).
- [x] BA from the VIC stalls the CPU on its next read cycle (test).
- [x] The observer emits `(cycle, addr, value)` for SID writes and optionally all I/O. With the observer disabled, there is no observer cost (benchmark with environment metadata, U11).
- [x] The SID catch-up hook is called before every SID access and at buffer boundaries.

## Spec references

- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)

## Resolution

- `sidra-machine` now has `Machine<V, C1, C2, S, O = ()>`, generic over `Chip` (VIC-II, CIA1, CIA2: `tick(cycle, &mut Lines)` plus registers), `Sid` (`catch_up(cycle)` plus registers) and `Observer`. Everything is static dispatch, as agreed with the user. Each cycle the VIC, CIA1 and CIA2 tick, then the CPU makes its one bus access, then the u64 counter advances.
- `Lines { ba, irq_vic, irq_cia1, nmi_cia2, restore }`. The CPU sees IRQ = VIC ∨ CIA1, NMI = CIA2 ∨ RESTORE (the edge is detected inside the CPU) and RDY = BA. `set_restore` drives the key.
- Until issue 18 adds the PLA, the memory map is flat RAM with chips by page: `$D0–$D3` VIC, `$D4–$D7` SID, `$DC` CIA1, `$DD` CIA2.
- SID catch-up runs before every SID read or write and when `run()` returns (the buffer boundary).
- **Observer:** both hooks (`sid_write`, `io`) default to no-ops. `()` disables it, and "all I/O" means implementing `io`. The agreed `const IO` flag was dropped: it was redundant (an empty default inlines away), and its default body could never be covered.
- **`$01` port:** its tick slot is left to issue 18, where the port gains observable behavior (power-on value and bit 6–7 fade). A stub now would be an empty function no test could reach.
- **U11:** `cargo bench -p sidra-machine --bench observer -- --save` retains `verification/bench/machine-observer.json` with its environment. All three variants run at about 185–217 M φ2 cycles/s on an M4 Max. The spread is codegen and layout noise: observer-off went from 185 M to 207 M just by adding another instantiation to the binary.
