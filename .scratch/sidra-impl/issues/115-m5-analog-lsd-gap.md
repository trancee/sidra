# M5: steady-state analog lsd gap

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Most of the 74 `[[known]]` T2 failures (issues 87–90) miss `lsd_db` by small margins. In the latest `verify t2`:

- 30 fail on lsd only, and 27 of those by at most 1 dB.
- 18 more fail on lsd and snr.
- The median lsd excess over the gate is 0.52 dB.
- 56 of the 74 are judged against vsid; 17 against reSIDfp.

Issue 113 Result C characterised the gap as shared and steady-state, with no single waveform behind it: sidra~vsid sits 0.3–1.7 dB above reSID~reSIDfp in failing passages. Result C3 put it at about 1 dB lsd with precise alignment. Wizball is a separate cluster (issue 114).

## Approach (read-only diagnosis, branch `proto/115-analog-lsd`)

The gate's spread is reSID~reSIDfp. If sidra's chip matched reSIDfp's on identical writes, sidra~vsid would sit on that spread. So the quantity to localise is sidra's chip against reSIDfp's chip on the same write stream, with driver timing removed:

- Feed sidra's dump of a failing subtune to the fit oracle (`scripts/fit-oracle`, reSIDfp's public chip API).
- Replay the same stream into a fresh sidra chip.
- Compare the two by band, by level and by voice state.
