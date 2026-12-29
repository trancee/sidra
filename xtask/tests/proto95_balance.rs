//! PROTOTYPE (proto/95-balance): the filtered/direct level balance, oracle vs the compiled
//! parameters, at full and quiet sustain (issue 95's T2 envelope regression).

use sidra_sid::Model;
use sidra_sid::registry::Params;
use xtask::fit::stage::Candidate;
use xtask::fit::{CACHE_DIR, Command, Group, PAL, Stimulus, capture, harness, simulate};

const HOLD: u32 = 24_000;
const SKIP: usize = 12_000;

fn routes() -> Vec<(&'static str, u8, u8, u16)> {
    // (name, res_filt, mode_vol, fc)
    vec![
        ("direct", 0x00, 0x1F, 2047),
        ("LP r0 fc2047", 0x01, 0x1F, 2047),
        ("LP r0 fc1024", 0x01, 0x1F, 1024),
        ("LP r0 fc512", 0x01, 0x1F, 512),
        ("LP r0 fc256", 0x01, 0x1F, 256),
        ("LP r8 fc512", 0x81, 0x1F, 512),
        ("LP r15 fc256", 0xF1, 0x1F, 256),
        ("BP r0 fc256", 0x01, 0x2F, 256),
        ("BP r8 fc256", 0x81, 0x2F, 256),
        ("HP r0 fc64", 0x01, 0x4F, 64),
    ]
}

fn plan() -> (Stimulus, Vec<(u8, &'static str, usize)>) {
    use Command::{Clock, Write};
    let mut commands = vec![Clock(2000), Write(0x00, 0xA2), Write(0x01, 0x0E)];
    let mut at = 2000usize;
    let mut segments = Vec::new();
    for sustain in [0xFu8, 0x8, 0x2] {
        for (name, res_filt, mode_vol, fc) in routes() {
            commands.extend([Write(0x04, 0x10), Write(0x05, 0x00), Write(0x06, 0x00)]);
            commands.push(Clock(4000));
            commands.extend([
                Write(0x15, (fc & 7) as u8),
                Write(0x16, (fc >> 3) as u8),
                Write(0x17, res_filt),
                Write(0x18, mode_vol),
                Write(0x06, sustain << 4),
                Write(0x04, 0x11),
            ]);
            commands.push(Clock(HOLD));
            segments.push((sustain, name, at + 4000));
            at += 4000 + HOLD as usize;
        }
    }
    let stimulus = Stimulus {
        group: Group::Filter,
        model: Model::Mos6581,
        clock: PAL,
        commands,
    };
    (stimulus, segments)
}

fn ac_db(x: &[f64]) -> f64 {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let power = x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64;
    10.0 * power.log10()
}

#[test]
#[ignore]
fn proto_balance() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (stimulus, segments) = plan();
    let harness = harness(root).unwrap();
    let oracle = capture(&harness, &stimulus, &root.join(CACHE_DIR)).unwrap();
    let oracle: Vec<f64> = oracle.output.iter().map(|&v| f64::from(v)).collect();
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *Params::of(Model::Mos6581);
    let model = simulate(&candidate.params, &candidate.board, &stimulus).output;
    let level = |series: &[f64], start: usize| ac_db(&series[start + SKIP..start + HOLD as usize]);
    let (o0, m0) = (level(&oracle, segments[0].2), level(&model, segments[0].2));
    println!("sus route            oracle   sidra   diff");
    for (sustain, name, start) in segments {
        let (o, m) = (level(&oracle, start) - o0, level(&model, start) - m0);
        println!("{sustain:X}   {name:14} {o:7.2} {m:7.2} {:6.2}", m - o);
    }
}
