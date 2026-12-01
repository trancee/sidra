# SID chip internals: what a cycle-exact 6581/8580 model must reproduce

Research for ticket `01-sid-chip-internals` (wayfinder map `sid-emulation`).
Date: 2026-12-01. Scope: hardware behaviour of the MOS 6581 and 8580, and the
clean-room evidence for each part (ADR 0001).

## How to read this

Every fact has a **provenance tag**:

| Tag | Meaning | OK under ADR 0001? |
|-----|---------|--------------------|
| **[DS]** | Original MOS/Commodore datasheet or Programmer's Reference Guide | Yes |
| **[BY]** | Bob Yannes, 1996 interview (the designer) | Yes |
| **[PAT]** | US patent 4,677,890 (Yannes, "Sound interface circuit") | Yes |
| **[DIE]** | Reverse-engineered schematics drawn from die photographs (SID_schematics wiki) | Yes: schematics/die analysis |
| **[SCH]** | C64 motherboard schematics | Yes |
| **[MEAS]** | Published measurements, samplings, or community hardware experiments | Yes: re-verify on our own chips where we can |
| **[OHL]** | Only documented in CERN-OHL-S reDIP-SID gateware/research by Dag Lem | Prose/test programs OK; **don't port the gateware** (strong copyleft, same problem as GPL) |
| **[GPL-ONLY]** | Only public source is reSID/reSIDfp/libsidplayfp code, comments, or GPL repo docs | **Flag.** Re-derive or verify on hardware before use |

The SID_schematics wiki [S5] has no licence file. Its content is prose and
schematic pictures, not code, so reading it counts as reading a schematic.
It was written by Leandro Nini (libsidplayfp maintainer) and "ttlworks". Its
facts come from die analysis, not emulator code, but where a wiki statement
can't be checked against a picture or a measurement, treat it as one
expert's reading of the die.

---

## 1. Clocking, bus, registers (both models)

- **Two-phase clocking.** The external φ2 is split into non-overlapping
  `sid_clk1` (φ2 low) and `sid_clk2` (φ2 high). Every state element is
  latched on one of these, so "one SID cycle" = one φ2 cycle [DIE: Clock].
  The 8580 clock circuit was redesigned, probably because of the 9 V supply
  [DIE: Clock].
- **Register access.** Reads and writes take effect while CS is low and φ2 is
  high. R/W is slightly delayed internally before the write strobe [DIE:
  Address-Decoders]. There are 29 registers: $00–$18 write-only, $19–$1C
  read-only [DS].
- **Reset** forces zero onto the internal data bus and enables every write
  decoder, so all writable registers are cleared [DIE: Data-Bus,
  Address-Decoders].
- **Open-bus read-back.** Reading a write-only or unused register returns the
  internal data-bus value from the last valid read or write. Writing a
  read-only register just puts the value on the bus. The bus value **fades to
  zero** after a model- and temperature-dependent time [DIE: Data-Bus]. The
  decay *time constants* (6581 vs 8580) are published only in reSID/reSIDfp
  source ("aging of the bus value", reSID NEWS [S8]) → **[GPL-ONLY] for the
  numbers**. Measure them.
- **8580 one-cycle write pipeline delay.** reSID 1.0 NEWS lists "MOS 8580
  one-cycle pipeline write delay" [S8]. No die-level write-up found →
  **[GPL-ONLY]**. Needs a hardware test (for example, write then sample
  OSC3/ENV3 at a known cycle offset).
- **Model differences in supply:** 6581 uses 12 V for the analog part and
  NMOS "op-amps" (inverters). 8580 uses 9 V and real op-amps [DIE:
  Analog-stage-overview, 8580-Opamps] [BY].

## 2. Oscillator / phase accumulator (both models)

- **24-bit phase accumulator**, adds the 16-bit FREQ every cycle. The upper 8
  bits of the adder input are grounded [BY][DIE: Oscillator].
  `Fout = Fn·Fclk/2^24` [DS].
- Logic detail [DIE: Oscillator]: the sum is latched at `sid_clk2`, then
  NORed with `osc_rst` at `sid_clk1`. So reset clears the accumulator for
  as long as `osc_rst` is high. The upper 12 bits drive the waveform logic.
- **`osc_rst = test ∨ (sync ∧ MSB_src ∧ ¬MSB_src_prev)`** [DIE: Oscillator].
  The sync source is the previous voice cyclically (V1←V3, V2←V1, V3←V2)
  [DS][BY].
- **Test bit:** resets and holds the accumulator at 0 [DS][DIE]. Effects on
  pulse and noise are covered below.
- **Model difference:** on the 8580 the accumulator MSB that feeds triangle
  XOR, sawtooth MSB, and pulse is **latched at `sid_clk2`**. On the 6581 it
  is wired directly, so on the 6581 a combined waveform that pulls the
  sawtooth MSB low can **write back into the accumulator top bit** [DIE:
  Triangle-Waveform][S6 README "Saw" note]. This is die-documented, and the
  combined-waveform samplers observed it on hardware [MEAS: S6 "About the
  samplings"].

## 3. Waveform generators

### 3.1 Sawtooth
Upper 12 accumulator bits sent straight to the waveform DAC [BY][DIE].
Selecting saw disables the triangle XOR [DIE: Triangle-Waveform].

### 3.2 Triangle and ring modulation
- The 11 bits below the MSB are XORed with `TriXOR`, then shifted left; the
  LSB is grounded [BY][DIE].
- `TriXOR = ¬Saw ∧ ((¬MSB_src ∧ Ring) ⊕ MSB_self)` [DIE: Triangle-Waveform].
  Ring mod substitutes the source voice's MSB into the XOR [BY]. That's why it
  only affects the triangle [DS].
- 8580 triangle bit cells differ: the inverted value is latched at
  `sid_clk2`. The logic result is the same [DIE].

### 3.3 Pulse
- 12-bit comparator (adder carry, two's-complement PW) of the upper 12 bits
  against PW. The output drives all 12 DAC bits [BY][DIE: Pulse-Waveform].
- **One-cycle delay:** the comparator carry is latched at `sid_clk2`, NORed
  with test, and latched again at `sid_clk1`. The pulse lags the
  accumulator by one cycle [DIE: Pulse-Waveform]. reSID NEWS confirms it
  independently [S8].
- **Test bit forces pulse output = $FFF** [DIE]. The datasheet only says
  "held at a DC level" [DS]. Note the datasheet's own errata: PW = $FFF is
  *not* constant DC [DS sidtech2 bracketed note].

### 3.4 Noise LFSR
- 23-bit Fibonacci LFSR (24 cells on die, last unused). Taps at **bits 17
  and 22**. The waveform bits come from LFSR bits **0, 2, 5, 9, 11, 14, 18,
  20** into waveform bits 4–11; the lower 4 waveform bits are grounded [DIE:
  Noise-Generator, Wave-Selector][BY gives "23-bit", clocked by an
  intermediate accumulator bit].
- **Clocking:** `clk = ¬(reset ∨ test ∨ (bit19[t−1] ∧ ¬bit19[t−2]))`. The
  shift happens in **two phases**: phase 1 one cycle after bit 19 rises
  (cells interconnected, value latched into the next cell), phase 2 the
  cycle after (new value active) [DIE: Noise-Generator]. So the noise output
  lags bit 19's rise by about 2 cycles. reSID NEWS calls this a "two-cycle
  pipeline delay" [S8].
- **Feedback:** `bit0 = ns17 ⊕ (/reset ∨ test ∨ ns22)`. With test held, the
  feedback is `¬bit17` [DIE].
- **Test-bit behaviour:** while test is high the register stays in shift
  phase 1 every cycle. Releasing test performs phase 2, a forced shift.
  Holding test long enough lets the floating inverter inputs **settle
  high**, so the LFSR "resets" towards all ones. The settling time depends
  on the process/chip and temperature [DIE: Noise-Generator][S6 README]. The
  settling **time constant** is not published anywhere outside emulator
  code → **[GPL-ONLY] for the number. Measure it.**
  - Dag Lem's `noise-reset.a65` shows a deterministic LFSR reset sequence
    on real hardware: clear the cells via writeback, shift ones in with
    test, then let bit 19 clock [OHL, test program usable as oracle] [S7].
- **Noise writeback / lock-up:** when noise is combined with another
  waveform, the waveform-selector outputs (an AND, see 3.5) **pull down the
  LFSR cells they read** during shift phase 1. Zeros get written back, and
  enough of them can fill the register with zeros. The XOR feedback can't
  recover from all zeros, so noise goes silent until a test-bit reset
  ("noise lock-up"). The designer described it: "it could lock up the
  pseudo-random sequence generator by filling it with zeroes" [BY].
  Mechanism: [DIE: Noise-Generator bit schematic][S6 README "Noise
  writeback", GPL repo prose]. The exact pull-down strength and which
  combos write back how strongly are **not** fully documented → [MEAS]
  needed.

### 3.5 Waveform selector and combined waveforms
- Single-transistor multiplexers with no lock-out. Selecting several
  waveforms gives roughly a **bitwise AND** [BY][DIE: Wave-Selector].
- On top of the AND, analog effects dominate: with pulse or saw+tri
  selected, the output lines are **interconnected**, so a zero bit also
  pulls neighbouring bits low, with model-, temperature- and
  distance-dependent strength [S6 README, GPL repo prose][DIE:
  Wave-Selector]. On the 8580 the upper 8 triangle selector transistors are
  narrower (higher resistance); on the 6581 they're all equal [DIE].
  P+T has a strong LSB pull-down [S6].
- **No closed-form model exists from die evidence.** The public data comes
  from samples off real chips (programs `combsample.a65` by Dag Lem [S7],
  sample sets by Trurl, ltx128, reFX-Mike in [S6]).
  - The sampled tables are measurements, but they're distributed inside
    GPL (libsidplayfp/combined-waveforms) and CERN-OHL-S (reDIP-SID `.hex`)
    repositories. **Licence of the data is unclear → treat as
    [GPL-ONLY]/[OHL] until clarified. Safest: sample our own chips with an
    equivalent program we write ourselves.**
  - Parametric fitting models (reSIDfp's Monte-Carlo fitted model, reDIP's
    espresso sum-of-products) are emulator artefacts → **[GPL-ONLY]/[OHL]**.
  - Older 6581 ST/PS/PST samplings are corrupted by the saw-MSB writeback
    (section 2). Some chips seem not to show writeback [S6 README, S14]. So
    **6581 combined waveforms vary from chip to chip**.
- **Noise + pulse (N+P) is not modelled/sampled yet** [S6 TODO].
- **Waveform 0 (none selected):** the DAC input floats and holds the last
  value, which slowly fades. Credit goes to Otto Järvinen's hardware work
  (reSID NEWS [S8]). Fade times per model are only in emulator code →
  **[GPL-ONLY] for numbers. Measure them.** Composers rely on it ("silence
  with waveform 0", codebase64 [S10]).

## 4. Envelope generator (ADSR)

Architecture [BY][DIE: Envelope pages]:

- **8-bit up/down counter.** Attack counts up to $FF linearly, decay counts
  down to sustain, release counts down to 0 [BY].
- **Rate prescaler = 15-bit LFSR** clocked at φ2 [DIE: LFSR15-counter,
  Envelope-Overview]. A small LUT maps the 4-bit A/D/R to an LFSR
  comparison ("stop") value. When it matches, the LFSR resets and the
  counter steps [S10][DIE]. Yannes recalled a "12 or 16 bit" divider and
  says the table was tuned by ear against a Sequential Pro-1 [BY]. The die
  shows a 15-bit LFSR [DIE].
  - The **cycle counts** per rate (8, 31, 62, 94, 148, 219, 266, 312, 391,
    976, 1953, 3125, 3906, 11719, 19531, 31250, i.e. periods 9…31251) are
    published in `envelope-lfsr.pl`, which checks the LFSR stop states
    against die-read LUT values [OHL, S7, references the wiki]. Datasheet
    attack times are 2 ms–8 s and decay/release 6 ms–24 s [DS]. These
    roughly match at 1 MHz. The exact counts were first published in reSID
    → **cross-check by measurement** (cheap: time ENV3 with each rate).
- **ADSR delay bug:** the LFSR isn't reset when the rate changes. If the new
  stop value has already been passed, the LFSR runs its full ~32768-cycle
  period before matching (≈1.7 PAL frames) [MEAS/community: codebase64
  [S10]][DIE: no reset path on rate write]. Any write to A/D/R or gate
  change that selects a *lower* rate can trigger it [S10]. Every tune with
  hard-restart depends on this, so it's **critical** for faithful playback.
- **Exponential decay:** a second divider, a **5-bit LFSR**, divides the
  rate clock by **1, 2, 4, 8, 16, 30** in decay/release, selected by
  counter value. Breakpoints are detected by AND gates at **$FF, $5D, $36,
  $1A, $0E, $06, $00** that set/reset five RS flip-flops [DIE:
  Exponential-Divider, LFSR5-counter][BY describes the piecewise-linear
  exponential]. Divider counts 2/4/8/16/30 [OHL envelope-lfsr.pl].
- **Sustain:** the 4-bit sustain is compared to **both** counter nibbles,
  giving levels $00, $11 … $FF. Active only in decay [DIE:
  Sustain-Comparator][BY: steps of 16]. If sustain is lowered during the
  sustain phase the counter follows it down. Raising it does not count back
  up [BY].
- **Direction / state logic** [DIE: ADSR-registers, Counter-Logic]:
  - The direction SR flip-flop is set by gate rising, and reset by gate
    falling or by the counter reaching $FF.
  - `R0` and `cnt_up` follow the direction with **1 and 2 cycle delays**. In
    the **first cycle of attack and decay the wrong rate is used** [DIE].
  - When the counter changes direction, the bits are inverted for one cycle
    (`cnt_clk_inv`).
  - The counter **freezes at $00** (enable flip-flop cleared by the zero
    detect) until gate rises again. That's the "envelope lock-up at zero".
  - **Wrap-around bug:** with the counter locked at $00, turn gate on and
    then off before the next counter clock, and the envelope counts *down*
    and wraps through $FF back to $00. The mirror trick works at $FF [DIE:
    Counter-Logic].
- reSID also lists a one-cycle pipeline delay in the exponential divider
  [S8]. The die latches are consistent with it, but it isn't spelled out in
  prose → verify.

## 5. DACs (non-linearity)

- **Waveform DAC (12-bit) → envelope MDAC (8-bit) per voice** [BY]. The
  waveform modulates the envelope DAC reference [BY].
- **6581:** R-2R poly-Si ladders with an effective ratio **R/2.02R**
  (including driver impedance), not 2.0. Plus an "odd" pull-up `Ry` to 12 V at
  the ladder output, and buffered outputs [DIE: 6581-DACs]. reSID NEWS says
  the die revectorisation revealed **non-monotonic** 6581 DACs [S8]. The
  claim that the ladder has **no termination resistor** (the commonly cited
  cause) is spelled out in prose only in reSID source comments →
  **[GPL-ONLY] as prose. Verify against the die pictures in [S4]/[S5].**
  - The envelope DAC buffer outputs the waveform signal for a 1 bit and
    **+5 V for a 0 bit**, so a zero envelope isn't zero output. Part of the
    6581's DC offset and leakage [DIE].
  - The filter cutoff DAC: Yannes says "it's actually a 12-bit D/A, but the
    LSB had no audible affect so I disconnected it" [BY]. The wiki reads the
    die differently: 11 programmable bits, MSB nailed to 1, ratio R/1.879R,
    two odd resistances. The author asks for independent checking [DIE:
    6581-DACs] → open question.
- **8580:** waveform ladder ratio **R/1.986R**, unbuffered. Envelope ladder
  **R/1.979R**, terminated to the 4.759 V virtual ground through
  105.36 kΩ + FET. A 0 envelope bit connects to the virtual ground, so
  there's far less DC leakage than on the 6581 [DIE: 8580-DACs]. That's
  close to linear.
- **8580 filter DACs:** two identical 12-bit DACs act as the integrator
  resistances. When FC = 0, an 11-input NOR drives the LSB so the
  resistance isn't infinite [DIE: 8580-DACs].
- Measured DAC transfer curves: none found outside emulator tables → **[MEAS]
  needed** (for example, slow saw with full envelope, filter bypassed,
  recorded through a DC-coupled ADC).

## 6. Filter

### 6.1 Common topology
- **State-variable (two-integrator-loop) multimode filter** giving LP, BP and
  HP at once. Notch = LP+HP. Analog switches route each voice and EXT IN
  through or around the filter [BY][DS].
- Voice 3 has an analog "3 OFF" switch that only mutes the **unfiltered**
  path. A filtered voice 3 is still heard [DS].
- The filtered output is inverted relative to the unfiltered one (reSID NEWS
  [S8], "Filtered output has been inverted") → **[GPL-ONLY] as a stated
  fact. Confirm from the die filter schematic [S5] by counting inverting
  stages, or by measuring the phase of one voice toggled between the
  filtered and unfiltered paths.** It matters when filtered and unfiltered
  voices are mixed.

### 6.2 6581 (NMOS, VCR-based, strongly non-linear)
- **No real op-amps:** the 6 "amplifiers" are 4-FET NMOS inverters running
  at 12 V [DIE: 6581-Opamps]. Yannes: "I could not create high-gain op-amps
  in NMOS, which were essential to a resonant filter" [BY].
- **Cutoff:** set by NMOS FETs used as **voltage-controlled resistors**
  (VCR), whose gates come from the FC DAC through a voltage divider (to
  reduce distortion) [BY][DIE: 6581-Filter-overview]. The FET resistance
  depends on process and temperature, so **cutoff curves vary a lot between
  production lots** [BY]. Curves also drift with temperature [DIE].
- **Resonance:** a 4-bit weighted resistor ladder feeds the output back
  [BY]. With low-gain amplifiers, maximum resonance is weak [BY].
- **Distortion:** the VCR's non-linear I–V behaviour plus the low-gain
  inverters make the filter level-dependent and distorting. That's the
  well-known 6581 "filter distortion".
  - The *mechanism* follows from the schematics [DIE].
  - Every quantitative model (op-amp transfer function from a DAQ on the
    capacitor pins, transistor parameters) was produced by Dag Lem and
    published only as reSID code/data [S8] → **[GPL-ONLY] for parameters.**
  - Antti Lankila published measured **fc curves of several 6581 chips**
    [S13] (now offline; reDIP cites it) [MEAS]. Recover via an archive or
    re-measure.
  - Dag Lem's published approximation `y = 12000·tanh(x/350)` over FC-DAC
    values fits those measured curves [OHL fc-curves.gnuplot]. It's a
    simple curve, re-derivable from the measurements.
- **Per-chip variance is intrinsic.** A model needs per-chip parameter
  presets (cutoff curve offset/slope, distortion), not one "true" 6581. 6581
  revisions R2/R3/R4/R4AR differ (anecdotal; no die comparison found) →
  open question.
- **Output stage:** the volume amplifier drives a big NFET source follower
  sourcing current from 12 V into AUDIO OUT. An **external pull-down is
  required** (1 kΩ on the C64 board) [DIE: 6581-Audio-output][SCH].

### 6.3 8580 (real op-amps, close to linear)
- **Real op-amps:** temperature-compensated differential pair, inverter,
  output stage [DIE: 8580-Opamps].
- **Cutoff:** two 12-bit switched-FET DACs serve as the integrator
  resistors [DIE]. The DAC gate voltage is temperature-compensated by a
  sensor FET compared against a **switched-capacitor divider clocked at
  φ2/8** (3-bit counter). The **filter curve therefore depends on φ2**:
  about a **4 % shift between PAL and NTSC** clocks (wiki author's estimate)
  [DIE: 8580-Virtual-ground, 8580-AC-Voltage-divider]. Decision-relevant:
  the 8580 filter model needs the host clock as an input.
- **Resonance:** two small DACs with decoding drive 8 switches R0…R7. That's
  different from the 6581's 4 weighted resistors [DIE: 8580-DACs].
  Resonance is much stronger than on the 6581 [BY: the op-amp problem was
  the reason the 6581 resonance was weak].
- **Virtual ground** 4.759 V from a poly-Si divider [DIE].
- Filter distortion is small. The 8580's main non-idealities are op-amp
  saturation at high levels and the resonance curve. Quantitative
  parameters are only in reSIDfp → **[GPL-ONLY]. Measure them.**

## 7. Volume register, mixer, $D418 digis

- **Master volume:** 4-bit multiplying DAC at the final amplifier [BY][DS].
- **$D418 digis:** with oscillators stopped, the voice outputs sit at a DC
  level. Writing the volume nibble modulates that DC and plays samples
  [BY]. Yannes also names the root cause: no proper MOS op-amp, so "signal
  leakage ... when the volume of the voice was supposed to be zero" [BY].
- **6581:** a large DC offset per voice and in the mixer (envelope DAC
  0-bits tied to +5 V [DIE], NMOS bias), so $D418 digis are **loud**.
- **8580:** offsets are referenced to virtual ground, so the DC level is tiny
  and **plain $D418 digis are almost silent**. That's why the 8580
  "digiboost" trick exists: an external resistor on EXT IN injects a DC
  offset (community hardware knowledge; no single primary doc found) →
  [MEAS] to confirm level.
- **Advanced digi techniques** (Mahoney's 8-bit "volume + filter mode"
  digis) depend on the exact filter-mode switch × volume transfer, measured
  per model in Pex Tufvesson's technical write-up [S12, archived PDF]
  [MEAS]. Faithful playback of such tunes needs **per-mode DC levels and the
  volume DAC non-linearity**.
- **Model difference to keep:** the mixer and volume DAC levels plus DC
  offset per model; the filter's own DC offset (6581) also shifts with FC.

## 8. External audio path (C64 board, not the chip)

From schematic #250469 (and the reDIP SPICE transcription of it) [SCH][S9]:

- 6581 boards: **R8 = 1 kΩ** pull-down at SID AUDIO OUT (required by the
  6581 source-follower output; not needed for 8580) [SCH][DIE].
- **RC low-pass R9 = 10 kΩ, C74 = 1 nF** → fc = 1/(2π·10k·1n) ≈ **15.9 kHz**
  [SCH][DIE: External-Filter "3 dB cutoff at 16 kHz"].
- **Emitter follower Q1 (2SC1815), R12 = 1 kΩ.** C76 = 220 pF to ground on
  6581 boards, but **470 pF bootstrap base–emitter on 8580 (C64C) boards**
  [SCH][S9][DIE: External-Filter].
- **DC-blocking output capacitor → high-pass**, whose corner depends on the
  load (amplifier input impedance) [DIE: External-Filter]. The often quoted
  ≈16 Hz corner comes from reSID → verify against the schematic (output cap
  value, typical load).
- Decision: model the external filter as a separate, board-revision-aware
  stage (6581 boards vs 8580/C64C boards). Keep it optional for "chip only"
  output.

## 9. Read-back registers

- **OSC3 ($1B):** upper 8 bits of voice 3's **waveform selector output**
  (not the raw accumulator), latched at `sid_clk1` [DIE: Registers][BY]. It
  shows combined-waveform and noise values. The noise read-back is a common
  RNG [DS "OSC3/RND"].
- **ENV3 ($1C):** voice 3 envelope counter [DS][BY]. Exact latch timing vs
  counter update: same `sid_clk1` style latch, assumed → verify.
- **POTX/POTY ($19/$1A):** a 9-bit counter at φ2. Bits 0–7 are latched into
  POT_X/Y when the pin voltage crosses the threshold, or forced at $FF. While
  bit 8 = 1 the pin capacitor is discharged. **One conversion per 512
  cycles** [DIE: Paddles-Overview, Paddle-counter][DS]. For SID playback
  without paddles: unconnected pots read $FF. Some tunes read POT as noise or
  RNG, so model the 512-cycle cadence.
- **Open-bus decay:** see section 1 ([GPL-ONLY] time constants).

## 10. Per-model summary

| Area | 6581 | 8580 |
|------|------|------|
| Supply | 12 V analog, NMOS | 9 V |
| Accumulator MSB to waveform logic | direct → saw-MSB writeback into accumulator possible | latched at `sid_clk2` → no writeback |
| Combined waveforms | chip-dependent, analog pull-downs | different selector sizing (narrow upper tri selectors) |
| Waveform DAC | R/2.02R, non-monotonic, buffered | R/1.986R, near-linear, unbuffered |
| Envelope DAC 0-bit | ties to +5 V → large DC leakage | ties to 4.759 V virtual ground → little leakage |
| Filter amps | NMOS inverters (low gain) | real op-amps, temperature-compensated |
| Cutoff element | NMOS VCR, strongly non-linear, lot/temp variance | switched-FET 12-bit DACs, switched-cap temp compensation, φ2-dependent (~4 % PAL vs NTSC) |
| Resonance | 4-bit weighted resistors, weak | 2 small DACs, 8 switches, strong |
| Distortion | strong, level-dependent | low |
| $D418 digis | loud | near-silent without digiboost |
| Audio-out pull-down | required (1 kΩ) | not required |
| Bus write | — | one-cycle pipeline delay ([GPL-ONLY]) |
| Open-bus fade | model-specific ([GPL-ONLY] number) | model-specific ([GPL-ONLY] number) |

Envelope, noise LFSR, pulse, sync/ring and test-bit digital logic are
functionally the same on both models [DIE]. The cell layouts differ.

## 11. Facts whose only public source is GPL emulator code or docs (ADR 0001 flags)

1. Open-bus value decay time constants, per model.
2. 8580 one-cycle register write delay.
3. Noise LFSR "settle high" time with test held, and the waveform-0 floating
   DAC fade times.
4. Combined-waveform models (fitted parameters) and the exact pull-down
   strengths. The *sample data* is a measurement but sits in GPL/CERN-OHL
   repositories (licence unclear).
5. 6581 DAC "missing termination" explanation as prose (the die pictures
   should settle it).
6. All quantitative filter parameters: 6581 op-amp transfer curve, VCR
   transistor parameters, DC offsets; 8580 op-amp/resonance parameters.
   Mechanisms are die-documented; numbers aren't.
7. The filtered-vs-unfiltered output polarity inversion.
8. External high-pass ≈16 Hz figure (verify from schematic plus a typical load).
9. Exact ADSR period table: also derivable from the die LUT
   ([OHL]/wiki-referenced), and cheap to measure.

Treatment: each one becomes a **measurement task** (ticket 05/08 oracles)
or is accepted only after reSID(fp) *rendered output* agrees with a hardware
recording. Never take the number from source.

## 12. Open questions

- Do we have access to real 6581 (several revisions) and 8580 chips plus a
  DC-coupled capture setup, so we can re-measure combined waveforms, DAC
  curves, fc curves, and decay constants? If not, the [GPL-ONLY] numbers
  stay unvalidated.
- Licence status of the community combined-waveform samples (Trurl, ltx128,
  reFX-Mike) and Lankila's fc-curve data. Could we get permission to use the
  raw data?
- Exact cycle at which a sync reset takes effect relative to the source
  MSB rise when both voices update in the same cycle (inter-voice
  evaluation order). The schematic expression is clear; the phase relative
  to `sid_clk1`/`sid_clk2` needs checking against VICE test programs.
- 6581 FC DAC: 11 vs 12 effective bits and the R/1.879R anomaly (wiki
  author asks for checking).
- 6581 revision differences (R2/R3/R4/R4AR): no die-level comparison found.
- Temperature dependence: model it at all, or fix it at a "warm chip" point?
- N+P combined waveform: never sampled.
- 8580 digiboost: standard resistor value and resulting DC level.

## Sources

- [S1] Bob Yannes interview by Andreas Varga, Aug 1996 — http://www.sidmusic.org/sid/yannes.html
- [S2] SID 6581 datasheet (transcribed, with errata notes) — http://www.sidmusic.org/sid/sidtech2.html , pins/timing http://www.sidmusic.org/sid/sidtech3.html ; scanned archive https://www.zimmers.net/anonftp/pub/cbm/documents/chipdata/6581.zip
- [S3] US Patent 4,677,890, R. J. Yannes, "Sound interface circuit" — https://patents.google.com/patent/US4677890A/en
- [S4] Michael Huth die photographs — http://retronn.de/imports/commodore_chips.html ; Tommi Lempinen revectorised layouts — http://oms.wmhost.com/misc/
- [S5] SID_schematics wiki (Leandro Nini, ttlworks; die-based reverse engineering) — https://github.com/libsidplayfp/SID_schematics/wiki (pages cited as [DIE: PageName]; repo https://github.com/libsidplayfp/SID_schematics)
- [S6] libsidplayfp/combined-waveforms README (GPL-2.0 repo; prose on selector/noise writeback, sampling notes) — https://github.com/libsidplayfp/combined-waveforms
- [S7] reDIP-SID research folder, Dag Lem (CERN-OHL-S): `noise-reset.a65`, `combsample.a65`, `envelope-lfsr.pl`, `fc-curves.gnuplot`, `c64-audio-out.spice` — https://github.com/daglem/reDIP-SID/tree/master/research
- [S8] reSID NEWS (release notes; provenance of die/DAQ work) — https://github.com/libsidplayfp/resid/blob/master/NEWS (release notes only; no code read)
- [S9] C64 schematics (incl. #250469) — https://www.zimmers.net/anonftp/pub/cbm/schematics/computers/c64/
- [S10] codebase64 "Classic hard-restart and about ADSR in generally" — https://codebase64.org/doku.php?id=base:classic_hard-restart_and_about_adsr_in_generally (archived: http://web.archive.org/web/20250316163021/https://codebase64.org/doku.php?id=base:classic_hard-restart_and_about_adsr_in_generally)
- [S11] Reverse-engineering discussion, forum.6502.org topic 4150 — http://forum.6502.org/viewtopic.php?f=8&t=4150 (404 at time of writing)
- [S12] Pex "Mahoney" Tufvesson, "Musik Run/Stop technical details" (8-bit $D418 digis, per-model measurements) — http://web.archive.org/web/20140909132530/http://www.livet.se/mahoney/c64-files/Musik_RunStop_Technical_Details_by_Pex_Mahoney_Tufvesson.pdf
- [S13] Antti Lankila 6581 fc-curve measurements — https://bel.fi/alankila/c64-sw/fc-curves/ (offline; cited by [S7] fc-curves.gnuplot)
- [S14] libresidfp issue #11 (saw top-bit writeback variance) — https://github.com/libsidplayfp/libresidfp/issues/11
