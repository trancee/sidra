//! PROTOTYPE (issue 89 diagnosis, throwaway): dumps oracle vs sidra for the filter stimulus.
//! Args: vt kp n (VCR); env RESINV=1 inverts the RES switch sense via the param bits.
use sidra_sid::Model;
use sidra_sid::registry::{Filter, Params};
use std::io::Write;
use xtask::fit::{self, Group, PAL};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let out = root.join(".cache/diag89");
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let mut params = *Params::of(Model::Mos6581);
    if let Filter::Die(d) = &mut params.filter {
        if a.len() >= 3 {
            (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (a[0], a[1], a[2]);
        } else {
            (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (0.33298, 2.73975e-5, 0.99670);
        }
    }
    let mut board =
        *sidra_sid::registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.224;
    for s in fit::stimuli(Model::Mos6581, PAL) {
        if s.group != Group::Filter {
            continue;
        }
        let cap = fit::capture(&harness, &s, &cache).unwrap();
        let run = fit::simulate(&params, &board, &s);
        let mut direct = s.clone();
        for c in &mut direct.commands {
            if let fit::Command::Write(0x17, v) = c {
                *v &= 0xF0;
            }
        }
        let x = fit::simulate(&params, &board, &direct);
        let mut f = std::io::BufWriter::new(std::fs::File::create(out.join("filter.f32")).unwrap());
        for ((o, r), x) in cap.output.iter().zip(&run.output).zip(&x.output) {
            f.write_all(&(f64::from(*o) as f32).to_le_bytes()).unwrap();
            f.write_all(&(*r as f32).to_le_bytes()).unwrap();
            f.write_all(&(*x as f32).to_le_bytes()).unwrap();
        }
        let segs: Vec<String> = s
            .segments()
            .iter()
            .map(|g| format!("{} {} {:02x?}", g.start, g.len, g.regs))
            .collect();
        std::fs::write(out.join("filter.segs"), segs.join("\n")).unwrap();
    }
}
