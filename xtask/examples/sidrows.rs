// PROTOTYPE, delete me: runs the 6581 SID rows only.
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;
use xtask::t1::vice;
fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let dir = root.join(".cache/vice-testprogs-r46460");
    let rows = vice::parse(&std::fs::read_to_string(dir.join("testbench/x64sc-testlist.txt")).unwrap()).unwrap();
    let booted = xtask::t1::boot(&root.join("files/ROM"), Cpu::new(Regs::default()), CiaModel::Mos6526, Revision::Mos6569, Model::Mos6581).unwrap();
    let filt = std::env::args().nth(1).unwrap_or_default();
    let rows: Vec<_> = rows.into_iter().filter(|r| r.dir.starts_with("SID/") && r.sid == Model::Mos6581 && r.cia == CiaModel::Mos6526 && r.prg.contains(&filt)).collect();
    let out: Vec<_> = std::thread::scope(|s| rows.iter().map(|r| s.spawn(|| format!("{}/{}: {}", r.dir, r.prg, vice::run(&booted, &dir, r)))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    let pass = out.iter().filter(|l| l.ends_with(": pass")).count();
    for l in &out { if !l.ends_with(": pass") { println!("{l}"); } }
    println!("{pass}/{} pass", out.len());
}
