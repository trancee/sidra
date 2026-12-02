# Bundled CPU test suites

Type: grilling
Status: claimed
Blocked by: none

## Question

The user added `tests/` with three suites: Klaus Dormann's 6502 tests (GPL-3; `.a65` source, `.bin`, `.lst`), Lorenz C64 Emulator Test Suite 2.15 (public domain; 265 PRGs plus source; `branchwrap` marked corrupt) and nestest (Kevin Horton; `.nes` ROM, log and documentation; no license statement).

To decide:
- where they live and which of them are committed;
- which test files are in scope and how each is run;
- how pass or fail is detected;
- which milestone each suite gates.

Spec conflict: M1 (CPU) currently gates on Lorenz, but Lorenz needs the KERNAL, the CIAs and a cold-booted machine, which arrive in M2.
