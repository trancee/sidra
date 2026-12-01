# Reference oracles: VICE testprogs, Lorenz suite, reSIDfp/VICE renders

Research for ticket `05-reference-oracles` (2026-12-01). Per ADR 0001 everything here is a
**Reference oracle**: run and compared against, never ported. Only docs, test-harness scripts,
CLI/option tables and the VICE "dump" sound driver (≈30 lines of file-format code) were read;
no reSID/reSIDfp emulation code was opened.

## 1. Sources and licences

| Oracle | Where | Licence | Notes |
|---|---|---|---|
| VICE testprogs (CPU, CIA, SID, VICII, general, interrupts…) | SVN `https://svn.code.sf.net/p/vice-emu/code/testprogs/` (rev 46460 at time of writing). Not in the GitHub mirror `VICE-Team/svn-mirror` (that only has `vice/`). | **No repository-wide licence**; per-program authorship/origin | Pin a revision; fetch at test time (`svn export -r 46460 …/testprogs/SID`), don't vendor until per-file licence is clarified. |
| Lorenz C64 Emulator Test Suite 2.15 | `testprogs/general/Lorenz-2.15/` (D64/D81 + 64tass sources in `src/`) | "Public Domain, no Copyright" ([readme](https://svn.code.sf.net/p/vice-emu/code/testprogs/general/Lorenz-2.15/readme.txt)) | CPU/CIA/IRQ/NMI; some tests CIA-old/new dependent; ~80 min on HW. |
| reSID test programs (Dag Lem) | `testprogs/SID/resid-test/` | No header in sources (e.g. `envrate.a65`); origin is the GPL reSID distribution → **treat as GPL-2.0+** | Includes real-chip sampled `.dat` (6581/8580). |
| SID waveform tests (gpz) | `testprogs/SID/waveforms/` | unstated | `ref6581.prg`/`ref8580.prg` recorded on gpz's real C64/C64C ([readme](https://svn.code.sf.net/p/vice-emu/code/testprogs/SID/waveforms/readme.txt)). |
| VICE 3.10 (x64sc, vsid) | `brew info vice` → stable 3.10, bottled, **not installed** | GPL-2.0-or-later | GTK3 build, ~15 deps. |
| libsidplayfp 3.1.2 (reSIDfp, reSID, SIDLite engines) | `brew info libsidplayfp` → bottled, **not installed** | GPL-2.0-or-later | Library only; brew formula builds no CLI ([formula](https://github.com/Homebrew/homebrew-core/blob/HEAD/Formula/lib/libsidplayfp.rb)). |
| sidplayfp CLI v3.2.3 (2026-10-25) | [libsidplayfp/sidplayfp](https://github.com/libsidplayfp/sidplayfp); **no brew formula** (`brew info sidplayfp` fails) | GPL-2.0 | Must build from source against brew libsidplayfp (project-local prefix, not system-wide). |
| SIDDump 1.11 (Cadaver) | [cadaver/siddump](https://github.com/cadaver/siddump) | BSD-3-style (readme) | Own 6502 emu; per-frame register prints — coarse but permissively licensed. |

Licence risk: all are only *executed*; nothing links into or ships with our crate. GPL test
binaries/reference data stay in a gitignored cache; recording their pass/fail results is fact.

## 2. Headless pass/fail mechanism (VICE testbench protocol)

Source: [`testprogs/testbench/readme.txt`](https://svn.code.sf.net/p/vice-emu/code/testprogs/testbench/readme.txt),
[`x64sc-hooks.sh`](https://svn.code.sf.net/p/vice-emu/code/testprogs/testbench/x64sc-hooks.sh).

- **Debug cartridge register `$D7FF`** (C64, C128, VSID, SCPU, DTV). Test writes `$00` = pass,
  `$FF` = fail; emulator **exits with the written value as process exit code**.
- Tests also typically print their name and set border green/red before writing `$D7FF`
  (border is human-only; exit code is the contract).
- **Timeout:** `-limitcycles <n>` → exit code 1 after n cycles. Per-test n is in
  `c64-testlist.in` (format `<path>,<prg>,<type>,<timeout-cycles>,<options>`), e.g.
  `../SID/envelope/,testADSRDelayBug.prg,exitcode,5500000`.
- **Test types:** `exitcode` (debug cart), `screenshot` (compare with `references/<prg>.png`
  via `cmpscreens.c`; pepto palette, CRT off, x64sc offset 32,35), `interactive`, `analyzer`
  (needs scope/analyzer on real HW — **skipped** by the testbench, as is interactive).
- **Options** affecting machine: `sid-old`/`sid-new` (6581/8580), `cia-old`/`cia-new`,
  `vicii-pal/ntsc/ntscold`, `mountd64:<img>`. x64sc opts used: `-default -warp -console
  -debugcart -jamaction 1 -model c64c -sidenginemodel 2048|2049`. **2048/2049 = reSIDfp, only in
  VICE trunk** (`HAVE_RESIDFP` in [`sid-cmdline-options.c`](https://github.com/VICE-Team/svn-mirror/blob/main/vice/src/sid/sid-cmdline-options.c));
  the 3.10 manual lists only reSID (256/257), so with brew 3.10 use the commented-out
  `-sidenginemodel 256/257` lines.
- Example: `x64sc -default -console -warp -debugcart -limitcycles 5500000 testADSRDelayBug.prg; echo $?`

**Counts in `c64-testlist.in`:** SID 167 exitcode / 15 analyzer / 7 interactive; CIA 189
exitcode; CPU 115 exitcode; general (Lorenz etc.) 324 exitcode; interrupts 39; VICII 37
exitcode + 279 screenshot. SID exitcode tests cover envelope (ADSR delay bug, env_test,
exp_counter_reset), noise LFSR writeback (`wb_testsuite`, `noisewriteback`), `osc_topbit`,
`oscinit`, `waveforms-*`/`oscsample*` (6581/8580 sample tables), `ringmod`, `writedelay`,
`busvalue`, `detect`, `wf12nsr`. They read **OSC3/ENV3 (`$D41B/$D41C`) digitally** and
compare against tables recorded on real chips — hardware ground truth, not emulator opinion,
which suits ADR 0001.

**What we must implement to run them:** a write-only `$D7FF` debug register → process exit
code; a cycle limit; PRG autostart (+ D64 mount for a few); SID model switch. Screenshot tests
additionally need a VIC-II framebuffer (irrelevant to SID scope; defer).

## 3. Render commands for the tunes in `roms/`

`roms/` holds five PSIDs (Cybernoid, Cybernoid II, Hawkeye, Ikari Union, Wizball) and one
**RSID** (RoboCop — needs full machine; both tools support it).

### 3a. sidplayfp (reSIDfp) — WAV

Options from [sidplayfp(1) pod](https://github.com/libsidplayfp/sidplayfp/blob/master/doc/en/sidplayfp.pod).
ROMs are found as `kernal`/`basic`/`chargen` under `$XDG_DATA_HOME/sidplayfp/` or
`~/.local/share/sidplayfp/`, or via `Kernal Rom=` etc. in `sidplayfp.ini`
([pod](https://github.com/libsidplayfp/sidplayfp/blob/master/doc/en/sidplayfp.ini.pod));
point them at `roms/kernal.901227-03.bin`, `basic.901226-01.bin`, `characters.901225-01.bin`.

```sh
sidplayfp --residfp -mof -vpf --delay=0 -nl0 -f48000 -p16 -m \
          -o1 -os -t60 -w out/Wizball-1-6581.wav roms/Wizball.sid
```

- `-mof` force 6581 (`-mnf` 8580); `-vpf` force PAL, no speed fix; `--delay=0` disables the
  **random-by-default** power-on delay; `-nl0` background noise off (default 4); `-o1 -os`
  subtune 1 only; `-t` length; `-w` WAV; `-p32` float output; `-u<n>` mutes voice n
  (per-voice stems). For 6581 also pin `--fcurve=0.5 --frange=0.5 -cwa -con` to avoid
  `auto` per-author presets and keep renders comparable.

### 3b. VICE vsid / x64sc — WAV and register-write log

From the VICE manual (§6.9.2 sound options, §7 SID/VSID options, §2 `-console`/`-limitcycles`).
**In VICE 3.x WAV output is a *recording* device**, not `-sounddev wav` (ticket wording is outdated):

```sh
# WAV (≈60 s PAL: 60*985248 cycles)
vsid -console -silent -sounddev dummy -soundrecdev wav -soundrecarg out.wav \
     -soundrate 48000 -sidenginemodel 256 -tune 1 -limitcycles 59114880 roms/Wizball.sid
# Cycle-stamped SID write stream
vsid -console -silent -sounddev dump -soundarg out.sidlog \
     -sidenginemodel 256 -tune 1 -limitcycles 59114880 roms/Wizball.sid
```

- `-sidenginemodel` 256 = reSID 6581, 257 = reSID 8580. `-warp -soundwarpmode 1` renders
  faster than real time while still emulating SID.
- `dump` driver writes one line per SID write: `"<delta_cycles> <addr> <value>\n"`, where
  delta = `maincpu_clk` − clock of previous write
  ([`sounddump.c`](https://github.com/VICE-Team/svn-mirror/blob/main/vice/src/arch/shared/sounddrv/sounddump.c),
  [`sound.c`](https://github.com/VICE-Team/svn-mirror/blob/main/vice/src/sound.c) L1827). This is a
  **per-cycle register oracle for the Host machine**, independent of any analog model.
- sidplayfp has no CLI register dump (`--cpu-debug` only in debug builds); SIDDump gives
  per-frame register snapshots.

## 4. Comparison methods

No first-party community standard for scoring SID *audio* accuracy was found. Established
practice in primary sources: (1) **exact digital readback** — OSC3/ENV3 compared against
real-chip sampled tables (`testprogs/SID` exitcode tests), exact pass/fail, analog-independent;
(2) **exit-code suites** for CPU/CIA/timing (Lorenz, CIA, interrupts); (3) **screenshots** for
VIC-II; (4) reSID's own tests compare sampled envelope dumps against real-chip `.dat` files
(`boundary`, `envsample`).

Proposed tiers for us (synthesis, not sourced):

- **T0 register-write stream:** exact match of `(cycle, addr, value)` sequence vs VICE `dump`
  log (align on first write). Validates CPU/CIA/IRQ timing and player environment; should be
  exact for PSIDs given a fixed power-on state.
- **T1 digital SID state:** VICE SID exitcode tests pass for both models.
- **T2 audio vs reSIDfp:** sample-exact diff only for self-regression (same engine, settings,
  version). Against reSIDfp: cross-correlation alignment, then SNR/RMS error, log-spectral
  distance on STFT frames, and per-voice envelope (RMS) comparison using `-u` stems; set
  tolerances from the reSID-vs-reSIDfp spread (both are "accurate"; 6581 filter varies per chip).
- **T3 real-hardware recordings** where available, same metrics as T2.

## 5. macOS (brew) status

- `vice` 3.10 — bottled; provides x64sc/vsid with `-debugcart`, `-limitcycles`, `-console`,
  dump device and wav recorder. No reSIDfp engine (needs trunk build).
- `libsidplayfp` 3.1.2 — bottled, library only.
- `sidplayfp` CLI — no formula; build with autotools against the brew library
  (`./configure --prefix=$PWD/.tools`). Nothing was installed for this research.

## 6. Open questions

1. Does VICE 3.10 bottle start WAV recording from `-soundrecdev/-soundrecarg` alone, and does
   `-limitcycles` flush the file cleanly? Verify after install.
2. Is `addr` in the dump log a register offset or full address, and how are multi-SID chips
   encoded? Check empirically.
3. Is sidplayfp `-nl` noise deterministic when non-zero; any other randomness left with
   `--delay=0` (RAM init pattern)?
4. Per-subdirectory licence of testprogs before vendoring any PRG (ask VICE team, or keep
   fetch-at-test-time cache).
5. Build VICE trunk to get reSIDfp in x64sc so the testbench `sid-*` options run unchanged?
6. Tolerance numbers for T2 — derive empirically once both renderers are available.
