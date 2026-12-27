# M5: steady-state analog lsd gap

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Most of the 74 `[[known]]` T2 failures (issues 87–90) miss `lsd_db` by small margins. In the latest `verify t2`:

- 30 fail on lsd only, and 27 of those by at most 1 dB.
- 18 more fail on lsd and snr.
- The median lsd excess over the gate is 0.52 dB.
- 56 of the 74 are judged against vsid; 17 against reSIDfp.

Issue 113 Result C characterised the gap as shared and steady-state, with no single waveform behind it: sidra~vsid sits 0.3–1.7 dB above reSID~reSIDfp in failing passages. Result C3 put it at about 1 dB lsd with precise alignment. Wizball is a separate cluster (issue 114).

## Approach (read-only diagnosis, branch `proto/115-analog-lsd`)

The gate's spread is reSID~reSIDfp. If sidra's chip matched reSIDfp's on identical writes, sidra~vsid would sit on that spread. So the quantity to localise is sidra's chip against reSIDfp's chip on the same write stream, with driver timing removed:

- Feed sidra's dump of a failing subtune to the fit oracle (`scripts/fit-oracle`, reSIDfp's public chip API).
- Replay the same stream into a fresh sidra chip.
- Compare the two by band, by level and by voice state.

## Result 1 (prototype `proto/115-analog-lsd`, ab07373)

### sidra's chip against reSIDfp's chip on identical writes

The harness (`xtask/tests/proto115.rs` plus scripts) replays `sidra dump` streams into a fresh sidra `Sid` + `Board` and into the fit oracle. Over 13 failing and 6 passing subtunes, lsd is 1.4–2.7 dB (failing) and 1.3–2.1 dB (passing), so the chip gap is broad.

- **Filter routing** explains part of it in some subtunes. With `$D417` routing stripped from both chips, Hawkeye #8 falls from 2.09 to 0.68; Last Ninja #1, Last Ninja 3 #5 and Sanxion #2 fall by 0.5–0.8.
- **Digital state matches.** OSC3 differs only by a one-cycle readback offset at wraps and during waveform 0 (the floating-DAC fade). ENV3 differs in 2-cycle bursts, about 2 µs of step timing.

### The start transient (the main finding)

- In Green Beret #2, unfiltered, coherence with reSIDfp is ≥ 0.99 in every band, yet snr is 5.7 dB. The cause is a thump in the first ~60 ms (local LS gain 200) that biases the global least-squares gain by about 2 dB.
- sidra's T2 renders have the same thump. Over the first 10 ms, Green Beret #2 has rms 0.60 against 0.08 for vsid and 0.04 for reSIDfp, a +0.55 DC step.
- **Cause:** `SidBank::start_audio` creates each `Board` with uncharged capacitors (`lowpass = blocked = 0`). The chip's DC output, already present after the 2.1 M-cycle boot, therefore enters as a step at session start. On a C64 the board is powered from power-on.

### Prototype: settle the board at `start_audio`

- `Board::settle(chip.output())` charges both capacitors to the steady state of the current output. This cuts the opening thump to the init's volume click (0.17).
- `verify t2`, settled against the baseline:
  - 13 known failures pass (74 → 61): Cybernoid #2; Forbidden Forest #1, #17 and #18; Green Beret #6; Hawkeye #2; Last Ninja #8; Miami Vice #2; Rambo #6, #7, #9 and #20; Supremacy #2.
  - Median snr rises from 14.57 to 17.76 dB and median lsd falls from 2.64 to 2.56 dB.
  - Many other entries improve (Forbidden Forest's snr misses are gone).
- **Side effect:** the vsid snr of Last Ninja 3 #1 and Hawkeye #5 rises by about 7 dB, so T2's higher-snr rule switches their judge from reSIDfp to vsid. Against vsid, their lsd improves (2.69 → 2.64 and 4.25 → 4.12), but vsid's lsd is higher than reSIDfp's was. Last Ninja 3 #1, previously passing, fails lsd 2.64 > 2.57. Last Ninja 3 #5's lsd worsens (3.03 → 3.12) and Last Ninja #9 picks up an envelope miss.

## Slice 1: settled board (decisions)

- Approach: settle each board on its chip's output at `start_audio` (`Board::settle`). Clocking the boards from power-on is rejected: it costs CPU during the boot for the same steady state.
- Test seam: `SidBank` only (`audio_started_on_a_steady_chip_opens_silent`).
- `verification/t2-known.toml`: the 13 entries that now pass are removed, and Last Ninja 3 #1 is added under 87-90. With settling, T2 judges it against vsid, where its lsd misses the spread by 0.07 dB.
- Spec §3.10 is amended: the board holds the steady state when audio starts.
- The CLI's render tests relied on the thump. The pitch test now counts over the settled half second, and the format test drops its f32-overshoot check, which no render without the thump reaches. s16 clamping stays tested in `sidra-player/tests/dither.rs`.
- Ticket 115 stays open after this slice to continue the diagnosis: the filter share (89) and the remaining ~1 dB chip gap.

Slice 1 merged in PR #87 (91b0166); 61 known remain.

## Result 2: the filter share

Prototype: branch `proto/115-filter` (`xtask/tests/proto115/`, see `probes.md`). Same writes into sidra and the fit oracle (reSIDfp), with and without `$D417` routing.

- **Batch** (40 filtered subtunes, routing share ≥ 0.2; `filtershare.txt`):
  - Mean lsd is 2.19 with the filter and 1.66 without it.
  - The filter worsens 23 of 40 subtunes by more than 0.3 dB, among them Hawkeye #7–#12 (about 2.1 against 0.7), Wizball #2, #4 and #5, and Last Ninja 3 #2.
  - It helps in a few: Cybernoid #2, Wizball #1 and #6, and Last Ninja 3 #1.
- **Regime attribution** (`regagg.sh`; frames after 1 s and above −40 dB):
  - About 83 % of the filter's lsd excess is LP at res 12–15.
  - By FC: 128–511 gives +1.34 dB over 22 % of frames, 512–1023 gives +0.84 over 24 %, and 1024–2047 gives +0.70 over 22 %.
  - HP and mixed modes are under 5 % of frames.
  - The per-octave error is concentrated at 2–16 kHz with a small signed mean. That is a peak-position or shape error, not a level error.
- **Probes** (noise; H = filtered / unfiltered per chip):
  - At res 0–8, the corners agree within about 5 %, so the FC curve itself is right.
  - At res 15, sidra's resonance peak and corner are 5–30 % low for FC 128–1300. Above FC 1300 the chips match. At FC 1472 and above, reSIDfp's peak is 1–3 dB higher.
  - Raising res from 0 to 15 lifts the −3 dB corner ×3.0 in reSIDfp against ×1.9 in sidra at FC 256, and ×2.5 against ×2.05 at FC 384.
  - **The shift is level-dependent in both chips**, so it is a nonlinear (VCR large-signal) effect. At FC 256 / res 15, the corner goes from 586 Hz to 1641 Hz in reSIDfp between sustain 2 and F, but only from 762 Hz to 1301 Hz in sidra. At low level, sidra's corner is the higher one.
  - `opamp_tau = 0` leaves the f0 ratios unchanged, so op-amp lag is not the cause.
- **Reading:**
  - The filter gap is mostly that sidra's VCR conductance rises too little with signal swing at high resonance and low-to-mid FC. Issue 95's residual (LP f0 10–14 % low, the RES 14–15 shape) is the same effect seen through the fit.
  - The fit's stimuli may not exercise large resonant swings at the corpus FC range enough to constrain it.

Decision: the filter share continues in issue 95 ("Close the 6581 filter fit's FC- and mode-structured residual"), starting with a no-refit VCR large-signal prototype. This ticket keeps the non-filter gap.
