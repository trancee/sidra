# SID measurement data: clean-room sources for parameters only known from measurement

Type: research
Status: resolved
Blocked by: 01

## Question

For each SID parameter the internals research flagged as measurement-only or GPL-only sourced (open-bus decay, 8580 write delay, noise-reset and waveform-0 fade, combined-waveform tables, 6581/8580 filter parameters and per-chip cutoff variance, filtered-output polarity, ~16 Hz output high-pass), which published, license-clear measurements or recordings exist (papers, forum measurement threads with raw data, sample recordings of real chips, die-analysis derived values), how complete are they, and what would a minimal capture rig (real C64/SID + audio interface + test program) need to fill the remaining gaps?

## Answer

License-clear *facts* exist for most digital/timing items; raw *analog* data is thin, unlicensed or copyleft.

- **Open-bus fade:** VICE `testprogs/SID/bitfade` README gives real-HW figures (8580R5 ~$7A000/~$108000, 6581 ~$1D00 timer counts; 3 chips, no temperature). Fact usable; re-measure.
- **8580 write delay:** VICE `writedelay` README (L. Nini) says there is *no* write delay. The lag is OSC3 sampled at φ2-low vs output latched at φ2-high. Verify with that PRG.
- **Noise settle / waveform-0 fade:** `delaynoise` (8580 ~$950000), `noiselfsrinit` reference (≥10 8580s), `osc3-wave0` (~3 s), `testwave00` (6581 5.29→6.34 V). No 6581 settle figure, no time constants.
- **Combined waveforms:** Trurl/ltx128/reFX-Mike 6581 OSC3 dumps (reDIP = CERN-OHL-S, VICE #1887 attachments = unlicensed, libsidplayfp = GPL). No license-clean 8580 set; N+P unsampled.
- **6581 cutoff variance:** Lankila fc-curves (~15–20 chips, Wayback, unlicensed, partly unrecoverable) + Dag Lem tanh fit (OHL). Cutoff only.
- **6581 distortion, 8580 filter, polarity, ~16 Hz HP:** no public raw measurements. Die/schematic gives mechanisms only. `zerolevel` gives one 6581 DC point ($380 @ 5.94 V, ≈1.5 V span).
- **Tune recordings:** none license-clear.

Gaps by priority: 6581 distortion/DC transfer, 8580 filter, clean 8580 + N+P waveforms, temperature, then 6581 fade/settle.
Minimal rig: 6581 + 8580 boards (socketed, several chips), a DC-coupled buffered tap at SID pin 27 plus the audio jack, a ≥96 kHz DC-coupled ADC (or ≥1 MS/s DAQ), a logic analyzer on φ2/CS, a thermocouple, and a 1541U for PRG load/RAM dump. Run ~10 of our own clean-room test PRGs (fades, settle, write delay, OSC3 sampler, DAC staircase, filter sweeps, $D418 DC, reference tunes) and publish the results as CC0.

Full findings: branch `research/sid-measurements`, file `research/sid-measurements.md`
