# Reference oracles: obtaining and using VICE testprogs and reSIDfp renders

Type: research
Status: open
Blocked by:

## Question

Where and under what licences can we obtain the **Reference oracles** — VICE testprogs (CPU, CIA, VIC, SID subsets), Lorenz 6510 suite, other SID test programs — and how do they report pass/fail headlessly (e.g. writing to `$D7FF`, border colour, screen RAM)? How can reSIDfp/sidplayfp (or VICE's `-sounddev wav`) render deterministic reference WAVs or per-cycle register/output dumps for the tunes in `roms/`, and what comparison methods are used in practice to judge SID accuracy (sample-exact diff, spectral distance, envelope tracking)? Confirm what installs on macOS (brew) for this.
