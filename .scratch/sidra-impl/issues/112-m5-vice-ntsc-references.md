# M5: vsid references of NTSC tunes render at NTSC (Forbidden Forest)

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

`scripts/t2-calibrate/render-vice.sh` doesn't force PAL. vsid 3.10 follows the PSID header, so Forbidden Forest, the only NTSC tune that T2 judges (Decathlon is `[[excluded]]`, issue 91), gets NTSC vice references:

- pitch 3.8 % high (622 Hz instead of 599 Hz at t = 10 s on #1, the NTSC/PAL clock ratio);
- the file is 57.8 s instead of 60 s, because `-limitcycles` counts PAL cycles;
- `vice_snr_db` is 0.00 and `vice_lsd_db` about 30 on every subtune.

T2 therefore judges all 17 Forbidden Forest `[[known]]` entries against reSIDfp only (`against_closer_reference`). sidra and reSIDfp play the same notes, but their inter-voice timing differs:

- The stem sums score lsd 4.0 against each other.
- sidra's mix scores lsd 1.0 against its own stem sum, the same as reSIDfp's, so the mixer is not the cause.
- sidra follows vsid's PSID driver timing (spec §3.7, issue 99), not sidplayfp's.

`-pal` alone has no effect, because the PSID header overrides it. `-pal -keepenv` works ("Override PSID settings for Video standard and SID model", `vsid -help`): 60.02 s, PAL pitch.

Prototype scores, sidra against a `-pal -keepenv` vsid render (drift ≈0 ppm):

| Subtune | vs vsid PAL: snr / lsd | vs reSIDfp: snr / lsd | vsid PAL vs reSIDfp: snr / lsd |
|---|---|---|---|
| 1 | 14.30 / 2.40 | 10.90 / 4.12 | 12.24 / 4.01 |
| 5 | 13.97 / 2.93 | 7.95 / 3.96 | 8.53 / 3.73 |
| 16 | 11.08 / 4.11 | 0.52 / 10.68 | 0.58 / 10.40 |

## Acceptance

- `render-vice.sh` passes `-pal -keepenv` (the SID model is already set explicitly by `-sidenginemodel`), with a comment citing `vsid -help`.
- The cached Forbidden Forest vice references are re-rendered, and `verify t2` is re-run.
- Each `[[known]]` entry that now passes is removed from `verification/t2-known.toml`. Any remaining miss keeps its entry, re-tied to this issue or to a follow-up.
- The spread CSVs are unaffected (they have no `vice_*` columns); this is confirmed rather than assumed.

## Notes

- The milestone 39 gate also needs `cargo xtask fit --check`, which has not been run yet.

## Result (branch `fix/112-vice-pal-references`)

- `render-vice.sh` passes `-pal -keepenv`. All 17 Forbidden Forest vice references were re-rendered (60.02 s, PAL pitch).
- `verify t2` re-renders the references and judges 16 of the 17 against vsid; #10 stays on reSIDfp.
- #4, #6 and #13 now pass and were removed from `t2-known.toml` (82 → 79 known entries). A second `verify t2` run passes (rc 0).
- The remaining 14 still miss, mostly on snr (vsid 11–15 dB against a spread of 12–21 dB) and lsd (2.8–4.1 dB). They keep `issue = "87-90"` like every other baseline entry, with their cause open for a follow-up diagnosis.
- The spread CSVs have no `vice_*` columns (checked against `scripts/t2-calibrate/spread-6581.csv`'s header) and are unchanged.
- Spec §4.3 now states that the vsid mix is forced to PAL.

## Answer

Merged in PR #84. `render-vice.sh` forces PAL with `-pal -keepenv`, so the Forbidden Forest vsid references are now 60 s at PAL pitch. #4, #6 and #13 pass. The other 14 subtunes still miss against vsid (snr 11–15 dB) and need a separate diagnosis.
