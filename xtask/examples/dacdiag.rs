//! PROTOTYPE (issue 87 diagnosis, throwaway): dumps oracle vs sidra for the dac/dc stimuli.
use sidra_sid::Model;
use std::io::Write;
use xtask::fit::{self, Group, PAL, stage::Candidate};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let out = root.join(".cache/diag87");
    std::fs::create_dir_all(&out).unwrap();
    let hp: f64 = std::env::args()
        .nth(1)
        .map_or(1.206, |s| s.parse().unwrap());
    for s in fit::stimuli(Model::Mos6581, PAL) {
        if ![Group::Dac, Group::Dc, Group::Distortion].contains(&s.group) {
            continue;
        }
        let cap = fit::capture(&harness, &s, &cache).unwrap();
        let c = Candidate::initial(Model::Mos6581);
        let mut board = c.board;
        board.highpass.value = hp;
        let mut params = c.params;
        params.voice_dc.value = std::env::args()
            .nth(2)
            .map_or(0x380, |s| u16::from_str_radix(&s, 16).unwrap());
        let run = fit::simulate(&params, &board, &s);
        let mut f = std::fs::File::create(out.join(format!("{}.f64", s.group.key()))).unwrap();
        for (o, r) in cap.output.iter().zip(&run.output) {
            f.write_all(&f64::from(*o).to_le_bytes()).unwrap();
            f.write_all(&r.to_le_bytes()).unwrap();
        }
        let segs: Vec<String> = s
            .segments()
            .iter()
            .map(|g| format!("{} {} {:02x?}", g.start, g.len, &g.regs))
            .collect();
        std::fs::write(out.join(format!("{}.segs", s.group.key())), segs.join("\n")).unwrap();
    }
}
