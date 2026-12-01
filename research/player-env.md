# SID file player environment: how PSID and RSID tunes are set up and driven

Research for wayfinder ticket `03-sid-file-player-environment` (2026-12-01).

## Sources

| Tag | Source | Notes |
|---|---|---|
| **[SFF]** | `docs/SID_file_format.txt` (in repo; v1–v4 edition) | Primary spec named by the ticket. `Lnnn` = line number in that file. |
| **[SFF5]** | HVSC `SID_file_format.txt` "V1-V5", *Last updated 2026-10-09*, <https://www.hvsc.c64.org/download/C64Music/DOCUMENTS/SID_file_format.txt> | Current upstream spec. Supersedes [SFF] and fixes several wording errors in it (§10). Cited by field/section name. |
| **[PRG]** | `docs/C64PRG10.txt` (Commodore 64 Programmer's Reference Guide) | Memory map, banking table, CIA timer semantics. `Lnnn` = line. |
| **[KERNAL]** | `roms/kernal.901227-0{1,2,3}.bin`, disassembled (py65) for this note | Ground truth for the reset state that the RSID environment describes. Commodore ROM, not GPL. |
| **[TUNES]** | `roms/*.sid`, header parsed and code disassembled with a throw-away Python/py65 script | Per-tune facts in §9. |
| **[PSID64]** | PSID64 README, <https://github.com/hermansr/psid64> (README.md), <https://psid64.sourceforge.io/> | Prose only (driver size limits, history). |

**Clean-room note (ADR 0001).** No source code of PSID64, libsidplayfp, reSID(fp) or VICE was read. Statements about how other players behave come only from their prose docs. Anything that could only be learned from their source is listed as an open question (§11).

---

## 1. Header fields that drive the environment

All header WORD/LONGWORD fields are **big-endian** [SFF L41–43]. The optional load-address prefix inside the data is little-endian [SFF L124–131].

| Offset | Field | Effect on the Host machine |
|---|---|---|
| +00 | magicID `PSID`/`RSID` | Selects the PSID (§3) or RSID (§4) environment. |
| +04 | version 1–4 (5 in [SFF5]) | v1 header is `$76` bytes; v2+ is `$7C`. RSID must be ≥ 2 [SFF L102–122]. |
| +08 | loadAddress | 0: the first 2 data bytes are the LE load address and are **not** loaded. RSID: the header value must be 0 and the effective address must be ≥ `$07E8` [SFF L124–159; SFF5 +08]. |
| +0A | initAddress | Called with **A = song − 1**. 0 means "= effective load address", except for RSID-BASIC and PSID-MUS, where it means "no machine-code init" [SFF5 +0A]. RSID: `$07E8–$9FFF` or `$C000–$CFFF`, and inside the image [SFF L161–173; SFF5]. |
| +0C | playAddress | 0: init installs its own IRQ handler. RSID: must be 0 [SFF L175–181]. |
| +0E / +10 | songs (1–256), startSong (1-based) | Number of Subtunes and the default one. |
| +12 | speed (32 bits) | One bit per Subtune: 0 = VBI, 1 = CIA 1 timer A. RSID: must be 0 (§2) [SFF L203–240]. |
| +76 | flags | bit 0 MUS; bit 1 psidSpecific (PSID) / **C64BASIC** (RSID); bits 2–3 clock; bits 4–5 model; bits 6–7 SID 2 model (v3+); bits 8–9 SID 3 model (v4) [SFF L266–372]. |
| +78 / +79 | startPage / pageLength | Free memory for the PSID driver (§5) [SFF L374–405]. |
| +7A / +7B | 2nd / 3rd SID address byte (v3 / v4) | §7 [SFF L407–433]. |

An RSID file whose version is not 2–4, or whose loadAddress, playAddress or speed is not 0, **MUST be rejected** [SFF L87–98].

## 2. Speed flags and the 32-subtune wrap

Let `s` be the 1-based Subtune number [SFF L208–231; SFF5 +12].

- **v1, or v2+ with psidSpecific (flags bit 1) set:** use bit `(s − 1) mod 32`. The pattern repeats, so tune 33 uses bit 0.
- **v2+ with psidSpecific clear:** use bit `min(s − 1, 31)`. Tune 32 and all later tunes use bit 31.

A 0 bit means a VIC-II vertical-blank (raster) interrupt: 50 Hz PAL, 60 Hz NTSC. A 1 bit means a CIA 1 timer A interrupt, 60 Hz by default [SFF L225–227].

- **Erratum in [SFF] L216:** "the speed specified for tune 32 is the same as tune 1" is off by one. [SFF5] says "tune 33 uses bit 0".
- **Spec conflict for playAddress = 0:**
  - [SFF] L235–237: "New SID players running in a C64 environment will ignore the speed bits in this case."
  - [SFF5]: "the selected speed bit determines the initial interrupt setup … This also applies when 'playAddress' is 0."
  - **Follow [SFF5]:** always set up the §3.1 interrupt sources from the speed bit, and let init reprogram them. The two readings only differ for PSIDs with play = 0 and a speed bit of 1. None of the six local tunes is affected.

## 3. PSID environment and calling convention

### 3.1 Initial hardware state [SFF L449–487; SFF5 "The SID file environment"]

| Item | VBI Subtune (speed bit 0) | CIA Subtune (speed bit 1) |
|---|---|---|
| VIC-II raster IRQ | enabled; compare line `< $100` (any) | disabled |
| CIA 1 timer A | running; latch `$4025` PAL / `$4295` NTSC; **IRQ masked** | running; same latch; **IRQ enabled** |
| CIA 1 TB, CIA 2 TA/TB | stopped; latch `$FFFF` | same |
| `$02A6` | 1 = PAL, 0 = NTSC, from the clock flag [SFF L455–457] | same |

**Start from a KERNAL reset.** The reset already gives this state, except for the VBI/CIA differences (§4.1):

- CIA 2 is stopped with `$FFFF` latches. [PRG] L20362 confirms that reset sets the "timer latches to all ones".
- CIA 1 TA runs at `$4025`/`$4295` with its IRQ enabled.

So a PSID setup can be "KERNAL reset, then apply the VBI/CIA differences".

**CIA 1 TA period** is latch + 1 cycles:

- PAL: 985 248 / 16 422 = 59.99 Hz
- NTSC: 1 022 727 / 17 046 = 60.00 Hz

### 3.2 Bank register (`$01`) per call [SFF L481–487]

> "When the init and play addresses are called the bank register value must be written for every call"

The value comes from **the address being called**, not the load address. The ticket's wording "`$01` from load address" is slightly off.

```
addr <  $A000 -> $37   ; BASIC, KERNAL, I/O
addr <  $D000 -> $36   ; KERNAL, I/O (RAM at $A000-$BFFF)
addr >= $E000 -> $35   ; I/O only
else          -> $34   ; all RAM ($D000-$DFFF entry points)
```

[PRG] L12950–13000 (LORAM/HIRAM/CHAREN) and the banking table at L13105–13135 give what these values map in.

Consequences:

- **Per-call value.** Init and play may get different values. The driver must rewrite `$01` before *every* play call, because the tune may change it.
- **`$34` maps I/O out.** A play routine in `$D000–$DFFF` has to bank I/O in itself before it can touch the SID.
- **`$34`/`$35` bank out the KERNAL ROM.** An IRQ taken in that state goes through the **RAM** vector at `$FFFE/$FFFF`, not `$FF48 → ($0314)`. A driver must therefore set up both vectors. The spec does not say this; it follows from the 6510 vector fetch plus the banking table.
- **Loading ignores banking.** CPU/loader writes into ROM areas always reach the underlying RAM.

### 3.3 Calling sequence (derived; details are implementation choices)

1. Reset the machine (§4.1), set `$02A6`, load the image, and place the driver (§5).
2. Configure VIC and CIA for the Subtune's speed bit (§3.1).
3. Write `$01 = bank(init)`, load `A = song − 1`, and `JSR init` from the driver.
   - X, Y and flags are not specified.
   - Init may run for any length of time (decompression, table setup).
4. When init returns, the driver idles in a main loop. On each VBI/CIA interrupt it:
   - saves the registers;
   - writes `$01 = bank(play)` and does `JSR play`;
   - acknowledges the source (write `$D019`, or read `$DC0D`);
   - restores the registers and does `RTI`.
5. If play = 0, there are no play calls. Init's own handler does the work, usually via `$0314` and the KERNAL exits `$EA31`/`$EA81`. That requires the real KERNAL ROM and the reset vectors.

**Not fixed by the spec (§11):** the I flag during init, acknowledging before or after play, and the exact raster line. Together they decide where in the cycle timeline the SID writes land. That matters for bit-exact comparison with a Reference oracle.

## 4. RSID environment

### 4.1 Power-on/reset state = what the KERNAL leaves behind

The RSID environment table [SFF L489–498] is an exact description of the machine after a KERNAL cold start. Disassembling the ROMs [KERNAL] shows where each item comes from:

| Spec item | KERNAL rev 2/3 origin |
|---|---|
| "VIC IRQ set to raster 0x137, but not enabled" | CINT → `$E518` copies the VIC table at `$ECB9`: `$D011 = $9B` (bit 7 = raster bit 8), `$D012 = $37`, `$D01A = $00`. |
| "CIA 1 timer A … 60 Hz … running and IRQs active" | IOINIT `$FDDD`: if `$02A6 ≠ 0`, latch = `$4025`, else `$4295`. Then `$DC0D = $81`, and `$DC0E = (old & $80) \| $11` (start + force load, continuous). |
| "Other timers disabled, `$FFFF`" | IOINIT writes `$08` (one-shot, stopped) to `$DC0F`, `$DD0E` and `$DD0F`. Reset leaves the latches at `$FFFF` ([PRG] L20362). |
| "Bank register 0x37" | IOINIT: `$00 = $2F`, `$01 = $E7` (bits 0–2 = `%111`, the `$37` configuration). |
| `$0314/$0315 = $EA31` | RESTOR `$FD15` copies the vector table at `$FD30`, whose first entry is `$EA31`. |
| `$02A6` PAL flag | CINT `$FF5B` (rev 2/3) waits for `$D012 = 0`, then stores `$D019 & 1`. The raster-`$137` compare only happens on a 312-line PAL VIC-II, so the flag reads 1 on PAL. |

**Rev 3 reset path:**

1. `$FCE2`: SEI, TXS, CLD
2. `$FD02`: cartridge check
3. IOINIT `$FDA3`
4. RAMTAS `$FD50`
5. RESTOR `$FD15`
6. CINT `$FF5B`
7. CLI, then `JMP ($A000)` (BASIC cold start)

**The KERNAL revision matters.** Rev 1 (`901227-01`) does not match the spec's RSID environment:

- it has no PAL/NTSC detection;
- it programs the CIA 1 TA latch to `$411B`;
- its VIC table leaves `$D011 = $1B`, `$D012 = $00`.

The RSID environment is therefore rev 2/3 behaviour. Default to rev 3 (`901227-03`, "the most widely spread" per `roms/README.md`).

### 4.2 Booting and starting the tune

The spec says RSIDs "will only be presented with the default C64 power-on environment and expected to configure and use all hardware appropriately" [SFF L81–85]. Init must be callable with `$01 = $37`, which is why it may not lie under ROM or I/O [SFF L500–504]. A faithful procedure:

1. **Boot.** Run the real KERNAL reset to the BASIC `READY.` prompt. RAMTAS tests and clears RAM from `$0400` upward, so the reset must finish **before** the image is loaded.
2. **Set `$02A6` and load.** Set `$02A6` from the clock flag. On rev 2/3 it already matches the emulated VIC-II if the Video standard was chosen from that flag. Then load the image.
3. **Machine-code RSID (BASIC flag clear).** Enter init the way BASIC `SYS` does. `SYS` loads A/X/Y/P from `SAREG`–`SPREG`, `$030C–$030F` [PRG L15551–15554].
   - Set `$030C = song − 1` and `SYS init`, or do the equivalent `JSR` from a stub with `$01 = $37`.
   - If init returns (RTS), control goes back to BASIC's input loop, exactly as on a real C64.
4. **BASIC RSID (BASIC flag set, init = 0).** The image is a BASIC program, normally loaded at `$0801`, the default TXTTAB `$2B/$2C`.
   - Set VARTAB/ARYTAB/STREND (`$2D–$32` [PRG L15353–15356]) to the end of the program.
   - Set `$030C = song − 1` [SFF L505–506].
   - Start it with `RUN`, for example by putting `RUN⏎` into the keyboard buffer `$0277` and its count into `$C6` [PRG L15460, L15502].
5. **Then leave it alone.** Never call play, and never touch VIC or CIA after boot. The tune programs everything itself.

**Implications for the Host machine:**

- **The KERNAL IRQ keeps running.** The real handler (`$FF48 → ($0314) → $EA31`) runs at 60 Hz until the tune replaces it. It scans the keyboard, updates the jiffy clock, and blinks the cursor when `BLNSW` `$CC` = 0 [PRG L15474]. While BASIC is idle at the prompt, the blinking cursor writes to screen RAM in `$0400–$07E7`.
- **Init timing varies.** Init may never return (busy-loop or sample players), or it may return immediately after installing an IRQ handler.
- **The rejection checks are mandatory** (§1).

## 5. PSID driver: what it is and where it lives

The spec defines no driver code. It only gives relocation information so that "a driver" can be placed in memory the tune does not touch [SFF L374–405]:

| startPage | Meaning |
|---|---|
| `0` | The file is "clean". It does not write outside its load range "within the driver ranges", so free memory "can be determined from the start address and the data length". |
| `$FF` | There is no free page, so relocation is impossible. |
| other | The single largest free range is `startPage × $100` for `pageLength` pages. It must not overlap the load image. For RSID it must also avoid `$A000–$BFFF`, `$D000–$FFFF` and `$0000–$03FF`. |

**"Driver ranges" is not defined** in [SFF] or [SFF5]. The term comes from Dag Lem and Simon White's "Proposal for C64 compatible PSID files" [PSID64 README], which I could not retrieve. The RSID constraints suggest RAM `$0400–$9FFF` plus `$C000–$CFFF`. This is **an assumption** (open question 1).

**Driver size.** PSID64 needs at least 2 free pages for its minimal driver and at least 9 for its extended driver with a screen [PSID64 README]. A display-less emulator driver should fit in 1 page: init stub, IRQ handler, and the targets for both vectors.

**Recommended clean-room design** (own derivation, not taken from any player):

- **Size and placement.** About one page of 6502 code in the relocation range. If startPage = 0, use the largest gap around the image, and avoid `$0400–$07FF` while the KERNAL screen is live.
- **Vectors.** Point both `$0314/$0315` and RAM `$FFFE/$FFFF` at the handler, so it works under all four `$01` values.
- **Behaviour.** The handler follows §3.3.
- **Why real 6502 code.** Running real code, rather than having the host trap init/play calls, keeps the IRQ entry/exit cycle cost and the bank switching honest. The cost is that the driver's own cycles appear in the timeline: a few dozen per interrupt.
- **MUS tunes** (flags bit 0). An external Compute! Sidplayer player must be merged in; init and play are 0 [SFF L273–279; SFF5]. Out of scope for now: reject or defer.
- **psidSpecific = 1** (PlaySID samples). These cannot be reproduced on real hardware [SFF L281–305]. Flag them and play best-effort.

## 6. PAL/NTSC and SID model flags, with fallbacks

- **clock (bits 2–3).** `01` = PAL, `10` = NTSC, `00` = unknown, `11` = both.
  - For PAL or NTSC, emulators SHOULD select that clock and VIC timing.
  - For unknown or both, the player MAY use its default or a user choice [SFF5 bits 2–3].
  - `$02A6` must match whichever standard is chosen [SFF L455–457].
- **Cross-standard playback.** For a PSID **VBI** tune played on a machine of the other standard, the player may use a CIA timer instead [SFF5; SFF L458–467]:
  - NTSC tune on PAL: `$3FFB` (`312·63·50/60 − 1`)
  - PAL tune on NTSC: `$5021` (`263·65·60/50 − 1`)

  [SFF] attaches this rule to "speed flag set to CIA". [SFF5] corrects it to VBI, the only reading that makes sense.
- **Erratum in [SFF] L324–326.** It gives the NTSC refresh as "every 17045 cycles" and the CIA latch as "17095". The two numbers are swapped: a 263 × 65 frame is 17 095 cycles, and the latch `$4295` is 17 045.
- **sidModel (bits 4–5).** 6581, 8580, unknown or both. For unknown or both, use a configurable default.
  - In v3/v4, an unknown model for SID 2 or SID 3 means "same as SID 1" [SFF L339–366].
  - In v5, every SID uses the bits 4–5 model [SFF5].
- **Clock rates** (PAL 312 × 63, NTSC 263 × 65 cycles per frame) are ticket 02's subject. No numbers are settled here.

## 7. Multi-SID addresses

- **v3.** Byte `+7A` gives the second SID's address `$Dxx0` [SFF L407–419].
  - Valid values are even `$42–$7F` (`$D420–$D7E0`) and `$E0–$FE` (`$DE00–$DFE0`).
  - Any other value means there is no second SID.
  - Its model is in flags bits 6–7.
- **v4.** `+7B` gives the third SID with the same rules, and it must differ from SID 2 [SFF L421–433]. Its model is in flags bits 8–9.
- **v5** [SFF5]:
  - `+7A` becomes `multiSidConfig`: bits 0–3 = total SID count (2–15), bits 4–7 = an address step scheme.
  - `+7B` becomes `sidAddressConfigStart`.
  - Addresses are generated only in `$D400–$D7E0` and `$DE00–$DFE0`.
  - Flags bits 6–9 become stereo panning hints.
  - Flags bit 10 marks song lengths embedded after the payload. These **must be stripped before loading**.
  - Flags bit 11 = FM OPL, which reserves `$DF00–$DFFF`.
- **Host-machine consequence.** A stock C64 decodes its single SID across `$D400–$D7FF`, mirrored every 32 bytes. A second SID in that range has to take over its 32-byte slot, so SID 1 no longer mirrors there. `$DE00` and `$DF00` are the I/O1/I/O2 expansion areas. Exact decoding belongs to tickets 06/09.

None of the six tunes is multi-SID: all are v2 with `+7A = +7B = 0`.

## 8. PSID vs RSID at a glance

| | PSID | RSID |
|---|---|---|
| Boot | Sane state plus §3.1. KERNAL reset recommended. | Real KERNAL cold start (rev 2/3). |
| Load address | Header or prefix; any value. | Prefix only; ≥ `$07E8`. |
| `$01` for init | From the init address (§3.2). | `$37`. |
| Interrupt source | Driver: VBI or CIA 1 TA, per speed bit. | Whatever the tune programs. KERNAL 60 Hz until then. |
| Play | Driver calls it on each IRQ (if ≠ 0). | Must be 0. |
| Song select | A = song − 1. | A = song − 1, or `$030C` for BASIC tunes. |
| Driver memory | From startPage/pageLength. | None beyond a SYS-like stub. |

## 9. The six tunes in `roms/`

All six tunes are **v2**, with loadAddress = 0 (little-endian prefix), clock = **PAL**, model = **6581**, flags = `$0014`, and no multi-SID [TUNES].

| File | Type | Load range | Init / Play | `$01` init / play | Songs (start) | Speed | startPage / len | Driver space |
|---|---|---|---|---|---|---|---|---|
| Cybernoid.sid (Jeroen Tel, 1988 Hewson) | PSID | `$AE00–$BFFF` | `$AE00` / `$AE06` | `$36` / `$36` | 2 (1) | 0 → VBI | 0 / 0 | clean: `$0400–$9FFF`, `$C000–$CFFF`† |
| Cybernoid_II.sid (Jeroen Tel, 1988 Hewson) | PSID | `$A600–$B717` | `$A600` / `$A603` | `$36` / `$36` | 2 (1) | VBI | 0 / 0 | clean: `$0400–$9FFF`, `$C000–$CFFF`† |
| Hawkeye.sid (Jeroen Tel, 1988 Thalamus) | PSID | `$7AE0–$9D1F` | `$7AE0` / `$7AE3` | `$37` / `$37` | 12 (1) | VBI | 0 / 0 | clean: largest `$0400–$79FF`† |
| Ikari_Union.sid (Jeroen Tel, 1987 Maniacs of Noise) | PSID | `$1000–$1937` | `$1000` / `$1003` | `$37` / `$37` | 1 (1) | VBI | 0 / 0 | clean: largest `$1A00–$9FFF`† |
| RoboCop.sid (Jonathan Dunn, 1988 Ocean) | **RSID** | `$2100–$52FA` | `$2100` / — | `$37` | 7 (1) | 0 (reserved) | 0 / 0 | n/a |
| Wizball.sid (Martin Galway, 1987 Ocean) | PSID | `$45D0–$664F` | `$6390` / `$6600` | `$37` / `$37` | 9 (**4**) | `$1FF` → **CIA** for all 9 | **`$06` / `$3F`** → `$0600–$44FF` | from header |

† Computed from the assumed driver ranges (open question 1).

What each tune exercises, from disassembly [TUNES]:

### Cybernoid and Cybernoid II

- **Banking.** Their code lies under the BASIC ROM, so they are the only tunes that exercise the **`$36` banking rule**. With `$37`, init would jump into BASIC ROM.
- **Entry points.**
  - Cybernoid has a three-entry jump table: `$AE00` init, `$AE03`, and `$AE06` play.
  - Cybernoid II's init goes `$A600 → $A606` (`TAX`; `JMP $A620`).

### Hawkeye

- **Plain VBI tune with 12 Subtunes.** Init is at `$918F`.
  - A < 6 selects the tune directly.
  - A = 6–11 first copies alternate tables from page `$92 + 2·(A − 6)`, using zero page `$02/$03`, then plays slot 6.
  - A ≥ 12 returns without doing anything.
- **Leftover game code.** The image still contains the original game's unused IRQ installer at `$9160`:
  - `$01 = $36`, `$0314 → $91D6`, raster line `$34`;
  - a `$D020` raster-time bar;
  - exit via `JMP $EA31`.

  This is the code a PSID driver replaces. It is never executed.

### Ikari Union

The simplest tune and a good first smoke test:

- Init (`JSR $189C; LDA #0; JSR $18CC`) ignores A, since there is one song.
- Play is `JMP $1886`.

### RoboCop (RSID)

Init at `$2100` stores A and branches.

- **Subtunes 1–5 (A < 5): raster-IRQ player.**
  - **Setup:** init sets up the music, then:
    - `SEI`;
    - `$D011 = $1B` (raster bit 8 cleared), `$D012 = $32`, `$D01A = $F1` (raster IRQ on);
    - `$DC0D = $7F` (CIA 1 IRQs off), `$DC0E = $00` (timer A stopped);
    - `$0314/$0315 → $213A`;
    - `CLI` and `RTS`, so init returns (to BASIC after `SYS`).
  - **Handler:** acknowledges `$D019`, calls `JSR $254F`, then `JMP $EA7E`. `$EA7E` is the KERNAL's "read `$DC0D`, pull Y/X/A, `RTI`" exit (identical in rev 1–3). The **KERNAL ROM must be mapped** in the IRQ.
  - **Possible immediate first IRQ:** the reset-default `$137` compare latches `$D019` bit 0 every frame, even while masked. The first IRQ may therefore fire right after `CLI`. This needs the latched-flag VIC behaviour (ticket 02).
- **Subtunes 6–7 (A = 5, 6): busy-loop 4-bit sample player inside init**, with no `SEI`.
  - **Setup:** voice 3 is set with `$D406 = $FF` and `$D404 = $49`.
  - **Playback:** nibbles are written to `$D418` between cycle-counted `DEX/BEQ/JMP` delay loops.
  - **Sample data:** `$3792–$4131` (song 6) and `$4132–$52F9` (song 7). Init returns with `RTS` after the sample.
  - **Jitter:** the reset-default KERNAL 60 Hz CIA IRQ (`$EA31`) keeps running during playback, adding the same jitter a real C64 has.
  - **Why it matters:** this is the case that needs a real KERNAL boot and a correct `$D418` DAC (tickets 01/07).

### Wizball (CIA multi-speed)

- **Init** at `$6390` saves A in `$63FF` and ends by setting `$01 = $37` itself.
- **Play** at `$6600` steps a 0–3 counter. On every call it:
  - **rewrites the CIA 1 TA latch** (`$DC05/$DC04`) from tables at `$6640`/`$6644`: `$0BCB`, `$1B15`, `$142D`, `$11B7`;
  - then `JSR`s a different entry point per step through a self-modified operand: `$641C`, `$6413`, `$640C`, `$6403`.
- **Timing result.** The periods (latch + 1) are 3020 + 6934 + 5166 + 4536 = **19 656 cycles = 312 × 63**, exactly one PAL frame. Wizball is a **4-calls-per-frame, unevenly spaced** player locked to the PAL frame rate (one cycle ≈ 50.12 Hz).
- **Latch timing.** Because the timer is running, each latch write only takes effect at the **next underflow** [PRG L20542–20545]. The first period after init is the environment's default `$4025`.
- **Driver requirements:**
  - use the **real CIA 1 TA interrupt**, not a fixed 60 Hz host callback;
  - never reload or restart TA after play;
  - emulate the CIA latch and force-load behaviour exactly.
- **Header details.**
  - The default song is **4**, not 1.
  - It shows why startPage matters. A naive gap search gives `$0400–$44FF` (65 pages), but the header says the free range is only `$0600–$44FF` (63 pages).

## 10. Differences between the repo spec [SFF] and current upstream [SFF5]

1. **v5 additions:**
   - version 5;
   - variable-length metadata strings;
   - `multiSidConfig`/`sidAddressConfigStart` at `+7A`/`+7B`;
   - flags bits 6–9 reused for panning;
   - bit 10, embedded song lengths (strip from the payload);
   - bit 11, FM OPL.
2. **RSID loadAddress.** [SFF] lists "`$07E8–$FFFF` (RSID)" as valid values for the header field, yet its text requires 0. [SFF5] is explicit: the header value is 0 and the effective address is ≥ `$07E8`.
3. **RSID initAddress `$0000`** is explicitly allowed for BASIC tunes in [SFF5].
4. **Speed wrap.** The off-by-one wording is fixed in [SFF5] (§2).
5. **play = 0.** [SFF5] says the speed bit still sets up the initial IRQ; [SFF] says it is ignored (§2).
6. **Cross-standard CIA substitution** applies to **VBI** tunes in [SFF5], not to "CIA" tunes as in [SFF] (§6).
7. **startSong.** "Default 1" became "MUST be 1 if no preference" in [SFF5].
8. **SID address upper bound.** It changed from `$7F` to `$7E`. Odd values were already invalid, so nothing changes in practice.

**Recommendation:** add the v5 edition to `docs/`, either replacing or sitting next to the current file, so implementation follows the current normative text.

## 11. Open questions

1. **What exactly are the "driver ranges"?** These are the ranges in which a startPage = 0 file promises to be clean. This note assumes `$0400–$9FFF` plus `$C000–$CFFF`. The original Lem/White proposal was not found. Either find a primary copy, or decide to treat startPage = 0 conservatively.
2. **Which PSID calling details does the spec leave open?** Examples:
   - the I flag during init;
   - X and Y on entry;
   - the VBI raster line;
   - acknowledging the IRQ before or after play;
   - when the first play happens relative to init's return;
   - whether interrupts are configured before or after init.

   These set the cycle placement of the SID writes, so they decide bit-exactness against a Reference oracle (tickets 05/08). Settle them by measuring oracle output, without reading GPL driver source.
3. **Is a full RSID boot fast enough?** A KERNAL cold start including RAMTAS costs a few million cycles (rough estimate, not measured) before the tune is loaded. Is that acceptable, or should we snapshot the post-reset machine once? A snapshot is equivalent if the state is exact.
4. **How do we start BASIC RSIDs?** Inject `RUN` into the keyboard buffer, or call BASIC internals? Which program-end pointers must be set? No local tune uses BASIC, so a test tune is needed.
5. **What are the defaults for unknown/both clock and model?** Suggestion: PAL + 6581, configurable. All local tunes are PAL/6581.
6. **What do we do with psidSpecific and MUS files?** Reject them, or play best-effort?
7. **Do PSID tunes with play = 0 also get the real KERNAL reset?** They need the KERNAL vectors and exit code, so `$EA31`/`$EA81` and `$0314` must be valid. A single boot path for both PSID and RSID would be simplest.
8. **VIC/CIA IRQ edge cases exercised by RoboCop:** a raster flag already latched when the IRQ is enabled, and a CIA IRQ disabled while it is pending. Ticket 02 should provide the hardware evidence.
