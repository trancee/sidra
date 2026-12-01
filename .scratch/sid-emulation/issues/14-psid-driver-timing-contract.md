# PSID driver timing contract: the calling details the spec leaves open

Type: grilling
Status: claimed
Blocked by:

## Question

Given a cold-booted **Host machine** and the cycle-stepped scheduler, what exactly does our PSID driver do, cycle for cycle, so that T0 matches VICE vsid: where the driver code lives (the undefined "driver ranges", `startPage`/`pageLength` handling, `$0314` vs RAM `$FFFE` vectors), the I flag and `$01` value during init, how long init may run and what happens if it never returns, the raster line/cycle at which VBI play calls are triggered and the CIA1 TA setup for CIA tunes, IRQ acknowledge order, how **Subtune** changes reset the machine, and how far we follow VICE vsid behaviour where it diverges from the HVSC spec? Also whether to adopt the HVSC v5 spec (`docs/SID_file_format.txt` replacement) as normative.
