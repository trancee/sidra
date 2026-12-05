//! Output level (spec §3.11): one SID plays at the same level as the T2 reference, the
//! pinned reSIDfp render whose RMS `scripts/t2-calibrate/spread-6581.csv` records.

use std::path::Path;

use sidra_machine::Roms;
use sidra_player::{Config, Player};
use sidra_sidfile::SidFile;

const RATE: u32 = 48_000;
/// The reference renders' length.
const SECONDS: usize = 60;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn roms() -> Roms {
    let rom = |name: &str| std::fs::read(root().join("files/ROM").join(name)).unwrap();
    Roms::new(
        &rom("basic.901226-01.bin"),
        &rom("kernal.901227-03.bin"),
        &rom("characters.901225-01.bin"),
    )
    .unwrap()
}

/// The 60 s render's RMS in dBFS around its mean, as `metrics.py` measures the reference.
fn rms_dbfs(tune: &SidFile, song: u16) -> f64 {
    let mut player = Player::new(roms(), Config::default());
    player.load(tune, song).unwrap();
    let mut out = vec![0.0; 2 * SECONDS * RATE as usize];
    player.render(&mut out);
    let left: Vec<f64> = out.iter().step_by(2).map(|&x| f64::from(x)).collect();
    let mean = left.iter().sum::<f64>() / left.len() as f64;
    let var = left.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / left.len() as f64;
    10.0 * var.log10()
}

#[test]
#[ignore = "needs files/ROM and the files/ corpus; renders a minute per tune (run with --release)"]
fn the_start_songs_of_single_6581_psids_play_at_the_reference_level() {
    let csv = std::fs::read_to_string(root().join("scripts/t2-calibrate/spread-6581.csv")).unwrap();
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let column = |name| header.iter().position(|&h| h == name).unwrap();
    let (tune, subtune, format, sids, rms, degenerate) = (
        column("tune"),
        column("subtune"),
        column("format"),
        column("sids"),
        column("ref_rms_dbfs"),
        column("degenerate"),
    );
    let mut deltas = Vec::new();
    for row in lines.map(|line| line.split(',').collect::<Vec<_>>()) {
        if row[format] != "PSID" || row[sids] != "1" || !row[degenerate].is_empty() {
            continue;
        }
        let file = SidFile::parse(
            &std::fs::read(root().join("files").join(format!("{}.sid", row[tune]))).unwrap(),
        )
        .unwrap();
        let song: u16 = row[subtune].parse().unwrap();
        if song != file.start_song {
            continue;
        }
        let reference: f64 = row[rms].parse().unwrap();
        let delta = rms_dbfs(&file, song) - reference;
        println!("{} {song}: {delta:+.2} dB", row[tune]);
        deltas.push(delta);
    }
    assert!(!deltas.is_empty());
    deltas.sort_by(f64::total_cmp);
    let median = deltas[deltas.len() / 2];
    assert!(
        median.abs() <= 1.0,
        "median {median:+.2} dB over {deltas:?}"
    );
}
