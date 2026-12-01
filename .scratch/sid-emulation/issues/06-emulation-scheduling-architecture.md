# Emulation scheduling architecture: how components are clocked and connected

Type: grilling
Status: open
Blocked by: 01, 02, 10

## Question

How is the **Host machine** clocked and wired: strictly cycle-stepped (every chip ticks each φ2 cycle) vs event-driven/catch-up (chips run lazily until next bus access), how the CPU yields per cycle (state machine vs per-instruction with cycle callbacks), how BA/RDY stalls and IRQ/NMI lines propagate, the bus/memory-map abstraction (PLA banking, I/O dispatch, multi-SID mapping), and what determinism guarantees the core gives (bit-identical output for a given **SID file**, **Subtune** and settings)?
