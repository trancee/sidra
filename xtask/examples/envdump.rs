// PROTOTYPE, delete me (issue 86): dumps env_test grids, measured | reference.
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;
fn main() {
    if std::env::var("TRACE").is_ok() { sidra_sid::TRACE_ON.store(true, std::sync::atomic::Ordering::Relaxed); unsafe { sidra_sid::TRACE_FN = Some(|a| eprint!("{a}")); } }
    if let Ok(k) = std::env::var("KN") {
        for (i, v) in k.split(',').enumerate() { sidra_sid::KNOBS[i].store(v.parse().unwrap(), std::sync::atomic::Ordering::Relaxed); }
        sidra_sid::KNOB_ON.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let booted = xtask::t1::boot(&root.join("files/ROM"), Cpu::new(Regs::default()), CiaModel::Mos6526, Revision::Mos6569, Model::Mos6581).unwrap();
    for name in std::env::args().skip(1) {
        let prg = std::fs::read(root.join(".cache/vice-testprogs-r46460/SID/env_test").join(&name)).unwrap();
        let mut c = booted.clone();
        c.autostart(&prg).unwrap();
        let o = c.run_test(40_000_000);
        let ram = c.ram();
        let bad: usize = (0..12).map(|r| (0..16).filter(|&i| ram[0x452 + r * 40 + i] != ram[0x466 + r * 40 + i]).count()).sum();
        println!("{name}: {o:?} bad cells {bad}");
        if std::env::var("BRIEF").is_ok() { continue; }
        for r in 0..12 {
            let row = |b: usize| (0..16).map(|i| format!("{:02x} ", ram[b + r * 40 + i])).collect::<String>();
            let bad = (0..16).filter(|&i| ram[0x452 + r * 40 + i] != ram[0x466 + r * 40 + i]).count();
            println!("{} | {} {}", row(0x452), row(0x466), if bad > 0 { "*" } else { "" });
        }
    }
}
