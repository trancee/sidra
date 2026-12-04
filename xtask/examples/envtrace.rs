// PROTOTYPE, delete me: traces SID I/O in env_test.
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, Observer, PowerLine, Roms};
use sidra_player::SidBank;
use sidra_sid::Model;
#[derive(Clone, Default)]
struct Log(Vec<(u64, u16, u8, bool)>, bool);
impl Observer for Log {
    fn io(&mut self, c: u64, a: u16, v: u8, w: bool) {
        if (0xD400..0xD800).contains(&a) && self.0.len() < 400 { self.0.push((c, a, v, w)); }
    }
}
fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let dir = root.join("files/ROM");
    let r = |n: &str| std::fs::read(dir.join(n)).unwrap();
    let roms = Roms::new(&r("basic.901226-01.bin"), &r("kernal.901227-03.bin"), &r("characters.901225-01.bin")).unwrap();
    let chips = Chips { vic: Vic::new(Revision::Mos6569), cia1: Cia::new(CiaModel::Mos6526, Output::Irq), cia2: Cia::new(CiaModel::Mos6526, Output::Nmi), sid: SidBank::new(&[Model::Mos6581]) };
    let config = Config { exit_register: true, power_line: PowerLine::PAL, ..Config::default() };
    let mut c = Machine::new(Cpu::new(Regs::default()), roms, config, chips, Log::default()).unwrap();
    c.cold_boot(5_000_000).unwrap();
    let name = std::env::args().nth(1).unwrap();
    let prg = std::fs::read(root.join(".cache/vice-testprogs-r46460/SID").join(&name)).unwrap();
    c.autostart(&prg).unwrap();
    // can't mutate observer directly? use unsafe-free approach: run then print
    let _ = &mut c;
    let o = c.run_test(40_000_000);
    println!("{o:?}");
    let mut prev = 0;
    for &(cy, a, v, w) in &c.observer().0 { println!("{cy:>10} +{:<4} {} {:04x} {:02x}", cy - prev, if w {"W"} else {"R"}, a, v); prev = cy; }
}
