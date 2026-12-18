# Close the dac_dc stage's voice DC code stall

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Split from issue 93. The dac_dc stage alternates between the levels search (9-D) and the voice DC code, and the code stalls short of the truth. In `dac_dc_recovers_the_voice_dc_…` it converges 0x317 → 0x30E → 0x30C → 0x30B and holds at 65.5 dB, while the truth (0x300) holds at 103 dB. Neither more Nelder–Mead iterations nor more rounds move it, so the test's tolerance is ±0x10.

A joint search could close it: either refit the levels for each code, or fold the code into the levels' search.

## Acceptance criteria

- [ ] The recovery test finds the truth's voice DC code within a tolerance tighter than ±0x10, agreed before implementation.
- [ ] `cargo xtask fit --check` passes, with no new T2 failures.
