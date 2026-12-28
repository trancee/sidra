# C64 SID Emulation

A cycle-exact Commodore 64 emulation whose purpose is playing SID music files as faithfully as real hardware.

## Language

### Music files

**SID file**:
A container holding C64 music code plus a header describing how to run it; either a **PSID** or an **RSID**.
_Avoid_: SID ROM, tune file

**PSID**:
A **SID file** that expects a player environment to call its init and play routines; it does not rely on the real C64 boot state.

**RSID**:
A **SID file** that must run on a fully emulated, booted C64 (real KERNAL, CIA, VIC-II interrupts) and installs its own interrupt handlers.

**Tune**:
The music contained in one **SID file**.
_Avoid_: song (ambiguous with **Subtune**)

**Subtune**:
One independently selectable piece of music inside a **Tune**, chosen by number at init time.
_Avoid_: song, track

**Song length**:
The declared playing time of a **Subtune**, taken from metadata (embedded in the **Tune** or from a song-length database), never detected from the audio.
_Avoid_: duration, track length

### Hardware

**SID**:
The MOS sound chip (6581 or 8580) being emulated; never a file.

**SID model**:
The chip revision, **6581** or **8580**; they differ in filter, waveform and DAC behavior.

**Chip preset**:
A named set of analog parameters standing for one plausible real chip of a given **SID model**.
_Avoid_: personality, profile, variant

**Board**:
The C64 mainboard revision a **SID** sits on (250407 or 250425 for a 6581, 250469 for an 8580), whose analog output stage shapes that chip's sound; it follows the **SID model** unless overridden.
_Avoid_: output filter, motherboard

**Snake**:
The fixed-gate transistor across each 6581 filter integrator that stands in for a leak resistor; it conducts more as the signal swings wider, so loud notes raise a low cutoff.
_Avoid_: leak, leak resistor

**Host machine**:
The emulated C64 (6510 CPU, PLA, two CIAs, VIC-II, ROMs) that runs **Tune** code and drives one or more **SID**s.
_Avoid_: player, engine

**Video standard**:
PAL or NTSC, which fixes the system clock and VIC-II line timing of the **Host machine**.

### Verification

**Reference oracle**:
An external, trusted source of expected behavior (VICE test programs, reSIDfp renders) that our emulation is compared against; consulted, never copied.

**Verification tier**:
One level of evidence that the emulation matches hardware, from exact **Host machine** register-write timing (T0) through **Reference oracle** audio comparison (T2) to real-hardware recordings (T3).

**Power-on state**:
The contents of RAM, the `$01` port and chip registers at the moment the **Host machine** is switched on, before the KERNAL cold boot runs.

**System ROMs**:
The Commodore KERNAL, BASIC and character generator ROM images the **Host machine** needs to boot; supplied by the user, never part of `sidra`.
_Avoid_: firmware, BIOS

**PSID driver**:
The small 6502 routine our **Host machine** runs to start a PSID **Tune**: it selects the **Subtune**, calls the tune's init routine once, then calls its play routine on every timer or raster interrupt.
_Avoid_: player, stub

**Fit stimulus**:
A synthetic sequence of SID register writes, played to the **Reference oracle** and to our **SID model**, whose responses are compared to fit the model's analog parameters. Never a **Tune**.
_Avoid_: probe tune, test tune

**Fidelity**:
The user-chosen trade-off between accuracy and speed. *Full* is the verified, default setting; *Fast* evaluates the analog part of the **SID model** less often so that slow devices keep up in real time.
_Avoid_: quality, low-CPU mode

**Stem**:
The isolated audio output of one **SID** (or one voice) of a multi-chip **Tune**, before mixing and panning.
_Avoid_: track, channel
