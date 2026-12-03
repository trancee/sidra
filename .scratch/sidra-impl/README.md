# sidra implementation backlog

Generated from the approved [hand-off spec](../sid-emulation/spec.md) per [Spec-to-tickets slicing](../sid-emulation/issues/23-spec-to-tickets-slicing.md) and its amendments. Tracker conventions are in [`AGENTS.md`](../../AGENTS.md) ("Issue tracker").

## Order

- M0 → M1 → M2 → M3 → M4 → M5 run strictly in sequence: the entry slices of each milestone are blocked by the previous milestone issue.
- After M5, M6, M7 and M8 may run in parallel.
- M9 starts after M6.
- A few slices also depend on an issue in a parallel milestone; their `Blocked by:` line says so (see "Cross-milestone dependencies" below).
- Each milestone issue is blocked by all of its slices and is closed by its gate (spec §5).

## Picking the next issue

1. Take an issue with `Status: open` whose `Blocked by:` issues are all `Status: resolved`.
2. Prefer the lowest-numbered one; take `ready-for-agent` issues as an agent, and leave `ready-for-human` ones to the user.
3. Set `Status: claimed`, build it test-first with the `tdd` skill on a feature branch (Constitution G1), and set `Status: resolved` with a short resolution note when every acceptance criterion holds.
4. When all slices of a milestone are resolved, run its gate; the milestone issue is resolved only when the gate passes.
5. If a slice finds an in-scope T1 test that needs an exemption, record it in `verification/suites.toml` and open a `ready-for-human` approval issue like [25-m2-approve-exemptions.md](issues/25-m2-approve-exemptions.md).

Statuses: `open`, `claimed`, `resolved`. Labels: `ready-for-agent`, `ready-for-human` (plus `needs-triage`, `needs-info`, `wontfix` when needed).

## Cross-milestone dependencies

These follow from the spec but cut across the stated ordering:

- [70-m8-gates.md](issues/70-m8-gates.md) needs RSID start-up from M7 ([61-m7-rsid.md](issues/61-m7-rsid.md)), because Analoque is a 2SID RSID.
- [76-m9-page.md](issues/76-m9-page.md) needs the presets from M7 ([64-m7-presets.md](issues/64-m7-presets.md)) for its preset dropdowns.
- [78-m9-budget.md](issues/78-m9-budget.md) needs multi-SID from M8 ([67-m8-multi-sid.md](issues/67-m8-multi-sid.md)) for the 3-SID budget.

## Milestones

### M0: Workspace, xtask and oracle tooling

| Issue | Title | Type | Label |
|---|---|---|---|
| [01-m0-milestone](issues/01-m0-milestone.md) | M0: Workspace, xtask and oracle tooling | milestone | ready-for-agent |
| [02-m0-workspace](issues/02-m0-workspace.md) | Set up the Cargo workspace and toolchain pin | slice | ready-for-agent |
| [03-m0-quality-gate](issues/03-m0-quality-gate.md) | Add the fmt, clippy and coverage job | slice | ready-for-agent |
| [04-m0-oracles-toml](issues/04-m0-oracles-toml.md) | Pin the oracles in verification/oracles.toml and verify them in the installer | slice | ready-for-agent |
| [05-m0-vice-testprogs](issues/05-m0-vice-testprogs.md) | Build VICE from a pinned tarball and fetch the pinned testprogs and nestest | slice | ready-for-agent |
| [06-m0-rerun-tolerance](issues/06-m0-rerun-tolerance.md) | Reproduce the T2 spread baselines and record the rerun tolerance | slice | ready-for-agent |
| [07-m0-format-copies](issues/07-m0-format-copies.md) | Pin the Songlengths.md5 and VICE dump format copies in docs/ | slice | ready-for-agent |
| [08-m0-verify-skeleton](issues/08-m0-verify-skeleton.md) | Add the cargo xtask verify skeleton | slice | ready-for-agent |

### M1: 6510 CPU including illegal opcodes

| Issue | Title | Type | Label |
|---|---|---|---|
| [09-m1-milestone](issues/09-m1-milestone.md) | M1: 6510 CPU including illegal opcodes | milestone | ready-for-agent |
| [10-m1-cpu-core](issues/10-m1-cpu-core.md) | Build the per-cycle 6510 core with legal load, store and ALU opcodes | slice | ready-for-agent |
| [11-m1-cpu-control](issues/11-m1-cpu-control.md) | Add the RMW, stack, branch, jump and decimal-mode opcodes | slice | ready-for-agent |
| [12-m1-cpu-illegal](issues/12-m1-cpu-illegal.md) | Implement every illegal opcode, including the RDY-sensitive ones | slice | ready-for-agent |
| [13-m1-cpu-interrupts](issues/13-m1-cpu-interrupts.md) | Implement IRQ, NMI, BRK and RDY timing | slice | ready-for-agent |
| [14-m1-dormann](issues/14-m1-dormann.md) | Run the Dormann suites on a bare 64K bus | slice | ready-for-agent |
| [15-m1-nestest](issues/15-m1-nestest.md) | Run nestest with a register and cycle trace | slice | ready-for-agent |

### M2: Bus, PLA, CIAs, VIC timing and cold boot

| Issue | Title | Type | Label |
|---|---|---|---|
| [16-m2-milestone](issues/16-m2-milestone.md) | M2: Bus, PLA, CIAs, VIC timing and cold boot | milestone | ready-for-agent |
| [17-m2-machine-scheduler](issues/17-m2-machine-scheduler.md) | Build the machine scheduler, signal lines, cycle counter and observer | slice | ready-for-agent |
| [18-m2-bus-pla](issues/18-m2-bus-pla.md) | Add the bus, PLA banking, the $01 port and I/O dispatch | slice | ready-for-agent |
| [19-m2-cia-timers](issues/19-m2-cia-timers.md) | Implement the CIA timers, ICR and interrupt outputs | slice | ready-for-agent |
| [20-m2-cia-races](issues/20-m2-cia-races.md) | Add the CIA ICR/timer-B races and NMI acknowledge timing | slice | ready-for-agent |
| [21-m2-vic-timing](issues/21-m2-vic-timing.md) | Implement headless VIC-II timing | slice | ready-for-agent |
| [22-m2-cold-boot](issues/22-m2-cold-boot.md) | Add the power-on state, KERNAL cold boot and post-boot snapshot | slice | ready-for-agent |
| [23-m2-lorenz](issues/23-m2-lorenz.md) | Run the Lorenz suite with LOAD and GETIN traps | slice | ready-for-agent |
| [24-m2-vice-testprogs](issues/24-m2-vice-testprogs.md) | Add the VICE testprog runner and sidra test | slice | ready-for-agent |
| [81-m2-cia-tod](issues/81-m2-cia-tod.md) | Model the CIA time-of-day clock | slice | ready-for-agent |
| [82-m2-cia-serial-port](issues/82-m2-cia-serial-port.md) | Model the CIA serial shift register | slice | ready-for-agent |
| [83-m2-unstable-stores](issues/83-m2-unstable-stores.md) | Model SHA/SHS/SHX/SHY and ANE under DMA | slice | ready-for-agent |
| [84-m2-testprog-stragglers](issues/84-m2-testprog-stragglers.md) | Fix the remaining CIA and interrupt testprogs | slice | ready-for-agent |
| [25-m2-approve-exemptions](issues/25-m2-approve-exemptions.md) | Approve any in-scope T1 exemptions found in M2 | slice | ready-for-human |

### M3: PSID driver and sidra dump

| Issue | Title | Type | Label |
|---|---|---|---|
| [26-m3-milestone](issues/26-m3-milestone.md) | M3: PSID driver and sidra dump | milestone | ready-for-agent |
| [27-m3-sidfile-header](issues/27-m3-sidfile-header.md) | Parse PSID v1–v4 and RSID headers | slice | ready-for-agent |
| [28-m3-sidfile-v5](issues/28-m3-sidfile-v5.md) | Parse the v5 header extensions | slice | ready-for-agent |
| [29-m3-psid-driver](issues/29-m3-psid-driver.md) | Write the clean-room PSID driver | slice | ready-for-agent |
| [30-m3-tune-loading](issues/30-m3-tune-loading.md) | Load PSID tunes into the booted machine and switch subtunes | slice | ready-for-agent |
| [31-m3-dump](issues/31-m3-dump.md) | Add sidra dump with a versioned format | slice | ready-for-agent |
| [32-m3-t0-harness](issues/32-m3-t0-harness.md) | Add the T0 harness and the exemptions file | slice | ready-for-agent |

### M4: SID digital part

| Issue | Title | Type | Label |
|---|---|---|---|
| [33-m4-milestone](issues/33-m4-milestone.md) | M4: SID digital part | milestone | ready-for-agent |
| [34-m4-oscillator](issues/34-m4-oscillator.md) | Implement the SID oscillators, sync, ring modulation and basic waveforms | slice | ready-for-agent |
| [35-m4-noise-combined](issues/35-m4-noise-combined.md) | Implement noise and combined waveforms | slice | ready-for-agent |
| [36-m4-envelope](issues/36-m4-envelope.md) | Implement the ADSR envelope generator | slice | ready-for-agent |
| [37-m4-readback](issues/37-m4-readback.md) | Add register writes and OSC3, ENV3, POT and open-bus reads | slice | ready-for-agent |
| [38-m4-t1-sid](issues/38-m4-t1-sid.md) | Run the VICE SID testprogs for the 6581 | slice | ready-for-agent |

### M5: 6581 analog part, fit pipeline and offline render

| Issue | Title | Type | Label |
|---|---|---|---|
| [39-m5-milestone](issues/39-m5-milestone.md) | M5: 6581 analog part, fit pipeline and offline render | milestone | ready-for-agent |
| [40-m5-fit-targets](issues/40-m5-fit-targets.md) | Set the numeric fit-stage targets from the T2 spread | slice | ready-for-agent |
| [41-m5-det-math](issues/41-m5-det-math.md) | Add deterministic math and the parameter registry | slice | ready-for-agent |
| [42-m5-dac-mixer](issues/42-m5-dac-mixer.md) | Build the 6581 DAC tables, mixer and volume | slice | ready-for-agent |
| [43-m5-filter-6581](issues/43-m5-filter-6581.md) | Build the 6581 filter | slice | ready-for-agent |
| [44-m5-board](issues/44-m5-board.md) | Add the board stage | slice | ready-for-agent |
| [45-m5-fit-harness](issues/45-m5-fit-harness.md) | Build the fit oracle harness and the fit stimuli | slice | ready-for-agent |
| [46-m5-fit-pipeline](issues/46-m5-fit-pipeline.md) | Implement cargo xtask fit for the 6581 | slice | ready-for-agent |
| [47-m5-resampler](issues/47-m5-resampler.md) | Build the two-stage resampler | slice | ready-for-agent |
| [48-m5-player-render](issues/48-m5-player-render.md) | Add the Player API, WAV writer and basic sidra render | slice | ready-for-agent |
| [49-m5-t2-harness](issues/49-m5-t2-harness.md) | Add the T2 harness and gate the 6581 PSID baseline | slice | ready-for-agent |

### M6: Real-time play, info, song lengths and the rest of the CLI

| Issue | Title | Type | Label |
|---|---|---|---|
| [50-m6-milestone](issues/50-m6-milestone.md) | M6: Real-time play, info, song lengths and the rest of the CLI | milestone | ready-for-agent |
| [51-m6-render-flags](issues/51-m6-render-flags.md) | Complete the sidra render flags | slice | ready-for-agent |
| [52-m6-config](issues/52-m6-config.md) | Add the config file, ROM lookup and precedence | slice | ready-for-agent |
| [53-m6-songlengths](issues/53-m6-songlengths.md) | Implement song-length lookup | slice | ready-for-agent |
| [54-m6-info](issues/54-m6-info.md) | Add sidra info with a versioned JSON schema | slice | ready-for-agent |
| [55-m6-realtime](issues/55-m6-realtime.md) | Add real-time playback and sidra devices | slice | ready-for-agent |
| [56-m6-play-ui](issues/56-m6-play-ui.md) | Add the play keys, display, seeking and subtune advance | slice | ready-for-agent |
| [57-m6-fidelity-fast](issues/57-m6-fidelity-fast.md) | Implement Fidelity::Fast | slice | ready-for-agent |
| [58-m6-fast-bound](issues/58-m6-fast-bound.md) | Measure and set the Fast-mode T2 bound | slice | ready-for-agent |
| [59-m6-perf](issues/59-m6-perf.md) | Add retained benchmarks and the 1-SID native budget | slice | ready-for-agent |

### M7: RSID, 8580 and Chip presets

| Issue | Title | Type | Label |
|---|---|---|---|
| [60-m7-milestone](issues/60-m7-milestone.md) | M7: RSID, 8580 and Chip presets | milestone | ready-for-agent |
| [61-m7-rsid](issues/61-m7-rsid.md) | Start RSID tunes, including BASIC-flag tunes | slice | ready-for-agent |
| [62-m7-8580-digital](issues/62-m7-8580-digital.md) | Finish the 8580 digital differences and its T1 SID tests | slice | ready-for-agent |
| [63-m7-8580-analog](issues/63-m7-8580-analog.md) | Build the 8580 analog part and fit it | slice | ready-for-agent |
| [64-m7-presets](issues/64-m7-presets.md) | Fit and expose the Chip presets | slice | ready-for-agent |
| [65-m7-gates](issues/65-m7-gates.md) | Gate RSID and 8580 in T0 and T2 | slice | ready-for-agent |

### M8: Multi-SID panning, stems and v5

| Issue | Title | Type | Label |
|---|---|---|---|
| [66-m8-milestone](issues/66-m8-milestone.md) | M8: Multi-SID panning, stems and v5 | milestone | ready-for-agent |
| [67-m8-multi-sid](issues/67-m8-multi-sid.md) | Clock and mix multiple SIDs | slice | ready-for-agent |
| [68-m8-panning](issues/68-m8-panning.md) | Implement v5 panning and mono | slice | ready-for-agent |
| [69-m8-stems](issues/69-m8-stems.md) | Expose stems in the API and sidra render --stems | slice | ready-for-agent |
| [70-m8-gates](issues/70-m8-gates.md) | Gate multi-SID in T0 and T2 | slice | ready-for-agent |
| [71-m8-perf](issues/71-m8-perf.md) | Reach the 3-SID native budget | slice | ready-for-agent |

### M9: WASM, AudioWorklet and window.sidra

| Issue | Title | Type | Label |
|---|---|---|---|
| [72-m9-milestone](issues/72-m9-milestone.md) | M9: WASM, AudioWorklet and window.sidra | milestone | ready-for-agent |
| [73-m9-wasm-exports](issues/73-m9-wasm-exports.md) | Export sidra-player to WASM and compare hashes | slice | ready-for-agent |
| [74-m9-worklet](issues/74-m9-worklet.md) | Run the core inside an AudioWorkletProcessor | slice | ready-for-agent |
| [75-m9-window-api](issues/75-m9-window-api.md) | Add the main-thread wrapper and window.sidra | slice | ready-for-agent |
| [76-m9-page](issues/76-m9-page.md) | Build the minimum web page | slice | ready-for-agent |
| [77-m9-smoke](issues/77-m9-smoke.md) | Add the headless Chrome smoke test to verify | slice | ready-for-agent |
| [78-m9-budget](issues/78-m9-budget.md) | Measure the worklet budget in a throttled Worker | slice | ready-for-agent |
| [79-m9-manual-checks](issues/79-m9-manual-checks.md) | Run the manual worklet and browser checks | slice | ready-for-human |

### Backlog (not gated)

| Issue | Title | Type | Label |
|---|---|---|---|
| [80-backlog-genuine-v5](issues/80-backlog-genuine-v5.md) | Replace the derived v5 test file with a genuine HVSC v5 tune | slice | ready-for-human |
