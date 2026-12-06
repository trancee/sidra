//! PROTOTYPE (issue 89 diagnosis, throwaway): oracle vs sidra for the filter stimulus with
//! voice 1 routed direct, isolating the noise source from the filter.
use sidra_sid::Model;
use sidra_sid::registry::Params;
use std::io::Write;
use xtask::fit::{self, Group, PAL};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let out = root.join(".cache/diag89");
    let params = *Params::of(Model::Mos6581);
    let mut board =
        *sidra_sid::registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.224;
    for s in fit::stimuli(Model::Mos6581, PAL) {
        if s.group != Group::Filter {
            continue;
        }
        let mut direct = s.clone();
        for c in &mut direct.commands {
            if let fit::Command::Write(0x17, v) = c {
                *v &= 0xF0;
            }
        }
        let cap = fit::capture(&harness, &direct, &cache).unwrap();
        let run = fit::simulate(&params, &board, &direct);
        let mut f = std::io::BufWriter::new(std::fs::File::create(out.join("direct.f32")).unwrap());
        for (o, r) in cap.output.iter().zip(&run.output) {
            f.write_all(&(f64::from(*o) as f32).to_le_bytes()).unwrap();
            f.write_all(&(*r as f32).to_le_bytes()).unwrap();
        }
    }
}
