# Add NTSC tunes to the verification corpus

Type: slice
Status: open
Label: needs-triage
Milestone: backlog (after M5)
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Every tune in `files/` is PAL (Supremacy's "unknown" clock renders as PAL), so NTSC timing is covered only by unit tests. Add one or two NTSC PSIDs from HVSC (ideally one with a CIA-timed player) and extend the gates:

- **T0:** `vsid` dumps at the tune's own clock, so NTSC tunes check the NTSC raster timing, the CIA timer rates and the PSID driver against VICE.
- **T2:** the pinned render forces PAL (`-vpf`, spec §4.2). Gating NTSC audio would need a spec change, so decide whether NTSC tunes join T2 as PAL renders or with their own clock.

## Acceptance criteria

- [ ] The new tunes are in `files/` with their HVSC source recorded, and in the corpus listing (spec §4.6).
- [ ] T0 passes for their sampled subtunes, with any `vsid` differences recorded in `verification/t0-exemptions.toml`.
- [ ] Their reference renders and spread rows are committed (`spread-*.csv`), and the T2 decision is recorded in the spec.
