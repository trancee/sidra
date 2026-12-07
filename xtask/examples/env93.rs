//! PROTOTYPE (issue 93, throwaway): a direct voice's static level by waveform code and envelope.
use sidra_sid::{Model, params::fitted as f, registry};
use std::io::Write;
use xtask::fit::{self, Command, Group, PAL, Stimulus};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let out = root.join(".cache/diag93/env");
    std::fs::create_dir_all(&out).unwrap();
    let ms = |n: u32| Command::Clock(PAL * n / 1000);
    let mut c = vec![Command::Write(0x18, 0x0F), Command::Write(0x17, 0x0E), ms(1000)];
    let w = |c: &mut Vec<Command>, r: u8, v: u8| c.push(Command::Write(r, v));
    for (r, val) in [(0, 0), (1, 0), (5, 0x00), (6, 0xF0)] {
        w(&mut c, r, val);
    }
    // (label, pw hi, control): pulse with PW 0 is all ones, PW $FFF all zeros (accumulator 0).
    let cases = [("wave0", 0x00u8, 0x00u8), ("p_fff", 0x00, 0x40), ("p_000", 0x0F, 0x40), ("wave0b", 0x00, 0x00)];
    for (_, pw, ctl) in cases {
        w(&mut c, 2, if pw == 0 { 0 } else { 0xFF });
        w(&mut c, 3, pw);
        // envelope 0: gate off, released.
        w(&mut c, 4, ctl);
        c.push(ms(80));
        // envelope FF: gate on.
        w(&mut c, 4, ctl | 1);
        c.push(ms(80));
        w(&mut c, 4, ctl);
        c.push(ms(80));
    }
    let s = Stimulus { group: Group::Distortion, model: Model::Mos6581, clock: PAL, commands: c };
    let cap = fit::capture(&harness, &s, &cache).unwrap();
    let mut params = *registry::Params::of(Model::Mos6581);
    let mut board = *registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.2372116458937017;
    if let registry::Filter::Die(d) = &mut params.filter {
        d.filter_amp = f::FILTER_AMP;
        d.vcr = f::VCR;
        d.fc_dac = f::FC_DAC;
        d.fc_volts = f::FC_VOLTS;
        d.voice_resistor = f::VOICE_RESISTOR;
        d.res_feedback = f::RES_FEEDBACK;
    }
    let run = fit::simulate(&params, &board, &s);
    let mut file = std::fs::File::create(out.join("env.f64")).unwrap();
    for (o, r) in cap.output.iter().zip(&run.output) {
        file.write_all(&f64::from(*o).to_le_bytes()).unwrap();
        file.write_all(&r.to_le_bytes()).unwrap();
    }
    let segs: Vec<String> = s.segments().iter().map(|g| format!("{} {} {:02x?}", g.start, g.len, &g.regs)).collect();
    std::fs::write(out.join("env.segs"), segs.join("\n")).unwrap();
}
