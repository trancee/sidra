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
