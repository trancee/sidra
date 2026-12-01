# Fitting analog SID parameters black-box against reSIDfp

Type: grilling
Status: claimed
Blocked by: 07, 13

## Question

How are the `fitted` parameters of the SID model obtained without making T2 circular: which probe programs/signals drive the fit (filter sweeps, DAC staircases, `$D418` DC steps, combined-waveform OSC3 scans, per **SID model** and **Video standard**), which loss and optimiser, which reSIDfp settings/preset are fitted against (consistent with the pinned T2 preset), how fitting data is held out from the T2 tunes so T2 remains a real validation, how fitted values and their provenance land in the parameter registry, and how a fit is re-run reproducibly (`cargo xtask`)?
