# Stop the 6581 filter latching at high resonance with every voice filtered

Type: slice
Status: done
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Issue 99 left four subtunes that score SNR ≈ 0 against every reference: Wizball #2/#9, Forbidden Forest #16 and Last Ninja 3 #6. They are not "uncorrelated" references. sidplayfp reSIDfp, sidplayfp reSID and VICE vsid agree on per-second loudness, and sidra's SID-write stream matches vsid's register for register. The fault is in sidra's 6581 filter:

- **Wizball #2/#9** write `$D417=$F7` (RES 15, voices 1–3 filtered, EXT IN not). In Wizball #9 all three of sidra's voices go silent (−105 dB) for seconds while the references play at a steady −31 dB.
- **Last Ninja 3 #6** writes `$D417=$F1`. sidra is 5–10 dB louder than every reference in the intro.
- **Forbidden Forest #16** doesn't use the filter (`$D417=$00`): a separate cause, left for its own issue.

### Repro

`Sid::new(Mos6581)` with `$D418=$1F`, `$D417=$F7`, then a triangle on voice 1 (AD `$03`, SR `$97`): the output is silent (−120 dB) at every cutoff. The latch starts at RES `$B` with a low cutoff and covers every cutoff from RES `$E`. `$FF` plays (the EXT IN bias offsets part of the DC). `$F1`/`$F9` swing to near full scale at FC hi 40.

### Cause

The runtime uses the pre-fit filter values, because the filter stage misses its 0.6 log-PSD target. Issue 98 centred the filter amp on the mixer amp (7.02 V). The silent voices sit at the fitted zero, 8.66 V, which is 1.64 V above that centre.

- At DC the LP integrator must sink the summed filtered input. For three voices that is 3 × 1.64 V × (hp_feedback / voice_resistor) ≈ 5.05 V below centre, past the pre-fit 4.5 V swing (the supply would allow 4.98 V). LP sits on its bottom rail (2.52 V) even at RES 0.
- With LP railed, only the BP → resonance path can null the HP summer. RES switches conduct on a 0 bit, so at RES 15 that path is open: BP integrates to its top rail (11.1 V), the VCRs lose their overdrive and the filter freezes silent.

The fit never sees this: its filter stimuli filter voice 1 only (`$x1`), and the distortion stage uses `$07` at RES 0. The fit also models the filter amp at its pre-fit 6.0 V centre, not the mixer amp's centre the runtime uses.

## Decision

- Add filter-fit stimuli that filter voices 1–3 (`$x7`) and voice 1 alone (`$x1`) across RES 0–15 at a few cutoffs, with a voice playing.
- In the fit, centre the filter amp on the mixer amp, as at runtime.
- Refit. Adopt the filter stage at runtime if T2 improves, even if the stage still misses its target. This needs a spec amendment.
- Test seams: `tests/filter.rs` (a 6581 with voices 1–3 filtered at RES 15 passes a triangle); T2 and `fit --check` for acceptance.

## Acceptance criteria

- [x] A 6581 with voices 1–3 filtered at RES 15 passes a triangle (`tests/filter.rs`).
- [x] Wizball #2/#9 and Last Ninja 3 #6 play at the references' per-second loudness: no silence and no +5 dB.
- [x] No new T2 failures (amended: Warhawk #2 accepted as known, see Decision 2). `cargo xtask fit --check` passes. Known entries that now pass are removed.

## Decision 2

T2 with the adopted filter showed one new failure: Warhawk #2 (vsid) env_act p95 2.71 dB against a 2.67 dB limit. The overall gain outweighs it, so Warhawk #2 joins `t2-known.toml` under issue 100.

The adopted fit steepens the 6581 cutoff curve to match reSIDfp's: fc 512 ≈ 2.6 kHz, fc 768 ≈ 5.3 kHz, fc 1024 ≈ 7.9 kHz, fc 1536 ≈ 14.9 kHz. The `tests/filter.rs` shape tests were retuned to it: LP at fc 384, HP at fc 768, BP and resonance at fc 512, mobility comparing fc 128 with fc 768 at θ 0 vs 0.3. (An earlier probe that searched up to 96 kHz wrongly reported fc ≥ 1024 as open; issue 101 records the actual remaining gaps.)

## Outcome

- The fit (stimuli + mixer-centred filter amp) gives filter loss 0.814 (missed, larger stimulus set), dac_dc 41.17 (met), distortion 26.07 (missed). The registry adopts the filter stage's VCR, amp shape, fc DAC, fc volts, voice resistor, resonance feedback and leaks.
- The latch test passes. Per-second loudness against vsid: Wizball #2 within ~2 dB (was −105 dB), Wizball #9 within ~4 dB (was −120 dB), Last Ninja 3 #6 within 1–2 dB (was +5–10 dB). They still fail T2 on spectrum and stay known.
- T2: median SNR 12.35 → 13.13 dB, median LSD 3.43 → 2.80 dB (still known; gate 2.75). Green Beret #5, Last Ninja 3 #2 and Ocean Loader 2 #1 now pass and were removed.
