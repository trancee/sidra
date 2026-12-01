# SID chip internals: what must be modelled for cycle-exact 6581/8580

Type: research
Status: open
Blocked by:

## Question

What hardware behaviour must a cycle-exact SID model reproduce, and what clean-room evidence (die shots, schematics, measurements, papers, Yannes interviews) documents each piece? Cover per model (6581 vs 8580): oscillator/accumulator and noise LFSR (incl. noise lock-up / writeback), combined waveforms, pulse, sync/ring-mod, test bit; ADSR (rate counter, exponential counter, ADSR delay bug, envelope lock-up); DAC non-linearity; filter topology (6581 NMOS VCR behaviour, 8580 op-amp/linear), resonance, filter distortion; external RC filter; volume register/$D418 digi samples; register read-back (OSC3, ENV3, POT, open-bus decay). Flag anything whose only public source is GPL emulator code (see ADR 0001).
