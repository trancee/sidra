# SID model architecture: structure and parameterisation of the 6581/8580 model

Type: grilling
Status: open
Blocked by: 01, 04, 10, 11, 12

## Question

Given the internals catalogued in research, how is the **SID** model structured: per-cycle vs batched clocking of voices, which parts are table-driven (combined waveforms, DAC curves) vs computed, the filter modelling approach for 6581 (circuit/transistor-level model vs fitted curves) and 8580, where floating vs fixed point is used, how **SID model** differences are expressed (trait/enum/config), and at which point in the chain resampling happens?
