# Model the CIA time-of-day clock

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

The TOD clock is not modelled: its registers only store. Add the BCD tenths/seconds/minutes/hours counter with AM/PM, the 50/60 Hz input divider (CRA bit 7), the alarm (CRB bit 7) and its ICR bit, the latch on reading hours and the stop on writing hours, for both CIA models. Clock the TOD input from the machine's mains frequency. The 60 `CIA/tod` rows of `verify t1` fail today.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The TOD counts, latches, stops and raises its alarm as documented, tested at the public `Cia` register interface (`read`/`write`/`tick`).
- [ ] Every `CIA/tod` row of `verify t1` passes on both CIA models.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

