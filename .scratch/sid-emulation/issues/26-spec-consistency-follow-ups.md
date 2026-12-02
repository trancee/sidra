# Spec consistency follow-ups

Type: grilling
Status: resolved
Blocked by: 25-spec-review-gaps.md

## Question

How should the eight contradictions found while folding [Spec review gaps](25-spec-review-gaps.md) into `spec.md` be resolved? They are listed in `spec.md` section 7.2.

1. **Provenance tags.** Ticket 12 uses `die/measured/fact/fitted/placeholder`; Constitution L1 uses `fitted/measured/documented/placeholder`. Which vocabulary is canonical?
2. **Backlog label.** Ticket 23 uses `needs-human`; `AGENTS.md` uses `ready-for-human`. Which one?
3. **Pinned format copies.** Constitution C10 also requires copies in `docs/` of the Songlengths.md5 and VICE dump formats. Where do they come from, or does C10 get narrowed?
4. **CIA default with mixed models.** Which CIA revision applies when a multi-SID tune or a per-chip override mixes the 6581 and 8580?
5. **Worklet p99.** How is the worklet's p99 below one 128-frame quantum measured automatically under the throttled-Worker approach?
6. **M0 oracle check.** The M0 gate applies audio bounds to the spread metrics files, and reSIDfp reruns aren't deterministic. What exactly must reproduce, and within what bounds?
7. **Oracle pinning.** VICE and the testprogs have no recorded hashes. How are they pinned to satisfy E1 and U2?
8. **Evidence for hardware-accurate claims.** U9 requires an evidence record for real-chip claims, and the testprog tables have none. What form does that record take?

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted.

1. **Provenance tags.** The one canonical set is `die` / `measured` / `documented` / `fitted` / `placeholder`. Ticket 12's `fact` is renamed `documented`, and Constitution L1 adds `die` (version 1.0.1).
2. **Backlog label.** Issues the agent can't do alone use `ready-for-human`, as in `AGENTS.md`. Ticket 23's `needs-human` is replaced.
3. **Format copies.** Pinning the Songlengths.md5 and VICE dump format copies in `docs/` is an M0 backlog item, with these sources:
   - the HVSC `DOCUMENTS/Songlengths` description;
   - the VICE manual's sound-dump section, at the pinned VICE version.

   C10 stays as written.
4. **CIA with mixed models.** The default CIA revision follows the effective model of SID #1 (`$D400`); the `--cia` override still applies.
5. **Worklet p99.** The throttled-Worker benchmark records the time of each 128-frame render call under 6× CDP throttling. The gate is p99 below 2.67 ms (128 frames at 48 kHz). The manual underrun check stays.
6. **M0 oracle check.** This replaces the SNR/LSD bounds in [Spec review gaps](25-spec-review-gaps.md) item 2.
   - M0 reruns the installed oracles 3 times and recomputes `spread-*.csv`.
   - Each row's metrics must stay within a tolerance of twice the largest rerun-to-rerun delta.
   - That tolerance is a recorded M0 output.
7. **Oracle pinning.**
   - VICE is built from a source tarball pinned by SHA-256.
   - The testprogs are pinned to an SVN revision plus the SHA-256 of an exported tarball.
   - sidplayfp stays built from source and pinned the same way.
   - All three are recorded in `verification/oracles.toml`, which the installer verifies.
8. **Evidence for testprog values.** These values are tagged `documented` and cite the VICE testprog README and its revision. v1 makes no claims of matching real chips: accuracy is worded "vs <oracle>" or "per VICE testprogs", which U9 already allows.
