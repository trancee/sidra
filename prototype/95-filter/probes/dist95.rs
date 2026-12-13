//! PROTOTYPE (issue 95, throwaway): the distortion stage alone from the generated fit, with
//! `DIELEAKS=1` restoring the die leaks and `THETA` overriding the VCR's degradation.
use sidra_sid::{
    Model,
    params::fitted as newf,
    registry::{self, Filter},
};
#[allow(dead_code)]
mod old {
    include!("old_fitted.rs");
}
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, stage, stimuli};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut refs = Vec::new();
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if s.group != Group::Distortion {
                continue;
            }
            let c = capture(&h, &s, &cache).unwrap();
            refs.push(stage::Reference {
                output: c.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: c.osc3,
                stimulus: s,
            });
        }
    }
    let oldv = std::env::var("OLD").is_ok();
    let oldf = oldv || std::env::var("OLDFILTER").is_ok();
    let oldl = oldv || std::env::var("OLDLEVELS").is_ok();
    macro_rules! f {
        ($n:ident) => {
            if oldv { old::$n } else { newf::$n }
        };
    }
    macro_rules! ff {
        ($n:ident) => {
            if oldf { old::$n } else { newf::$n }
        };
    }
    macro_rules! fl {
        ($n:ident) => {
            if oldl { old::$n } else { newf::$n }
        };
    }
    let mut c = stage::Candidate::initial(Model::Mos6581);
    c.output_gain = fl!(OUTPUT_GAIN).value;
    c.comparison_highpass = if oldl {
        1.2306747315759667
    } else {
        1.230473929253339
    };
    c.params.voice_dc.value = fl!(VOICE_DC).value;
    c.params.combined = if oldl { old::COMBINED } else { newf::COMBINED };
    c.params.voice_volts.value = fl!(VOICE_VOLTS).value;
    let Filter::Die(d) = &mut c.params.filter else {
        panic!()
    };
    d.vcr.value = ff!(VCR).value;
    d.filter_amp.value = ff!(FILTER_AMP).value;
    d.fc_dac.value = ff!(FC_DAC).value;
    d.fc_volts.value = ff!(FC_VOLTS).value;
    d.voice_resistor.value = ff!(VOICE_RESISTOR).value;
    d.res_feedback.value = ff!(RES_FEEDBACK).value;
    d.amp.value = fl!(AMP).value;
    d.vol_amp.value = fl!(VOL_AMP).value;
    d.ext_in.value = fl!(EXT_IN).value;
    (d.amp.value.tail, d.vol_amp.value.tail) = (0.0, 0.0);
    if std::env::var("DIELEAKS").is_err() {
        d.resistors.value.bp_leak = newf::BP_LEAK.value;
        d.resistors.value.lp_leak = newf::LP_LEAK.value;
    }
    if let Ok(t) = std::env::var("THETA") {
        d.vcr.value.theta = t.parse().unwrap();
    }
    let _ = registry::DIE_6581_PREFIT;
    if std::env::var("PREFITSTART").is_ok() {
        let init = stage::Candidate::initial(Model::Mos6581);
        let Filter::Die(i) = init.params.filter else {
            panic!()
        };
        let Filter::Die(d) = &mut c.params.filter else {
            panic!()
        };
        (d.amp.value, d.vol_amp.value, d.ext_in.value) =
            (i.amp.value, i.vol_amp.value, i.ext_in.value);
        c.params.voice_volts.value.zero = init.params.voice_volts.value.zero;
    }
    let t = std::time::Instant::now();
    let loss = stage::fit_stage(Stage::Distortion, &mut c, &refs, &AtomicBool::new(false)).unwrap();
    println!(
        "OLD={oldv} F={oldf} L={oldl} DIELEAKS={:?} THETA={:?} distortion {loss:.3} in {:.0}s",
        std::env::var("DIELEAKS").ok(),
        std::env::var("THETA").ok(),
        t.elapsed().as_secs_f64()
    );
}
