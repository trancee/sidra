//! PROTOTYPE (proto/95-shape): the filter loss of the compiled 6581 parameters, split by
//! segment group, to find which part of the loss rewards the refit's shape changes (issue 95).

use sidra_sid::Model;
use xtask::fit::stage::{Candidate, Reference, filter_loss_where};
use xtask::fit::{CACHE_DIR, NTSC, PAL, Segment, capture, harness, render, stimuli};

fn fc(s: &Segment) -> u16 {
    u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3
}
fn res(s: &Segment) -> u8 {
    s.regs[0x17] >> 4
}
fn mode(s: &Segment) -> u8 {
    s.regs[0x18] & 0x70
}
fn sustain(s: &Segment) -> u8 {
    s.regs[0x06] >> 4
}
fn routed(s: &Segment) -> u8 {
    s.regs[0x17] & 0x0F
}

#[test]
#[ignore]
fn proto_shape() {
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
    let full = |s: &Segment| sustain(s) == 0xF && routed(s) == 1;
    let groups: Vec<(&str, Box<dyn Fn(&Segment) -> bool>)> = vec![
        ("all", Box::new(|_| true)),
        ("full v1 LP r0-11", Box::new(move |s| full(s) && mode(s) == 0x10 && res(s) < 12)),
        ("full v1 LP r12-15", Box::new(move |s| full(s) && mode(s) == 0x10 && res(s) >= 12)),
        ("full v1 BP r0-11", Box::new(move |s| full(s) && mode(s) == 0x20 && res(s) < 12)),
        ("full v1 BP r12-15", Box::new(move |s| full(s) && mode(s) == 0x20 && res(s) >= 12)),
        ("full v1 HP r0-11", Box::new(move |s| full(s) && mode(s) == 0x40 && res(s) < 12)),
        ("full v1 HP r12-15", Box::new(move |s| full(s) && mode(s) == 0x40 && res(s) >= 12)),
        ("full v1 fc>=1792", Box::new(move |s| full(s) && fc(s) >= 1792)),
        ("full v1 fc<1792", Box::new(move |s| full(s) && fc(s) < 1792)),
        ("full v1 BP fc>=1024 r>=12", Box::new(move |s| full(s) && mode(s) == 0x20 && fc(s) >= 1024 && res(s) >= 12)),
        ("v123 (res_filt 7)", Box::new(|s| routed(s) == 7)),
        ("level 8 filtered", Box::new(|s| sustain(s) == 8 && routed(s) == 1)),
        ("level 2 filtered", Box::new(|s| sustain(s) == 2 && routed(s) == 1)),
        ("level 8 r15", Box::new(|s| sustain(s) == 8 && routed(s) == 1 && res(s) == 15)),
        ("level 2 r15", Box::new(|s| sustain(s) == 2 && routed(s) == 1 && res(s) == 15)),
        ("F filtered + direct", Box::new(|s| sustain(s) == 0xF && routed(s) <= 1)),
        ("8 filtered + direct", Box::new(|s| sustain(s) == 8 && routed(s) <= 1)),
        ("2 filtered + direct", Box::new(|s| sustain(s) == 2 && routed(s) <= 1)),
    ];
    for (name, keep) in groups {
        println!("{name:28} {:.3}", filter_loss_where(&candidate, &references, keep));
    }
}
