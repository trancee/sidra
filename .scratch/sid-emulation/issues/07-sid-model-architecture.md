# SID model architecture: structure and parameterisation of the 6581/8580 model

Type: grilling
Status: resolved
Blocked by: 01, 04, 10, 11, 12

## Question

Given the internals catalogued in research, how is the **SID** model structured: per-cycle vs batched clocking of voices, which parts are table-driven (combined waveforms, DAC curves) vs computed, the filter modelling approach for 6581 (circuit/transistor-level model vs fitted curves) and 8580, where floating vs fixed point is used, how **SID model** differences are expressed (trait/enum/config), and at which point in the chain resampling happens?

## Answer

Decided with the user (grilling, 2026-12-01). All recommendations accepted.

- **Digital clocking:** during catch-up the digital part (oscillators, noise LFSR, ADSR rate/exponential counters, sync/ring, test bit, LFSR writeback) is clocked every φ2 cycle; a multi-cycle fast path is only a possible later optimisation.
- **Analog rate:** waveform DACs, mixer, filter and volume are evaluated every cycle (~1 MHz) before the ÷8 decimation stage in `sidra-player`.
- **Tables:** non-linear curves are tables built once per chip at construction using our own exp/tanh implementations (ADR 0002): waveform/envelope DACs per **SID model** from die R/2R ratios, combined waveforms from the parameterised pull-down model, 6581 op-amp/VCR transfer and FC DAC. The per-cycle path is lookups plus plain arithmetic.
- **6581 filter:** die-structured circuit model — state-variable filter whose integrators are NMOS inverter op-amps + VCR, solved per cycle via tables, with `fitted` parameters.
- **8580 filter:** near-linear state-variable filter with op-amp saturation; cutoff from the 12-bit FC DAC scaled by the φ2 clock (PAL/NTSC shift); resonance from the 8-switch network.
- **Numerics:** digital state in integers, analog state in `f64`, output `f32`.
- **Model selection:** one `Sid` struct; **SID model** is a runtime enum selecting table sets, with `match` in the filter step (static dispatch, no trait objects).
- **Board stage:** the external C64 output stage (10 kΩ/1 nF low-pass, DC-blocking high-pass, emitter follower) is a separate per-chip stage in `sidra-sid`; board type follows the model by default (6581 → 250407/250425, 8580 → 250469), overridable; multi-SID mixing happens after the board stages in `sidra-player`.
- **Parameter registry:** Rust const data in `sidra-sid`, one struct per model/board, each value with provenance tag + source; `cargo xtask fit` regenerates the `fitted` entries by writing that file. No runtime parsing.
- **EXT IN:** grounded; no 8580 digiboost option in v1.

Basis: [SID chip internals](01-sid-chip-internals.md), [Rust audio stack and resampling](04-rust-audio-and-resampling.md), [Implementation language](10-implementation-language-for-wasm.md), [SID measurement data](11-sid-measurement-data-sources.md), [Sourcing measurement-only SID parameters](12-sourcing-measurement-only-parameters.md).
