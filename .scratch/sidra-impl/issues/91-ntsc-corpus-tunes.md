# Add NTSC tunes to the verification corpus

Type: slice
Status: resolved
Label: needs-triage
Milestone: backlog (after M5)
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Every tune in `files/` is PAL (Supremacy's "unknown" clock renders as PAL), so NTSC timing is covered only by unit tests. Add one or two NTSC PSIDs from HVSC (ideally one with a CIA-timed player) and extend the gates:

- **T0:** `vsid` dumps at the tune's own clock, so NTSC tunes check the NTSC raster timing, the CIA timer rates and the PSID driver against VICE.
- **T2:** the pinned render forces PAL (`-vpf`, spec §4.2). Gating NTSC audio would need a spec change, so decide whether NTSC tunes join T2 as PAL renders or with their own clock.

## Acceptance criteria

- [x] The new tunes are in `files/` with their HVSC source recorded, and in the corpus listing (spec §4.6).
- [x] T0 passes for their sampled subtunes, with any `vsid` differences recorded in `verification/t0-exemptions.toml`.
- [x] Their reference renders and spread rows are committed (`spread-*.csv`), and the T2 decision is recorded in the spec.

## Outcome

Started before M5 (#39) closed, by the user's choice.

- **Tunes** (HVSC, byte-identical on three mirrors, SHA-256 in `files/corpus.sha256`, rows in `crates/sidra-sidfile/tests/corpus.rs`):
  - `Decathlon.sid` (Russell Lieblich, 1984 Activision): NTSC, 6581, VBI, 5 subtunes.
  - `Forbidden_Forest.sid` (Paul Norman, 1983 Cosmi): NTSC, 6581, CIA, 18 subtunes.
- **T0:** Decathlon matches `vsid` on every subtune. Forbidden Forest writes the same register/value sequence, but its 17 046-cycle CIA period drifts through the 17 095-cycle NTSC frame, so play calls keep meeting bad lines and writes land ±1–4 cycles (rarely ±44) off VICE's, the category of [T0 residuals](85-m3-t0-residuals.md). Each subtune is exempted from its first differing write (§3.1).
- **T2:** NTSC tunes join `spread-6581.csv` as PAL renders (23 rows; Decathlon 3–5 and Forbidden Forest 15 are degenerate). `verify t2` renders sidra with the new `render --clock pal` to match the references' `-vpf`; NTSC audio is gated only through T0's write timing.
  - Forbidden Forest's 17 gated subtunes then miss only by margins like the rest of the corpus and are listed in `verification/t2-known.toml` as `87-90`.
  - Decathlon is `[[excluded]]` from T2 (a new entry kind, neither rendered nor judged): sidra's PAL write stream matches `vsid -pal` exactly (14 452 writes over 10 s), but sidplayfp `-vpf` plays something else (10 ms envelope correlation ≈ 0 against both), while sidplayfp at NTSC tracks sidra at NTSC (0.62). The reference, not sidra, disagrees.
