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
