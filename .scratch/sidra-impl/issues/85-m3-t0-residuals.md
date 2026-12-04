# Close the T0 residuals against vsid

Type: slice
Status: open
Label: needs-triage
Milestone: M3
Blocked by: [32-m3-t0-harness.md](32-m3-t0-harness.md)

## What

When the T0 harness landed, 73 of 154 sampled subtunes of the single-SID PSIDs matched `vsid -sounddev dump` exactly. The other 81 are listed as `[[known]]` in `verification/t0-exemptions.toml`, all pointing to this issue. The register sequences agree, but some play calls land a few cycles away from `vsid` (Green_Beret #1: +12 cycles after a long init; most others ±1–3 cycles).

Hypotheses, from black-box probing of `vsid` (ADR 0001):

1. **CIA IRQ timing.** A probe CIA tune with a play routine whose length varies (`/tmp/fp/v1.sid` during issue 32) matches at best 36 of 41 gaps for any choice of driver constants. The misses are at specific raster positions (for example line 167, cycle 8), which points at sidra's CIA underflow → IRQ → CPU latency rather than at the driver.
2. **KERNAL-path handler.** When play interrupts an init that cleared I, `vsid`'s play comes about 1 cycle earlier and its handler runs about 9 cycles longer than sidra's. Long inits (Green_Beret, Rambo) hit this path.
3. **RAM power-on pattern.** In one probe, uninitialised zero page shifted the timing pattern; tunes that read uninitialised RAM may diverge.

## Acceptance criteria

- [ ] Each cause is found by black-box probes against `vsid` and fixed test-first, or recorded as a spec-vs-vsid `[[exemption]]` with the spec section.
- [ ] Every `[[known]]` entry citing this issue is gone, and `cargo xtask verify t0` passes.

## Progress

- **RAM and bank rule** (`fc8bc08`, `88294e7`): init gets `vsid`'s RAM picture, and init starts earlier by its own and play's banking cost. 34 known entries left.
- **Acknowledge after play** (hypothesis 2): `vsid`'s handler acknowledges only after play returns (cycle 14 VBI / 15 CIA), and its `RTI` ends at cycle 40. So an interrupt that comes due during play is dropped, and a play that clears I is re-entered at once (68 cycles). Through the KERNAL's `$0314` path it takes 7 cycles more to reach play and 1 fewer after it, which fits both the re-entry gap and an init that clears I (returns at 43637). 14 more entries match; 21 known left.
  - The handler's two copies overflowed the driver's page (259 bytes), so the untimed CIA1 timer B, CIA2 timer and PAL-flag setup moved out of the driver. The driver now asserts it fits.
  - `vsid` crashes when a play banks the KERNAL out and clears I, so the RAM path's re-entry can't be compared.
- **Regressed: Last_Ninja_2 #1** (now known, write 27, +2 cycles). Init runs about 52k cycles and leaves an IRQ pending, so play #1 follows init at once. The handler's tail after it runs into a badline, and the CPU freezes at a different point in our tail than in `vsid`'s, which shifts the idle loop's phase by 2.
  - A direct write-under-BA probe matches `vsid` exactly, so the VIC/CPU model is right; `vsid`'s tail writes sit elsewhere. Sweeping the badline against the play length (L = 4000–4600) puts `vsid`'s stall windows 3 steps later than ours (4078–80 against 4069–71 and 4075–77), which conflicts with the ack-at-14 measurement. Open.
- **IRQ at stall onset** (hypothesis 1, Wizball's CIA jitter): a CIA interrupt seen at the idle `JMP`'s second-to-last cycle, with BA dropping 2 cycles later, is taken at once by sidra but one `JMP` later (+3 cycles) by `vsid`. Open.
- Still known: Green_Beret #1, Last_Ninja #1/2/3/5/6/8/11, Last_Ninja_2 #1/4/10, RoboCop_3 #2/14, Wizball #2–9.
