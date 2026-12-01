# SID chip internals: what must be modelled for cycle-exact 6581/8580

Type: research
Status: resolved
Blocked by:

## Question

What hardware behaviour must a cycle-exact SID model reproduce, and what clean-room evidence (die shots, schematics, measurements, papers, Yannes interviews) documents each piece? Cover per model (6581 vs 8580): oscillator/accumulator and noise LFSR (incl. noise lock-up / writeback), combined waveforms, pulse, sync/ring-mod, test bit; ADSR (rate counter, exponential counter, ADSR delay bug, envelope lock-up); DAC non-linearity; filter topology (6581 NMOS VCR behaviour, 8580 op-amp/linear), resonance, filter distortion; external RC filter; volume register/$D418 digi samples; register read-back (OSC3, ENV3, POT, open-bus decay). Flag anything whose only public source is GPL emulator code (see ADR 0001).

## Answer

- **Best clean-room source:** the SID_schematics wiki (die-photo reverse engineering by L. Nini/ttlworks, from M. Huth's photos and T. Lempinen's vectorisations). Together with the Yannes 1996 interview, the datasheet and the C64 schematic #250469, it covers almost all of the *digital* behaviour at gate level.
- **Oscillator:** 24-bit accumulator. `osc_rst = test ∨ (sync ∧ srcMSB rising)`. Pulse lags the accumulator by 1 cycle; test forces pulse = $FFF. On the 6581 the saw MSB is unlatched, so combined waveforms can write back into the accumulator MSB. On the 8580 it is latched.
- **Noise:** 23-bit LFSR, taps 17/22, outputs bits 0,2,5,9,11,14,18,20. Shifts in two phases starting 1 cycle after bit 19 rises. Test holds phase 1, and the cells slowly float to 1. Combined waveforms pull LFSR bits low (writeback), which can lock noise at zero (confirmed by Yannes).
- **Combined waveforms:** an AND plus analog neighbour pull-downs, model- and chip-dependent. There is no analytic model; only real-chip samples exist, and they sit in GPL/CERN-OHL repos. Sample our own chips. N+P has never been sampled.
- **ADSR:** 15-bit LFSR rate prescaler (periods 9…31251) whose stop value comes from a LUT. It isn't reset on rate change, which causes the ADSR delay bug (up to ~32768 cycles). The 5-bit LFSR exponential divider runs at 1/2/4/8/16/30 with breakpoints $FF/$5D/$36/$1A/$0E/$06/$00. Sustain matches both nibbles. The first cycle of A/D uses the wrong rate. The counter freezes at $00, and a quick gate on/off at $00 wraps it to $FF.
- **DACs:** 6581 ladders are R/2.02R and non-monotonic, and an envelope 0-bit ties to +5 V, giving large DC leakage (loud $D418 digis). 8580 ladders are about R/1.98R, referenced to a 4.759 V virtual ground, so plain $D418 digis are near-silent.
- **Filter:**
  - Both are state-variable (two-integrator) filters.
  - 6581: NMOS inverter "op-amps" plus FET VCRs. It is non-linear and distorting, resonance is weak, and the cutoff varies strongly between lots and with temperature, so it needs per-chip presets.
  - 8580: real op-amps; cutoff from 12-bit switched-FET DACs with switched-cap temperature compensation clocked by φ2. The cutoff therefore depends on the host clock (~4 % PAL vs NTSC). Resonance uses 8 switches and is strong.
- **External path (C64 board):** 1 kΩ pull-down (6581 only), a 10 kΩ/1 nF low-pass (≈16 kHz), and an emitter follower. C76 is 220 pF to ground on 6581 boards and a 470 pF bootstrap on 8580 boards. The DC-blocking high-pass depends on the load. Model it as a separate, board-aware stage.
- **Read-back:**
  - OSC3 is the voice 3 selector output, upper 8 bits.
  - ENV3 is the voice 3 envelope counter.
  - POT does one conversion per 512 cycles, $FF when unconnected.
  - Open bus returns the last bus value, which fades to 0.
- **Known only from GPL code (ADR 0001 flags; must be measured):** open-bus decay times, the 8580 one-cycle write delay, the LFSR test-settle and waveform-0 fade times, combined-waveform model parameters, the 6581 "missing termination" explanation, all numeric filter/op-amp parameters, the inverted polarity of filtered output, and the ≈16 Hz external high-pass.
- **Open questions:** do we have real chips and DC-coupled capture? What licence covers the community sample data? Sync-reset phase, the 6581 FC DAC bit count, R2–R4AR differences, and temperature handling.

Full findings: branch `research/sid-internals`, file `research/sid-internals.md`
