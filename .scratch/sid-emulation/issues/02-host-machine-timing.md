# Host machine timing: what cycle-exact C64 behaviour SID playback depends on

Type: research
Status: open
Blocked by:

## Question

Which cycle-level behaviours of the 6510, PLA/$01 banking, CIA 6526 vs 6526A, and VIC-II (PAL 6569 / NTSC 6567R8/R56A) do SID tunes — especially RSID and digi tunes — actually depend on, and where are they documented? Include: per-cycle bus access patterns and illegal/unstable opcodes (`docs/65xx_*`, `64doc`), IRQ/NMI latency and the "taken branch delays IRQ" quirks, CIA timer/ICR edge cases and the old/new CIA difference, VIC raster IRQ timing, badlines/BA stealing cycles from the CPU, sprite DMA, clock frequencies, and power-on RAM/state. Summarise what `docs/` already covers and what's missing.
