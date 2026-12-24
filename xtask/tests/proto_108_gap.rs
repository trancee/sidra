//! PROTOTYPE (issue 108, branch `proto/108-gap`): runs the fit chain once and, after every
//! stage, scores the candidate as it stands and centred the way `fitted.rs` is rendered, to find
//! which step turns the filter stage's own loss into the worse shipped one.

use std::sync::atomic::AtomicBool;

use sidra_sid::Model;
use xtask::fit::{self, stage};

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
