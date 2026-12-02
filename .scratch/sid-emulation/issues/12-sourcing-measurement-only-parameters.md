# Sourcing measurement-only SID parameters under the clean-room rule

Type: grilling
Status: resolved
Blocked by: 11

## Question

Given that no license-clear data exists for 6581 filter distortion/DC transfer, the 8580 filter, filtered-output polarity, the ~16 Hz output high-pass and full combined-waveform sets, how do we source them: build our own capture rig and publish CC0 measurements, fit parameters black-box against **Reference oracle** renders (and is that still clean-room under ADR 0001?), use CERN-OHL-S/unlicensed datasets with permission, or relax ADR 0001 (GPL license)? Which parameters may ship as provisional placeholders, and how does that change the acceptance bar?

## Answer

Decided with the user (grilling, 2026-12-01, two rounds).

- **No hardware:** the user has no real C64/SID or capture gear and won't acquire any; no capture rig.
- **Facts from GPL projects:** hardware figures quoted in READMEs/tickets of GPL projects (e.g. VICE testprogs) are usable facts with citation; files and code are never copied. ADR 0001 amended.
- **Analog parameters** (6581 distortion/DC transfer, 8580 filter, output polarity, ~16 Hz high-pass): model *structure* comes from die/schematic analysis; only numeric parameters are fitted black-box against **Reference oracle** output (reSIDfp rendered audio and OSC3/ENV3 readback), never by reading reSIDfp source. ADR 0001 amended to permit this.
- **Combined waveforms:** die-justified model (waveform AND + neighbor-bit pull-down, parameterized per **SID model**) fitted black-box to oracle OSC3 readback; replaced by real-chip dumps if [Requesting licenses for existing SID measurement datasets](16-requesting-dataset-licenses.md) succeeds.
- **Parameter registry:** every model parameter carries a provenance tag — `die` / `measured` / `fact` / `fitted` / `placeholder` — plus its source, in one registry; provisional values are allowed in v1 but visible.
- **Accuracy claim in the spec:** digital and timing behavior is hardware-accurate (backed by VICE real-hardware tests, T0/T1); analog behavior matches reSIDfp within T2 tolerance and is not hardware-verified.
- **T3** (real-hardware recording comparison) is ruled out of scope: no hardware and no license-clear recordings.

Basis: [SID measurement data](11-sid-measurement-data-sources.md), [SID chip internals](01-sid-chip-internals.md).

**Amendment (2026-12-02):** the provenance tag `fact` is renamed `documented`; see [Spec consistency follow-ups](26-spec-consistency-follow-ups.md).
