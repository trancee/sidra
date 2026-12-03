//! 6510 CPU: per-cycle state machine, including illegal opcodes.
//!
//! Each [`Cpu::step`] is one φ2 cycle and performs exactly one bus access, following the
//! per-cycle tables in `docs/64doc.txt` ("6510 Instructions by Addressing Modes").

#![no_std]

/// The CPU's view of the system bus. Each call is one bus cycle.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);
}

/// The programmer-visible registers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
}

/// Status register bits.
pub mod flag {
    pub const C: u8 = 0x01;
    pub const Z: u8 = 0x02;
    pub const I: u8 = 0x04;
    pub const D: u8 = 0x08;
    pub const V: u8 = 0x40;
    pub const N: u8 = 0x80;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Imp,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Absx,
    Absy,
    Izx,
    Izy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Ora,
    And,
    Eor,
    Adc,
    Sta,
    Lda,
    Cmp,
    Sbc,
    Ldx,
    Ldy,
    Stx,
    Sty,
    Cpx,
    Cpy,
    Bit,
    Tax,
    Tay,
    Txa,
    Tya,
    Tsx,
    Txs,
    Inx,
    Iny,
    Dex,
    Dey,
    Clc,
    Sec,
    Cli,
    Sei,
    Clv,
    Cld,
    Sed,
    Nop,
}

impl Op {
    fn is_write(self) -> bool {
        matches!(self, Op::Sta | Op::Stx | Op::Sty)
    }
}

/// Decodes the opcodes implemented so far (`docs/64doc.txt` opcode matrix).
fn decode(opcode: u8) -> Option<(Op, Mode)> {
    use Mode::*;
    use Op::*;
    // The `cc = 01` column: ORA AND EOR ADC STA LDA CMP SBC across eight addressing modes.
    if opcode & 0x03 == 0x01 && opcode != 0x89 {
        let op = [Ora, And, Eor, Adc, Sta, Lda, Cmp, Sbc][usize::from(opcode >> 5)];
        let mode = [Izx, Zp, Imm, Abs, Izy, Zpx, Absy, Absx][usize::from((opcode >> 2) & 7)];
        return Some((op, mode));
    }
    Some(match opcode {
        0xA2 => (Ldx, Imm),
        0xA6 => (Ldx, Zp),
        0xB6 => (Ldx, Zpy),
        0xAE => (Ldx, Abs),
        0xBE => (Ldx, Absy),
        0xA0 => (Ldy, Imm),
        0xA4 => (Ldy, Zp),
        0xB4 => (Ldy, Zpx),
        0xAC => (Ldy, Abs),
        0xBC => (Ldy, Absx),
        0x86 => (Stx, Zp),
        0x96 => (Stx, Zpy),
        0x8E => (Stx, Abs),
        0x84 => (Sty, Zp),
        0x94 => (Sty, Zpx),
        0x8C => (Sty, Abs),
        0xE0 => (Cpx, Imm),
        0xE4 => (Cpx, Zp),
        0xEC => (Cpx, Abs),
        0xC0 => (Cpy, Imm),
        0xC4 => (Cpy, Zp),
        0xCC => (Cpy, Abs),
        0x24 => (Bit, Zp),
        0x2C => (Bit, Abs),
        0xAA => (Tax, Imp),
        0xA8 => (Tay, Imp),
        0x8A => (Txa, Imp),
        0x98 => (Tya, Imp),
        0xBA => (Tsx, Imp),
        0x9A => (Txs, Imp),
        0xE8 => (Inx, Imp),
        0xC8 => (Iny, Imp),
        0xCA => (Dex, Imp),
        0x88 => (Dey, Imp),
        0x18 => (Clc, Imp),
        0x38 => (Sec, Imp),
        0x58 => (Cli, Imp),
        0x78 => (Sei, Imp),
        0xB8 => (Clv, Imp),
        0xD8 => (Cld, Imp),
        0xF8 => (Sed, Imp),
        0xEA => (Nop, Imp),
        _ => return None,
    })
}

pub struct Cpu {
    pub regs: Regs,
    /// Cycle within the current instruction; 0 means the next step fetches an opcode.
    t: u8,
    op: Op,
    mode: Mode,
    /// Effective address, possibly with an unfixed high byte.
    addr: u16,
    /// Zero-page pointer for the indirect modes.
    ptr: u8,
    /// The indexed low byte carried into the high byte.
    carry: bool,
    halted: Option<u8>,
}

impl Cpu {
    pub fn new(regs: Regs) -> Self {
        Self {
            regs,
            t: 0,
            op: Op::Nop,
            mode: Mode::Imp,
            addr: 0,
            ptr: 0,
            carry: false,
            halted: None,
        }
    }

    /// True when the next [`Cpu::step`] fetches an opcode.
    pub fn at_boundary(&self) -> bool {
        self.t == 0
    }

    /// The opcode that halted the CPU, if any. A halted CPU keeps reading the address after it
    /// and never executes another instruction.
    pub fn halted(&self) -> Option<u8> {
        self.halted
    }

    fn fetch(&mut self, bus: &mut impl Bus) -> u8 {
        let value = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        value
    }

    fn set_nz(&mut self, value: u8) {
        self.regs.p &= !(flag::N | flag::Z);
        self.regs.p |= value & flag::N;
        if value == 0 {
            self.regs.p |= flag::Z;
        }
    }

    fn set_flag(&mut self, mask: u8, on: bool) {
        if on {
            self.regs.p |= mask;
        } else {
            self.regs.p &= !mask;
        }
    }

    fn compare(&mut self, reg: u8, value: u8) {
        self.set_flag(flag::C, reg >= value);
        self.set_nz(reg.wrapping_sub(value));
    }

    fn add(&mut self, value: u8) {
        let a = self.regs.a;
        let sum = u16::from(a) + u16::from(value) + u16::from(self.regs.p & flag::C);
        let result = sum as u8;
        self.set_flag(flag::C, sum > 0xFF);
        self.set_flag(flag::V, (a ^ result) & (value ^ result) & 0x80 != 0);
        self.set_nz(result);
        self.regs.a = result;
    }

    fn read_op(&mut self, value: u8) {
        let r = &mut self.regs;
        match self.op {
            Op::Ora => r.a |= value,
            Op::And => r.a &= value,
            Op::Eor => r.a ^= value,
            Op::Lda => r.a = value,
            Op::Ldx => r.x = value,
            Op::Ldy => r.y = value,
            Op::Adc => return self.add(value),
            Op::Sbc => return self.add(!value),
            Op::Cmp => return self.compare(self.regs.a, value),
            Op::Cpx => return self.compare(self.regs.x, value),
            Op::Cpy => return self.compare(self.regs.y, value),
            _ => {
                // BIT
                self.regs.p =
                    (self.regs.p & !(flag::N | flag::V | flag::Z)) | (value & (flag::N | flag::V));
                self.set_flag(flag::Z, self.regs.a & value == 0);
                return;
            }
        }
        let value = match self.op {
            Op::Ldx => self.regs.x,
            Op::Ldy => self.regs.y,
            _ => self.regs.a,
        };
        self.set_nz(value);
    }

    fn write_value(&self) -> u8 {
        match self.op {
            Op::Stx => self.regs.x,
            Op::Sty => self.regs.y,
            _ => self.regs.a,
        }
    }

    fn implied(&mut self) {
        let r = &mut self.regs;
        let nz = match self.op {
            Op::Tax => {
                r.x = r.a;
                r.x
            }
            Op::Tay => {
                r.y = r.a;
                r.y
            }
            Op::Txa => {
                r.a = r.x;
                r.a
            }
            Op::Tya => {
                r.a = r.y;
                r.a
            }
            Op::Tsx => {
                r.x = r.s;
                r.x
            }
            Op::Inx => {
                r.x = r.x.wrapping_add(1);
                r.x
            }
            Op::Iny => {
                r.y = r.y.wrapping_add(1);
                r.y
            }
            Op::Dex => {
                r.x = r.x.wrapping_sub(1);
                r.x
            }
            Op::Dey => {
                r.y = r.y.wrapping_sub(1);
                r.y
            }
            Op::Txs => return r.s = r.x,
            Op::Clc => return self.set_flag(flag::C, false),
            Op::Sec => return self.set_flag(flag::C, true),
            Op::Cli => return self.set_flag(flag::I, false),
            Op::Sei => return self.set_flag(flag::I, true),
            Op::Clv => return self.set_flag(flag::V, false),
            Op::Cld => return self.set_flag(flag::D, false),
            Op::Sed => return self.set_flag(flag::D, true),
            _ => return,
        };
        self.set_nz(nz);
    }

    /// The effective-address cycle: a read or write, then the instruction ends.
    fn access(&mut self, bus: &mut impl Bus) {
        if self.op.is_write() {
            bus.write(self.addr, self.write_value());
        } else {
            let value = bus.read(self.addr);
            self.read_op(value);
        }
        self.t = 0;
    }

    /// The cycle after an indexed address was formed: reads skip it unless the page was
    /// crossed; otherwise it reads the unfixed address and fixes the high byte.
    fn fix(&mut self, bus: &mut impl Bus) {
        if !self.carry && !self.op.is_write() {
            return self.access(bus);
        }
        bus.read(self.addr);
        if self.carry {
            self.addr = self.addr.wrapping_add(0x100);
        }
    }

    fn index(&mut self, lo: u8, hi: u8, index: u8) {
        let (lo, carry) = lo.overflowing_add(index);
        self.addr = u16::from_le_bytes([lo, hi]);
        self.carry = carry;
    }

    /// Runs one φ2 cycle: exactly one bus access.
    pub fn step(&mut self, bus: &mut impl Bus) {
        if self.halted.is_some() {
            bus.read(self.regs.pc);
            return;
        }
        let t = self.t;
        if t == 0 {
            let opcode = self.fetch(bus);
            match decode(opcode) {
                Some((op, mode)) => {
                    self.op = op;
                    self.mode = mode;
                    self.t = 1;
                }
                None => self.halted = Some(opcode),
            }
            return;
        }
        self.t += 1;
        let (x, y) = (self.regs.x, self.regs.y);
        match (self.mode, t) {
            (Mode::Imp, _) => {
                bus.read(self.regs.pc);
                self.implied();
                self.t = 0;
            }
            (Mode::Imm, _) => {
                let value = self.fetch(bus);
                self.read_op(value);
                self.t = 0;
            }
            (Mode::Zp | Mode::Zpx | Mode::Zpy | Mode::Abs | Mode::Absx | Mode::Absy, 1) => {
                self.addr = u16::from(self.fetch(bus));
            }
            (Mode::Zpx | Mode::Zpy, 2) => {
                bus.read(self.addr);
                let index = if self.mode == Mode::Zpx { x } else { y };
                self.addr = u16::from((self.addr as u8).wrapping_add(index));
            }
            (Mode::Abs | Mode::Absx | Mode::Absy, 2) => {
                let hi = self.fetch(bus);
                let index = match self.mode {
                    Mode::Absx => x,
                    Mode::Absy => y,
                    _ => 0,
                };
                self.index(self.addr as u8, hi, index);
            }
            (Mode::Absx | Mode::Absy, 3) => self.fix(bus),
            (Mode::Izx | Mode::Izy, 1) => self.ptr = self.fetch(bus),
            (Mode::Izx, 2) => {
                bus.read(u16::from(self.ptr));
                self.ptr = self.ptr.wrapping_add(x);
            }
            (Mode::Izx, 3) => self.addr = u16::from(bus.read(u16::from(self.ptr))),
            (Mode::Izx, 4) => {
                let hi = bus.read(u16::from(self.ptr.wrapping_add(1)));
                self.addr |= u16::from(hi) << 8;
            }
            (Mode::Izy, 2) => self.addr = u16::from(bus.read(u16::from(self.ptr))),
            (Mode::Izy, 3) => {
                let hi = bus.read(u16::from(self.ptr.wrapping_add(1)));
                self.index(self.addr as u8, hi, y);
            }
            (Mode::Izy, 4) => self.fix(bus),
            _ => self.access(bus),
        }
    }
}
