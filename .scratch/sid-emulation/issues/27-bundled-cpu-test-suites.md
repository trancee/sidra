# Bundled CPU test suites

Type: grilling
Status: resolved
Blocked by: none

## Question

The user added `tests/` with three suites: Klaus Dormann's 6502 tests (GPL-3; `.a65` source, `.bin`, `.lst`), Lorenz C64 Emulator Test Suite 2.15 (public domain; 265 PRGs plus source; `branchwrap` marked corrupt) and nestest (Kevin Horton; `.nes` ROM, log and documentation; no license statement).

To decide:
- where they live and which of them are committed;
- which test files are in scope and how each is run;
- how pass or fail is detected;
- which milestone each suite gates.

Spec conflict: M1 (CPU) currently gates on Lorenz, but Lorenz needs the KERNAL, the CIAs and a cold-booted machine, which arrive in M2.

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted.

1. **Location.** The suites now live in `verification/suites/`, and every suite is recorded in [`verification/suites.toml`](../../../verification/suites.toml) with its source, license, scope and gate.
   - Dormann (GPL-3, with `license.txt`) and Lorenz 2.15 (public domain) are committed as test data. They aren't linked into sidra code, so no Constitution change is needed.
   - nestest has no license statement, so it is fetched by SHA-256 into `.cache/suites/nestest/`.
2. **Dormann.** `6502_functional_test`, `6502_decimal_test` (checking only the flags NMOS defines) and `6502_interrupt_test` (with a harness IRQ/NMI feedback port) run on a bare flat-64K bus. A test passes when the PC traps at the success label from the `.lst`; any other self-loop fails. `65C02_extended_opcodes_test` is excluded.
3. **nestest.** It runs in automation mode: the PRG is mapped at `$8000` and `$C000`, and execution starts at `$C000`. Every step is compared with `nestest.log`, including the illegal opcodes.
   - The pinned public log has `CYC` and `PPU` columns, which the user's copy lacked (CRLF, no `CYC`).
   - So the comparison checks the cycle count as well as PC, A, X, Y, P and SP.
4. **Gates.** M1 gates on Dormann and nestest. Lorenz moves to M2, together with the VICE CPU, CIA and interrupt testprogs.
5. **Lorenz harness.** After a cold boot, each PRG runs individually with the caller's ROMs (from a gitignored path).
   - **Pass:** the KERNAL `LOAD` trap at `$FFD5` fires.
   - **Fail:** the test waits for a key at `$FFE4` or hits the cycle limit.
   - **Diagnostics:** `CHROUT` (`$FFD2`) output is captured.
6. **Exemptions.** T1 means 100% of the rest. Exemptions go in the committed T1 exclusion file, with a reason and the user's approval. `branchwrap` is the first ("corrupt in the 2.15 distribution").

**Amendment (2026-12-02):**
- **Correction to item 5:** Lorenz uses the normal ROM directory lookup, which defaults to the tracked `files/ROM/`, not a gitignored path.
- **Item 7 (accepted):** `verification/suites.toml` is the only T1 exclusion record, and it includes a `[vice-testprogs]` entry for the D64-only tests (they are still pinned in `oracles.toml`). Each entry needs a reason. Out-of-scope entries (such as the 65C02 test) are approved by the scope decision itself. Exemptions of in-scope tests (such as `branchwrap`) need the user's explicit approval each time.
