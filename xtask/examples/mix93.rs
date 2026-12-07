//! PROTOTYPE (issue 93, throwaway): mixer characterisation, oracle vs sidra.
//! Mode off; every direct-input subset with silent and full voices; a voice-1 sustain sweep.
use sidra_sid::{Model, params::fitted as f, registry};
use std::io::Write;
use xtask::fit::{self, Command, Group, PAL, Stimulus};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let out = root.join(".cache/diag93/mix");
    std::fs::create_dir_all(&out).unwrap();
    let ms = |n: u32| Command::Clock(PAL * n / 1000);
    let mut c = vec![Command::Write(0x18, 0x0F), ms(1000)];
    let w = |c: &mut Vec<Command>, r: u8, v: u8| c.push(Command::Write(r, v));
    for v in 0..3u8 {
        for (r, val) in [(0, 0), (1, 0), (2, 0), (3, 0), (5, 0x00), (6, 0xF0)] {
            w(&mut c, v * 7 + r, val);
        }
    }
    w(&mut c, 0x15, 0);
    w(&mut c, 0x16, 0x80);
    // A: every FILT value (direct set = clear bits), silent voices: vol 0, F, 8.
    for filt in 0..16u8 {
        w(&mut c, 0x17, filt);
        for vol in [0u8, 0x0F, 0x08] {
            w(&mut c, 0x18, vol);
            c.push(ms(60));
        }
    }
    // B: every FILT value, all voices full: vol 0, F, 8.
    for v in 0..3u8 {
        w(&mut c, v * 7 + 4, 0x41);
    }
    for filt in 0..16u8 {
        w(&mut c, 0x17, filt);
        for vol in [0u8, 0x0F, 0x08] {
            w(&mut c, 0x18, vol);
            c.push(ms(60));
        }
    }
    // C: voice 1 sustain sweep, others silent; v1 alone direct (filt E) and all direct (filt 8).
    for v in 1..3u8 {
        w(&mut c, v * 7 + 4, 0x00);
    }
    for filt in [0x0Eu8, 0x08] {
        w(&mut c, 0x17, filt);
        w(&mut c, 0x18, 0x0F);
        for s in (0..16u8).rev() {
            w(&mut c, 6, s << 4);
            c.push(ms(60));
        }
        w(&mut c, 6, 0xF0);
        w(&mut c, 4, 0x40);
        w(&mut c, 4, 0x41);
        c.push(ms(60));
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
    let mut file = std::fs::File::create(out.join("mix.f64")).unwrap();
    for (o, r) in cap.output.iter().zip(&run.output) {
        file.write_all(&f64::from(*o).to_le_bytes()).unwrap();
        file.write_all(&r.to_le_bytes()).unwrap();
    }
    let segs: Vec<String> = s.segments().iter().map(|g| format!("{} {} {:02x?}", g.start, g.len, &g.regs)).collect();
    std::fs::write(out.join("mix.segs"), segs.join("\n")).unwrap();
}
