//! PROTOTYPE (issue 87 diagnosis, throwaway): grid voice_volts zero/range against dac/dc SNR.
use sidra_sid::Model;
use xtask::fit::{self, Group, PAL, loss::snr_db, stage::Candidate};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let refs: Vec<_> = fit::stimuli(Model::Mos6581, PAL)
        .into_iter()
        .filter(|s| [Group::Dac, Group::Dc].contains(&s.group))
        .map(|s| {
            let c = fit::capture(&harness, &s, &cache).unwrap();
            (s, c)
        })
        .collect();
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let stdin = std::io::stdin();
    for line in std::io::BufRead::lines(stdin.lock()) {
        let v: Vec<f64> = line
            .unwrap()
            .split_whitespace()
            .map(|a| a.parse().unwrap())
            .collect();
        let _ = &args;
        let (z, r, dc, gain, swing) = (v[0], v[1], v[2] as u16, v[3], v[4]);
        {
            let mut c = Candidate::initial(Model::Mos6581);
            if let sidra_sid::registry::Filter::Die(d) = &mut c.params.filter {
                d.amp.value.gain = gain;
                d.amp.value.swing = swing;
                if std::env::var("BINVOL").is_ok() {
                    d.resistors.value.vol = [792.0, 396.0, 198.0, 99.0];
                }
            }
            c.board.highpass.value = 1.206;
            c.params.voice_dc.value = dc;
            c.params.voice_volts.value.zero = z;
            c.params.voice_volts.value.range = r;
            let mut line = format!("zero {z:5.2} range {r:5.2}");
            for (s, cap) in &refs {
                let run = fit::simulate(&c.params, &c.board, s);
                let o: Vec<f64> = cap.output.iter().map(|&x| f64::from(x)).collect();
                let skip = 985_248;
                let l = snr_db(&o[skip..], &run.output[skip..]);
                line += &format!("  {:?} {:6.2} dB g {:8.0}", s.group, l.db, l.gain);
            }
            println!("{line}");
            use std::io::Write;
            std::io::stdout().flush().unwrap();
        }
    }
}
