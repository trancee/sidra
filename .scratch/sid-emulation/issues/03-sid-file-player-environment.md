# SID file player environment: how PSID and RSID tunes are set up and driven

Type: research
Status: open
Blocked by:

## Question

Exactly how must the **Host machine** be prepared and driven for each kind of **SID file**, per `docs/SID_file_format.txt` and the conventions real players follow? Cover: PSID load/init/play calling convention, speed flags (VBI vs CIA 60 Hz, per-**Subtune** bits, the 32-subtune wrap), what the PSID driver code looks like and where it lives (relocation info, free pages), bank switching expectations (`$01` from load address), RSID boot (KERNAL reset, `$0315/$0314`, init via BASIC `SYS`, BASIC flag tunes), multi-SID addresses in v3/v4 headers, PAL/NTSC/model flags and fallbacks, and how the six tunes in `roms/` exercise these (RoboCop is RSID, Wizball is CIA-timed).
