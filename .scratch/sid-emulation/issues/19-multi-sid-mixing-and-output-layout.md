# Multi-SID mixing and output channel layout

Type: grilling
Status: resolved
Blocked by:

## Question

After each chip's board stage, how does `sidra-player` mix 1/2/3 **SID**s into its output: mono vs stereo output by default, pan positions for 2SID/3SID (and whether the HVSC v5 multiSidConfig/header can express placement), per-chip gain and headroom so 3SID never clips, how mixed **SID models** within one tune are handled (per-chip model from v3/v4 header, fallback to SID1's model), what `render(&mut [f32])` returns in each case (channel count, interleaving), and how `sidra render`/`sidra dump` and T2 stems treat multiple chips?

## Answer

Grilled 2026-12-01; all recommendations accepted. Fact basis: HVSC v5 (`SID_file_format.txt`, 2026-10-09):
- multiSidConfig allows 2–15 SIDs;
- flags bits 6–9 are panning hints (a layout Standard / L/C/R / Center First / Fully Centered, times a mode Direct / Reverse / Group / Spread). Honoring them is optional, but if honored the spec's tables MUST be reproduced;
- bit 11 marks tunes that need an FM OPL chip.

1. **SID count:** 1–15 SIDs, clocked in lock-step. The performance budget is guaranteed only for ≤3; beyond that it's best effort, and the browser offers Fast. FM OPL tunes are rejected with a clear error; OPL is out of scope.
2. **Output:** `render(&mut [f32])` always produces interleaved stereo (L, R). A single SID is centered.
3. **Panning:** v5 hints are honored exactly per the spec tables. v3/v4 multi-SID tunes use Standard/Direct. L = left only, R = right only, C = full level to both. The user can override with `header | mono | custom list`.
4. **Gain:** each channel is divided by the number of chips feeding it, a fixed value known before playback, so the mix never clips. No limiter; there is a user volume control. One SID plays at the same level as the T2 reference.
5. **Models:** each chip's model comes from the header (v3/v4 per-chip bits, with "unknown" meaning SID 1's model; v5 uses bits 4–5 for all chips). It can be overridden per chip (`--model 6581,8580`). Each chip's board stage follows its own model.
6. **Per-chip output:** the API also exposes each chip's mono output before panning, for stems and debugging.
7. **CLI:** `sidra render` writes stereo WAV by default; `--mono` mixes down to (L+R)/2 and `--stems` writes one WAV per chip. `sidra dump` adds a chip-index column; `--vice-compat` writes VICE's format without it.
8. **Verification:** for multi-SID tunes, T0 compares the merged stream (register 0–24, value, cycle) against VICE, and T2 compares mono mixdowns against sidplayfp. Thresholds come from re-running `scripts/t2-calibrate/` on the multi-SID set.
9. **Multi-SID test set:** a small pinned list of HVSC tunes (2SID, 3SID, and one v5 with panning hints), identified by URL and SHA-256 and fetched into `.cache/`; the tunes are never committed.

**Amendment (2026-12-02):** the user supplied multi-SID tunes in `files/`: `2SID/Phonky_2SID.sid`, `2SID/Super_Mario_Bros_64_2SID.sid`, `3SID/Acid_Storm_3SID.sid` and `RSID/Analoque_2SID.sid` (RSID, second SID at `$D500`). These replace the planned HVSC download. Only one HVSC v5 tune with panning hints is still to be pinned (URL + SHA-256) and fetched into `.cache/`.

**Amendment (2026-12-02, v5 test file):** HVSC #85 contains no v5 tunes yet, so the v5 panning case uses our own test file, `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid`. It is derived from the genuine v4 `files/3SID/Devils_ReSIDence_3SID.sid` by changing only header fields: L/C/R layout, Direct mode, 3 SIDs with address config 0. See `files/v5/README.md`. It will be replaced by a genuine HVSC v5 tune once one exists.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.
