# Spec review gaps: decisions left open by the draft spec

Type: grilling
Status: claimed
Blocked by:

## Question

The draft [hand-off spec](../spec.md), section 7 "Spec review notes", lists contradictions and gaps that need a decision before hand-off:
- snapshots vs cold boot;
- the M0 and M5 gates, and RSIDs in the M5 baseline;
- testprogs that need a D64 disk image;
- default CIA/VIC revisions and the open host-timing details;
- dither vs bit-identical output;
- how `RUN` is started for BASIC-flag RSIDs;
- which reference machine and worklet measurement the performance budget uses;
- T0 exemptions, the T0 subtune sample, and T0 for the v5 file;
- whether the library API keeps a custom pan list;
- the relative envelope gates and `env_act`;
- whether a genuine v5 tune still needs pinning;
- the fit-stage and Fast-mode T2 targets.

Notes 2–5, 23 and 24 (stale amendments, the v5 spec copy) are housekeeping and are done without a decision.
