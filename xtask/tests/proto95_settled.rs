//! PROTOTYPE: the test's exact sequence, oracle vs sidra, a fresh chip per route.
use sidra_sid::Model;
use xtask::fit::stage::Candidate;
use xtask::fit::{CACHE_DIR, Command, Group, PAL, Stimulus, capture, harness, simulate};

fn stimulus(res_filt: u8) -> Stimulus {
    use Command::{Clock, Write};
    let commands = vec![
        Write(0x00, 0x00), Write(0x01, 0x10), Write(0x04, 0x10), Clock(4000),
        Write(0x15, 7), Write(0x16, 0xFF), Write(0x17, res_filt), Write(0x18, 0x1F),
        Write(0x06, 0xF0), Write(0x04, 0x11), Clock(212_288),
    ];
    Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands }
}

fn ac_db(x: &[f64]) -> f64 {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    10.0 * (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64).log10()
}

#[test]
#[ignore]
fn proto_settled() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let candidate = Candidate::initial(Model::Mos6581);
    let mut params = candidate.params;
    params = *sidra_sid::registry::Params::of(Model::Mos6581);
    let level = |res_filt| {
        let s = stimulus(res_filt);
        let o = capture(&harness, &s, &root.join(CACHE_DIR)).unwrap();
        let o: Vec<f64> = o.output.iter().map(|&v| f64::from(v)).collect();
        let m = simulate(&params, &candidate.board, &s).output;
        let w = 4000 + 200_000..4000 + 212_288;
        (ac_db(&o[w.clone()]), ac_db(&m[w]))
    };
    let (od, md) = level(0x00);
    let (ol, ml) = level(0x01);
    println!("oracle {:.2} sidra {:.2}", ol - od, ml - md);
}
