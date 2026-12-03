//! The MOS 656x VIC-II, headless: the raster counter, the raster interrupt, the BA line that
//! stalls the CPU on badlines and sprite DMA, and sprite-sprite collisions. No pixels are
//! produced.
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
//! - Sprite data is fetched through [`Video`] and shifted out per pixel one cycle behind the
//!   fetches, following the order of VICE x64sc `vicii-draw-cycle.c`: X match, the halt during
//!   a sprite's own fetches, X expansion and multicolour. Two opaque sprite pixels at one X set
//!   `$D01E` and, if it was empty, IRQ bit 2; reading `$D01E` clears it after the next cycle's
//!   pixels. VICE testprog `interrupts/irq-ackn-bug/irq-ack-vicii` pins the timing.
//!
//! Out of scope: graphics, light pen, sprite-background collisions and their interrupt, which
//! no SID player depends on.

use crate::{Chip, Lines, Video, VideoBank};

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

    /// The X coordinate of the first of the 8 pixels whose sprite logic runs in φ1 of `cycle`
    /// (VICE x64sc cycle tables; the 6567R8 repeats `$180` in its extra cycle).
    const fn draw_x(self, cycle: u8) -> u16 {
        let x = 0x190 + 8 * cycle as u16;
        match self {
            Self::Mos6569 => x % 0x1F8,
            Self::Mos6567R56A => (x + 8) % 0x200,
            Self::Mos6567R8 if cycle >= 62 => x % 0x200,
            Self::Mos6567R8 => (x + 8) % 0x200,
        }
    }

    /// The cycle of sprite `n`'s pointer fetch (p-access); its three data bytes (s-accesses)
    /// follow in φ2 of that cycle and φ1 and φ2 of the next.
    const fn sprite_pointer_cycle(self, n: u8) -> u8 {
        (self.first_sprite_ba() + 3 + 2 * n) % self.cycles_per_line()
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
    sequencer: Sequencer,
    /// The latch bits of `$D019`, with bit 7 set while IRQ is asserted.
    flags: u8,
    mask: u8,
}

const IRQ_RASTER: u8 = 0x01;
const IRQ_SPRITE_SPRITE: u8 = 0x04;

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
            sequencer: Sequencer::default(),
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

impl Vic {
    fn step(&mut self, lines: &mut Lines, bank: Option<VideoBank<'_>>) {
        self.sample_den();
        let previous = self.cycle;
        self.cycle = (self.cycle + 1) % self.revision.cycles_per_line();
        self.draw_sprites(previous);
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
            self.sprites.check_display(self.raster, &self.regs);
        }
        if let Some(bank) = bank {
            self.fetch_sprites(bank);
        }
        lines.ba = !((11..=53).contains(&self.cycle) && self.badline() || self.sprite_ba());
        lines.irq_vic = self.flags & 0x80 != 0;
    }

    /// The p- and s-accesses of this cycle, read at once in its φ1: with BA low since three
    /// cycles before, the CPU cannot touch memory in between.
    fn fetch_sprites(&mut self, bank: VideoBank<'_>) {
        let cycles = self.revision.cycles_per_line();
        let Some(n) = (0..8).find(|&n| {
            let pointer = self.revision.sprite_pointer_cycle(n);
            self.cycle == pointer || self.cycle == (pointer + 1) % cycles
        }) else {
            return;
        };
        let n = usize::from(n);
        if self.cycle == self.revision.sprite_pointer_cycle(n as u8) {
            let matrix = u16::from(self.regs[0x18] & 0xF0) << 6;
            self.sequencer.pointer[n] = bank.read(matrix | 0x3F8 | n as u16);
        } else if self.sprites.dma & 1 << n != 0 {
            let base = u16::from(self.sequencer.pointer[n]) << 6;
            self.sequencer.data[n] = (0..3).fold(0, |data, k| {
                let mc = u16::from((self.sprites.mc[n] + k) & 0x3F);
                data << 8 | u32::from(bank.read(base | mc))
            });
        } else {
            // Without DMA the φ1 access is an idle read and φ2 sees the bus pulled high (VICE
            // x64sc); a sprite shifts this out if displayed before its first fetch.
            self.sequencer.data[n] = 0xFF_00FF | u32::from(bank.read(0x3FFF)) << 8;
        }
    }

    /// Runs the sprite sequencers over the 8 pixels of `cycle`, one cycle behind the fetches,
    /// then latches sprite-sprite collisions; the IRQ fires only when the register was empty.
    fn draw_sprites(&mut self, cycle: u8) {
        let revision = self.revision;
        let pointer = (0..8)
            .find(|&n| revision.sprite_pointer_cycle(n) == cycle)
            .map_or(0, |n| 1 << n);
        let fetched = (0..8)
            .find(|&n| (revision.sprite_pointer_cycle(n) + 1) % revision.cycles_per_line() == cycle)
            .map_or(0, |n| 1 << n);
        let empty = self.sequencer.collisions == 0;
        let display = (cycle == revision.sprite_display_check()).then_some(self.sprites.display);
        self.sequencer.draw(
            revision.draw_x(cycle),
            pointer,
            fetched,
            display,
            &self.regs,
        );
        if core::mem::take(&mut self.sequencer.clear) {
            self.sequencer.collisions = 0;
        }
        if empty && self.sequencer.collisions != 0 {
            self.flags |= IRQ_SPRITE_SPRITE;
            self.update_irq();
        }
    }
}

impl Chip for Vic {
    fn tick(&mut self, _cycle: u64, lines: &mut Lines) {
        self.step(lines, None);
    }

    fn read(&mut self, addr: u16) -> u8 {
        let reg = addr as usize & 0x3F;
        match reg {
            0x11 => self.regs[reg] & 0x7F | ((self.raster >> 1) & 0x80) as u8,
            0x12 => self.raster as u8,
            // The light pen never triggers; sprite-background collisions are not modelled.
            0x13 | 0x14 | 0x1F => 0,
            // Reading clears the collisions in the next φ1, after that cycle's pixels.
            0x1E => {
                self.sequencer.clear = true;
                self.sequencer.collisions
            }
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

impl Video for Vic {
    fn tick_video(&mut self, _cycle: u64, lines: &mut Lines, bank: VideoBank<'_>) {
        self.step(lines, Some(bank));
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
    /// The sprites shown on the next line, decided in the display-check cycle.
    display: u8,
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

    /// Reloads MC from MCBASE; a sprite is displayed while its DMA runs, from the line its Y
    /// coordinate matches while enabled.
    fn check_display(&mut self, raster: u16, regs: &[u8; 0x40]) {
        self.mc = self.mc_base;
        for n in 0..8 {
            let bit = 1 << n;
            if self.dma & bit == 0 {
                self.display &= !bit;
            } else if regs[0x15] & bit != 0 && regs[1 + 2 * n] == raster as u8 {
                self.display |= bit;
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

/// The sprite sequencers: each shifts out its 24 fetched bits from the pixel its X coordinate
/// matches, following the per-pixel order of VICE x64sc `draw_sprites8` (only what decides
/// whether a pixel is set; colours and priorities are not produced).
#[derive(Clone, Default)]
struct Sequencer {
    pointer: [u8; 8],
    /// The three bytes of the last s-accesses.
    data: [u32; 8],
    /// The shift registers, loaded with `data` one cycle after the fetch.
    shift: [u32; 8],
    /// The pixel each sequencer outputs: 0 is transparent.
    pixel: [u8; 8],
    /// The X coordinates, as latched at the end of the previous cycle.
    x: [u16; 8],
    /// Displayed this line: waiting for an X match, unless already shifting.
    pending: u8,
    active: u8,
    /// Shifting is held from the pointer fetch until the data is in.
    halt: u8,
    /// Shift on this pixel (toggles every pixel when X-expanded).
    expx_flops: u8,
    /// Take a new 2-bit pixel on this shift (toggles every shift in multicolour).
    mc_flops: u8,
    expx: u8,
    multicolour: u8,
    /// `$D01E`.
    collisions: u8,
    /// A `$D01E` read clears the collisions in the next φ1.
    clear: bool,
}

impl Sequencer {
    /// One cycle of 8 pixels from `x`, given the sprites whose pointer and data fetches fell
    /// in this cycle and, in the display-check cycle, the sprites to display.
    fn draw(&mut self, x: u16, pointer: u8, fetched: u8, display: Option<u8>, regs: &[u8; 0x40]) {
        for i in 0..8 {
            match i {
                2 => self.active &= !fetched,
                3 => self.halt |= pointer,
                4 => {
                    if let Some(display) = display {
                        self.pending = display;
                    }
                    for n in (0..8).filter(|n| fetched & 1 << n != 0) {
                        self.shift[n] = self.data[n];
                    }
                }
                6 => self.expx = regs[0x1D],
                7 => {
                    // The 6569 and 6567 latch $D01C late, resetting a toggled sprite's flop.
                    self.mc_flops &= !(regs[0x1C] ^ self.multicolour);
                    self.multicolour = regs[0x1C];
                    self.halt &= !fetched;
                }
                _ => {}
            }
            self.trigger(x + i);
            self.shift_pixel();
        }
        for n in 0..8 {
            self.x[n] = u16::from(regs[0x10] >> n & 1) << 8 | u16::from(regs[2 * n]);
        }
    }

    fn trigger(&mut self, x: u16) {
        for n in 0..8 {
            let bit = 1 << n;
            let waiting = self.pending & !self.active & !self.halt & bit != 0;
            if waiting && self.x[n] == x {
                self.expx_flops |= bit;
                self.mc_flops |= bit;
                self.active |= bit;
            }
        }
    }

    fn shift_pixel(&mut self) {
        let mut opaque = 0u8;
        for n in 0..8 {
            let bit = 1 << n;
            if self.active & bit == 0 {
                continue;
            }
            if self.shift[n] == 0 && self.pixel[n] == 0 {
                self.active &= !bit;
                continue;
            }
            if self.halt & bit == 0 {
                if self.expx_flops & bit != 0 {
                    if self.multicolour & bit == 0 {
                        self.pixel[n] = (self.shift[n] >> 23 & 1) as u8 * 2;
                    } else {
                        if self.mc_flops & bit != 0 {
                            self.pixel[n] = (self.shift[n] >> 22 & 3) as u8;
                        }
                        self.mc_flops ^= bit;
                    }
                    self.shift[n] = self.shift[n] << 1 & 0xFF_FFFF;
                }
                if self.expx & bit != 0 {
                    self.expx_flops ^= bit;
                } else {
                    self.expx_flops |= bit;
                }
            }
            if self.pixel[n] != 0 {
                opaque |= bit;
            }
        }
        if opaque & opaque.wrapping_sub(1) != 0 {
            self.collisions |= opaque;
        }
    }
}
