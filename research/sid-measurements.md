# SID measurement data: clean-room sources for measurement-only parameters

Research for ticket `11-sid-measurement-data-sources` (wayfinder map
`sid-emulation`). Date: 2026-12-01. Builds on `research/sid-internals.md`
(branch `research/sid-internals`), section 11 "[GPL-ONLY]" list.

ADR 0001 rule applied: only measurements, recordings, test programs (as
black-box oracles), their prose READMEs, schematics and die analyses were
read. No reSID/reSIDfp/libsidplayfp/VICE *emulator* source and no
reDIP-SID gateware was opened. Numbers below are *facts reported from
hardware runs*; facts aren't copyrightable, but the files that carry them
have the licences listed.

## Licence key

| Code | Meaning for us |
|------|----------------|
| **CLEAR** | Prose/facts with no restrictive licence, or our own measurement. Use freely, cite. |
| **FACT-in-GPL** | Hardware result quoted in a README/ticket inside a GPL project (VICE SVN, libsidplayfp). The number is a fact → usable; don't copy the files. Re-verify. |
| **DATA-unlicensed** | Raw measurement files with no licence statement. Usable as comparison oracle; ask the author before redistributing. |
| **DATA-OHL** | Raw data inside a CERN-OHL-S v2 repository (reDIP-SID). Compare against it; don't vendor. |
| **DATA-GPL** | Raw tables inside GPL code trees (reSID `wave*.dat`). Compare only; don't vendor. |

## Per-parameter table

| # | Parameter | Best existing source(s) | Licence | Completeness | Gap / action |
|---|-----------|-------------------------|---------|--------------|--------------|
| 1 | **Open-bus (data-bus) fade time** | VICE `testprogs/SID/bitfade` README, real-HW results of `delayfrq0` (reads write-only FREQ until it fades): 8580R5 on 250469 boards **~$7A000** and **~$108000** (two machines); 6581 on 250407 **~$1D00** [M1]. `busvalue` README documents refresh-on-valid-read [M2]. | FACT-in-GPL | 3 chips, one value each, no temperature, unit = the test's CIA-timer count (≈ cycles; confirm with our own loop). The two 8580s differ ~2×. | Measure per chip vs warm-up; model as per-model range. Write our own timing loop. |
| 2 | **8580 one-cycle write delay** | VICE `testprogs/SID/writedelay` README (Leandro Nini): "Register writes are **not** delayed one cycle on the 8580, from circuit analysis the control logic looks identical"; the apparent lag is OSC3 being sampled in φ2-low while the tri/saw output latches in φ2-high [M3]. Consistent with the die-documented 8580 MSB latch at `sid_clk2` (internals §2). | FACT-in-GPL + DIE | Mechanism explained; ready test PRG. | Contradicts reSID NEWS wording. Treat as "no write delay; 8580 OSC3/output phase differs". Confirm with `writedelay.prg` on our 6581 + 8580. |
| 3a | **Noise LFSR settle-high (test bit held)** | `bitfade/delaynoise` real HW: 8580R5 **~$950000** counts (seconds range); 6581 not reported [M1]. `noiselfsrinit` (Swallow): deterministic LFSR init + `reference.bin`, identical on **≥10 real 8580s** [M4]. Dag Lem `noise-reset.a65` fast deterministic reset [M5]. | FACT-in-GPL / DATA-OHL | 8580 only, one chip for the time; no public 6581 figure. | Measure 6581 + 8580 settle time vs temperature. Use `noiselfsrinit/scan` values as pass/fail oracle. |
| 3b | **Waveform-0 DAC fade** | `osc3-wave0` README: OSC3 still $FF after switching to waveform 0, **$00 after ~3 s** (model not stated) [M6]. `bitfade/test1osc3` ("SID vicious" digi relies on the fade) [M1]. `testwave00`: on a 6581 the output "start[s] at around 5.29 V and then rise[s] to ~6.34 V" (citing the C64 digi article) [M7]. | FACT-in-GPL | Digital: one coarse number. Analog: two voltages, no time constant, 6581 only. | Measure per bit (OSC3 poll) and analog (DC-coupled) per model. |
| 4 | **Combined waveforms** (ST, PS, PT, PST, N+x) | (a) Trurl, 6581R4AR 3488, `combsample.prg` OSC3 dumps `6581wf30/50/60/70.dat` [M8]. (b) Trurl's multi-chip pulse+saw zip on VICE bug #1887, plus Dag Lem's PS samples [M9]. (c) "new" 6581 samplings (Trurl, ltx128, reFX-Mike) used by libsidplayfp/combined-waveforms, issue #97 [M10]. (d) VICE `resid-test/oscsample{0,1}-{6581,8580}wf10..80.dat` reference dumps [M11]. Samplers `combsample.a65`, `pulse-saw.a65` [M5]. | (a) DATA-OHL; its 8580 files are copied from reSID → DATA-GPL. (b) DATA-unlicensed. (c) GPL repo. (d) data in GPL tree. | 6581 ST/PS/PT/PST on a handful of chips; pre-2023 6581 samples corrupted by saw-MSB writeback (#1887). **8580: no licence-clean set. N+P and writeback strengths: unsampled.** No temperature log. | Sample our own chips with a clean-room, MSB-writeback-aware OSC3 sampler. Ask Trurl/ltx128/reFX-Mike for an explicit licence (cheap win). |
| 5 | **6581 DAC non-linearity / missing termination** | Die photos + wiki DAC pages (R/2.02R etc.) [internals S4, S5]. `zerolevel` README: waveform-DAC "zero" at **$380** (ideal $800) at **5.94 V**; on 6581R4AR 0687 14 one voice spans **≈1.5 V**, zero rides at **≈5.0 V** [M12]. | DIE + FACT-in-GPL | Zero point and span only; no full transfer curve. | Capture full 12-bit staircase (slow saw, ENV=$FF, filter off), DC-coupled, per chip. |
| 6a | **6581 cutoff curves, per-chip variance** | Antti Lankila fc-curve collection (2008–09), dirs KruLLo, Trurl_Ext, ZrX-oMs, alankila, grue, lord_nightmare, nata; one file per chip (e.g. 6581R2_3984, 6581R4AR_3789), plus `sidtestdisk_4.0C1.d64` and `curves.png` — on Wayback [M13]. Dag Lem fits these with `b + 12000·(1+tanh((dac(fc)−(1536+d))/350))`, per-chip `(b,d)` e.g. r3 4885 (240,−785), r2 3384 (280,−405), r4ar 2286 (240,−20), r4ar 3789 (300,+40); `fc-curves-dac.dat` = 2048-entry FC-DAC table [M14]. | Lankila: DATA-unlicensed (listing only; the individual `.txt` files 404'd on Wayback in this session). Fit + DAC table: DATA-OHL. | ~15–20 chips, cutoff only (no resonance, distortion, temperature). Archive incomplete. | Recover files via Wayback CDX / ask Lankila; re-measure 3–5 chips. Re-derive our own curve fit from our data. |
| 6b | **6581 distortion / op-amp transfer, DC offsets** | Only quantitative model is Dag Lem's DAQ work, published only as reSID code [internals §6.2]. `zerolevel` gives one DC point [M12]. Pex Tufvesson's "Musik Run/Stop technical details" measured per-mode DC × volume for 8-bit $D418 digis [M15] (archive URL exists; PDF body not retrievable in this session). | GPL-only / CLEAR (PDF prose) | No public raw transfer curve. | **Biggest gap.** DC-coupled capture of filter output vs input level (saw/sine, several FC/RES/levels) plus EXT IN injection. |
| 6c | **8580 filter (cutoff, resonance, saturation)** | Die wiki: φ2/8 switched-cap compensation, ~4 % PAL/NTSC shift (estimate) [internals §6.3]. No public measured curves found. | DIE | Mechanism only. | Cutoff vs FC on PAL *and* NTSC, Q per RES, clip level. |
| 7 | **Filtered-output polarity** | No measurement found. Die schematics allow counting inverting stages [internals S5]. | DIE | None. | One-shot A/B: same voice routed bypass vs LP at FC=$7FF; compare step sign on DC-coupled capture. |
| 8 | **Output high-pass (~16 Hz)** | Schematic 250469 + External-Filter wiki (LP 10 kΩ/1 nF ≈ 15.9 kHz; DC-blocking cap after Q1, corner depends on load) [internals S9, S5]. VICE `resid-test/extfilt.prg` exists; no published HW result seen [M11]. | SCH | LP known; HP needs cap value × load. | Read cap from schematic; measure AUDIO-OUT step into 10 kΩ and 47 kΩ. |
| 9 | **ADSR periods, delay bug** | VICE `resid-test` env programs + `envsample-dec0..3.dat`; `env_test`, `exp_counter_reset`, `envelope` tests [M11]. codebase64 hard-restart article [internals S10]. | FACT-in-GPL | Strong (deterministic logic, many PRGs). | Run on HW and our core; derive from die LUT. |
| 10 | **8580 digiboost / $D418 DC levels** | Pex PDF [M15] (per model). No primary for the resistor value. | CLEAR if PDF recovered | Partial. | DC step per volume nibble per model, with/without EXT IN resistor. |
| 11 | **Real-chip tune recordings** | None with an explicit licence. HVSC holds SID files, not recordings; YouTube/forum captures are unlicensed with unknown analog chains. | — | Unusable as reference. | Record our own (rig below); tickets 05/08 need this anyway. |

No peer-reviewed paper with raw SID measurements was located (general web
search was blocked by bot checks in this session): "not found", not
"doesn't exist".

## What's genuinely missing (priority order)

1. 6581 filter distortion / DC transfer (numbers exist only as GPL code).
2. 8580 filter curves (nothing public).
3. 8580 combined waveforms with a clean licence; N+P anywhere.
4. Temperature dependence of all analog/leakage effects.
5. 6581 noise-settle, and more chips for open-bus / waveform-0 fades.
6. Licence-clear recordings of real tunes.

## Minimal capture rig

**Hardware**
- 2 C64 boards: 250407/250425 (6581, 12 V) and 250469 (8580, 9 V); add an
  NTSC board if the 8580 φ2 dependence is in scope. Socketed SIDs: ≥3 × 6581
  across R2/R3/R4AR, ≥2 × 8580.
- **DC-coupled tap at SID pin 27 (AUDIO OUT)** before the board's coupling
  cap, through a high-Z unity-gain op-amp buffer on ≥12 V rails (keep the
  6581's 1 kΩ pull-down). Second channel at the board's audio jack for the
  external stage.
- DC-coupled audio interface ≥96 kHz/24-bit, or a USB DAQ/scope ≥1 MS/s for
  cycle-level work. Logic analyser (≥24 MHz) on φ2 + CS to align captures to
  CPU cycles.
- Thermocouple on the SID package, 20-min warm-up, log temperature per run.
- Ultimate-II+/1541U (or serial link) to load PRGs and dump OSC3/ENV3 RAM
  buffers to the PC.

**Test programs** (our own clean-room code; existing PRGs used only as black-box oracles)
1. Sync marker burst for alignment.
2. Bus fade: write $FF to a write-only reg, poll every N cycles, log the
   cycle each bit drops (cold/warm).
3. Waveform-0 fade: pulse $000 → waveform 0; poll OSC3 per bit; capture analog.
4. Noise settle: hold test for T ∈ {1 ms … 30 s}, release, read OSC3; find
   minimal T for the all-ones state.
5. Write delay: write→OSC3 read at every cycle offset, both models.
6. Combined waveforms: OSC3 sampler for $30–$70 + noise combos, re-syncing
   phase per sample (saw-MSB writeback aware).
7. DAC staircase: saw FREQ=1, ENV=$FF, filter off, 8× averaging.
8. Filter sweeps: noise and EXT IN sine at 3 levels × FC in 64 steps × RES
   {0,8,15} × LP/BP/HP; plus the polarity A/B test.
9. Volume/mode DC: oscillators stopped, step $D418 through all 256 values.
10. Reference tunes: ~20 HVSC tunes (hard-restart, digis, filter sweeps) on
    both models → ticket 08 oracles.

**Outputs:** raw WAV/CSV + JSON sidecar (chip marking, board rev, φ2,
temperature, test-program hash), published by us under CC0/CC-BY so the
project owns a licence-clean dataset.

## Sources

- [M1] VICE testprogs `SID/bitfade` (readme with real-C64 results) — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/bitfade/
- [M2] VICE testprogs `SID/busvalue` — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/busvalue/
- [M3] VICE testprogs `SID/writedelay` (Leandro Nini) — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/writedelay/
- [M4] VICE testprogs `SID/noiselfsrinit` (Swallow; VICE bug #1920) — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/noiselfsrinit/
- [M5] reDIP-SID research folder (CERN-OHL-S): `noise-reset.a65`, `combsample.a65`, `pulse-saw.a65` — https://github.com/daglem/reDIP-SID/tree/master/research
- [M6] VICE testprogs `SID/osc3-wave0` — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/osc3-wave0/
- [M7] VICE testprogs `SID/testwave00` — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/testwave00/
- [M8] reDIP-SID `research/waveforms/README.md` — https://github.com/daglem/reDIP-SID/tree/master/research/waveforms
- [M9] VICE bug #1887 "6581 pulse + sawtooth – incorrect samples" — https://sourceforge.net/p/vice-emu/bugs/1887/
- [M10] libsidplayfp/combined-waveforms README (GPL-2.0) — https://github.com/libsidplayfp/combined-waveforms ; libsidplayfp#97 — https://github.com/libsidplayfp/libsidplayfp/issues/97
- [M11] VICE testprogs `SID/` index and `SID/resid-test` — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/
- [M12] VICE testprogs `SID/zerolevel` — https://sourceforge.net/p/vice-emu/code/HEAD/tree/testprogs/SID/zerolevel/
- [M13] Antti Lankila fc-curves archive — https://web.archive.org/web/20220703203017/https://bel.fi/alankila/c64-sw/fc-curves/
- [M14] reDIP-SID `fc-curves.gnuplot`, `fc-curves-dac.dat` — https://github.com/daglem/reDIP-SID/blob/master/research/fc-curves.gnuplot
- [M15] Pex Tufvesson, "Musik Run/Stop technical details" (archived PDF) — http://web.archive.org/web/20140909132530/http://www.livet.se/mahoney/c64-files/Musik_RunStop_Technical_Details_by_Pex_Mahoney_Tufvesson.pdf
