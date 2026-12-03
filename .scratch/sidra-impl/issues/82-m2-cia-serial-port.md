# Model the CIA serial shift register

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

The serial port is not modelled: `SDR` only stores. Add output mode (shifted out on CNT at half the timer A underflow rate), input mode (shifted in on CNT edges), the SP interrupt after 8 bits, and the 6526/6526A differences in when the ICR bit is set. The 74 `CIA/shiftregister` rows of `verify t1` fail today, including the `cia-sdr-icr` matrix.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Serial output, input and the SP interrupt timing are tested at the public `Cia` register interface (`read`/`write`/`tick`), for both models.
- [ ] Every `CIA/shiftregister` row of `verify t1` passes, including the `expect:error` rows.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

