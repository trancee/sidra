# Host machine timing: what cycle-exact C64 behavior SID playback depends on

Type: research
Status: resolved
Blocked by:

## Question

Which cycle-level behaviors of the 6510, PLA/$01 banking, CIA 6526 vs 6526A, and VIC-II (PAL 6569 / NTSC 6567R8/R56A) do SID tunes — especially RSID and digi tunes — actually depend on, and where are they documented? Include: per-cycle bus access patterns and illegal/unstable opcodes (`docs/65xx_*`, `64doc`), IRQ/NMI latency and the "taken branch delays IRQ" quirks, CIA timer/ICR edge cases and the old/new CIA difference, VIC raster IRQ timing, badlines/BA stealing cycles from the CPU, sprite DMA, clock frequencies, and power-on RAM/state. Summarize what `docs/` already covers and what's missing.

## Answer

- **Why:** RSIDs/digis get only the power-on C64 and time their own SID writes, so every SID write must be stamped with its exact φ2 cycle from cycle-exact CPU + CIA + VIC + PLA models.
- **Clocks:** PAL 985.248 kHz, 312×63 = 19 656 cyc/frame; NTSC 6567R8 1022.7 kHz, 263×65 = 17 095; 6567R56A 262×64 (vic-ii.txt). Exact crystal divisors not in docs/. SID_file_format.txt L325 swaps 17045/17095.
- **CPU:** 64doc gives full per-cycle bus tables (dummy reads, RMW double-write, RDY ignored on writes). `65xx_ins.txt` is a CRLF duplicate of `64doc.txt`. ANE/LXA magic constant and SHA/SHX/SHY/TAS `&(H+1)` drop-off depend on VIC DMA (RDY) timing. Only qualitative in docs/; real-hardware VICE test readmes have the details.
- **Interrupts:** docs/ cover 7-cycle sequences and BRK hijack. Missing from docs/: polling happens at the end of the penultimate cycle, CLI/SEI/PLP delay by one instruction but RTI doesn't, a taken non-page-crossing branch delays an IRQ/NMI by one instruction, and the vector is chosen after cycle 4. Sources: nesdev wiki (derived from Visual6502), plus VTP `interrupts/branchquirk`. IRQ recognition during DMA is only known from `irqdma` real dumps.
- **CIA:** datasheet (C64PRG App. M) gives function only, with no cycle pipeline. Old 6526 raises IRQ 1 cycle later than 6526A/8521. ICR-read/timer-B races and NMI-ack timing differ by model. Evidence: real-machine dumps and logic-analyzer captures in VICE testprogs (`CIA/*`, `interrupts/cia-int`). Machines mix models, so the model must be set per chip.
- **VIC-II:** vic-ii.txt covers badline condition, 40–43 stolen cycles, BA 3-cycle lead, sprite DMA, raster IRQ at cycle 0 (line 0 at cycle 1), DMA delay and refresh well. The VIC must run headless because badlines change the CPU budget and add digi jitter.
- **$01/PLA:** map in C64PRG. Not in docs/: power-on DDR/DATA = 0 (pull-ups give $17), and unused bits 6–7 fade (Boot_Zak_v2.sid depends on it). PSID bank rules differ slightly between SID_file_format and the VICE vsid notes.
- **Power-on:** the RAM pattern is not zero and depends on the board (VTP `C64/raminitpattern`). RSID needs a real KERNAL boot. Machine state when init is called is unspecified, so we need a deterministic convention.
- **Open:** crystal divisors, CIA pipeline details (period = latch+1? load latency), IRQ under RDY, ANE constant choice, `$01` write latency, RAM pattern choice, CIA/VIC revision per tune (STIL?), and how to split SID-bus effects with the SID ticket.

Full findings: branch `research/host-timing`, file `research/host-timing.md`

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.
