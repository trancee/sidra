# Reference oracles: obtaining and using VICE testprogs and reSIDfp renders

Type: research
Status: resolved
Blocked by:

## Question

Where and under what licenses can we obtain the **Reference oracles** — VICE testprogs (CPU, CIA, VIC, SID subsets), Lorenz 6510 suite, other SID test programs — and how do they report pass/fail headlessly (e.g. writing to `$D7FF`, border color, screen RAM)? How can reSIDfp/sidplayfp (or VICE's `-sounddev wav`) render deterministic reference WAVs or per-cycle register/output dumps for the tunes in `roms/`, and what comparison methods are used in practice to judge SID accuracy (sample-exact diff, spectral distance, envelope tracking)? Confirm what installs on macOS (brew) for this.

## Answer

Full findings: branch `research/oracles`, file `research/oracles.md`.

- **Sources:** VICE testprogs come from SVN `svn.code.sf.net/p/vice-emu/code/testprogs` (rev 46460; not in the GitHub mirror). There is no repo-wide license. Lorenz 2.15 is public domain. The reSID tests (Dag Lem) should be treated as GPL. gpz's waveform tests have no stated license. Pin a revision and fetch into a gitignored cache rather than vendoring.
- **Headless pass/fail:** tests write `$00` (pass) or `$FF` (fail) to the debug-cart register `$D7FF`, and the emulator exits with that value. `-limitcycles n` exits with 1 when a test times out. Per-test cycle timeouts and options (`sid-old`/`sid-new`, `cia-old`/`cia-new`, `vicii-pal`/`vicii-ntsc`) are listed in `testbench/c64-testlist.in`. The border color is only for humans. Other test types: screenshot (PNG references, pepto palette), analyzer and interactive. The testbench skips analyzer and interactive tests.
- **Coverage in `c64-testlist.in`:** SID has 167 exitcode, 15 analyzer and 7 interactive tests. CIA has 189, CPU 115, general/Lorenz 324 and interrupts 39 exitcode tests. The SID tests read OSC3/ENV3 back and compare them with tables recorded on real 6581/8580 chips. That makes them hardware ground truth.
- **To run them we need:** a `$D7FF` register that sets the exit code, a cycle limit, PRG autostart (D64 mount for a few tests) and a 6581/8580 switch.
- **sidplayfp render:** `sidplayfp --residfp -mof -vpf --delay=0 -nl0 -f48000 -p16 -m -o1 -os -t60 -w out.wav tune.sid`. The power-on delay is random by default, so `--delay=0` is required for repeatable renders. For 6581 also pin `--fcurve`, `--frange` and `-cw`/`-co`. ROMs are found via `~/.local/share/sidplayfp/{kernal,basic,chargen}` or `sidplayfp.ini`.
- **VICE render:** in VICE 3.x, WAV is a recording device, so `-sounddev wav` is wrong. Use `vsid -console -sounddev dummy -soundrecdev wav -soundrecarg out.wav -sidenginemodel 256|257 -tune 1 -limitcycles N`.
- **Cycle-level register log:** `-sounddev dump -soundarg f` writes one `"<delta_cycles> <addr> <value>"` line per SID write. That gives a Host-machine timing oracle that doesn't depend on any analog model.
- **reSIDfp inside VICE:** `-sidenginemodel 2048`/`2049` exists only in VICE trunk. Brew's 3.10 has reSID only.
- **Comparison methods:** in practice people use exact digital readback, exit-code suites and screenshots. I found no published standard for scoring audio. Proposed tiers:
  - T0: exact match of the register-write stream against the VICE dump.
  - T1: the SID exitcode tests pass.
  - T2: audio against reSIDfp. Sample-exact comparison is only useful for self-regression. Otherwise align by cross-correlation, then measure SNR, STFT log-spectral distance and per-voice envelopes using `-u` stems.
  - T3: real-hardware recordings.
- **brew:** `vice` 3.10 and `libsidplayfp` 3.1.2 (library only) are both bottled. There is no `sidplayfp` CLI formula, so it has to be built locally against the library. Nothing was installed.
- **Open questions:**
  - Does 3.10 record WAV from the command line alone, and does `-limitcycles` flush the file?
  - What is the `addr` format in the dump log, including for multi-SID?
  - Is there leftover randomness (noise, RAM init) in sidplayfp renders?
  - What is the license of each testprogs directory?
  - Should we build VICE trunk to get reSIDfp?
  - What T2 tolerances should we use?

**Amendment (2026-12-02):** superseded by [Calibrating T2 audio tolerances](13-calibrating-t2-audio-tolerances.md). With VICE 3.10, `-soundrecdev wav` writes only a header. WAV output needs `-sounddev wav -soundarg out.wav` and runs in real time.
