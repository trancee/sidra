# Host machine timing: what cycle-exact C64 behaviour SID playback depends on

Research for wayfinder ticket `.scratch/sid-emulation/issues/02-host-machine-timing.md`.
Clean-room per `docs/adr/0001-clean-room-sid-implementation.md`: every fact below is
cited to hardware documentation, die/visual-simulation analysis, or real-hardware
measurements. VICE test programs are cited only for their *documentation and
real-hardware reference results* (they are a **Reference oracle**); no emulator source
was read.

Citation shorthand: `64doc:L885` = `docs/64doc.txt` line 885; likewise `vic-ii:`,
`PRG:` (`docs/C64PRG10.txt`), `ill:` (`docs/65xx_ill.txt`), `SIDfmt:`
(`docs/SID_file_format.txt`). `VTP:<path>` = file in the VICE test-program suite,
mirrored at <https://github.com/libsidplayfp/VICE-testprogs> (fetched 2026-12-01).

---

## 1. Why the host machine matters for SID playback

* **PSID** tunes are called by a player at a fixed rate; only instruction timing within
  one call and the bank register matter much (SIDfmt:L472-490).
* **RSID** tunes "strictly require a real C64 environment": they are "multi-speed
  and/or contain samples and/or use additional interrupt sources or do busy looping",
  are given only "the default C64 power-on environment" and must "configure and use all
  hardware appropriately" (SIDfmt:L69-84). So for RSID the *whole* host — CPU, both
  CIAs, VIC-II DMA and IRQs, PLA banking, KERNAL — determines **when** each SID register
  write lands, and therefore what the SID produces.
* **Digi tunes** (sample playback) write `$D418` (volume / DAC bias) or other registers
  at a high rate from a CIA timer NMI/IRQ or from cycle-counted loops. The audible
  sample rate and jitter are exactly the host's interrupt latency + DMA stalls. A
  one-cycle error in IRQ latency or a missing badline shifts every sample.

The consequence for the design: SID register writes must be time-stamped with the
exact φ2 cycle in which the CPU write happens, and that cycle must be produced by a
cycle-exact model of everything below.

---

## 2. Clocks and frame geometry

| Item | PAL (6569) | NTSC (6567R8) | old NTSC (6567R56A) | Source |
|---|---|---|---|---|
| φ2 system clock | 985.248 kHz | 1022.7 kHz | 1022.7 kHz | vic-ii:L133-135 |
| Pixel clock φIN | 7.88 MHz | 8.18 MHz | 8.18 MHz | vic-ii:L237-240 (φ0 = φIN / 8, vic-ii:L242-245) |
| Lines / frame | 312 | 263 | 262 | vic-ii:L780-785 |
| Cycles / line | 63 | 65 | 64 | vic-ii:L780-785 |
| Cycles / frame (derived) | 19 656 | 17 095 | 16 768 | product of the two rows above |
| Frame rate (derived) | ≈ 50.125 Hz | ≈ 59.826 Hz | ≈ 60.99 Hz | clock ÷ cycles/frame |

Notes and gaps:

* The docs give φ2 to 4–5 significant digits only. Exact values come from the crystal:
  PAL 17.734475 MHz ÷ 18 ≈ 985 248.6 Hz, NTSC 14.31818 MHz ÷ 14 ≈ 1 022 727 Hz. These
  divisor ratios are *not* stated in `docs/`; they should be confirmed against the C64
  mainboard schematics / 8701 clock-generator datasheet before being baked in (open
  question Q1). Errors at ppm level are inaudible but make sample-by-sample comparison
  against a **Reference oracle** render drift, so the exact ratio matters.
* The 8562/8565 (C64C) VIC-II are "functionally equivalent" to 6567/6569; only the
  6567R56A differs notably (vic-ii:L176-184).
* KERNAL default CIA1 Timer A latch: `$4025` (PAL) / `$4295` (NTSC) (SIDfmt:L459, L492-496),
  ≈ 60 Hz on both standards. Whether a continuous timer's period is *latch+1* cycles is
  not stated by the datasheet (PRG:L20518-20545); the VICE timer tests imply it (open
  question Q4).
* **Doc defect:** SIDfmt:L325-326 says "the NTSC refresh rate is once every 17045 cycles,
  while the CIA 1 timer A is latched with 17095 cycles". From vic-ii:L784 the NTSC frame is
  263 × 65 = **17095** cycles and `$4295` = **17045**; the two numbers are swapped in the
  SID file format doc.
* The PSID `speed` / `clock` fields (SIDfmt:L203-241, L312-330) select VBI vs CIA and PAL
  vs NTSC; RSID forces `speed = 0` and leaves everything to the tune (SIDfmt:L86-96).

---

## 3. 6510 CPU

### 3.1 Per-cycle bus behaviour (covered well)

* Every cycle is a bus access, including dummy reads; the 6510 accesses in φ2, the VIC
  in φ1 (vic-ii:L137-140, L375-384). 64doc gives full per-cycle address/R-W tables for
  every addressing mode (64doc:L862-1377). `docs/65xx_ins.txt` is byte-identical to
  `docs/64doc.txt` apart from CRLF line endings — it adds nothing.
* Bus side effects that SID/RSID code relies on:
  * **Dummy reads** of the wrong page on indexed page-cross and on taken branches
    (64doc:L802-810). A dummy read of `$DC0D`/`$DD0D` acknowledges a CIA interrupt (the
    ICR is cleared by a read, PRG:L20657-20670) — the VTP `CIA/dd0dtest` readme lists
    real-hardware cases with `lda $dcfd,x` / `inc $dd0d` reading the ICR via dummy cycles.
  * **Read-modify-write writes twice** (unmodified, then modified; 64doc:L812-813).
    `INC $D019`/`LSR $D019` interrupt acknowledgement depends on this
    (64doc:L1378-1401). For the SID this means `INC $D418`-style code produces **two**
    SID writes one cycle apart; the first (old value) is audible in digis.
  * **RDY is ignored during writes**; at most three consecutive writes (during
    BRK/IRQ/NMI/JSR pushes), which is why BA leads AEC by three cycles (64doc:L815-818,
    vic-ii:L208-217).
* Reset: all registers except PC unchanged; D flag indeterminate on NMOS
  (64doc:L822-823, L848-850). RESET "lasts probably 6 cycles" — unmeasured
  (64doc:L929-931); nesdev/Visual6502 describe reset as the BRK sequence with writes
  suppressed (three stack decrements, I set) [nesdev].

### 3.2 Undocumented ("illegal") opcodes

Stable ones (SLO, RLA, SRE, RRA, SAX, LAX, DCP, ISB, ANC, ALR, ARR, SBX, NOPs) have
defined function and cycle counts (64doc:L308-360, ill: whole file, cycle counts per
opcode; [masswerk]). Players and packers use them; they must be exact including
decimal-mode quirks of ARR/ISB/RRA (64doc:L360-460).

Unstable ones depend on the **host**, specifically VIC DMA (RDY):

| Opcode | Behaviour | Host dependency | Source |
|---|---|---|---|
| ANE `$8B`, LXA `$AB` | `A = (A | C) & X & imm`, magic constant C varies ($EE/$EF/$FE/$FF…) by chip and temperature | C changes "when the video chip starts DMA between the opcode fetch and the parameter fetch" | 64doc:L314-327, L514-565; VTP `CPU/ane/readme.txt` (real C64C: bits 0/4 drop when RDY changes at badline start; recommends C=$EF normally, $EE in the RDY cycle as best compromise for real-world programs) |
| SHA `$93/$9F`, SHX `$9E`, SHY `$9C`, TAS `$9B` | store `V & (H+1)`; on page cross the high address byte becomes the stored value | If DMA (RDY low) begins between cycles 3 and 4, the `& (H+1)` drops off and the plain value is stored | 64doc:L330-336, L569-578; ill:L466-505 ("connected with the video display… never occurs if screen is blanked"); VTP `CPU/shxy/readme.txt`, `CPU/sha/readme.txt` |
| LAS `$BB` | `M & S → A,X,S` | flagged "possibly unreliable" | ill:L531-572 |
| JAM/KIL (`$02` etc.) | CPU halts until reset | none, but a player must detect it | 64doc:L465-470; ill |

These are rare in music code but exist in RSIDs ripped from demos/games; correct
handling requires that the CPU model *sees* RDY per cycle, not just a "stall N cycles"
abstraction.

### 3.3 Interrupt timing (partially covered; key quirks only on the web)

From `docs/`:

* IRQ and NMI sequences take 7 cycles, BRK-like (64doc:L885-889, L936-948).
* An interrupt is taken before the next instruction only if it "occurs before the last
  cycle of the current instruction" (64doc:L891-893). vic-ii:L143-146 says the sequence
  "begins after two or more clock cycles at the start of the next instruction" and that
  "interrupts are only recognized if the RDY line is high" (vic-ii:L149).
* BRK can be hijacked by an IRQ/NMI arriving before its 4th cycle (64doc:L895-910).
* NMI/IRQ overlap priority: "This has not been measured yet" (64doc:L912-921).
* VIC IRQ line is level-triggered; the latch must be cleared by writing 1 (vic-ii:L2155-2166).

Gaps filled from outside `docs/` (6502 core shared with NES 2A03; derived from Visual6502
transistor-level simulation and tested with real-hardware test ROMs) [nesdev]:

* IRQ is level-sensed and NMI edge-sensed in φ2 of every cycle; the detector output is
  polled at the end of the **second-to-last** cycle of each instruction. That is the
  precise meaning of "before the last cycle".
* **CLI, SEI, PLP** change I *after* polling → the instruction after CLI always executes
  before a pending IRQ is taken; SEI lets one IRQ slip in. **RTI** restores I before
  polling, so a pending IRQ is taken immediately after RTI.
* **Branches**: polled before the operand-fetch cycle but *not* before the 3rd cycle of a
  taken branch; on page-crossing taken branches polled again before the PCH fix-up. Net
  effect: a taken, non-page-crossing branch (3 cycles) can delay an IRQ/NMI by one whole
  instruction — the "taken branch delays IRQ" quirk. VTP `interrupts/branchquirk`
  verifies this on real C64s with both CIA models, for IRQ and NMI
  (`branchquirk-old/new`, `branchquirk-nmiold/nminew`).
* **Hijacking**: the vector is chosen after cycle 4 of the sequence; an NMI arriving in
  cycles 1–4 of an IRQ/BRK sequence makes it fetch `$FFFA`. The interrupt sequence
  itself does not poll, so at least one handler instruction runs before the next
  interrupt. This resolves 64doc's unmeasured NMI/IRQ overlap question.
* **IRQ during RDY stalls**: VTP `interrupts/irqdma` (and `nmidma.asm`) contain
  real-C64 reference dumps (`irqX.dump`) of interrupt latency when VIC DMA overlaps the
  interrupt, recorded for both CIA models. No prose document describes the rule; it must
  be derived from these measurements (open question Q3).

Practical number for digi playback: IRQ/NMI latency = (remaining cycles of current
instruction, 0–7 for documented opcodes, up to 8 for RMW (ind),Y illegals) + 7 cycles
sequence + any badline/sprite stall + the CIA's own 0/1-cycle pipeline delay (§4).

---

## 4. CIA 6526 / 6526A (8521)

### 4.1 What the datasheet (`docs/C64PRG10.txt` Appendix M) gives

* Two 16-bit down-counters with latches; start/stop, PB6/PB7 output in toggle/pulse
  mode, one-shot vs continuous, force-load strobe (CRA/CRB bit 4), Timer B input modes
  (φ2, CNT, TA underflow, TA underflow while CNT high) (PRG:L20500-20540, L20702-20760).
* Latch→counter on underflow, force-load, or write to high byte while stopped
  (PRG:L20542-20545).
* ICR: five sources (TA, TB, TOD alarm, SP, FLAG); write-only mask with set/clear bit 7;
  read-only data register **cleared by reading** and IRQ released (PRG:L20657-20700).
* TOD 50/60 Hz select (CRA bit 7) and alarm (CRB bit 7) (PRG:L20718, L20750).
* In the C64, CIA1 /IRQ → CPU IRQ, CIA2 /IRQ → CPU NMI (memory map PRG:L15872-16041;
  RESTORE also on NMI).

### 4.2 What the datasheet does **not** give (all needed for RSID/digis)

The datasheet has no cycle-level pipeline. Behaviour below is known only from
real-hardware measurements:

1. **Old vs new CIA one-cycle IRQ delay.** The original NMOS 6526 (breadbin C64s) raises
   /IRQ one cycle *later* after a timer underflow than the 6526A / HMOS-II 8521 used in
   the C64C. VTP `CIA/irqdelay/readme.txt`: tests "detect the CIA type(s) by the 1-cycle
   IRQ delay difference". VTP `interrupts/cia-int` provides **logic-analyzer captures**
   of a real 6526, 6526A and 6526B (`logic_analyzer/250407-6526-test*.alc`,
   `250407-6526A-test*.alc`, `250469-6526B-test4.alc`) plus machine inventories
   (`README.txt`: breadbin PAL/NTSC with 6526; Drean C64 with mixed 6526 + 6526A-1).
   This is primary, clean-room-usable evidence.
2. **Timer-B ICR bug / read-clear race.** Reading the ICR in the same cycle as (or a
   cycle near) an underflow can lose the flag/IRQ, and the pattern differs between old
   and new CIAs. VTP `interrupts/irq-ackn-bug/cia.txt` gives the old-6526 result pattern;
   VTP `CIA/cia-timer/readme.txt` gives **side-by-side screen dumps from real machines**
   (C64 with 2×6526 vs C64C with 2×6526A, and one C64C with CIA1 = 6526A, CIA2 = 6526),
   where the old CIA's TB column differs by one position.
3. **NMI acknowledge timing on CIA2.** VTP `CIA/dd0dtest/readme.txt`: how long after an
   ICR read a new NMI edge can occur differs between old and new CIA; also disabling TA
   and enabling TB in one write behaves differently. The `cia-int/logic_analyzer`
   transcript documents a half-cycle-delayed NMI edge after a "dummy" ICR ack.
4. **Timer start/load latency, one-shot restart, and timer value read-back near
   underflow** — VTP `CIA/timerbasics`, `CIA/reload0`, `CIA/CIA-AcountsB` (real-hardware
   reference values). Needed for exact sample periods.
5. **TOD** read-latch / write-stop ordering (hours latches/stops, tenths releases/starts)
   is in the datasheet but timing of the 50/60 Hz tick vs. φ2 is not. Rarely relevant
   for music; some RSIDs use TOD alarms. VTP `CIA/tod`.

**Model mix:** CIA model must be selectable **per chip** — real machines mix models
(VTP `CIA/cia-timer/readme.txt`, `interrupts/cia-int/README.txt`). VICE's own changelog
notes that its "6526A" model is more correctly the 8521 (`gh search code 6526A` →
VICE NEWS: 'Call the new CIA "8521" instead of "6526A"').

**SID relevance:** NMI-driven digis use CIA2 Timer A/B; the 1-cycle model difference
shifts every sample by one cycle and changes which ack patterns lose interrupts. The
RSID environment starts with CIA1 TA running at `$4025`/`$4295` with IRQ enabled
(SIDfmt:L492-496), so even tunes that only reprogram the CIA inherit the old/new
behaviour.

---

## 5. VIC-II (6569 / 6567R8 / 6567R56A)

### 5.1 Covered well by `docs/vic-ii.txt`

* **Bus sharing**: VIC φ1, CPU φ2; extra VIC φ2 cycles for c-accesses (40 per badline)
  and s-accesses (2 per active sprite); BA goes low 3 cycles before AEC is held low; CPU
  stalls on the first *read* while BA is low (vic-ii:L208-217, L398-439).
* **Badline condition**: raster in `$30-$F7`, `(RASTER & 7) == YSCROLL`, and DEN set in
  some cycle of line `$30`; checked every cycle, so `$D011` writes can create/suppress
  badlines mid-line (vic-ii:L833-846). Stall is 40-43 cycles (vic-ii:L812-818).
* **Exact per-cycle access tables** for 6569, 6567R56A, 6567R8 with and without
  badlines/sprites (vic-ii:L955-1110): which cycles the CPU loses for each sprite and
  for the c-accesses, including the 3-cycle BA lead.
* **Sprite DMA** turn-on/off rules (cycles 55/56/58 on 6569) (vic-ii:L1822-1850).
* **Raster IRQ**: compare done in cycle 0 of each line, cycle 1 for line 0; line 0's
  RASTER increment/IRQ is one cycle late (vic-ii:L962-967, L2170-2177). IRQ latch
  `$D019`, enable `$D01A`, bit 7 = inverted IRQ output, level-triggered (vic-ii:L2145-2190).
* **DMA delay** (badline forced in cycles 15-53) and the 3-cycle AEC lag where VIC reads
  `$FF` (vic-ii:L2397-2420).
* **DRAM refresh**: 5 accesses/line, REF counter reset to `$FF` in line 0
  (vic-ii:L2195-2210) — determines the `$3Fxx` values the VIC puts on the bus in φ1,
  which leak into `$DE00` reads, ANE constants, and writes to RAM `$00/$01`
  (vic-ii:L2508-2550).

### 5.2 SID-relevant consequences

* With the KERNAL default screen on (25 rows, YSCROLL 3), a PAL frame steals
  25 × 40-43 ≈ 1000-1075 cycles in badlines, plus 2 (+3 lead) cycles per sprite per line.
  Busy-loop / cycle-counted RSIDs and digi players assume this budget; a blanked screen
  (DEN = 0) removes it (ill:L487-490 notes SHA/SHX instability disappears when blanked).
  The emulator must therefore run the VIC even with no video output.
* Digi NMIs that land in a badline are delayed up to ~43 cycles → audible jitter that is
  part of the "real hardware" sound. Many digi players sync to raster (double-IRQ /
  stable-raster technique) to avoid it; these depend on exact raster-IRQ cycle (§5.1)
  and on branch/IRQ latency quirks (§3.3).
* RSID default: VIC raster IRQ set to line `$137` but **not enabled** (SIDfmt:L492-494);
  PSID: raster < `$100`, enabled iff speed flag = 0 (SIDfmt:L472-478).

### 5.3 Gaps

* `vic-ii.txt` documents 6569 cycle numbers; NTSC differences are given mainly by the
  diagrams. Fine VIC register-write timing (which pixel/cycle a `$D011` write takes
  effect) — VTP `VICII/vicii_timing`, `VICII/rasterirq`, `VICII/dmadelay`,
  `VICII/spritesteal` hold real-hardware references.
* Light-pen/collision IRQs: unlikely in music, ignore initially.

---

## 6. PLA, `$00/$01` port and banking

* `$01` bits: LORAM (0), HIRAM (1), CHAREN (2), cassette write (3), sense (4, input),
  motor (5); DDR `$00` default `%101111` = `$2F` (PRG:L12940-12970). Configuration table
  with /GAME and /EXROM in PRG:L13093-13180.
* **Power-on state** (not in `docs/`): DDR and DATA both reset to 0; pull-ups on bits
  0,1,2,4 make the default map readable; KERNAL then writes `$2F`/`$37`. VTP
  `CPU/cpuport/readme.txt` (initvalue test, expected DDR `$00`, DATA `$17`).
* **Unused bits 6/7 of `$01` fade** to 0 (readme says "some hundred microseconds" but its
  measurement on one new C64 is ~200 000 µs — inconsistent, re-measure)
  after switching from output to input; **`C64Music/MUSICIANS/R/Rayden/Boot_Zak_v2.sid`
  depends on this** (VTP `CPU/cpuport/readme.txt`). Must be modelled for RSID.
* Writing `$00/$01` also writes RAM at `$00/$01` with the byte the VIC read in φ1
  (vic-ii:L2530-2540).
* SID-player bank rules: SIDfmt:L484-490 (`$37/$36/$35/$34` by init/play address);
  VTP `vsid/environment/readme.txt` gives a slightly different, "mostly working in
  practice" rule set based on load end address. RSID: bank `$37`, init must not be under
  ROM/IO, load address ≥ `$07E8` (SIDfmt:L497-503).
* Banking is combinational in the PLA — no cycle delay is documented; a write to `$01`
  takes effect for the next access. (Unverified; open question Q6.)

---

## 7. Power-on RAM and system state

* RAM is not zero at power-on: roughly half the cells read 1, typically forming
  `$00`/`$FF` patterns that depend on RAM chip type and board; "a surprising number of
  programs" depend on it (VTP `C64/raminitpattern/readme.txt`, real-machine dumps in
  `dumps/`, with CSDb forum and C64-Wiki RAM-manufacturer cross-references).
* RSID needs a genuinely booted KERNAL state (vectors `$0314`, CIA setup, `$02A6`
  PAL/NTSC flag, `$030C` song number if the C64BASIC flag is set) (SIDfmt:L452-462,
  L492-506). The ROM images are in `roms/` in this repo; the exact post-boot cycle
  position (raster line, CIA timer phase when `init` is called) is not specified anywhere
  and influences IRQ phase relationships.
* CPU after reset: VTP `CPU/cpuport` initvalue test expects SP = `$FF` as seen by its
  cartridge code; I set, D undefined (64doc:L848-850). Whether that SP value is inherent
  to the reset sequence or a power-on artefact is not documented.

---

## 8. What `docs/` covers vs gaps

| Topic | Covered in `docs/` | Gap / where to get it |
|---|---|---|
| Clock frequencies, lines, cycles/line | Yes (vic-ii §2.2, §3.4) | Exact crystal divisors (schematic/8701 datasheet) |
| Per-cycle CPU bus access | Yes, complete (64doc) | `65xx_ins.txt` is a duplicate of 64doc |
| Stable illegal opcodes | Yes (64doc, 65xx_ill) | Lorenz test suite as oracle |
| Unstable opcodes vs DMA | Partial, qualitative ("fairy tale", 64doc:L509) | VTP `CPU/ane`, `sha`, `shxy`, `shs`, `lax` real-hardware readmes; "No More Secrets" (groepaz) |
| IRQ/NMI basic latency, BRK hijack | Yes (64doc) | — |
| CLI/SEI/PLP/RTI delay, branch quirk, hijack rules, NMI/IRQ overlap | **No** | nesdev wiki "CPU interrupts" (Visual6502-derived); VTP `interrupts/branchquirk` |
| IRQ during RDY/DMA | One sentence (vic-ii:L149) | VTP `interrupts/irqdma` real dumps |
| CIA functional behaviour | Yes (datasheet) | — |
| CIA cycle pipeline, old/new 1-cycle IRQ delay, ICR/timer-B bug, NMI ack | **No** | VTP `CIA/*`, `interrupts/cia-int` logic-analyzer captures, `irq-ackn-bug` |
| VIC raster IRQ timing, badlines, BA/AEC, sprite DMA | Yes, detailed (vic-ii) | VTP `VICII/*` for register-write timing |
| `$01` banking map | Yes (PRG) | Power-on value & bit-fade: VTP `CPU/cpuport` |
| Power-on RAM pattern | **No** | VTP `C64/raminitpattern` dumps |
| RSID/PSID environment | Yes (SID_file_format) | Contains swapped 17045/17095 numbers (L325) |

---

## 9. Open questions

* **Q1** Exact PAL/NTSC crystal and divider (17.734475 MHz ÷ 18, 14.31818 MHz ÷ 14) —
  confirm from mainboard schematics before using as the oracle-matching clock.
* **Q2** Default CIA model for "PAL C64" vs "C64C" presets, and whether HVSC/STIL
  annotates tunes needing a particular CIA or VIC revision (search STIL / HVSC docs).
* **Q3** Precise rule for IRQ/NMI recognition while RDY is low (vic-ii:L149 vs measured
  `irqdma` dumps); needs derivation from the recorded data.
* **Q4** CIA continuous-mode period (latch+1?), start/force-load latency in cycles, and
  ICR read/clear timing for both models — derive from `CIA/timerbasics`, `cia-timer`,
  `dd0dtest` reference outputs and the `.alc` captures.
* **Q5** ANE/LXA magic constant to use (VTP recommends $EF / $EE-in-RDY-cycle as a
  compromise); decide if exposing it as a config is needed.
* **Q6** Does a `$01` write affect the very next bus cycle (e.g. an opcode fetch right
  after `STA $01`)? Believed combinational; verify with `C64/bankio`.
* **Q7** Machine state at the moment RSID `init` is called (raster line, CIA phase):
  unspecified by SIDfmt; pick a deterministic convention and document it, since it
  affects reproducibility vs reference renders.
* **Q8** Power-on RAM pattern to adopt (VTP dumps show several); does any HVSC tune
  depend on it?
* **Q9** Which SID-specific bus effects (write-only register reads returning the last bus
  value — VTP `SID/busvalue`; RMW double-write timing; SID write latching in φ2 —
  VTP `SID/writedelay/readme.txt`) belong to the host ticket vs the SID ticket.

---

## Sources

Local (`docs/`): 64doc.txt (West & Mäkelä, 1994), 65xx_ins.txt (same text, CRLF),
65xx_ill.txt (Vardy, 1996), vic-ii.txt (Bauer, "The MOS 6567/6569 VIC-II and its
application in the C64"), C64PRG10.txt (C64 Programmer's Reference Guide incl.
Appendix M 6526 datasheet), SID_file_format.txt (HVSC).

Web:
* [nesdev] NESdev Wiki, "CPU interrupts", <https://www.nesdev.org/wiki/CPU_interrupts>
  (rev. 21632; Visual6502-derived per-cycle interrupt behaviour).
* Visual6502 wiki, "6502 BRK and B bit",
  <http://visual6502.org/wiki/index.php?title=6502_BRK_and_B_bit> (referenced by nesdev).
* [masswerk] N. Landsteiner, "6502 'Illegal' Opcodes Demystified", 2021,
  <https://www.masswerk.at/nowgobang/2021/6502-illegal-opcodes>.
* VICE test programs (documentation and real-hardware reference results only),
  <https://github.com/libsidplayfp/VICE-testprogs>: `CIA/irqdelay`, `CIA/cia-timer`,
  `CIA/dd0dtest`, `CIA/timerbasics`, `interrupts/branchquirk`, `interrupts/cia-int`
  (+ `logic_analyzer/`), `interrupts/irq-ackn-bug`, `interrupts/irqdma`, `CPU/ane`,
  `CPU/sha`, `CPU/shxy`, `CPU/cpuport`, `C64/raminitpattern`, `vsid/environment`,
  `SID/writedelay`.
* C64-Wiki, "CIA", <https://www.c64-wiki.com/wiki/CIA> (6526 vs 6526A clock ratings,
  later C64s use 6526A/8521).
