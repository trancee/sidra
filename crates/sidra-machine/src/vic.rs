//! The MOS 656x VIC-II, headless: the raster counter, the raster interrupt and the BA line
//! that stalls the CPU on badlines and sprite DMA. No pixels are produced.
//!
//! Timing follows Christian Bauer's "The MOS 6567/6569 video controller" (line cycles counted
//! from 0 here), checked against the behaviour of libsidplayfp and VICE and the VICE `irqdma`
//! hardware recordings; no code is taken from either. Where sources disagree on the 6567R8
//! sprite fetch slots, the first sprite's BA window starts one cycle later than on PAL.
//!
//! - A badline holds BA low from cycle 11 to 53 for as long as the condition holds.
//! - Sprite *n* holds BA low for 5 cycles from `first + 2n` (54 on PAL, 55 on NTSC).
//! - Register writes take effect from the next cycle; a write to `$D011`/`$D012` rechecks the
//!   raster compare in that cycle.
//!
//! Out of scope: graphics, light pen, sprite collisions and the sprite-sprite/background
//! interrupts, which no SID player depends on.

use crate::{Chip, Lines};

/// The video standard a tune asks for, which picks the default [`Revision`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standard {
    Pal,
    Ntsc,
}

/// The VIC-II revision, which fixes the frame geometry and the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revision {
    /// PAL-B.
    Mos6569,
    /// NTSC-M, 65 cycles per line.
    Mos6567R8,
    /// Early NTSC-M, 64 cycles per line.
    Mos6567R56A,
}

impl From<Standard> for Revision {
    fn from(standard: Standard) -> Self {
        match standard {
            Standard::Pal => Self::Mos6569,
            Standard::Ntsc => Self::Mos6567R8,
        }
    }
}

impl Revision {
    /// Raster lines per frame.
    pub const fn lines(self) -> u16 {
        match self {
            Self::Mos6569 => 312,
            Self::Mos6567R8 => 263,
            Self::Mos6567R56A => 262,
        }
    }

    pub const fn cycles_per_line(self) -> u8 {
        match self {
            Self::Mos6569 => 63,
            Self::Mos6567R8 => 65,
            Self::Mos6567R56A => 64,
        }
    }

    pub const fn cycles_per_frame(self) -> u32 {
        self.lines() as u32 * self.cycles_per_line() as u32
    }

    /// The crystal frequency; the CPU clock is this divided by [`Revision::divider`].
    pub const fn crystal_hz(self) -> u32 {
        match self {
            Self::Mos6569 => 17_734_475,
            Self::Mos6567R8 | Self::Mos6567R56A => 14_318_180,
        }
    }

    /// The cycle sprite 0 drops BA, 3 cycles before its pointer fetch; sprite `n` follows
    /// `2n` cycles later, wrapping into the next line.
    const fn first_sprite_ba(self) -> u8 {
        match self {
            Self::Mos6569 => 54,
            Self::Mos6567R8 | Self::Mos6567R56A => 55,
        }
    }

    /// The cycle that reloads each sprite's MC from MCBASE.
    const fn sprite_display_check(self) -> u8 {
        match self {
            Self::Mos6569 | Self::Mos6567R56A => 57,
            Self::Mos6567R8 => 58,
        }
    }

    pub const fn divider(self) -> u32 {
        match self {
            Self::Mos6569 => 18,
            Self::Mos6567R8 | Self::Mos6567R56A => 14,
        }
    }
}

/// The VIC-II, clocked in φ1 of every cycle.
#[derive(Clone)]
pub struct Vic {
    revision: Revision,
    regs: [u8; 0x40],
    /// The raster line counter, `RASTER` in `$D011`/`$D012`.
    raster: u16,
    /// The cycle within the line, 0 to [`Revision::cycles_per_line`] − 1.
    cycle: u8,
    /// Line 0 starts one cycle late: the counter holds the last line through cycle 0.
    vblank: bool,
    /// Whether `RASTER` matched the compare line at the last check (the IRQ is edge-triggered).
    matched: bool,
    /// A `$D011`/`$D012` write moved the compare line; it is checked again in the next φ1.
    recheck: bool,
    /// Whether DEN was seen in some cycle of line $30 this frame, which allows badlines.
    badlines: bool,
    sprites: Sprites,
    /// The latch bits of `$D019`, with bit 7 set while IRQ is asserted.
    flags: u8,
    mask: u8,
}

const IRQ_RASTER: u8 = 0x01;

const FIRST_DMA_LINE: u16 = 0x30;
const LAST_DMA_LINE: u16 = 0xF7;

impl Vic {
    /// A VIC at power-on: the next cycle is cycle 0 of the last line.
    pub fn new(revision: Revision) -> Self {
        Self {
            revision,
            regs: [0; 0x40],
            raster: revision.lines() - 1,
            cycle: revision.cycles_per_line() - 1,
            vblank: false,
            badlines: false,
            sprites: Sprites::default(),
            matched: false,
            recheck: false,
            flags: 0,
            mask: 0,
        }
    }

    fn compare_line(&self) -> u16 {
        u16::from(self.regs[0x11] & 0x80) << 1 | u16::from(self.regs[0x12])
    }

    /// Latches the raster IRQ on the rising edge of `RASTER == compare`.
    fn compare(&mut self) {
        let was = self.matched;
        self.matched = self.raster == self.compare_line();
        if self.matched && !was {
            self.flags |= IRQ_RASTER;
            self.update_irq();
        }
    }

    fn sample_den(&mut self) {
        if self.raster == FIRST_DMA_LINE && self.regs[0x11] & 0x10 != 0 {
            self.badlines = true;
        }
    }

    /// The Bad Line Condition: the low three bits of `RASTER` equal YSCROLL inside the
    /// display window, in a frame whose line $30 saw DEN.
    fn badline(&self) -> bool {
        self.badlines
            && (FIRST_DMA_LINE..=LAST_DMA_LINE).contains(&self.raster)
            && self.raster & 7 == u16::from(self.regs[0x11] & 7)
    }

    /// Whether sprite DMA holds BA low in this cycle: each sprite owns 5 cycles, the 3 before
    /// its pointer fetch and the 2 of the pointer and data fetches.
    fn sprite_ba(&self) -> bool {
        let cycles = self.revision.cycles_per_line();
        let offset = (self.cycle + cycles - self.revision.first_sprite_ba()) % cycles;
        (0..8).any(|n| self.sprites.dma & 1 << n != 0 && offset.wrapping_sub(2 * n) < 5)
    }

    fn update_irq(&mut self) {
        if self.flags & self.mask & 0x0F != 0 {
            self.flags |= 0x80;
        } else {
            self.flags &= 0x7F;
        }
    }
}

impl Chip for Vic {
    fn tick(&mut self, _cycle: u64, lines: &mut Lines) {
        self.sample_den();
        self.cycle = (self.cycle + 1) % self.revision.cycles_per_line();
        match self.cycle {
            0 if self.raster == self.revision.lines() - 1 => self.vblank = true,
            0 => {
                self.raster += 1;
                self.compare();
            }
            1 if self.vblank => {
                self.vblank = false;
                self.badlines = false;
                self.raster = 0;
                self.compare();
            }
            _ => {}
        }
        if core::mem::take(&mut self.recheck) {
            self.compare();
        }
        self.sample_den();
        let first = self.revision.first_sprite_ba();
        if self.cycle == first || self.cycle == first + 1 {
            self.sprites.check_dma(self.raster, &self.regs);
        }
        match self.cycle {
            14 => self.sprites.advance(),
            15 => self.sprites.reload_base(),
            55 => self.sprites.flip_expansion(self.regs[0x17]),
            _ => {}
        }
        if self.cycle == self.revision.sprite_display_check() {
            self.sprites.mc = self.sprites.mc_base;
        }
        lines.ba = !((11..=53).contains(&self.cycle) && self.badline() || self.sprite_ba());
        lines.irq_vic = self.flags & 0x80 != 0;
    }

    fn read(&mut self, addr: u16) -> u8 {
        let reg = addr as usize & 0x3F;
        match reg {
            0x11 => self.regs[reg] & 0x7F | ((self.raster >> 1) & 0x80) as u8,
            0x12 => self.raster as u8,
            // The light pen never triggers and sprites never collide headless.
            0x13 | 0x14 | 0x1E | 0x1F => 0,
            0x16 => self.regs[reg] | 0xC0,
            0x18 => self.regs[reg] | 0x01,
            0x19 => self.flags | 0x70,
            0x1A => self.mask | 0xF0,
            0x20..=0x2E => self.regs[reg] | 0xF0,
            0x2F.. => 0xFF,
            _ => self.regs[reg],
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        let reg = addr as usize & 0x3F;
        self.regs[reg] = value;
        match reg {
            0x11 | 0x12 => self.recheck = true,
            0x17 => self.sprites.crunch(value, self.cycle),
            0x19 => {
                self.flags &= !value & 0x0F | 0x80;
                self.update_irq();
            }
            0x1A => {
                self.mask = value & 0x0F;
                self.update_irq();
            }
            _ => {}
        }
    }
}

/// The sprite DMA state: which sprites fetch data this line and how far they have read.
#[derive(Clone, Default)]
struct Sprites {
    dma: u8,
    /// The Y expansion flip-flops, set while a sprite line is fetched (or always when not
    /// expanded); a cleared one repeats the line.
    expand: u8,
    mc: [u8; 8],
    mc_base: [u8; 8],
}

impl Sprites {
    /// Starts DMA for each enabled sprite whose Y coordinate matches the raster line.
    fn check_dma(&mut self, raster: u16, regs: &[u8; 0x40]) {
        for n in 0..8 {
            let bit = 1 << n;
            if regs[0x15] & bit != 0 && regs[1 + 2 * n] == raster as u8 && self.dma & bit == 0 {
                self.dma |= bit;
                self.mc_base[n] = 0;
                self.expand |= bit;
            }
        }
    }

    fn flip_expansion(&mut self, yexp: u8) {
        self.expand ^= self.dma & yexp;
    }

    /// Clearing a Y expansion bit sets the sprite's flip-flop so the line is not repeated;
    /// in cycle 14, after MC advanced, it also mixes MC with MCBASE (the sprite crunch).
    fn crunch(&mut self, yexp: u8, cycle: u8) {
        for n in 0..8 {
            let bit = 1 << n;
            if yexp & bit == 0 && self.expand & bit == 0 {
                if cycle == 14 {
                    let (mc, base) = (self.mc[n], self.mc_base[n]);
                    self.mc[n] = 0x2A & (base & mc) | 0x15 & (base | mc);
                }
                self.expand |= bit;
            }
        }
    }

    /// The three s-accesses of each fetching sprite.
    fn advance(&mut self) {
        for n in 0..8 {
            if self.dma & 1 << n != 0 {
                self.mc[n] = (self.mc[n] + 3) & 0x3F;
            }
        }
    }

    /// Moves each sprite past the line just fetched, unless it repeats it, ending DMA after
    /// the last of its 63 bytes.
    fn reload_base(&mut self) {
        for n in 0..8 {
            if self.expand & 1 << n != 0 {
                self.mc_base[n] = self.mc[n];
                if self.mc_base[n] == 0x3F {
                    self.dma &= !(1 << n);
                }
            }
        }
    }
}
