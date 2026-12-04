# PSID driver timing contract: the calling details the spec leaves open

Type: grilling
Status: resolved
Blocked by:

## Question

Given a cold-booted **Host machine** and the cycle-stepped scheduler, what exactly does our PSID driver do, cycle for cycle, so that T0 matches VICE vsid: where the driver code lives (the undefined "driver ranges", `startPage`/`pageLength` handling, `$0314` vs RAM `$FFFE` vectors), the I flag and `$01` value during init, how long init may run and what happens if it never returns, the raster line/cycle at which VBI play calls are triggered and the CIA1 TA setup for CIA tunes, IRQ acknowledge order, how **Subtune** changes reset the machine, and how far we follow VICE vsid behavior where it diverges from the HVSC spec? Also whether to adopt the HVSC v5 spec (`docs/SID_file_format.txt` replacement) as normative.

## Answer

Grilled 2026-12-01; all recommendations accepted.

1. **Normative spec:** HVSC SID file format v5 (2026-10-09). A copy goes in `docs/` with its source URL, and `docs/SID_file_format.txt` is marked superseded. multiSidConfig is supported; v5's embedded song lengths are parsed and stripped.
2. **Clean-room driver:** our own driver; VICE's driver bytes are never copied. T0 equality means:
   - the same (register, value) sequence;
   - exact cycle gaps within each play call;
   - one constant cycle offset per subtune allowed for when calls start.
3. **Placement:** the driver is about one page of real 6502 code.
   - It goes in a free page from `startPage`/`pageLength`.
   - If `startPage` = 0, use the highest free page in `$0400–$CFFF` outside the image.
   - If `startPage` = `$FF`, use page `$0400` and log a warning.
4. **Vectors:** both `$0314/5` and RAM `$FFFE/F` point to the driver's IRQ handler; NMI (`$0318`, `$FFFA`) points to an RTI. The handler:
   - saves the registers;
   - acknowledges the source before play;
   - sets `$01` for the play address;
   - calls `JSR play`;
   - restores everything and returns with RTI.
5. **Init:** called with SEI, A = song−1, X = Y = 0, and the stack as the boot left it. `$01` is set from the init address, and pending IRQs are acknowledged first.
6. **Init that never returns:** there is no timeout. Play IRQs are armed only after init returns. Output still renders whatever init produces, such as digis. A diagnostic is logged if init is still running after 1 s of emulated time. If play = 0, the tune's own IRQ setup is left alone.
7. **Triggers:**
   - VBI: VIC raster IRQ on line 0.
   - CIA: CIA1 timer A in continuous mode with latch `$4025` (PAL) or `$4295` (NTSC), acknowledged by reading `$DC0D`.
   - Speed-bit index and cross-standard substitution follow v5.
8. **Changing subtune:** each change is a full cold boot, implemented as a deterministic restore of a snapshot taken after the KERNAL boot. It is bit-identical to a real boot.
9. **psidSpecific:** its speed and clock semantics are implemented. PlaySID's extended digi registers (`$D41D` and up) are out of scope.
10. **Spec vs VICE:** where VICE vsid differs from the spec, the spec wins, and each affected tune is listed as a T0 exemption.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.

**Amendment (2026-12-03):** the user approved following HVSC v5 (as `vsid` does) on points 4–6, during the T0 harness work ([issue 32](../../sidra-impl/issues/32-m3-t0-harness.md)). The handler saves `$01`, acknowledges, sets `$01` and calls play with A = `$01`. The play interrupt is armed before init, not after it. Init runs with SP = `$FF` at `vsid`'s frame position. Spec §3.7 has the details and the measured timing.
