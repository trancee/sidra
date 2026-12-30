//! PROTOTYPE (issue 95): model-vs-oracle level per filter segment group, in dB.

use sidra_sid::Model;
use xtask::fit::stage::{Candidate, Reference, segment_levels};
use xtask::fit::{CACHE_DIR, NTSC, PAL, capture, harness, render, stimuli};

#[test]
#[ignore]
fn proto_levels() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let mut references = Vec::new();
    for clock in [PAL, NTSC] {
        for stimulus in stimuli(Model::Mos6581, clock) {
            let c = capture(&harness, &stimulus, &root.join(CACHE_DIR)).unwrap();
            references.push(Reference {
                output: c.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: c.osc3,
                env3: c.env3,
                stimulus,
            });
        }
    }
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *sidra_sid::registry::Params::of(Model::Mos6581);
    candidate.comparison_highpass = render::recorded_highpass(&text).unwrap();
    let mut groups: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
    for (s, model, oracle) in segment_levels(&candidate, &references) {
        let fc = u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3;
        let (res, routed, mode, sus) = (s.regs[0x17] >> 4, s.regs[0x17] & 0xF, s.regs[0x18] & 0x70, s.regs[0x06] >> 4);
        let db = 20.0 * (model / oracle).log10();
        let band = match fc { 0..=255 => "fc<256", 256..=767 => "fc256-767", 768..=1535 => "fc768-1535", _ => "fc>=1536" };
        let key = if routed == 0 {
            format!("s{sus:X} direct")
        } else {
            format!("s{sus:X} r{routed} m{mode:02x} {} {band}", if res >= 12 { "res12-15" } else { "res0-11" })
        };
        groups.entry(key).or_default().push(db);
    }
    for (k, v) in groups {
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        println!("{k:40} n={:3} {mean:+.2} dB", v.len());
    }
}
