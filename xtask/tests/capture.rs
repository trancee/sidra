//! Fit stimuli and oracle captures (spec §3.10, issue 17).

use sidra_sid::Model;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use xtask::fit::{Command, Group, NTSC, PAL, Stimulus, capture, stimuli};

const MODELS: [Model; 2] = [Model::Mos6581, Model::Mos8580];

/// The register file each `Clock` span of `stimulus` runs with.
fn spans(stimulus: &Stimulus) -> Vec<[u8; 32]> {
    let mut regs = [0u8; 32];
    let mut out = Vec::new();
    for command in &stimulus.commands {
        match *command {
            Command::Write(reg, value) => regs[usize::from(reg)] = value,
            Command::Clock(_) => out.push(regs),
        }
    }
    out
}

fn group(model: Model, clock: u32, group: Group) -> Stimulus {
    stimuli(model, clock)
        .into_iter()
        .find(|s| s.group == group)
        .unwrap_or_else(|| panic!("{model:?} {clock}: no {group:?} stimulus"))
}

#[test]
fn every_group_is_generated_for_both_models_and_clocks() {
    for model in MODELS {
        for clock in [PAL, NTSC] {
            let groups: Vec<Group> = stimuli(model, clock).iter().map(|s| s.group).collect();

            assert_eq!(groups, Group::ALL, "{model:?} {clock}");
        }
    }
}

#[test]
fn no_stimulus_writes_a_register_twice_in_one_cycle() {
    // A CPU writes at most once a cycle; the oracle acts on each write at once, but the chip
    // only sees the last, so a gate toggled within one cycle would split the two.
    for model in MODELS {
        for clock in [PAL, NTSC] {
            for stimulus in stimuli(model, clock) {
                let mut written = BTreeSet::new();
                for command in &stimulus.commands {
                    match *command {
                        Command::Write(reg, _) => assert!(
                            written.insert(reg),
                            "{model:?} {clock} {:?}: ${reg:02X} twice",
                            stimulus.group
                        ),
                        Command::Clock(_) => written.clear(),
                    }
                }
            }
        }
    }
}

#[test]
fn the_filter_sweep_covers_fc_0_and_2047_at_every_resonance_in_every_mode() {
    for model in MODELS {
        let seen: BTreeSet<(u16, u8, u8)> = spans(&group(model, PAL, Group::Filter))
            .iter()
            .map(|r| {
                let fc = u16::from(r[0x15] & 7) | u16::from(r[0x16]) << 3;
                (fc, r[0x17] >> 4, r[0x18] & 0x70)
            })
            .collect();

        for fc in [0, 2047] {
            for res in 0..16 {
                for mode in [0x10, 0x20, 0x40] {
                    assert!(
                        seen.contains(&(fc, res, mode)),
                        "{model:?} {fc} {res} {mode:#x}"
                    );
                }
            }
        }
    }
}

/// Settings under FC 256 run long enough for about four averaged 8192-cycle Welch segments,
/// which resolve resonances under the 2048-cycle segments' first bin (issue 108).
#[test]
fn the_filter_sweep_holds_each_cutoff_under_256_for_40_ms() {
    for model in MODELS {
        for clock in [PAL, NTSC] {
            let stimulus = group(model, clock, Group::Filter);
            let low: Vec<_> = stimulus
                .segments()
                .into_iter()
                .skip(1)
                .filter(|s| (u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3) < 256)
                .collect();

            assert!(!low.is_empty(), "{model:?} {clock}");
            for s in low {
                assert!(
                    s.len as u64 >= u64::from(clock) * 40 / 1000,
                    "{model:?} {clock}: {} cycles at {:02x?}",
                    s.len,
                    &s.regs[0x15..]
                );
            }
        }
    }
}

/// The filter loss removes one level offset per reference, so the 6581's filter sweep also runs
/// voice 1 direct at each of its sustain levels, against which the filtered level is held
/// (issue 95).
#[test]
fn the_6581_filter_sweep_runs_voice_1_direct_at_each_sustain_level() {
    let direct: BTreeSet<u8> = spans(&group(Model::Mos6581, PAL, Group::Filter))
        .iter()
        .filter(|r| r[0x17] & 0x0F == 0 && r[0x04] & 0x01 != 0)
        .map(|r| r[0x06] >> 4)
        .collect();

    assert_eq!(direct, BTreeSet::from([0x2, 0x8, 0xF]));
}

/// The 6581's snakes lift the cutoff with the signal level, so its filter sweep also runs
/// voice 1 at sustain 2 and 8 through LP and BP (issue 95); the 8580's stays at full level.
#[test]
fn the_6581_filter_sweep_steps_voice_1s_sustain_through_lp_and_bp() {
    let levels = |model| -> BTreeSet<(u8, u8)> {
        spans(&group(model, PAL, Group::Filter))
            .iter()
            .filter(|r| r[0x17] & 0x01 != 0)
            .map(|r| (r[0x06] >> 4, r[0x18] & 0x70))
            .collect()
    };

    let (mos6581, mos8580) = (levels(Model::Mos6581), levels(Model::Mos8580));

    for level in [0x2, 0x8] {
        for mode in [0x10, 0x20] {
            assert!(mos6581.contains(&(level, mode)), "{level:x} {mode:#x}");
        }
    }
    assert!(
        mos8580.iter().all(|&(level, _)| level == 0xF),
        "{mos8580:x?}"
    );
}

#[test]
fn the_combined_scan_reads_osc3_for_every_combined_waveform_and_noise() {
    for model in MODELS {
        let seen: BTreeSet<u8> = spans(&group(model, PAL, Group::Combined))
            .iter()
            .map(|r| r[0x12] & 0xF0)
            .collect();

        for waveform in [0x30, 0x50, 0x60, 0x70, 0x80] {
            assert!(seen.contains(&waveform), "{model:?} {waveform:#x}");
        }
    }
}

#[test]
fn the_dc_steps_visit_every_volume() {
    for model in MODELS {
        let seen: BTreeSet<u8> = spans(&group(model, PAL, Group::Dc))
            .iter()
            .map(|r| r[0x18] & 0x0F)
            .collect();

        assert_eq!(seen.len(), 16, "{model:?} {seen:?}");
    }
}

/// A stand-in harness that logs each run to `runs` and emits 4 bytes per stimulus cycle:
/// the cycle's low byte as the sample, then OSC3 = 0xAA and ENV3 = 0x55.
fn stub(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("sidra-capture-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let harness = dir.join("harness");
    std::fs::write(
        &harness,
        format!(
            "#!/bin/sh\necho \"$@\" >> {}/runs\n\
             LC_ALL=C awk '$1==\"c\"{{for(i=0;i<$2;i++){{printf \"%c%c%c%c\", (n%256), 0, 170, 85; n++}}}}'\n",
            dir.display()
        ),
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&harness)
        .status()
        .unwrap();
    (dir, harness)
}

fn runs(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("runs"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

fn tiny(value: u8) -> Stimulus {
    Stimulus {
        group: Group::Dc,
        model: Model::Mos8580,
        clock: NTSC,
        commands: vec![Command::Write(0x18, value), Command::Clock(3)],
    }
}

#[test]
fn a_capture_runs_the_harness_once_and_then_comes_from_the_cache() {
    let (dir, harness) = stub("cache");
    let cache = dir.join("cache");

    let first = capture(&harness, &tiny(0x0F), &cache).unwrap();
    let second = capture(&harness, &tiny(0x0F), &cache).unwrap();

    assert_eq!(runs(&dir), ["8580 1022730"]);
    assert_eq!(first, second);
    assert_eq!(first.output, [0, 1, 2]);
    assert_eq!(first.osc3, [0xAA; 3]);
    assert_eq!(first.env3, [0x55; 3]);
}

#[test]
fn a_changed_stimulus_misses_the_cache() {
    let (dir, harness) = stub("miss");
    let cache = dir.join("cache");

    capture(&harness, &tiny(0x0F), &cache).unwrap();
    capture(&harness, &tiny(0x0E), &cache).unwrap();

    assert_eq!(runs(&dir).len(), 2);
}

#[test]
fn a_short_capture_is_rejected_and_not_cached() {
    let (dir, harness) = stub("short");
    let cache = dir.join("cache");
    let stimulus = tiny(0x0F);
    std::fs::write(&harness, "#!/bin/sh\nprintf 'ab'\n").unwrap();

    let err = capture(&harness, &stimulus, &cache).unwrap_err();

    assert!(err.contains("12") && err.contains('2'), "{err}");
    assert!(std::fs::read_dir(&cache).map_or(true, |mut d| d.next().is_none()));
}

/// Issue 17: the oracle is checked deterministic once. Two uncached captures of the same
/// stimulus are identical, one record per cycle. Needs `scripts/fit-oracle/build.sh`.
#[test]
fn the_built_oracle_captures_deterministically_one_record_per_cycle() {
    let harness = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.tools/fit-oracle/fit-oracle");
    if !harness.is_file() {
        eprintln!(
            "skipped: {} not built (scripts/fit-oracle/build.sh)",
            harness.display()
        );
        return;
    }
    let dir = std::env::temp_dir().join(format!("sidra-capture-oracle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for model in MODELS {
        let stimulus = group(model, PAL, Group::Dc);

        let first = capture(&harness, &stimulus, &dir.join("a")).unwrap();
        let second = capture(&harness, &stimulus, &dir.join("b")).unwrap();

        assert_eq!(first.output.len() as u64, stimulus.cycles(), "{model:?}");
        assert!(first == second, "{model:?}: two captures differ");
    }
}
