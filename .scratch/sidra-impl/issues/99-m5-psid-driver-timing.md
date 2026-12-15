# Separate PSID-driver timing from SID-model error in T2

Type: investigation
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Several T2 subtunes score SNR ≈ 0 even though their loudness matches the reference. The question was whether the SID model drifts out of phase, or whether something outside the SID is responsible.

## Findings

- **The oscillator phase is exact.** A synthetic PSID drives three saws at different frequencies, with and without a test-bit reset. Against sidplayfp reSIDfp, sidra shows the same +43.1-sample shift on every voice in both cases. So sidra's power-on accumulator (`$555555`) and its oscillator dynamics match the references.
  - Correction: an earlier "per-voice accumulator offset" came from a stale `target/release/sidra` that had been built with a throwaway acc = 0 edit.
- **Both T2 references come from sidplayfp.** The `-residfp-` files use the reSIDfp engine and the `-resid-` files use its reSID engine, so they share one PSID driver. Their 12–19 dB agreement says nothing about the play-call timing.
- **sidra's register writes match VICE vsid cycle for cycle** (Rambo #1, 20 s, 4691 writes, constant offset). sidplayfp's play calls sit about 6.5 ms away from them. Because the accumulators run freely across the note changes, the per-voice lag then varies with each note.
- **Scored against a VICE vsid render** (20 s, the same settings as `render-vice.sh`):

| Subtune | sidra vs vsid SNR / LSD | reSIDfp vs vsid SNR / LSD |
|---|---|---|
| Rambo #1 | 12.67 / 1.75 | −2.39 / 4.37 |
| Platoon #3 | 12.44 / 1.74 | −3.03 / 6.63 |
| Last Ninja 2 #13 | 13.27 / 1.97 | −2.59 / 5.82 |
| Green Beret #9 | 10.12 / 1.35 | −2.76 / 9.67 |
| Last Ninja #2 | 6.44 / 3.40 | 0.99 / 2.24 |
| Wizball #2 | 0.23 / 9.73 | 0.88 / 5.53 |
| Wizball #9 | −0.27 / 12.98 | −0.70 / 4.42 |
| Forbidden Forest #16 | −2.86 / 11.99 | −3.04 / 12.41 |
| Last Ninja 3 #6 | 2.48 / 10.08 | 4.98 / 5.91 |

- The first four are **driver timing only**: sidra agrees with VICE, and sidplayfp disagrees with both.
- Wizball #2/#9, Forbidden Forest #16 and Last Ninja 3 #6 are uncorrelated with every reference. Their cause is still open (randomness or noise-LFSR state are candidates).

## Open

- How should T2 handle a driver-timing disagreement between the references?
- What causes the four subtunes that no reference agrees on?

## Decision

- T2 scores sidra's mix against both reSIDfp and the VICE vsid mix.
- Per subtune, SNR and LSD both come from the reference with the higher SNR, and the gate line names that reference.
- The envelope gates stay on the reSIDfp stems (see Decision 2 for their gain).
- vsid renders are required: `verify t2` runs `render-vice.sh` for any that are missing.
- Spec §4.3 has been amended to match.

## Outcome (full `verify t2`)

- Median SNR passes, so it was removed from the known failures. The median LSD went from 4.54 to 3.43.
- 80 subtunes are scored against vsid and 39 against reSIDfp.
- 12 known subtunes now pass and were removed: Green Beret #4/#7, Last Ninja #3/#11, Last Ninja 2 #3/#8, Platoon #1/#7/#8 and Rambo #2/#7/#10.
- No new failures.
- The driver-timing subtunes (Rambo #1, Platoon #3, Green Beret #9, Last Ninja 2 #13) now fail only the envelope gates (10–19 dB). Their stems are scaled by the gain fitted against the uncorrelated reSIDfp mix.

## Decision 2 (envelope gain)

- When vsid is the closer reference, every gated metric comes from it. The envelope metrics still use the reSIDfp stems, but scale them by an RMS loudness gain (`r.std()/t.std()`) instead of the least-squares gain fitted against the uncorrelated reSIDfp mix.
- metrics.py emits `vice_env_act_max_db` and `vice_env_act_p95_max_db`, and the judge swaps all four `GATES` metrics together.

## Outcome 2 (full `verify t2`)

- Rambo #1: env_act went from 13.78 to 0.86 and p95 from 15.43 to 3.64. Platoon #3: env_act went from 10.14 to 1.28.
- 4 more known subtunes now pass and were removed: Green Beret #13, Last Ninja 2 #6, Platoon #4 and Warhawk #2.
- No new failures. Median SNR is 12.35 (passes). Median LSD stays at 3.43 (known failure, issue 95).
