//! 6510 CPU: per-cycle state machine, including illegal opcodes.
//!
//! Each [`Cpu::step`] is one φ2 cycle and performs exactly one bus access, following the
//! per-cycle tables in `docs/64doc.txt` ("6510 Instructions by Addressing Modes").

#![no_std]

/// The CPU's view of the system bus. Each call is one bus cycle.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);

    /// The RDY line in the current cycle, sampled before that cycle's access. Low means a
    /// DMA (VIC-II bad line or sprite fetch) has claimed the bus: a read cycle is repeated at
    /// the same address, a write cycle goes ahead.
    fn rdy(&self) -> bool {
        true
    }

    /// The wired-OR IRQ line in the current cycle, sampled after that cycle's access. True
    /// means asserted (low on the pin).
    fn irq(&self) -> bool {
        false
    }

    /// The NMI line in the current cycle, sampled after that cycle's access. True means
    /// asserted; the CPU reacts to its edge, not its level.
    fn nmi(&self) -> bool {
        false
    }
}

/// Forwards to the bus, noting whether the cycle wrote.
struct Probe<'a, B> {
    bus: &'a mut B,
    wrote: bool,
}

impl<B: Bus> Bus for Probe<'_, B> {
    fn read(&mut self, addr: u16) -> u8 {
        self.bus.read(addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.wrote = true;
        self.bus.write(addr, value);
    }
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
    Rel,
    Push,
    Pull,
    Jsr,
    Rts,
    Rti,
    Brk,
    Jmp,
    Ind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// A hardware IRQ or NMI: BRK's cycles without the PC increment or B.
    Int,
    /// RESET: an interrupt sequence whose pushes are reads, through `$FFFC`.
    Reset,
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
    Asl,
    Lsr,
    Rol,
    Ror,
    Inc,
    Dec,
    /// A conditional branch; the opcode selects the flag and the value that takes it.
    Branch(u8),
    Pha,
    Php,
    Pla,
    Plp,
    Sax,
    Lax,
    Las,
    Anc,
    Alr,
    Arr,
    Ane,
    Lxa,
    Sbx,
    Slo,
    Rla,
    Sre,
    Rra,
    Dcp,
    Isc,
    Sha,
    Shx,
    Shy,
    Tas,
}

impl Op {
    fn is_write(self) -> bool {
        matches!(self, Op::Sta | Op::Stx | Op::Sty | Op::Sax) || self.is_store_high()
    }

    /// SHA, SHX, SHY and TAS: indexed stores that AND the value with the address high byte + 1.
    fn is_store_high(self) -> bool {
        matches!(self, Op::Sha | Op::Shx | Op::Shy | Op::Tas)
    }

    fn is_rmw(self) -> bool {
        matches!(
            self,
            Op::Asl
                | Op::Lsr
                | Op::Rol
                | Op::Ror
                | Op::Inc
                | Op::Dec
                | Op::Slo
                | Op::Rla
                | Op::Sre
                | Op::Rra
                | Op::Dcp
                | Op::Isc
        )
    }
}

/// The constant LXA ($AB) ORs into A before the AND: 64doc's `$EE` (`docs/64doc.txt`), which
/// Lorenz's `lxab.asm` and VICE testprogs `CPU/lax` check, and VICE's `LXA_MAGIC` in and out
/// of RDY stalls.
const LXA_MAGIC: u8 = 0xEE;

/// The bits of the ANE constant that survive a RDY stall of its operand fetch (VICE
/// testprogs `CPU/ane/readme.txt`: "bit 4 and bit 0 may drop in rdy cycle"; VICE x64sc
/// drops bit 0).
const ANE_RDY_MASK: u8 = 0xEE;

/// Decoded opcodes, built at compile time from [`decode_opcode`].
#[cfg(not(coverage))]
static DECODE: [Option<(Op, Mode)>; 256] = {
    let mut table = [None; 256];
    let mut opcode = 0;
    while opcode < 256 {
        table[opcode] = decode_opcode(opcode as u8);
        opcode += 1;
    }
    table
};

#[cfg(not(coverage))]
fn decode(opcode: u8) -> Option<(Op, Mode)> {
    DECODE[usize::from(opcode)]
}

/// Coverage builds decode at run time so the behavior tests exercise every arm of
/// [`decode_opcode`], which otherwise only runs in the compiler.
#[cfg(coverage)]
fn decode(opcode: u8) -> Option<(Op, Mode)> {
    decode_opcode(opcode)
}

/// Decodes an opcode (`docs/64doc.txt` opcode matrix); `None` is one of the twelve JAMs.
const fn decode_opcode(opcode: u8) -> Option<(Op, Mode)> {
    use Mode::*;
    use Op::*;
    // The `cc = 01` column: ORA AND EOR ADC STA LDA CMP SBC across eight addressing modes.
    if opcode & 0x03 == 0x01 && opcode != 0x89 {
        let op = [Ora, And, Eor, Adc, Sta, Lda, Cmp, Sbc][(opcode >> 5) as usize];
        let mode = [Izx, Zp, Imm, Abs, Izy, Zpx, Absy, Absx][((opcode >> 2) & 7) as usize];
        return Some((op, mode));
    }
    // The `cc = 11` column: the illegal combinations of the `cc = 01` and `cc = 10` columns.
    if opcode & 0x03 == 0x03 {
        let row = (opcode >> 5) as usize;
        let col = ((opcode >> 2) & 7) as usize;
        if col == 2 {
            return Some(([Anc, Anc, Alr, Arr, Ane, Lxa, Sbx, Sbc][row], Imm));
        }
        let mode = match (row, col) {
            // The store and load rows index zp and abs by Y, like STX and LDX.
            (4 | 5, 5) => Zpy,
            (4 | 5, 7) => Absy,
            _ => [Izx, Zp, Imm, Abs, Izy, Zpx, Absy, Absx][col],
        };
        let op = match (row, col) {
            (4, 4 | 7) => Sha,
            (4, 6) => Tas,
            (4, _) => Sax,
            (5, 6) => Las,
            (5, _) => Lax,
            _ => [Slo, Rla, Sre, Rra, Nop, Nop, Dcp, Isc][row],
        };
        return Some((op, mode));
    }
    if opcode & 0x1F == 0x10 {
        return Some((Branch(opcode), Rel));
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
        0x48 => (Pha, Push),
        0x08 => (Php, Push),
        0x68 => (Pla, Pull),
        0x28 => (Plp, Pull),
        0x20 => (Nop, Mode::Jsr),
        0x60 => (Nop, Mode::Rts),
        0x40 => (Nop, Mode::Rti),
        0x00 => (Nop, Mode::Brk),
        0x4C => (Nop, Mode::Jmp),
        0x6C => (Nop, Ind),
        0x0A => (Asl, Imp),
        0x06 => (Asl, Zp),
        0x16 => (Asl, Zpx),
        0x0E => (Asl, Abs),
        0x1E => (Asl, Absx),
        0x4A => (Lsr, Imp),
        0x46 => (Lsr, Zp),
        0x56 => (Lsr, Zpx),
        0x4E => (Lsr, Abs),
        0x5E => (Lsr, Absx),
        0x2A => (Rol, Imp),
        0x26 => (Rol, Zp),
        0x36 => (Rol, Zpx),
        0x2E => (Rol, Abs),
        0x3E => (Rol, Absx),
        0x6A => (Ror, Imp),
        0x66 => (Ror, Zp),
        0x76 => (Ror, Zpx),
        0x6E => (Ror, Abs),
        0x7E => (Ror, Absx),
        0xE6 => (Inc, Zp),
        0xF6 => (Inc, Zpx),
        0xEE => (Inc, Abs),
        0xFE => (Inc, Absx),
        0xC6 => (Dec, Zp),
        0xD6 => (Dec, Zpx),
        0xCE => (Dec, Abs),
        0xDE => (Dec, Absx),
        0x9E => (Shx, Absy),
        0x9C => (Shy, Absx),
        0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => (Nop, Imp),
        0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 => (Nop, Imm),
        0x04 | 0x44 | 0x64 => (Nop, Zp),
        0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => (Nop, Zpx),
        0x0C => (Nop, Abs),
        0x1C | 0x3C | 0x5C | 0x7C | 0xDC | 0xFC => (Nop, Absx),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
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
    /// The value read by an RMW instruction, written back unmodified before the result.
    data: u8,
    /// RMW write cycles still to run after the read: 2, then 1.
    rmw: u8,
    halted: Option<u8>,
    /// Interrupt wanted (NMI latched, or IRQ with I clear) as sampled one and two cycles ago.
    poll: [bool; 2],
    /// Starts an interrupt sequence instead of the next opcode fetch.
    interrupt: bool,
    /// A taken branch skips the poll in its operand-fetch cycle.
    hold_poll: bool,
    /// The NMI line last cycle, for edge detection.
    nmi_line: bool,
    /// An NMI edge seen and not yet serviced.
    nmi: bool,
    /// The vector an interrupt sequence (BRK included) reads, chosen when it pushes P.
    vector: u16,
    /// The last step was a read cycle repeated because RDY was low.
    stalled: bool,
    /// D selects BCD arithmetic; false models a core without decimal mode (the NES 2A03).
    decimal: bool,
    /// The constant ANE ORs into A outside RDY stalls; see [`Cpu::with_ane_magic`].
    ane_magic: u8,
}

impl Cpu {
    /// The constant ANE ($8B) ORs into A before the AND outside RDY stalls: VICE x64sc's `$EF`
    /// (`6510dtvcore.c`), which VICE testprogs `CPU/ane` and real loaders (`readme.txt`:
    /// Spectipede, BMX Racer) need. The constant is unstable and chip-dependent.
    pub const ANE_MAGIC: u8 = 0xEF;

    pub fn new(regs: Regs) -> Self {
        Self {
            regs,
            t: 0,
            op: Op::Nop,
            mode: Mode::Imp,
            addr: 0,
            ptr: 0,
            carry: false,
            data: 0,
            rmw: 0,
            halted: None,
            poll: [false; 2],
            interrupt: false,
            hold_poll: false,
            nmi_line: false,
            nmi: false,
            vector: 0,
            stalled: false,
            decimal: true,
            ane_magic: Self::ANE_MAGIC,
        }
    }

    /// The same core without decimal mode, like the NES 2A03: D is kept in P but ADC, SBC and
    /// their illegal relatives stay binary. Used to run `nestest`.
    pub fn without_decimal(self) -> Self {
        Self {
            decimal: false,
            ..self
        }
    }

    /// The same core with another ANE constant outside RDY stalls; a stall still clears bit 0.
    /// `$EE` is the chip Wolfgang Lorenz recorded his `trap1`–`trap17` results on (64doc's
    /// value).
    pub fn with_ane_magic(self, magic: u8) -> Self {
        Self {
            ane_magic: magic,
            ..self
        }
    }

    /// Decimal arithmetic is on: D is set and the core has decimal mode.
    fn bcd(&self) -> bool {
        self.decimal && self.regs.p & flag::D != 0
    }

    /// Pulls RESET: the next seven cycles read the PC twice, read the stack three times as S
    /// counts down, set I and load the PC from `$FFFC`. A jammed CPU restarts.
    pub fn reset(&mut self) {
        self.halted = None;
        self.t = 0;
        self.rmw = 0;
        self.op = Op::Reset;
        self.interrupt = true;
    }

    /// True when the next [`Cpu::step`] fetches an opcode.
    pub fn at_boundary(&self) -> bool {
        self.t == 0
    }

    /// The JAM opcode that halted the CPU, if any. A jammed CPU keeps reading the address after
    /// it and never executes another instruction.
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

    /// True when the branch `opcode` (`xxy10000`) is taken: `xx` selects N, V, C or Z and
    /// `y` the value that takes it.
    fn taken(&self, opcode: u8) -> bool {
        let mask = [flag::N, flag::V, flag::C, flag::Z][usize::from(opcode >> 6)];
        (self.regs.p & mask != 0) == (opcode & 0x20 != 0)
    }

    fn push(&mut self, bus: &mut impl Bus, value: u8) {
        bus.write(0x0100 | u16::from(self.regs.s), value);
        self.regs.s = self.regs.s.wrapping_sub(1);
    }

    /// Reads the stack at S; `then_inc` increments S afterwards.
    fn stack_read(&mut self, bus: &mut impl Bus, then_inc: bool) -> u8 {
        let value = bus.read(0x0100 | u16::from(self.regs.s));
        if then_inc {
            self.regs.s = self.regs.s.wrapping_add(1);
        }
        value
    }

    /// P as pushed by PHP and BRK: B and bit 5 set.
    fn pushed_p(&self) -> u8 {
        self.regs.p | 0x30
    }

    /// P as pulled by PLP and RTI: bit 5 forced on, B forced off.
    fn set_pulled_p(&mut self, value: u8) {
        self.regs.p = (value | 0x20) & !0x10;
    }

    fn set_pc_hi(&mut self, hi: u8) {
        self.regs.pc = u16::from_le_bytes([self.addr as u8, hi]);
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

    /// ADC; in decimal mode N and V come from the half-fixed result and Z from the binary sum.
    fn adc(&mut self, value: u8) {
        if !self.bcd() {
            return self.add(value);
        }
        let a = self.regs.a;
        let c = self.regs.p & flag::C;
        let mut lo = (a & 0x0F) + (value & 0x0F) + c;
        if lo > 9 {
            lo += 6;
        }
        let mut hi = (a >> 4) + (value >> 4) + u8::from(lo > 0x0F);
        self.set_flag(flag::Z, a.wrapping_add(value).wrapping_add(c) == 0);
        self.set_flag(flag::N, hi & 0x08 != 0);
        self.set_flag(
            flag::V,
            ((hi << 4) ^ a) & 0x80 != 0 && (a ^ value) & 0x80 == 0,
        );
        if hi > 9 {
            hi += 6;
        }
        self.set_flag(flag::C, hi > 0x0F);
        self.regs.a = (hi << 4) | (lo & 0x0F);
    }

    /// SBC; in decimal mode only the result is BCD-corrected, the flags are binary.
    fn sbc(&mut self, value: u8) {
        let a = i16::from(self.regs.a);
        let borrow = i16::from(self.regs.p & flag::C == 0);
        self.add(!value);
        if !self.bcd() {
            return;
        }
        let s = i16::from(value);
        let lo = (a & 0x0F) - (s & 0x0F) - borrow;
        let mut result = if lo & 0x10 != 0 {
            ((lo - 6) & 0x0F) | ((a & 0xF0) - (s & 0xF0) - 0x10)
        } else {
            (lo & 0x0F) | ((a & 0xF0) - (s & 0xF0))
        };
        if result & 0x100 != 0 {
            result -= 0x60;
        }
        self.regs.a = result as u8;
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
            Op::Adc => return self.adc(value),
            Op::Sbc => return self.sbc(value),
            Op::Cmp => return self.compare(self.regs.a, value),
            Op::Cpx => return self.compare(self.regs.x, value),
            Op::Cpy => return self.compare(self.regs.y, value),
            Op::Nop => return,
            Op::Lax => {
                r.a = value;
                r.x = value;
            }
            Op::Las => {
                r.s &= value;
                r.a = r.s;
                r.x = r.s;
            }
            Op::Anc => {
                r.a &= value;
                self.set_flag(flag::C, self.regs.a & 0x80 != 0);
            }
            Op::Alr => {
                let t = r.a & value;
                r.a = t >> 1;
                self.set_flag(flag::C, t & 1 != 0);
            }
            Op::Arr => return self.arr(value),
            // `data` holds the magic constant chosen in the operand fetch.
            Op::Ane => r.a = (r.a | self.data) & r.x & value,
            Op::Lxa => {
                r.a = (r.a | self.data) & value;
                r.x = r.a;
            }
            Op::Sbx => {
                let ax = r.a & r.x;
                self.compare(ax, value);
                self.regs.x = ax.wrapping_sub(value);
                return;
            }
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

    /// ARR: AND, then ROR with ADC-like C and V, and a BCD fix-up in decimal mode
    /// (`docs/64doc.txt`, "$6B ARR").
    fn arr(&mut self, value: u8) {
        let t = self.regs.a & value;
        let c = self.regs.p & flag::C;
        let a = t >> 1 | c << 7;
        self.set_nz(a);
        if !self.bcd() {
            self.set_flag(flag::C, a & 0x40 != 0);
            self.set_flag(flag::V, (a ^ a << 1) & 0x40 != 0);
            self.regs.a = a;
            return;
        }
        // N is the old C, which the ROR already put in bit 7.
        self.set_flag(flag::V, (t ^ a) & 0x40 != 0);
        let (lo, hi) = (t & 0x0F, t >> 4);
        let mut a = a;
        if lo + (lo & 1) > 5 {
            a = (a & 0xF0) | (a.wrapping_add(6) & 0x0F);
        }
        let carry = hi + (hi & 1) > 5;
        if carry {
            a = a.wrapping_add(0x60);
        }
        self.set_flag(flag::C, carry);
        self.regs.a = a;
    }

    /// Shifts, rotates, increments or decrements `value`, setting the flags. The illegal
    /// combinations then apply the result to A as ORA, AND, EOR, ADC, CMP or SBC.
    fn modify(&mut self, value: u8) -> u8 {
        let c = self.regs.p & flag::C;
        let (result, carry) = match self.op {
            Op::Asl | Op::Slo => (value << 1, value >> 7),
            Op::Lsr | Op::Sre => (value >> 1, value & 1),
            Op::Rol | Op::Rla => (value << 1 | c, value >> 7),
            Op::Ror | Op::Rra => (value >> 1 | c << 7, value & 1),
            Op::Inc | Op::Isc => (value.wrapping_add(1), c),
            _ => (value.wrapping_sub(1), c),
        };
        self.set_flag(flag::C, carry != 0);
        self.set_nz(result);
        let a = self.regs.a;
        match self.op {
            Op::Slo => self.set_a(a | result),
            Op::Rla => self.set_a(a & result),
            Op::Sre => self.set_a(a ^ result),
            Op::Rra => self.adc(result),
            Op::Dcp => self.compare(a, result),
            Op::Isc => self.sbc(result),
            _ => {}
        }
        result
    }

    fn set_a(&mut self, value: u8) {
        self.regs.a = value;
        self.set_nz(value);
    }

    fn write_value(&self) -> u8 {
        match self.op {
            Op::Stx => self.regs.x,
            Op::Sty => self.regs.y,
            Op::Sax => self.regs.a & self.regs.x,
            Op::Sha | Op::Shx | Op::Shy | Op::Tas => self.data,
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
            Op::Nop => return,
            _ => {
                // Accumulator shifts and rotates.
                self.regs.a = self.modify(self.regs.a);
                return;
            }
        };
        self.set_nz(nz);
    }

    /// The effective-address cycle: a read or write, then the instruction ends.
    fn access(&mut self, bus: &mut impl Bus) {
        if self.op.is_write() {
            bus.write(self.addr, self.write_value());
        } else if self.op.is_rmw() {
            self.data = bus.read(self.addr);
            self.rmw = 2;
            return;
        } else {
            let value = bus.read(self.addr);
            self.read_op(value);
        }
        self.t = 0;
    }

    /// The cycle after an indexed address was formed: reads skip it unless the page was
    /// crossed; otherwise it reads the unfixed address and fixes the high byte.
    fn fix(&mut self, bus: &mut impl Bus) {
        if !self.carry && !self.op.is_write() && !self.op.is_rmw() {
            return self.access(bus);
        }
        let rdy = !self.stalled;
        bus.read(self.addr);
        if self.op.is_store_high() {
            return self.store_high(rdy);
        }
        if self.carry {
            self.addr = self.addr.wrapping_add(0x100);
        }
    }

    /// Forms the SHA/SHX/SHY/TAS value `V & (H + 1)` from the unfixed high byte; on a page
    /// crossing it also replaces the high byte of the address (`docs/64doc.txt`, "SHA
    /// $93,$9F"). A RDY stall of this cycle, the one before the write, drops the `& (H + 1)`
    /// from the value but not from the address (VICE testprogs `CPU/shxy/readme.txt`).
    fn store_high(&mut self, rdy: bool) {
        let r = &mut self.regs;
        let register = match self.op {
            Op::Shx => r.x,
            Op::Shy => r.y,
            Op::Tas => {
                r.s = r.a & r.x;
                r.s
            }
            _ => r.a & r.x,
        };
        let [lo, hi] = self.addr.to_le_bytes();
        let anded = register & hi.wrapping_add(1);
        self.data = if rdy { anded } else { register };
        if self.carry {
            self.addr = u16::from_le_bytes([lo, anded]);
        }
    }

    fn index(&mut self, lo: u8, hi: u8, index: u8) {
        let (lo, carry) = lo.overflowing_add(index);
        self.addr = u16::from_le_bytes([lo, hi]);
        self.carry = carry;
    }

    /// Runs one φ2 cycle: exactly one bus access. With RDY low a read cycle is repeated: the read
    /// happens, then the CPU state is put back. The interrupt lines are sampled after the access;
    /// an instruction ends in an interrupt sequence if one was wanted in its penultimate cycle.
    /// A stalled cycle renews the sample but doesn't age it, so an interrupt arriving in a stall
    /// is taken after the stalled cycle completes.
    pub fn step(&mut self, bus: &mut impl Bus) {
        let saved = (!bus.rdy()).then_some(*self);
        let mut probe = Probe { bus, wrote: false };
        self.cycle(&mut probe);
        // CLI and SEI act even in a stalled last cycle; other changes to I (PLP, RTI) wait.
        let finishing = self.t == 0;
        let (cli, sei) = (
            finishing && self.op == Op::Cli,
            finishing && self.op == Op::Sei,
        );
        // A taken branch that stays in its page delays an interrupt first seen in its last
        // cycle past the next instruction, stalled or not.
        let delayed =
            self.mode == Mode::Rel && self.t == 0 && saved.is_some_and(|saved| saved.t == 2);
        let stalled = match saved {
            Some(saved) if !probe.wrote => {
                *self = saved;
                true
            }
            _ => false,
        };
        self.stalled = stalled;
        let nmi = bus.nmi();
        self.nmi |= nmi && !self.nmi_line;
        self.nmi_line = nmi;
        let want = self.nmi || bus.irq() && (cli || self.regs.p & flag::I == 0);
        // A stall only renews the latest sample: it can supply the first cycle of interrupt
        // latency, never the second. A stalled SEI keeps an interrupt already seen but admits
        // no new IRQ.
        if stalled {
            if sei {
                self.poll[1] |= self.nmi;
            } else if !delayed {
                self.poll[1] = want;
            }
            return;
        }
        if self.hold_poll {
            self.hold_poll = false;
        } else {
            self.poll = [self.poll[1], want];
        }
        // An interrupt sequence (BRK included) doesn't poll: one handler instruction always runs.
        if self.t == 0 && self.rmw == 0 {
            self.interrupt = self.poll[0] && self.mode != Mode::Brk;
        }
    }

    fn cycle(&mut self, bus: &mut impl Bus) {
        if self.halted.is_some() {
            bus.read(self.regs.pc);
            return;
        }
        match self.rmw {
            2 => {
                bus.write(self.addr, self.data);
                self.data = self.modify(self.data);
                self.rmw = 1;
                return;
            }
            1 => {
                bus.write(self.addr, self.data);
                self.rmw = 0;
                self.t = 0;
                return;
            }
            _ => {}
        }
        let t = self.t;
        if t == 0 && self.interrupt {
            bus.read(self.regs.pc);
            if self.op != Op::Reset {
                self.op = Op::Int;
            }
            self.mode = Mode::Brk;
            self.t = 1;
            return;
        }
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
                match self.op {
                    Op::Ane if self.stalled => self.data = self.ane_magic & ANE_RDY_MASK,
                    Op::Ane => self.data = self.ane_magic,
                    Op::Lxa => self.data = LXA_MAGIC,
                    _ => {}
                }
                let value = self.fetch(bus);
                self.read_op(value);
                self.t = 0;
            }
            (Mode::Push, 1) | (Mode::Pull | Mode::Rts | Mode::Rti, 1) => {
                bus.read(self.regs.pc);
            }
            (Mode::Push, _) => {
                let value = if self.op == Op::Php {
                    self.pushed_p()
                } else {
                    self.regs.a
                };
                self.push(bus, value);
                self.t = 0;
            }
            (Mode::Pull | Mode::Rts | Mode::Rti, 2) => {
                self.stack_read(bus, true);
            }
            (Mode::Pull, _) => {
                let value = self.stack_read(bus, false);
                if self.op == Op::Plp {
                    self.set_pulled_p(value);
                } else {
                    self.regs.a = value;
                    self.set_nz(value);
                }
                self.t = 0;
            }
            (Mode::Rts, 3) => self.addr = u16::from(self.stack_read(bus, true)),
            (Mode::Rts, 4) => {
                let hi = self.stack_read(bus, false);
                self.set_pc_hi(hi);
            }
            (Mode::Rts, _) => {
                self.fetch(bus);
                self.t = 0;
            }
            (Mode::Rti, 3) => {
                let p = self.stack_read(bus, true);
                self.set_pulled_p(p);
            }
            (Mode::Rti, 4) => self.addr = u16::from(self.stack_read(bus, true)),
            (Mode::Rti, _) => {
                let hi = self.stack_read(bus, false);
                self.set_pc_hi(hi);
                self.t = 0;
            }
            (Mode::Jsr | Mode::Jmp | Mode::Ind, 1) => self.addr = u16::from(self.fetch(bus)),
            (Mode::Jsr, 2) => {
                self.stack_read(bus, false);
            }
            (Mode::Jsr, 3) => self.push(bus, (self.regs.pc >> 8) as u8),
            (Mode::Jsr, 4) => self.push(bus, self.regs.pc as u8),
            (Mode::Jsr | Mode::Jmp, _) => {
                let hi = bus.read(self.regs.pc);
                self.set_pc_hi(hi);
                self.t = 0;
            }
            (Mode::Ind, 2) => {
                let hi = self.fetch(bus);
                self.addr |= u16::from(hi) << 8;
            }
            (Mode::Ind, 3) => self.data = bus.read(self.addr),
            (Mode::Ind, _) => {
                // The pointer's high byte is read without carrying into the page.
                let hi_addr = (self.addr & 0xFF00) | (self.addr.wrapping_add(1) & 0x00FF);
                let hi = bus.read(hi_addr);
                self.regs.pc = u16::from_le_bytes([self.data, hi]);
                self.t = 0;
            }
            (Mode::Brk, 1) if matches!(self.op, Op::Int | Op::Reset) => {
                bus.read(self.regs.pc);
            }
            (Mode::Brk, 1) => {
                self.fetch(bus);
            }
            (Mode::Brk, 2..=4) if self.op == Op::Reset => {
                bus.read(0x0100 | u16::from(self.regs.s));
                self.regs.s = self.regs.s.wrapping_sub(1);
                if self.t == 4 {
                    self.set_flag(flag::I, true);
                    self.vector = 0xFFFC;
                }
            }
            (Mode::Brk, 2) => self.push(bus, (self.regs.pc >> 8) as u8),
            (Mode::Brk, 3) => self.push(bus, self.regs.pc as u8),
            (Mode::Brk, 4) => {
                let b = if self.op == Op::Int { 0x10 } else { 0 };
                self.push(bus, self.pushed_p() & !b);
                self.set_flag(flag::I, true);
                // An NMI seen by now hijacks the sequence, even a BRK's.
                self.vector = if self.nmi { 0xFFFA } else { 0xFFFE };
                self.nmi = false;
            }
            (Mode::Brk, 5) => self.addr = u16::from(bus.read(self.vector)),
            (Mode::Brk, _) => {
                let hi = bus.read(self.vector + 1);
                self.set_pc_hi(hi);
                self.t = 0;
            }
            (Mode::Rel, 1) => {
                self.data = self.fetch(bus);
                if let Op::Branch(opcode) = self.op
                    && !self.taken(opcode)
                {
                    self.t = 0;
                } else {
                    self.hold_poll = true;
                }
            }
            (Mode::Rel, 2) => {
                bus.read(self.regs.pc);
                let target = self.regs.pc.wrapping_add(self.data as i8 as u16);
                let hi = (self.regs.pc >> 8) as u8;
                self.regs.pc = u16::from_le_bytes([target as u8, hi]);
                if target >> 8 == u16::from(hi) {
                    self.t = 0;
                } else {
                    self.addr = target;
                }
            }
            (Mode::Rel, _) => {
                bus.read(self.regs.pc);
                self.regs.pc = self.addr;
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
