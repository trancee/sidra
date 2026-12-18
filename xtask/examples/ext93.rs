//! PROTOTYPE (issue 93, throwaway): black-box steps of EXT IN into the filter. From a base
//! state (silent voices, FILT 00), switches to each test state and reports the output jump at
//! 1, 10 and 100 ms for the oracle and the shipped model, scaled by the volume step's gain.
use sidra_sid::registry::{self, Params};
use sidra_sid::{BoardKind, Model};
use xtask::fit::{CACHE_DIR, Command, Group, PAL, Stimulus, capture, harness, simulate};

const MS: u32 = PAL / 1000;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut cases: Vec<(String, Vec<(u8, u8)>)> = vec![("vol 0->F (gain ref)".into(), vec![(0x18, 0x0F)])];
    for (filt, mode) in [(0x01u8, 0x0Fu8), (0x07, 0x0F), (0x0F, 0x0F), (0x01, 0x1F), (0x07, 0x1F), (0x0F, 0x1F)] {
        cases.push((
            format!("fc 1024 res 0 mode {mode:02X} filt 00->{filt:02X}"),
            vec![(0x15, 0), (0x16, 0x80), (0x18, mode), (0xFF, 0), (0x17, filt)],
        ));
    }
    for fc in [0u16, 1024, 2047] {
        for res in [0x00u8, 0xF0] {
            for mode in [0x0Fu8, 0x1F, 0x2F, 0x4F, 0x7F] {
                cases.push((
                    format!("fc {fc:4} res {:X} mode {mode:02X} filt 00->08", res >> 4),
                    vec![
                        (0x15, (fc & 7) as u8),
                        (0x16, (fc >> 3) as u8),
                        (0x18, mode),
                        (0x17, res),
                        (0xFF, 0),
                        (0x17, res | 0x08),
                    ],
                ));
            }
        }
    }
    let mut commands = vec![Command::Write(0x18, 0x0F), Command::Clock(1000 * MS)];
    let mut marks = Vec::new();
    let mut at = 1000 * MS as usize;
    for (_, writes) in &cases {
        // Base: silent voices, nothing filtered, mode off, volume 0, for 600 ms.
        for (r, v) in [(0x17, 0x00), (0x18, 0x00)] {
            commands.push(Command::Write(r, v));
        }
        let mut pre: Vec<(u8, u8)> = Vec::new();
        let mut post: Vec<(u8, u8)> = writes.clone();
        if let Some(split) = writes.iter().position(|w| w.0 == 0xFF) {
            pre = writes[..split].to_vec();
            post = writes[split + 1..].to_vec();
        }
        for (r, v) in pre {
            commands.push(Command::Write(r, v));
        }
        commands.push(Command::Clock(600 * MS));
        at += 600 * MS as usize;
        marks.push(at);
        for (r, v) in post {
            commands.push(Command::Write(r, v));
        }
        commands.push(Command::Clock(300 * MS));
        at += 300 * MS as usize;
    }
    let stimulus = Stimulus { group: Group::Distortion, model: Model::Mos6581, clock: PAL, commands };
    let oracle: Vec<f64> = capture(&harness(root).unwrap(), &stimulus, &root.join(CACHE_DIR))
        .unwrap()
        .output
        .iter()
        .map(|&x| f64::from(x))
        .collect();
    let params = *Params::of(Model::Mos6581);
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.230_474_401_197_270_1;
    let model = simulate(&params, &board, &stimulus).output;
    let jump = |s: &[f64], m: usize, d: usize| {
        let mean = |r: std::ops::Range<usize>| s[r.clone()].iter().sum::<f64>() / r.len() as f64;
        mean(m + d * MS as usize..m + (d + 1) * MS as usize) - mean(m - 2 * MS as usize..m)
    };
    let g = jump(&oracle, marks[0], 1) / jump(&model, marks[0], 1);
    println!("gain {g:.1}");
    for ((name, _), &m) in cases.iter().zip(&marks) {
        let row: Vec<String> = [1, 10, 100]
            .iter()
            .map(|&d| format!("{:8.0} {:8.0}", jump(&oracle, m, d), g * jump(&model, m, d)))
            .collect();
        println!("{name:38} | {}", row.join(" | "));
    }
}
