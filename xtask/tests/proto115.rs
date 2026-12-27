//! PROTOTYPE (issue 115, throwaway): replays a `sidra dump` stream into a fresh sidra chip and
//! board, and writes the reSIDfp fit-oracle stimulus for the same stream.
//!
//! DUMP=<file> OUT=<prefix> cargo test --release -p xtask --test proto115 -- --ignored
//! Writes `<prefix>.sidra.f32` (volts per φ2 cycle) and `<prefix>.stim` (oracle stdin).

use sidra_sid::{Board, BoardKind, Model, Sid};
use std::io::Write;

#[test]
#[ignore]
fn replay_dump_on_both_chips() {
    let dump = std::fs::read_to_string(std::env::var("DUMP").unwrap()).unwrap();
    let out = std::env::var("OUT").unwrap();
    let total: u64 = std::env::var("CYCLES").map_or(985_248 * 60, |c| c.parse().unwrap());
    let solo: Option<u8> = std::env::var("SOLO").ok().map(|v| v.parse().unwrap());
    let rot: u8 = std::env::var("ROT").map_or(0, |v| v.parse().unwrap());
    let nofilt = std::env::var("NOFILT").is_ok();
    let mut writes = Vec::new();
    for line in dump.lines().skip(1) {
        let f: Vec<u64> = line.split(' ').map(|x| x.parse().unwrap()).collect();
        let (mut reg, mut value) = (f[2] as u8, f[3] as u8);
        if reg < 0x15 {
            reg = (reg / 7 + rot) % 3 * 7 + reg % 7;
        }
        if solo.is_some_and(|v| reg < 0x15 && reg / 7 != v) {
            continue;
        }
        if nofilt && reg == 0x17 {
            value &= 0xF0;
        }
        if f[1] == 0 && f[0] < total {
            writes.push((f[0], reg, value));
        }
    }
    let mut sid = Sid::new(Model::Mos6581);
    let mut board = Board::new(BoardKind::for_model(Model::Mos6581));
    board.set_clock(985_248);
    let mut samples = Vec::with_capacity(total as usize * 4);
    let mut regs3 = Vec::with_capacity(total as usize * 2);
    let mut stim = String::new();
    let mut now = 0u64;
    let mut next = 0;
    while now < total {
        while next < writes.len() && writes[next].0 == now {
            let (_, reg, value) = writes[next];
            sid.write(reg, value);
            stim.push_str(&format!("w {reg:02x} {value:02x}\n"));
            next += 1;
        }
        let until = writes.get(next).map_or(total, |w| w.0.min(total));
        stim.push_str(&format!("c {}\n", until - now));
        for _ in now..until {
            sid.clock(1);
            samples.extend_from_slice(&board.clock(sid.output()).to_le_bytes());
            regs3.push(sid.read(0x1B));
            regs3.push(sid.read(0x1C));
        }
        now = until;
    }
    std::fs::File::create(format!("{out}.sidra.f32"))
        .unwrap()
        .write_all(&samples)
        .unwrap();
    std::fs::write(format!("{out}.stim"), stim).unwrap();
    std::fs::write(format!("{out}.regs3"), regs3).unwrap();
}
