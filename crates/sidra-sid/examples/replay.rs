//! PROTOTYPE (throwaway): replays a `sidra dump` into a 6581 and prints the output's RMS per
//! quarter second. `RES=n` forces the resonance nibble.
use sidra_sid::{Model, Sid, params::fitted as f, registry::{Filter, Params}};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let res: Option<u8> = std::env::var("RES").ok().map(|v| v.parse().unwrap());
    let mut p = *Params::of(Model::Mos6581);
    if std::env::var_os("FITTED").is_some() {
        let Filter::Die(d) = &mut p.filter else { panic!() };
        d.vcr.value = f::VCR.value; d.filter_amp.value = f::FILTER_AMP.value; d.fc_dac.value = f::FC_DAC.value;
        d.fc_volts.value = f::FC_VOLTS.value; d.voice_resistor.value = f::VOICE_RESISTOR.value; d.res_feedback.value = f::RES_FEEDBACK.value;
        d.resistors.value.bp_leak = f::BP_LEAK.value; d.resistors.value.lp_leak = f::LP_LEAK.value;
        d.resistors.value.mode = f::MODE_RESISTOR.value;
        d.amp.value = f::AMP.value; d.vol_amp.value = f::VOL_AMP.value; d.ext_in.value = f::EXT_IN.value;
        p.voice_volts.value = f::VOICE_VOLTS.value;
    }
    if let (Some(t), Filter::Die(d)) = (std::env::var("TAIL").ok(), &mut p.filter) { d.filter_amp.value.tail = t.parse().unwrap(); }
    if let (Some(t), Filter::Die(d)) = (std::env::var("CENTRE").ok(), &mut p.filter) { d.filter_amp.value.centre = t.parse().unwrap(); }
    if let Filter::Die(d) = &p.filter { eprintln!("filter_amp {:?} vcr {:?} voice {:?}", d.filter_amp.value, d.vcr.value, p.voice_volts.value); }
    let mut sid = if std::env::var_os("NEW").is_some() { Sid::new(Model::Mos6581) } else { Sid::with_params(Model::Mos6581, &p) };
    sid.set_clock(985_248);
    let mut now = 0u64;
    let quarter = 985_248 / 4;
    let (mut sum, mut sum2, mut n, mut next) = (0.0f64, 0.0f64, 0u64, quarter);
    let mut line = String::new();
    let mut step = |sid: &mut Sid, until: u64, now: &mut u64| {
        while *now < until {
            sid.clock(1);
            *now += 1;
            let v = f64::from(sid.output());
            sum += v; sum2 += v * v; n += 1;
            if *now == next {
                let mean = sum / n as f64;
                line += &format!("{:4.0} ", 10.0 * ((sum2 / n as f64 - mean * mean).max(1e-20)).log10());
                line += &format!("[{mean:+.3}] ");
                (sum, sum2, n) = (0.0, 0.0, 0);
                next += quarter;
            }
        }
    };
    for l in text.lines().skip(1) {
        let f: Vec<u64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
        if f[0] > 4 * 985_248 { break; }
        step(&mut sid, f[0], &mut now);
        let mut v = f[3] as u8;
        if f[2] == 0x17 { if let Some(r) = res { v = (v & 0x0F) | (r << 4); } }
        sid.write(f[2] as u8, v);
    }
    println!("{line}");
}
