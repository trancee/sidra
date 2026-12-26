# M5: 6581 envelope DAC low codes (Warhawk #2)

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

T2 judges Warhawk #2 (unfiltered) on `vice_env_act_p95_max_db`, sidra's stems against reSIDfp's at a loudness-matched gain, with a spread limit of 2.67 dB. Main before issue 108 passed by 0.03 dB (2.64). Every refit since issue 103 misses it:

| Build | Value |
| --- | --- |
| 103 | 2.71 |
| 106+103 | 2.70 |
| 108vt | 2.68 |
| 109alt | 2.85 |
| 108 as merged | 2.70 |

Issue 108's investigation (`.cache` probe, renders of main and 108):
- All three voices worsen uniformly: p95 +0.06–0.07 dB, mean +0.02 dB.
- Each stem's level matches reSIDfp within 0.4 %.
- The cause is dac_dc refitting the shared mixer amp (gain 2.14 → 2.02, centre 6.55 → 6.61), which reshapes the compression all voices go through.

The fit has no stimulus that pins the envelope shape through the mixer amp's compression. Listed as a known failure under this issue by explicit user approval (issue 108, round 9).

## Acceptance

- Warhawk #2 passes T2 again, and its `t2-known.toml` entry is removed.
- No other tier regresses.

## Grilling

### Round 1

- Q1: diagnose first. A throwaway release probe on `proto/111-envelope` measures the T2-style envelope dB error (20 ms RMS, p95) on the fit's existing fit-oracle references, pre-108 against merged parameters. **Yes.**
- Q2: fit only fit-oracle stimuli, never Warhawk or other T2 tunes. **Yes.**
- Q3: "no regression" means T2 passes with no new known entries and the 1.740 guard holds; stage losses may move. **Yes.**

## Results

### Result 1: diagnosis (branch `proto/111-envelope`)

- On the fit's own references, the dac envelope walk's T2-style envelope error is the same for pre-108 and merged parameters (within 0.04 dB). The walk ends near -22 dB, so it never reaches low envelope codes.
- Warhawk #2, binned by reference level (`warhawk2-bins.log`): loud frames match within 0.2 dB. Quiet frames (-50 to -40 dBFS) are 1–2 dB too quiet in **both** builds, and they set the p95. The merged build only shifts every bin by about -0.05 dB through the loudness match. Pre-108 passed by luck.
- The worst frames are long plateaus from 5.49 s that step by 1.4 dB, a slow release at envelope codes of about 6–7 (sidra is 2.0 dB under). The first five frames are a power-on transient.
- Release probe (`proto_111_release.rs`, a 440 Hz saw on voice 3, release A, at volume 15 and 7; fit-oracle against the shipped parameters, level per ENV3 code relative to code 93): sidra's level drops in **steps at the bit boundaries** 64, 32, 16 and 8. It reaches -0.3 dB below 64, -0.7 below 32, -1.4 at code 13, -2.9 at code 5 and -7.2 at code 1. It is identical at volume 15 and 7, and pre-108 and merged differ by 0.004 dB.
- Cause: the 6581 envelope DAC ladder's bit weights (die-documented R/2.02R, unterminated, never fitted) differ from the oracle's. The mixer amp refit is not the cause.

### Round 2

- Q1: retitle 111 to "M5: 6581 envelope DAC low codes"; the acceptance is unchanged. **Yes.**
- Q2: fit the envelope ladder's 2R/R ratio only (unterminated as on the die, die 2.02 as the seed; the provenance becomes fitted). **(a).**
- Q3: a new release stimulus group, scored by the mean dB error per envelope code relative to a high code, in a new `env_dac` stage first in the chain; its target set from the measured loss. **Yes.**
- Q4: envelope DAC only; a wave-DAC mismatch becomes a separate ticket. **Yes.**

### Result 2: a ratio alone cannot fit; leak + ratio does (branch `proto/111-envelope`)

- Ratio scan, unterminated, 1.9–2.5 (`proto_111_release.rs::release`): the best mean |err| is 0.315 dB at 2.4. That overshoots codes 61/29 by +0.2 dB while codes 5 and 1 stay 1.1 and 4.7 dB under. Terminated is worse everywhere.
- Leak probe (`leak`; 440 Hz Goertzel, release 0 to code 0): the oracle's waveform still sounds at envelope 0, **-42.7 dB** under envelope 255 (≈ 0.0073 of full scale, ≈ 1.9 LSB). sidra's sits at -72 dB, numerical only.
- An additive leak (`env' = leak + (1 − leak) · ladder`) times ratio, scanned (`leak.log`): leak 0.0073 with ratio 2.20 gives mean |err| **0.052 dB**, every code within ±0.1 dB (now 0.727). Hard-coded, sidra's code-0 leak reads -42.5 dB.
- Warhawk #2 with that build (`warhawk2-leak.log`): `vice_env_act_p95_max_db` **1.00** (limit 2.67; merged 2.70, pre-108 2.64), `env_act_max_db` 0.34 (0.59).
- So the round 2 Q2 answer (a), the ratio only, is insufficient; a leak parameter is needed (round 3).

### Round 3

- Q1: an additive envelope-DAC leak, `env = leak + (1 − leak) · ladder(code)`, as a separate registry parameter `dac.env_leak`. Fitted for the 6581; the 8580 stays at a 0 placeholder (out of scope). **Yes.**
- Q2: the `env_dac` stage fits leak and ratio jointly by Nelder–Mead on the per-code dB loss, seeded at (0, 2.02). Supersedes round 2 Q2. **Yes.**
- Q3: the `env_dac` target is a mean per-code |error| ≤ 0.1 dB. **Yes.**
- Q4: seams:
  - S1: `Sid` with `env_leak` outputs the waveform at envelope 0 at the leak's fraction.
  - S2: the `env_dac` loss on synthetic runs.
  - S3: the chain order, with `env_dac` first.
  - S4: `fit-targets.toml` requires an `env_dac` target.

  **Yes.**

### Result 3: mute semantics (`.cache/proto111`, a one-voice PSID)

- An ungated saw on voice 1 through sidplayfp `--residfp`: the leak sounds at -64.5 dB RMS unmuted and -101.6 dB with `-u1`. The oracle's mute silences the voice, leak included, so sidra's muted voice outputs envelope level 0.0 with no leak.

### Round 4 (chain position, during implementation)

- Run first, `env_dac` fits on the initial amps and misses (0.171 dB); from the fitted amps it reaches 0.038. Every other stage holds the envelope at $FF, out of the leak's and ladder's reach. Q: run it last? **Yes.**
- Run last, it fits on distortion's amps, which do not ship while distortion misses: 0.085 dB at its stage, 0.110 shipped. Q: run it after the last `dac_dc`, before distortion, on the amps that ship? **Yes.** Supersedes round 3 Q4 S3's "first".

### Result 4: the fit (branch `feat/111-env-dac-leak`)

- `cargo xtask fit`: `env_dac` **0.038 dB** shipped and at its stage (target 0.1, met): leak **0.00742**, ladder 2R/R **2.165** (die 2.02). dac_dc 41.41 shipped (41.34 on main), filter 0.993 (0.994), distortion 7.57 (7.56); the high-resonance guard 1.333 (max 1.740). `fit --score --check` passes.
- `verify t2`: Warhawk #2 passes (its known entry removed), as do Rambo #8 and the median lsd (removed). Rambo #7 improves on every metric (reSIDfp SNR 14.76 → 16.19 dB, lsd 2.90 → 2.79; vsid lsd 2.20 → 2.14), but its higher reSIDfp SNR now selects reSIDfp as its reference, whose lsd limit (2.40) main already exceeded. User decision: listed under 87-90.
- The full `verify t2` rerun also passes Cybernoid #1, Green Beret #1, Hawkeye #11, Last Ninja 2 #11 and Last Ninja 3 #8; their known entries (87-90) are removed, and the tier passes.
- Tests that pinned the tight die envelope DAC as shipped now say what they mean: the die-ladder nodal check reads `ENV_DAC_6581_DIE`, the registry test expects `dac.env` and `dac.env_leak` fitted, and the SID/zerolevel test runs on a tight DAC (the leak tests cover the leak).

## Answer

Resolved by PR #83 (75aa60c). The 6581 envelope DAC is `leak + (1 − leak) · ladder(code)`, with a fitted leak of 0.00742 and a ladder 2R/R of 2.165, both from a new `env_dac` fit stage. The stage runs after the last `dac_dc` and before distortion, so it fits on the amps that ship, and it meets its 0.1 dB target at 0.038 dB. Warhawk #2 now passes `verify t2`, as do Rambo #8, Cybernoid #1, Green Beret #1, Hawkeye #11, Last Ninja 2 #11, Last Ninja 3 #8 and the median lsd. Rambo #7 is listed under 87-90: it improved on every metric, but its reference switched to reSIDfp.
