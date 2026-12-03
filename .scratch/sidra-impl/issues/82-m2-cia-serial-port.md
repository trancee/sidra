# Model the CIA serial shift register

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

The serial port is not modelled: `SDR` only stores. Add output mode (shifted out on CNT at half the timer A underflow rate), input mode (shifted in on CNT edges), the SP interrupt after 8 bits, and the 6526/6526A differences in when the ICR bit is set. The 74 `CIA/shiftregister` rows of `verify t1` fail today, including the `cia-sdr-icr` matrix.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Serial output and the SP interrupt timing (input mode out of scope, see Resolution) are tested at the public `Cia` register interface (`read`/`write`/`tick`), for both models.
- [x] Every `CIA/shiftregister` row of `verify t1` passes, including the `expect:error` rows.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)


## Resolution

`Cia` models output mode after libsidplayfp `SerialPort.cpp`:
- Each timer A underflow schedules a CNT toggle two cycles later; sixteen toggles shift a byte out, and the SP interrupt (ICR bit 3) comes two cycles after the fifteenth.
- An underflow while a toggle is still pending replaces it with a dummy toggle (`flipFake`), so back-to-back underflows (latch 0) stall the byte.
- An SDR write reaches the shift register at φ2 of the next cycle, after that cycle's underflow; a byte written while another shifts waits behind it.
- Switching to input cuts the byte short. If CNT was low in either of the two cycles before, or a toggle is due next cycle, the byte finishes (interrupts) when output resumes.

One rule goes beyond both libsidplayfp and VICE. VICE testprog `cia-sdr-icr-test2` (its reference `generate-test2.c`) shows that a byte cut once under way interrupts at the switch itself: from three cycles after the first toggle, or while stalled. The rule was fitted to that test's recorded results for both models, so it is empirical.

Not modelled, by decision:
- Input mode: CNT and SP idle high with the user port unconnected, and no test row needs it. SDR reads back what was written.
- The 4485 (Commodore 128 DCR) variant: its `expect:error` rows behave as expected.

All 106 `CIA/shiftregister` lines of `verify t1` pass on both models. The VICE total rises from 443 to 509 rows. The remaining failures belong to issues 83 and 84.
