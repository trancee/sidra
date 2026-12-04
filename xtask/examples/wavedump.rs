// PROTOTYPE, delete me.
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;
fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let booted = xtask::t1::boot(&root.join("files/ROM"), Cpu::new(Regs::default()), CiaModel::Mos6526, Revision::Mos6569, Model::Mos6581).unwrap();
    let prg = std::fs::read(root.join(".cache/vice-testprogs-r46460/SID/waveforms/waveforms-80-6581.prg")).unwrap();
    let mut c = booted.clone();
    c.autostart(&prg).unwrap();
    println!("{:?}", c.run_test(40_000_000));
    let ram = c.ram();
    for r in 0..8 { 
        let ours: String = (0..32).map(|i| format!("{:02x}", ram[0x400 + r*32 + i])).collect();
        let refr: String = (0..32).map(|i| format!("{:02x}", ram[0x4800 + r*32 + i])).collect();
        println!("{ours}\n{refr}\n");
    }
}
