//! PROTOTYPE (issue 93, throwaway): the filter stage's log-PSD loss at fitted values vs a given voice resistor.
use sidra_sid::{BoardKind, Model, registry::{self, Filter, Params}};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::log_psd_db, simulate, stimuli};

fn main() {
    let transient: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.2372116458937017;
    for vr in [143.01422698917645, 300.0, 500.0, 755.0772816193265] {
        let mut p = *Params::of(Model::Mos6581); fitted_filter(&mut p);
        let Filter::Die(d) = &mut p.filter else { panic!() };
        d.voice_resistor.value = vr;
        let mut db = 0.0; let mut n = 0.0;
        for clock in [PAL, NTSC] {
            for s in stimuli(Model::Mos6581, clock) {
                if s.group != Group::Filter { continue; }
                let r: Vec<f64> = capture(&h, &s, &cache).unwrap().output.iter().map(|&v| f64::from(v)).collect();
                let m = simulate(&p, &board, &s).output;
                let blocks: Vec<_> = s.segments().iter().skip(1).filter(|g| g.len > transient)
                    .map(|g| { let rg = g.start + transient..g.start + g.len; (&r[rg.clone()], &m[rg]) }).collect();
                db += log_psd_db(&blocks); n += 1.0;
            }
        }
        println!("vr {vr:.1}: filter log-psd {:.3} dB", db / n);
    }
}

fn fitted_filter(p: &mut sidra_sid::registry::Params) {
    use sidra_sid::params::fitted as ff;
    let sidra_sid::registry::Filter::Die(d) = &mut p.filter else { panic!() };
    d.vcr.value = ff::VCR.value; d.filter_amp.value = ff::FILTER_AMP.value; d.fc_dac.value = ff::FC_DAC.value;
    d.fc_volts.value = ff::FC_VOLTS.value; d.voice_resistor.value = ff::VOICE_RESISTOR.value; d.res_feedback.value = ff::RES_FEEDBACK.value;
}
