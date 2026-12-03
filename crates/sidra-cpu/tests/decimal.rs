//! S4: NMOS decimal mode and the illegal opcodes built on ADC, SBC and CMP, against the test
//! programs embedded in `docs/64doc.txt`.
//!
//! Each program tests every A/operand/carry combination, ends with RTS on success and stops with
//! BRK on the first mismatch. They are decoded from the document at test time.

use sidra_cpu::{Bus, Cpu, Regs};

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.0[addr as usize] = value;
    }
}

/// Decodes the uuencoded file `name` from `docs/64doc.txt`.
fn program(name: &str) -> Vec<u8> {
    let doc = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/64doc.txt")).unwrap();
    let doc = String::from_utf8_lossy(&doc);
    let header = format!(" {name}\n");
    let start = doc
        .find(&format!("begin 600{header}"))
        .or_else(|| doc.find(&format!("begin 644{header}")));
    let body = &doc[start.unwrap_or_else(|| panic!("no {name} in 64doc"))..];
    let mut out = Vec::new();
    for line in body.lines().skip(1).take_while(|l| *l != "end") {
        let six = |c: u8| (c.wrapping_sub(b' ')) & 0x3F;
        let bytes = line.as_bytes();
        let Some(&len) = bytes.first() else { continue };
        let len = usize::from(six(len));
        let mut decoded = Vec::new();
        for group in bytes[1..].chunks(4) {
            let mut quad = [0u8; 4];
            for (q, &c) in quad.iter_mut().zip(group) {
                *q = six(c);
            }
            decoded.extend([
                quad[0] << 2 | quad[1] >> 4,
                quad[1] << 4 | quad[2] >> 2,
                quad[2] << 6 | quad[3],
            ]);
        }
        out.extend(&decoded[..len.min(decoded.len())]);
    }
    out
}

const SUCCESS: u16 = 0xFFF0;
const FAILURE: u16 = 0xFF00;

/// Loads the PRG, calls its machine code (BASIC `SYS PEEK(43)+256*PEEK(44)+26`) as a
/// subroutine and returns the address it stopped at.
fn run(name: &str) -> u16 {
    run_for(name, 100_000_000)
}

/// Like [`run`], with a cycle budget.
fn run_for(name: &str, cycles: u64) -> u16 {
    let prg = program(name);
    let load = u16::from_le_bytes([prg[0], prg[1]]);
    assert_eq!(load, 0x0801, "{name} load address");
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[0x0801..0x0801 + prg.len() - 2].copy_from_slice(&prg[2..]);
    ram.0[0x2B..0x2D].copy_from_slice(&[0x01, 0x08]);
    // RTS from the program lands on SUCCESS; BRK vectors to FAILURE.
    let ret = SUCCESS - 1;
    ram.0[0x01FE..0x0200].copy_from_slice(&ret.to_le_bytes());
    ram.0[0xFFFE..].copy_from_slice(&FAILURE.to_le_bytes());
    // The SBX tests print progress dots through the KERNAL's CHROUT; return straight away.
    ram.0[0xFFD2] = 0x60;
    let mut cpu = Cpu::new(Regs {
        s: 0xFD,
        p: 0x24,
        pc: 0x0801 + 26,
        ..Regs::default()
    });
    for _ in 0..cycles {
        cpu.step(&mut ram);
        if cpu.at_boundary() && matches!(cpu.regs.pc, SUCCESS | FAILURE) {
            break;
        }
    }
    assert_eq!(cpu.halted(), None, "{name}");
    cpu.regs.pc
}

#[test]
fn decimal_adc_matches_every_nmos_combination() {
    assert_eq!(run("dadc"), SUCCESS);
}

#[test]
fn decimal_sbc_matches_every_nmos_combination() {
    assert_eq!(run("dsbc"), SUCCESS);
}

#[test]
fn sbc_and_cmp_flags_ignore_the_decimal_flag() {
    assert_eq!(run("dsbc-cmp-flags"), SUCCESS);
}

#[test]
fn rra_inherits_decimal_adc() {
    assert_eq!(run("droradc"), SUCCESS);
}

#[test]
fn isc_inherits_decimal_sbc() {
    assert_eq!(run("dincsbc"), SUCCESS);
}

#[test]
fn isc_and_dcp_flags_ignore_the_decimal_flag() {
    assert_eq!(run("dincsbc-deccmp"), SUCCESS);
}

/// 33554432 SBX combinations; slow, so it runs in the M1 gate (`--ignored`).
#[test]
#[ignore = "slow: about 10^9 cycles; run in the M1 gate"]
fn sbx_leaves_v_alone() {
    assert_eq!(run_for("vsbx", 20_000_000_000), SUCCESS);
}

/// 67108864 SBX combinations over every D and C; slow, so it runs in the M1 gate.
#[test]
#[ignore = "slow: about 10^9 cycles; run in the M1 gate"]
fn sbx_subtracts_from_a_and_x_ignoring_c_and_d() {
    assert_eq!(run_for("sbx", 20_000_000_000), SUCCESS);
}
