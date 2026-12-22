//! PROTOTYPE (issue 109), throwaway: where the chain's second DacDc degrades the filter fit.
//! Run: cargo test --release -p xtask --test proto109 -- --ignored --nocapture

use std::path::Path;
use std::sync::atomic::AtomicBool;

use sidra_sid::Model;
use xtask::fit::stage::{Reference, diagnose_chain};
use xtask::fit::{CACHE_DIR, NTSC, PAL, capture, harness, stimuli};

#[test]
#[ignore]
fn proto109_chain_diagnostic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let references: Vec<Reference> = [PAL, NTSC]
        .into_iter()
        .flat_map(|clock| stimuli(Model::Mos6581, clock))
        .map(|stimulus| {
            let captured = capture(&harness, &stimulus, &cache).unwrap();
            Reference {
                output: captured.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: captured.osc3,
                stimulus,
            }
        })
        .collect();
    diagnose_chain(&references, &AtomicBool::new(false)).unwrap();
}
