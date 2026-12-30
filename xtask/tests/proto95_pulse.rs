//! PROTOTYPE (issue 95): Wizball #7's filtered voice (pulse ~166 Hz, sustain 6, LP r15 fc ~450)
//! against the direct path, oracle vs the compiled 6581, settled (second half of 300 ms segments).

use sidra_sid::Model;
use xtask::fit::stage::{Candidate, Reference, segment_levels};
use xtask::fit::{Command, Group, Stimulus};
use xtask::fit::{CACHE_DIR, PAL, capture, harness, render};

#[test]
#[ignore]
fn proto_pulse() {
    use xtask::fit::Command::{Clock, Write};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let hold = 300_000;
    let mut commands = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    commands.extend([Write(0x00, 0x0E), Write(0x01, 0x0B), Write(0x02, 0x06), Write(0x03, 0x09), Write(0x04, 0x41)]);
    // (name, control, mode_vol, res_filt, fc); the first is the gate's start-up, discarded.
    let settings: [(&str, u8, u8, u8, u16); 9] = [
        ("startup", 0x41, 0x1F, 0x00, 450),
        ("v1 direct, none filtered", 0x41, 0x1F, 0x00, 450),
        ("v1 direct, v2 filtered", 0x41, 0x1F, 0x02, 450),
        ("v1 direct, v3 filtered", 0x41, 0x1F, 0xF4, 450),
        ("v1 direct, v2+v3 filtered", 0x41, 0x1F, 0xF6, 450),
        ("v1 direct, v3 filt, no mode", 0x41, 0x0F, 0xF4, 450),
        ("v1 direct, v3 filt, HP", 0x41, 0x4F, 0xF4, 450),
        ("v1 dir, v3 filt fc2047", 0x41, 0x1F, 0x04, 2047),
        ("v1 direct, none filtered 2", 0x41, 0x1F, 0x00, 450),
    ];
    for (_, control, mode, res_filt, fc) in settings {
        commands.extend([Write(0x04, control), Write(0x18, mode), Write(0x17, res_filt), Write(0x15, (fc & 7) as u8), Write(0x16, (fc >> 3) as u8), Clock(hold)]);
    }
    let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
    let c = capture(&harness, &stimulus, &root.join(CACHE_DIR)).unwrap();
    let references = [Reference { output: c.output.iter().map(|&v| f64::from(v)).collect(), osc3: c.osc3, env3: c.env3, stimulus }];
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *sidra_sid::registry::Params::of(Model::Mos6581);
    candidate.comparison_highpass = render::recorded_highpass(&text).unwrap();
    let levels = segment_levels(&candidate, &references);
    let long: Vec<_> = levels.iter().filter(|(s, _, _)| s.len > 100_000).collect();
    let db = |m: f64, o: f64| 20.0 * (m / o).log10();
    let direct = db(long[1].1, long[1].2);
    for ((name, ..), (_, m, o)) in settings.iter().zip(long) {
        println!("{name:28} model-oracle {:+.2} dB, vs direct {:+.2} dB", db(*m, *o), db(*m, *o) - direct);
    }
}
