# Spec consistency follow-ups

Type: grilling
Status: open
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
