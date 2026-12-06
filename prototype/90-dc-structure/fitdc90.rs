//! PROTOTYPE (issue 90, throwaway): SNR of probe/dac+dc/distortion groups for parameter
//! vectors on stdin: mixc volc filtc ext zero range mixg mixs volg vols voice_dc.
use sidra_sid::{Model, params::fitted as f, registry};
use std::io::BufRead;
use xtask::fit::{self, Command, Group, PAL, Stimulus, loss};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let ms = |n: u32| Command::Clock(PAL * n / 1000);
    let mut c = vec![Command::Write(0x18, 0x1F), ms(1000)];
    let w = |c: &mut Vec<Command>, r: u8, v: u8| c.push(Command::Write(r, v));
    // A: envelope walks.
    for v in 0..3u8 {
        for (r, val) in [(0, 0), (1, 0), (2, 0), (3, 0), (5, 0x80), (6, 0xF8), (4, 0x08)] {
            w(&mut c, v * 7 + r, val);
        }
    }
    w(&mut c, 0x15, 0);
    w(&mut c, 0x16, 0x80);
    c.push(ms(20));
    for route in 0..3u8 {
        for vol in [0x0F, 0x07] {
            for voices in 1..=3u8 {
                let mask = (1u8 << voices) - 1;
                let filt = [0, mask, 7][route as usize];
                w(&mut c, 0x17, filt);
                w(&mut c, 0x18, 0x10 | vol);
                c.push(ms(50));
                for v in 0..voices {
                    w(&mut c, v * 7 + 4, 0x41);
                }
                c.push(ms(150));
                for v in 0..voices {
                    w(&mut c, v * 7 + 4, 0x40);
                }
                c.push(ms(450));
            }
        }
    }
    // B: silent voices routed into LP.
    for v in 0..3u8 {
        w(&mut c, v * 7 + 4, 0);
    }
    w(&mut c, 0x18, 0x1F);
    for filt in [0, 1, 3, 7, 0, 7, 0] {
        w(&mut c, 0x17, filt);
        c.push(ms(100));
    }
    // C: static levels: n voices at full (pulse+TEST-equivalent), each routing for 100 ms.
    for v in 0..3u8 {
        for (r, val) in [(5, 0x00), (6, 0xF0)] {
            w(&mut c, v * 7 + r, val);
        }
    }
    for full in 0..=3u8 {
        for v in 0..3u8 {
            w(&mut c, v * 7 + 4, if v < full { 0x41 } else { 0x00 });
        }
        for (filt, mode) in [(0, 0x1F), (7, 0x1F), (7, 0x0F), (0, 0x9F), (1, 0x0F), (0, 0x1F), (7, 0x1F), (0, 0x17), (7, 0x17)] {
            w(&mut c, 0x17, filt);
            w(&mut c, 0x18, mode);
            c.push(ms(100));
        }
    }
    // D: volume steps with no voice mixed (filt 7, mode 0) and with silent voices direct.
    for v in 0..3u8 {
        w(&mut c, v * 7 + 4, 0);
    }
    for filt in [7u8, 0, 0x0F, 0x08] {
        w(&mut c, 0x17, filt);
        for vol in [0u8, 15, 0, 8, 0, 15] {
            w(&mut c, 0x18, vol);
            c.push(ms(100));
        }
    }
    let probe = Stimulus { group: Group::Distortion, model: Model::Mos6581, clock: PAL, commands: c };
    let c = probe.commands.clone();
    let _ = c;
    let mut c = vec![Command::Write(0x18, 0x1F), ms(500)];
    // C: static levels: n voices at full (pulse+TEST-equivalent), each routing for 100 ms.
    for v in 0..3u8 {
        for (r, val) in [(5, 0x00), (6, 0xF0)] {
            w(&mut c, v * 7 + r, val);
        }
    }
    for full in 0..=3u8 {
        for v in 0..3u8 {
            w(&mut c, v * 7 + 4, if v < full { 0x41 } else { 0x00 });
        }
        for (filt, mode) in [(0, 0x1F), (7, 0x1F), (7, 0x0F), (0, 0x9F), (1, 0x0F), (0, 0x1F), (7, 0x1F), (0, 0x17), (7, 0x17)] {
            w(&mut c, 0x17, filt);
            w(&mut c, 0x18, mode);
            c.push(ms(50));
        }
    }
    // D: volume steps with no voice mixed (filt 7, mode 0) and with silent voices direct.
    for v in 0..3u8 {
        w(&mut c, v * 7 + 4, 0);
    }
    for filt in [7u8, 0, 0x0F, 0x08] {
        w(&mut c, 0x17, filt);
        for vol in [0u8, 15, 0, 8, 0, 15] {
            w(&mut c, 0x18, vol);
            c.push(ms(50));
        }
    }
    let probe2 = Stimulus { group: Group::Distortion, model: Model::Mos6581, clock: PAL, commands: c };
    let mut refs = vec![];
    for (k, s) in [(0usize, probe), (3, probe2)].into_iter().chain(
        fit::stimuli(Model::Mos6581, PAL).into_iter().filter_map(|s| match s.group {
            Group::Dac | Group::Dc => Some((1, s)),
            Group::Distortion => Some((2, s)),
            _ => None,
        }),
    ) {
        let cap = fit::capture(&harness, &s, &cache).unwrap();
        let out: Vec<f64> = cap.output.iter().map(|&v| f64::from(v)).collect();
        refs.push((k, s, out));
    }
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
    let only: Option<usize> = std::env::var("ONLY").ok().map(|v| v.parse().unwrap());
    let skip0 = std::env::var("SKIP0").is_ok();
    for line in std::io::stdin().lock().lines() {
        let x: Vec<f64> = line.unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
        let mut p = params;
        p.voice_volts.value.zero = x[4];
        p.voice_volts.value.range = x[5];

        if let registry::Filter::Die(d) = &mut p.filter {
            d.amp.value.centre = x[0];
            d.vol_amp.value.centre = x[1];
            d.filter_amp.value.centre = x[2];
            d.ext_in.value = x[3];
            d.amp.value.gain = x[6].max(1e-3);
            d.amp.value.swing = x[7].clamp(1e-3, 8.0);
            d.vol_amp.value.gain = x[8].max(1e-3);
            d.vol_amp.value.swing = x[9].clamp(1e-3, 8.0);
            if x.len() > 11 {
                d.resistors.value.mix_feedback *= x[10];
                d.resistors.value.vol_feedback *= x[11];
            }
        }
        let mut acc = [(0.0, 0usize); 4];
        for (k, s, out) in &refs {
            if only.is_some_and(|o| o != *k) || (skip0 && *k == 0) {
                continue;
            }
            let run = fit::simulate(&p, &board, s);
            let skip = s.segments()[0].len;
            if let Ok(dir) = std::env::var("DUMP") {
                use std::io::Write;
                let i = acc[*k].1;
                let mut file = std::fs::File::create(format!("{dir}/g{k}_{i}.f64")).unwrap();
                for (o, r) in out.iter().zip(&run.output) {
                    file.write_all(&o.to_le_bytes()).unwrap();
                    file.write_all(&r.to_le_bytes()).unwrap();
                }
                let segs: Vec<String> = s.segments().iter().map(|g| format!("{} {} {:02x?}", g.start, g.len, &g.regs)).collect();
                std::fs::write(format!("{dir}/g{k}_{i}.segs"), segs.join("\n")).unwrap();
            }
            acc[*k].0 += loss::snr_db(&out[skip..], &run.output[skip..]).db;
            acc[*k].1 += 1;
        }
        let r: Vec<String> = acc.iter().map(|(s, n)| format!("{:.4}", if *n > 0 { s / *n as f64 } else { 0.0 })).collect();
        println!("{}", r.join(" "));
    }
}
