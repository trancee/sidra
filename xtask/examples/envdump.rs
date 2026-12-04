// PROTOTYPE, delete me: dumps env_test screen grids.
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;
fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let booted = xtask::t1::boot(&root.join("files/ROM"), Cpu::new(Regs::default()), CiaModel::Mos6526, Revision::Mos6569, Model::Mos6581).unwrap();
    for name in std::env::args().skip(1) {
        let prg = std::fs::read(root.join(".cache/vice-testprogs-r46460/SID").join(&name)).unwrap();
        let mut c = booted.clone();
        c.autostart(&prg).unwrap();
        let o = c.run_test(40_000_000);
        println!("{name}: {o:?}");
        let ram = c.ram();
        for r in 0..12 {
            let row = |b: usize| (0..16).map(|i| format!("{:02x} ", ram[b + r * 40 + i])).collect::<String>();
            println!("{} | {}", row(0x452), row(0x466));
        }
    }
}
