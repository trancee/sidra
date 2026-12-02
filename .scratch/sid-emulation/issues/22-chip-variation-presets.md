# Chip variation presets: selectable 6581/8580 personalities

Type: grilling
Status: resolved
Blocked by: 

## Question

Should users be able to pick 6581/8580 chip personalities (filter curve, DAC non-linearity, combined-waveform strength), given no hardware and only reSIDfp as oracle? Options: a single fitted default only; a few presets fitted against reSIDfp's filter-curve/range settings; presets reserved for licensed measured datasets. How are presets named, exposed in API/CLI/web, tagged in the parameter registry, and verified (T2 per preset or default only)?

## Answer

Resolved by grilling (2026-12-02); every recommendation was accepted.

1. **Two independent settings**, since their fitting stages are already separate:
   - **Filter preset** per SID model: `dark`, `default` or `bright`. Each is fitted against reSIDfp, using `fcurve` for the 6581 and `frange` for the 8580, at roughly 0.2, 0.5 and 0.8. The names follow the measured cutoff after fitting, not the raw setting number.
   - **Combined-waveform strength:** `weak`, `average` or `strong`, matching reSIDfp's `-cww`/`-cwa`/`-cws`.
   
   The defaults are the pinned T2 settings (`fcurve=0.5`, `frange=0.5`, `-cwa`).
2. **Glossary:** added "Chip preset".
3. **Where users choose them:**
   - API: `config.chip_preset[chip] = { filter, combined }`.
   - CLI: `--filter [chip=]dark|default|bright` and `--combined [chip=]weak|average|strong`, repeatable like `--model`.
   - Config file: keys for both settings.
   - Web: settings dropdowns plus `window.sidra.setChipPreset(chip, {...})`.
   
   A live switch rebuilds the analog tables off the audio path and swaps them in at a buffer boundary.
4. **Parameter registry:** preset parameters are tagged `fitted` together with their oracle setting, for example `reSIDfp fcurve=0.2`. A non-default preset with any stage still tagged `placeholder` is hidden from the CLI and web until it has been fitted.
5. **Verification:** T2 gates the default preset only. Non-default presets get their fit-loss targets checked in `xtask fit --check`, plus a smoke render: no NaN, output within bounds, and the same hash on native and WASM.
6. **Measured datasets:** a licensed dataset, if one ever arrives, is added as extra named presets tagged `measured`. No work now.
7. **Choosing per tune:** always the default. There is no automatic choice from STIL or HVSC hints.
