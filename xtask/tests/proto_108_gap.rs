//! PROTOTYPE (issue 108, branch `proto/108-gap`): runs the fit chain once and, after every
//! stage, scores the candidate as it stands and centred the way `fitted.rs` is rendered, to find
//! which step turns the filter stage's own loss into the worse shipped one.

use std::sync::atomic::AtomicBool;

use sidra_sid::Model;
use xtask::fit::{self, Stage, stage};

#[test]
#[ignore = "prototype; needs the fit-oracle captures, ~2 h"]
fn gap() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (references, _) = fit::references(root).unwrap();
    let cancel = AtomicBool::new(false);
    let mut candidate = stage::Candidate::initial(Model::Mos6581);
    let mut snapshots = Vec::new();
    stage::fit_chain(&mut candidate, &references, &cancel, |s, loss, c| {
        println!("gap {}: at stage {loss:.4}", s.key());
        snapshots.push((s.key(), *c));
    })
    .unwrap();
    for (key, c) in snapshots {
        for (form, c) in [("raw", c), ("centred", stage::centred(&c))] {
            let shipped = stage::shipped_losses(&c, &references, &cancel).unwrap();
            let high = stage::high_resonance_loss(&c, &references, &cancel).unwrap();
            println!("gap after {key} {form}: losses {shipped:.4?} high-res {high:.4}");
        }
    }
}

/// Alternates the filter and dac_dc stages after the chain's first four, logging both losses
/// and the LP r12–15 loss after every step: does coordinate descent settle both targets?
#[test]
#[ignore = "prototype; needs the fit-oracle captures"]
fn alternate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (references, _) = fit::references(root).unwrap();
    let cancel = AtomicBool::new(false);
    let mut c = stage::Candidate::initial(Model::Mos6581);
    let steps = [Stage::DacDc, Stage::Combined, Stage::Filter, Stage::DacDc]
        .into_iter()
        .chain([Stage::Filter, Stage::DacDc].repeat(3));
    for (n, s) in steps.enumerate() {
        let started = std::time::Instant::now();
        let loss = stage::fit_stage(s, &mut c, &references, &cancel).unwrap();
        let shipped = stage::shipped_losses(&c, &references, &cancel).unwrap();
        let high = stage::high_resonance_loss(&c, &references, &cancel).unwrap();
        println!(
            "alt {n} {}: at stage {loss:.4}; dac_dc {:.4} filter {:.4} high-res {high:.4} in {:.0?}",
            s.key(),
            shipped[0],
            shipped[2],
            started.elapsed()
        );
    }
}
