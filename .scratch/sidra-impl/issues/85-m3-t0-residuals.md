# Close the T0 residuals against vsid

Type: slice
Status: resolved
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

- [x] Each cause is found by black-box probes against `vsid` and fixed test-first, or recorded as a spec-vs-vsid `[[exemption]]` with the spec section.
- [x] Every `[[known]]` entry citing this issue is gone, and `cargo xtask verify t0` passes.

## Progress

- **RAM and bank rule** (`fc8bc08`, `88294e7`): init gets `vsid`'s RAM picture, and init starts earlier by its own and play's banking cost. 34 known entries left.
- **Acknowledge after play** (hypothesis 2): `vsid`'s handler acknowledges only after play returns (cycle 14 VBI / 15 CIA), and its `RTI` ends at cycle 40. So an interrupt that comes due during play is dropped, and a play that clears I is re-entered at once (68 cycles). Through the KERNAL's `$0314` path it takes 7 cycles more to reach play and 1 fewer after it, which fits both the re-entry gap and an init that clears I (returns at 43637). 14 more entries match; 21 known left.
  - The handler's two copies overflowed the driver's page (259 bytes), so the untimed CIA1 timer B, CIA2 timer and PAL-flag setup moved out of the driver. The driver now asserts it fits.
  - `vsid` crashes when a play banks the KERNAL out and clears I, so the RAM path's re-entry can't be compared.
- **Regressed: Last_Ninja_2 #1** (now known, write 27, +2 cycles). Init runs about 52k cycles and leaves an IRQ pending, so play #1 follows init at once. The handler's tail after it runs into a badline, and the CPU freezes at a different point in our tail than in `vsid`'s, which shifts the idle loop's phase by 2.
  - A direct write-under-BA probe matches `vsid` exactly, so the VIC/CPU model is right; `vsid`'s tail writes sit elsewhere. Sweeping the badline against the play length (L = 4000–4600) puts `vsid`'s stall windows 3 steps later than ours (4078–80 against 4069–71 and 4075–77), which conflicts with the ack-at-14 measurement. Open.
- **IRQ at stall onset** (hypothesis 1, Wizball's CIA jitter): a CIA interrupt seen at the idle `JMP`'s second-to-last cycle, with BA dropping 2 cycles later, is taken at once by sidra but one `JMP` later (+3 cycles) by `vsid`. `vsid` ignores an IRQ that arrives during a stall of an instruction's last cycle. The irqdma hardware recordings (test1/1b/2/2b/4/4b/6/6b) and `x64sc` take it, as sidra does; adopting `vsid`'s rule fails those 8 tests and changes no T0 entry. **`vsid` deviation, kept.**
- **`JSR` under BA** (Wizball #2, write 265): the `JSR $4E86` at `$6446` pushes PCH on the first BA-low cycle; both pushes complete and the operand fetch stalls (41 extra cycles), and `vsid` takes 1 cycle more. A debug-cart PRG timing `LDA $DC04 / JSR rts / LDX $DC04` across all badline alignments gives the same histogram class on `x64sc` and sidra: 41, 42 and 43 extra cycles all occur (exit 15). A `vsid` sweep of the same `JSR` (D = 3000–3519) matches sidra except one play whose PCL push meets BA. Neither "only the first BA write passes" nor a swapped push order fits all `vsid` data. **`vsid` deviation (`x64sc` agrees with sidra).**
- Still known: Green_Beret #1, Last_Ninja #1/2/3/5/6/8/11, Last_Ninja_2 #1/4/10, RoboCop_3 #2/14, Wizball #2–9.
- **Driver bus pattern** (first play after a long init: Last_Ninja #1/3/6/8/11, RoboCop_3 #2/14, Green_Beret #1, likely Last_Ninja_2 #1/4/10): when init outlasts a frame, the pending IRQ is taken right after init returns, and a badline can overlap the driver's post-init code and handler prologue. A write on the first BA-low cycle shortens the stall, so the first play's time depends on where the driver's writes fall. An init-length sweep (N = 22900–23200, VBI) puts the badline across that path; `vsid` and sidra both give 129/128/127, but at different N (`vice ..........wW..w....…w`, `ours ....ww...w....w….w.`). Same cycle totals, different read/write layout. Matching it means inferring `vsid`'s handler write cycles from black-box sweeps (no code dump, per ADR 0001).
  - Full map (p = path cycle from init's last write, p=86 = play's first write; `w` = 1 cycle saved, `W` = 2):
    `vice w................w..............w....w....w............................w..Ww..........`
    `ours w..........ww....w...W....www....w....w....w...........................w....w...ww....`
    (The `ours` row was mis-sampled; re-measured, consecutive writes read `Ww` and the pushes at 26–28 save 3/2/1, as the stall model says.)
    Layout differences: our post-init `INC $CFD9` (11/12) has no `vsid` counterpart; `vsid`'s handler `PHA`s sit 1 cycle earlier (32/37/42). CPU-core differences: `vsid` saves nothing where the interrupt sequence pushes (ours 26–28) or where the driver's `JSR` pushes (80/81). On hardware/`x64sc` those writes complete under BA, so no driver layout can reproduce `vsid` there.
- **Post-init marker moved** (layout part): the `INC` marking init's return now runs after `CLI; NOP`, when a pending interrupt has already been taken, and 6 cycles of reads take its old place, so the first-play gap stays 86. Re-measured, our map matches `vsid`'s from p=1 to p=20. T0 is unchanged (same 21 entries, same divergence writes), so the residuals aren't the driver's layout. Matching `vsid`'s handler `PHA`s (32/37/42) would put play 47 cycles after the handler starts, against the 46 measured in steady state, so the handler stays.
- **Attribution to `vsid`'s CPU core** (throwaway experiment, reverted): sidra's CPU was changed to approximate `vsid` under BA (no IRQ renewal in a stalled last cycle; interrupt-sequence pushes stall; `JSR` and `PHA`/`PHP` pushes act one cycle early; optionally RMW writes too). With the RMW shift, Green_Beret #1, Last_Ninja #1, RoboCop_3 #2/14 and Wizball #3 match and others diverge later (Wizball #5 877→6621), but 4 passing subtunes regress. Without it, Green_Beret #1, Last_Ninja #1/2 and Wizball #3 match, with no regressions. An `INC $0400` sweep confirms that `vsid` differs from hardware rules on RMW under BA (D=3153–3155), with a rule not yet fitted. So the residuals come from `vsid`'s CPU core; the exact rule isn't needed, since sidra follows hardware (`x64sc`, `irqdma`, `docs/64doc.txt`).
- **Resolved:** all 21 remaining subtunes are `[[exemption]]`s citing spec §3.1 (writes and interrupts under BA), each from its divergence write.
