# Clock and mix multiple SIDs

Type: slice
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Support 1–15 SIDs at their header addresses, clocked in lock-step, each with its own model and board stage. Divide each channel by the number of chips feeding it.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Chips are clocked in lock-step (test).
- [ ] Each chip's model comes from the header and can be overridden per chip (`--model chip=…`).
- [ ] The mix never clips: gain is fixed before playback (test).
- [ ] Analoque's second SID at `$D500` is mapped.

## Spec references

- [spec §3.11 Multi-SID mixing and output layout (sidra-player)](../../sid-emulation/spec.md#311-multi-sid-mixing-and-output-layout-sidra-player)
- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
