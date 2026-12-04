# Build the 6581 DAC tables, mixer and volume

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [41-m5-det-math.md](41-m5-det-math.md)

## What

Build the per-model waveform and envelope DAC tables from the die R/2R ratios (6581 ≈ R/2.02R, non-monotonic, +5 V leakage), once per chip at construction. Add the mixer and the `$D418` volume, evaluated every cycle at `Fidelity::Full`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] DAC tables are built from registry values with `die` tags and are non-monotonic where the ratio says so (tests).
- [x] Tables are built at construction, never on the per-cycle path.
- [x] Analog state is `f64` and output `f32`.
- [x] The DAC zero level matches the cited `zerolevel` value.

## Resolution

- **Ladder model (die).** The ttlworks 6581 analog schematic on the SID_schematics wiki, drawn from the 6581R2 die, shows both 6581 ladders **open at the LSB end**, with no 2R leg to ground.
  - Waveform ladder: 14.844k / 29.772k plus a ~216.6 Ω driver.
  - Envelope ladder: 18.82k / 37.73k plus a ~295.6 Ω driver.
  - `sidra_sid::dac::table` folds a Thévenin equivalent from the LSB end and normalises the result to 0..1. The values are registry `dac.wave` and `dac.env` (`Die`).
  - The open end gives non-monotonic steps at every carry. The worst are −13.7 LSB at 0x7FF→0x800 and −0.85 LSB at 0x7F→0x80. These match an independent nodal solve.
  - The waveform ladder's Ry pull-up (37.44k to +12 V) only offsets and scales the output linearly, so it is dropped in normalised units.
- **8580.** Ratios R/1.986R and R/1.979R, with the ladders assumed terminated, so they are monotonic. Tagged `Placeholder` until issue 63. The envelope ladder's 105.36k to the 4.759 V virtual ground is not modelled yet.
- **Zero level.** Registry `voice_dc` = 0x380 (`Documented`, VICE SID/zerolevel). A voice outputs Z + (W[wave] − Z)·E[env] with Z = W[0x380], so a silent voice sits at the 0x380 level. The test replays zerolevel1/zerolevel2. The 8580 uses 0x800 as a `Placeholder`.
- **Mixer and volume.** `Sid::output() -> f32` is mixed every cycle in `clock()`: vol/15 · Σ voices, and 3OFF drops voice 3. Volume writes step the voices' DC level (`$D418` digis). The DC stays in the signal until the board stage (issue 44).
- **Deferred.** Filter routing ($D417) and 3OFF's filtered-voice exception go to issue 43. The non-linear mixer op-amp goes to issues 43/44.
- **Construction.** The tables are `Sid` fields built in `with_params`; `clock()` only indexes them. Analog values are `f64`; the output is `f32`.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)
