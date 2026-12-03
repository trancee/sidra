# Model the CIA time-of-day clock

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

The TOD clock is not modelled: its registers only store. Add the BCD tenths/seconds/minutes/hours counter with AM/PM, the 50/60 Hz input divider (CRA bit 7), the alarm (CRB bit 7) and its ICR bit, the latch on reading hours and the stop on writing hours, for both CIA models. Clock the TOD input from the machine's power-line frequency. The 60 `CIA/tod` rows of `verify t1` fail today.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The TOD counts, latches, stops and raises its alarm as documented, tested at the public `Cia` register interface (`read`/`write`/`tick`).
- [x] Every `CIA/tod` row of `verify t1` passes on both CIA models.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)


## Resolution

`Cia` models the TOD clock after VICE `ciacore.c`, and the machine pulses `Lines::tod` from `Config::power_line`: PAL 50 Hz at 985248 Hz, NTSC 60 Hz at 1022730 Hz. The pulses are evenly spaced and carry no jitter. `verify t1` and `sidra test --clock` choose `PowerLine::NTSC` for the NTSC VIC revisions. All 60 `CIA/tod` rows pass, and the VICE total rises from 373 to 435 of 534 rows.
