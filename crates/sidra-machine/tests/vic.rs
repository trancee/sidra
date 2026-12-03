//! The headless VIC-II: frame geometry, raster IRQ and BA timing per revision, checked against
//! the cycle diagrams in `docs/vic-ii.txt` (Bauer, cycles numbered from 1 there; 0-based here).

use sidra_machine::vic::{Revision, Standard, Vic};
use sidra_machine::{Chip, Lines, Video, VideoBank};

#[test]
fn geometry_matches_the_spec_table() {
    let table = [
        (Revision::Mos6569, 312, 63, 19_656, 17_734_475, 18),
        (Revision::Mos6567R8, 263, 65, 17_095, 14_318_180, 14),
        (Revision::Mos6567R56A, 262, 64, 16_768, 14_318_180, 14),
    ];
    for (revision, lines, cycles, frame, crystal, divider) in table {
        assert_eq!(revision.lines(), lines, "{revision:?}");
        assert_eq!(revision.cycles_per_line(), cycles, "{revision:?}");
        assert_eq!(revision.cycles_per_frame(), frame, "{revision:?}");
        assert_eq!(revision.crystal_hz(), crystal, "{revision:?}");
        assert_eq!(revision.divider(), divider, "{revision:?}");
    }
}

#[test]
fn defaults_are_6569_for_pal_and_6567r8_for_ntsc() {
    assert_eq!(Revision::from(Standard::Pal), Revision::Mos6569);
    assert_eq!(Revision::from(Standard::Ntsc), Revision::Mos6567R8);
}

const REVISIONS: [Revision; 3] = [
    Revision::Mos6569,
    Revision::Mos6567R8,
    Revision::Mos6567R56A,
];

/// A VIC on its own, clocked one φ2 cycle at a time; reads and writes land in φ2 after the tick.
struct Rig {
    revision: Revision,
    vic: Vic,
    lines: Lines,
    cycle: u64,
}

impl Rig {
    fn new(revision: Revision) -> Self {
        Self {
            revision,
            vic: Vic::new(revision),
            lines: Lines::default(),
            cycle: 0,
        }
    }

    fn tick(&mut self) {
        self.vic.tick(self.cycle, &mut self.lines);
        self.cycle += 1;
    }

    fn raster(&mut self) -> u16 {
        u16::from(self.vic.read(0xD011) & 0x80) << 1 | u16::from(self.vic.read(0xD012))
    }

    /// Ticks until the raster counter reads `line`, returning whether IRQ was asserted in the
    /// cycle before and in the first cycle of the line.
    fn run_to(&mut self, line: u16) -> (bool, bool) {
        let mut before = self.lines.irq_vic;
        loop {
            self.tick();
            if self.raster() == line {
                return (before, self.lines.irq_vic);
            }
            before = self.lines.irq_vic;
        }
    }

    /// BA for each cycle of the current line, from its first cycle (where [`Rig::run_to`]
    /// stops), as `-` (bus available) or `#` (BA low), with each `(cycle, addr, value)` poke
    /// written in φ2 of that cycle.
    fn line_ba(&mut self, poke: &[(u8, u16, u8)]) -> String {
        (0..self.revision.cycles_per_line())
            .map(|cycle| {
                if cycle > 0 {
                    self.tick();
                }
                for &(at, addr, value) in poke {
                    if at == cycle {
                        self.vic.write(addr, value);
                    }
                }
                if self.lines.ba { '-' } else { '#' }
            })
            .collect()
    }
}

/// BA low in cycles 11–53 (Bauer 12–54): 3 cycles before the first c-access in cycle 14,
/// through the last in cycle 53.
const BADLINE: &str = "-----------###########################################";

fn pad(revision: Revision, head: &str) -> String {
    format!(
        "{head:-<width$}",
        width = usize::from(revision.cycles_per_line())
    )
}

#[test]
fn badlines_pull_ba_low_in_cycles_11_to_53() {
    for revision in REVISIONS {
        let idle = pad(revision, "");
        for (d011, line, expected) in [
            (0x1B, 0x33, pad(revision, BADLINE)),
            (0x1B, 0x34, idle.clone()),
            (0x1B, 0x2B, idle.clone()),
            (0x1B, 0xFB, idle.clone()),
            (0x1F, 0xF7, pad(revision, BADLINE)),
            (0x18, 0x30, pad(revision, BADLINE)),
            (0x0B, 0x33, idle.clone()),
        ] {
            let mut rig = Rig::new(revision);
            rig.vic.write(0xD011, d011);
            rig.run_to(line);
            assert_eq!(
                rig.line_ba(&[]),
                expected,
                "{revision:?} $D011={d011:02X} line {line:02X}"
            );
        }
    }
}

#[test]
fn raster_irq_fires_in_the_cycle_the_line_starts() {
    for revision in REVISIONS {
        for line in [0, 1, 0x30, 0xFF, 0x100, revision.lines() - 1] {
            let mut rig = Rig::new(revision);
            rig.vic.write(0xD011, ((line >> 1) & 0x80) as u8);
            rig.vic.write(0xD012, line as u8);
            rig.vic.write(0xD01A, 0x01);
            if line == revision.lines() - 1 {
                // Power-on is already on the last line, which the first cycle's compare catches.
                rig.run_to(0);
                rig.vic.write(0xD019, 0x01);
            }
            assert_eq!(rig.run_to(line), (false, true), "{revision:?} line {line}");
            assert_eq!(rig.vic.read(0xD019), 0xF1, "{revision:?} line {line}");
        }
    }
}

#[test]
fn line_zero_starts_one_cycle_late() {
    for revision in REVISIONS {
        let mut rig = Rig::new(revision);
        rig.run_to(1);
        let cycles = u32::from(revision.cycles_per_line());
        let mut lengths = vec![];
        let mut line = 1;
        let mut length = 1;
        for _ in 0..revision.cycles_per_frame() {
            rig.tick();
            let now = rig.raster();
            if now == line {
                length += 1;
            } else {
                lengths.push((line, length));
                (line, length) = (now, 1);
            }
        }
        let last = revision.lines() - 1;
        for (line, length) in lengths {
            let expected = match line {
                0 => cycles - 1,
                _ if line == last => cycles + 1,
                _ => cycles,
            };
            assert_eq!(length, expected, "{revision:?} line {line}");
        }
    }
}

#[test]
fn badline_condition_is_rechecked_every_cycle() {
    for revision in REVISIONS {
        let mut cases = vec![
            // DMA delay: YSCROLL matches RASTER from cycle 30's write, BA drops in cycle 31.
            (
                0x18,
                0x33,
                vec![(30, 0xD011, 0x1B)],
                pad(revision, &format!("{:-<31}{:#<23}", "", "")),
            ),
            // Linecrunch: the condition is negated in cycle 12, BA comes back in cycle 13.
            (
                0x1B,
                0x33,
                vec![(12, 0xD011, 0x18)],
                pad(revision, "-----------##"),
            ),
            // DEN switched on mid-line $30 with YSCROLL 0 makes $30 a badline from there.
            (
                0x08,
                0x30,
                vec![(40, 0xD011, 0x18)],
                pad(revision, &format!("{:-<41}{:#<13}", "", "")),
            ),
            // ... and the last cycle of line $30 still counts.
            (0x0B, 0x2F, vec![], pad(revision, "")),
        ];
        let last = revision.cycles_per_line() - 1;
        cases.push((0x0B, 0x30, vec![(last, 0xD011, 0x1B)], pad(revision, "")));
        for (d011, line, poke, expected) in cases {
            let mut rig = Rig::new(revision);
            rig.vic.write(0xD011, d011);
            rig.run_to(line);
            assert_eq!(
                rig.line_ba(&poke),
                expected,
                "{revision:?} line {line:02X} {poke:?}"
            );
        }
    }
}

#[test]
fn den_must_be_seen_in_line_30() {
    for revision in REVISIONS {
        for (set_in, expected) in [
            (0x2F, pad(revision, BADLINE)),
            (0x30, pad(revision, BADLINE)),
            (0x31, pad(revision, "")),
        ] {
            let mut rig = Rig::new(revision);
            rig.vic.write(0xD011, 0x0B);
            rig.run_to(set_in);
            let last = revision.cycles_per_line() - 1;
            rig.line_ba(&[(last, 0xD011, 0x1B)]);
            rig.run_to(0x33);
            assert_eq!(
                rig.line_ba(&[]),
                expected,
                "{revision:?} DEN set in line {set_in:02X}"
            );
            rig.run_to(0x33);
            assert_eq!(
                rig.line_ba(&[]),
                pad(revision, BADLINE),
                "{revision:?} next frame"
            );
            // A frame whose line $30 never sees DEN has no badlines, even after earlier ones.
            rig.vic.write(0xD011, 0x0B);
            rig.run_to(0x31);
            rig.vic.write(0xD011, 0x1B);
            rig.run_to(0x33);
            assert_eq!(
                rig.line_ba(&[]),
                pad(revision, ""),
                "{revision:?} DEN off in $30"
            );
            // One cycle of DEN in line $30 is enough.
            rig.vic.write(0xD011, 0x0B);
            rig.run_to(0x30);
            rig.line_ba(&[(20, 0xD011, 0x1B), (21, 0xD011, 0x0B)]);
            rig.run_to(0x31);
            rig.vic.write(0xD011, 0x1B);
            rig.run_to(0x33);
            assert_eq!(
                rig.line_ba(&[]),
                pad(revision, BADLINE),
                "{revision:?} one cycle of DEN"
            );
        }
    }
}

/// The cycles each sprite holds BA low, from VICE 3.10 `viciisc/vicii-chip-model.c`
/// (`BaSpr*` in φ1, made 0-based). Bauer's 6567R8 diagram puts these one cycle later; VICE
/// and libsidplayfp agree with each other and are followed.
fn sprite_window(revision: Revision, sprite: usize) -> &'static [u8] {
    const PAL: [&[u8]; 8] = [
        &[54, 55, 56, 57, 58],
        &[56, 57, 58, 59, 60],
        &[58, 59, 60, 61, 62],
        &[0, 1, 60, 61, 62],
        &[0, 1, 2, 3, 62],
        &[1, 2, 3, 4, 5],
        &[3, 4, 5, 6, 7],
        &[5, 6, 7, 8, 9],
    ];
    const NTSC: [&[u8]; 8] = [
        &[55, 56, 57, 58, 59],
        &[57, 58, 59, 60, 61],
        &[59, 60, 61, 62, 63],
        &[0, 61, 62, 63, 64],
        &[0, 1, 2, 63, 64],
        &[0, 1, 2, 3, 4],
        &[2, 3, 4, 5, 6],
        &[4, 5, 6, 7, 8],
    ];
    const OLD_NTSC: [&[u8]; 8] = [
        &[55, 56, 57, 58, 59],
        &[57, 58, 59, 60, 61],
        &[59, 60, 61, 62, 63],
        &[0, 1, 61, 62, 63],
        &[0, 1, 2, 3, 63],
        &[1, 2, 3, 4, 5],
        &[3, 4, 5, 6, 7],
        &[5, 6, 7, 8, 9],
    ];
    match revision {
        Revision::Mos6569 => PAL[sprite],
        Revision::Mos6567R8 => NTSC[sprite],
        Revision::Mos6567R56A => OLD_NTSC[sprite],
    }
}

fn ba_string(revision: Revision, low: impl Fn(u8) -> bool) -> String {
    (0..revision.cycles_per_line())
        .map(|cycle| if low(cycle) { '#' } else { '-' })
        .collect()
}

/// Checks BA for the lines a lone sprite at Y = $40 fetches: `fetches` lines of windows, the
/// first starting late in line $40 and a window that wraps past the line end finishing early in
/// the line after the last.
/// `poke` writes `(line, cycle, register, value)` with `line` counted from $40 and `register`
/// counted from `$D000`.
fn check_sprite_lines(
    revision: Revision,
    sprite: usize,
    yexp: bool,
    poke: &[(u16, u8, u16, u8)],
    fetches: u16,
) {
    let window = sprite_window(revision, sprite);
    let mut rig = Rig::new(revision);
    rig.vic.write(0xD001 + 2 * sprite as u16, 0x40);
    rig.vic.write(0xD017, if yexp { 1 << sprite } else { 0 });
    rig.vic.write(0xD015, 1 << sprite);
    rig.run_to(0x40);
    for line in 0..fetches + 2 {
        let expected = ba_string(revision, |cycle| {
            window.contains(&cycle)
                && match line {
                    0 => cycle >= 54,
                    _ if line == fetches => cycle < 54,
                    _ => line < fetches,
                }
        });
        let poke: Vec<_> = poke
            .iter()
            .filter(|p| p.0 == line)
            .map(|&(_, cycle, reg, value)| (cycle, 0xD000 + reg, value))
            .collect();
        assert_eq!(
            rig.line_ba(&poke),
            expected,
            "{revision:?} sprite {sprite} line +{line}"
        );
        rig.tick();
    }
}

#[test]
fn a_sprite_holds_ba_low_for_21_lines_of_fetches() {
    for revision in REVISIONS {
        for sprite in 0..8 {
            check_sprite_lines(revision, sprite, false, &[], 21);
        }
    }
}

#[test]
fn a_y_expanded_sprite_fetches_each_line_twice() {
    for revision in REVISIONS {
        for sprite in 0..8 {
            check_sprite_lines(revision, sprite, true, &[], 42);
        }
    }
}

#[test]
fn a_sprite_restarts_only_after_its_dma_ends() {
    for revision in REVISIONS {
        for sprite in 0..8u16 {
            let y = 1 + 2 * sprite;
            let n = usize::from(sprite);
            // Y moved ahead of the raster while fetching: no restart, still 21 lines.
            check_sprite_lines(revision, n, false, &[(1, 30, y, 0x45)], 21);
            // Y moved to the line where DMA ends: it starts again there.
            check_sprite_lines(revision, n, false, &[(1, 30, y, 0x55)], 21 + 21);
        }
    }
}

#[test]
fn clearing_y_expansion_mid_sprite_stops_the_repeat_or_crunches() {
    for revision in REVISIONS {
        for sprite in 0..8 {
            // In a repeated line, outside cycle 14: that line is not repeated (22 lines).
            check_sprite_lines(revision, sprite, true, &[(1, 30, 0x17, 0)], 22);
            // In cycle 14, the sprite crunch: MC becomes 1 and counts on to 63 through a
            // wrap, 1 + 3k = 63 (mod 64) at k = 42, so 43 lines.
            check_sprite_lines(revision, sprite, true, &[(1, 14, 0x17, 0)], 43);
            // In a line that is not repeated, only the later repeats are lost (22 lines too).
            check_sprite_lines(revision, sprite, true, &[(2, 30, 0x17, 0)], 22);
            // Clearing it after the last repeat changes nothing.
            check_sprite_lines(revision, sprite, true, &[(41, 30, 0x17, 0)], 42);
        }
    }
}

#[test]
fn badline_and_sprites_match_bauers_6567r56a_diagram() {
    // 6567R56A, Bad Line, sprites 5-7 active in this line, sprite 0 in the next line: BA as
    // drawn in docs/vic-ii.txt section 3.6.3, cycles 1-64 made 0-based.
    let bauer = "-#########-###########################################-#####----";
    let mut rig = Rig::new(Revision::Mos6567R56A);
    rig.vic.write(0xD011, 0x1B);
    for (sprite, y) in [(0, 0x33), (5, 0x32), (6, 0x32), (7, 0x32)] {
        rig.vic.write(0xD001 + 2 * sprite, y);
    }
    rig.vic.write(0xD015, 0xE1);
    rig.run_to(0x33);
    assert_eq!(rig.line_ba(&[]), bauer);
}

#[test]
fn registers_read_back_with_unused_bits_set() {
    let mut rig = Rig::new(Revision::Mos6569);
    for reg in 0..0x40u16 {
        rig.vic.write(0xD000 + reg, 0x00);
    }
    let read: Vec<u8> = (0..0x40u16).map(|reg| rig.vic.read(0xD000 + reg)).collect();
    let mut expected = [0x00; 0x40];
    expected[0x11] = 0x80; // RASTER bit 8: power-on is line 311
    expected[0x12] = 0x37;
    expected[0x16] = 0xC0;
    expected[0x18] = 0x01;
    expected[0x19] = 0x70;
    expected[0x1A] = 0xF0;
    expected[0x20..0x2F].fill(0xF0);
    expected[0x2F..].fill(0xFF);
    assert_eq!(read, expected);
    // Every register is mirrored every 64 bytes, and the light pen and collision registers
    // never latch anything here.
    rig.vic.write(0xD3C1, 0x5A);
    rig.vic.write(0xD013, 0xFF);
    rig.vic.write(0xD01E, 0xFF);
    assert_eq!(
        [0xD001, 0xD041, 0xD013, 0xD014, 0xD01E, 0xD01F].map(|addr| rig.vic.read(addr)),
        [0x5A, 0x5A, 0, 0, 0, 0]
    );
}

#[test]
fn the_raster_latch_drives_irq_only_while_enabled() {
    let mut rig = Rig::new(Revision::Mos6569);
    rig.vic.write(0xD012, 0x40);
    assert_eq!(rig.run_to(0x40), (false, false));
    assert_eq!(rig.vic.read(0xD019), 0x71, "latched without IRQ");
    rig.vic.write(0xD01A, 0x01);
    assert_eq!(rig.vic.read(0xD019), 0xF1);
    rig.tick();
    assert!(rig.lines.irq_vic, "enabling a latched source asserts IRQ");
    rig.vic.write(0xD019, 0x0E);
    rig.tick();
    assert!(rig.lines.irq_vic, "writing 0 to a latch bit keeps it");
    rig.vic.write(0xD019, 0x01);
    assert_eq!(rig.vic.read(0xD019), 0x70);
    rig.tick();
    assert!(!rig.lines.irq_vic, "writing 1 acknowledges");
    rig.vic.write(0xD012, 0x41);
    rig.run_to(0x41);
    rig.vic.write(0xD01A, 0x00);
    assert_eq!(rig.vic.read(0xD019), 0x71);
    rig.tick();
    assert!(!rig.lines.irq_vic, "masking releases IRQ");
}

/// Writes `(reg, value)` pairs in φ2 of successive cycles of line $40 from its first cycle,
/// with IRQ enabled and the compare line at 0, and returns IRQ after each following tick.
fn compare_writes(writes: &[(u16, u8)]) -> Vec<bool> {
    let mut rig = Rig::new(Revision::Mos6569);
    rig.vic.write(0xD01A, 0x01);
    rig.run_to(0x40);
    rig.vic.write(0xD019, 0x01);
    writes
        .iter()
        .map(|&(reg, value)| {
            rig.vic.write(0xD000 + reg, value);
            rig.tick();
            let irq = rig.lines.irq_vic;
            rig.vic.write(0xD019, 0x01);
            irq
        })
        .collect()
}

#[test]
fn writing_the_compare_line_rechecks_it_in_the_next_cycle() {
    // Matching the current line fires in the next cycle, once: the compare is edge-triggered.
    assert_eq!(compare_writes(&[(0x12, 0x40), (0x12, 0x40)]), [true, false]);
    // Leaving and re-entering the match fires again.
    assert_eq!(
        compare_writes(&[(0x12, 0x40), (0x12, 0x41), (0x12, 0x40)]),
        [true, false, true]
    );
    // RST8 in $D011 is bit 8 of the compare line.
    assert_eq!(
        compare_writes(&[(0x12, 0x40), (0x11, 0x80), (0x11, 0x00)]),
        [true, false, true]
    );
}

/// A VIC fetching from 64 KB of RAM in bank 0 with the video matrix at `$0000`; sprite `n`
/// points at `$0D + n`, reading its data from `$0340 + 64n`.
struct Screen {
    revision: Revision,
    vic: Vic,
    ram: Vec<u8>,
    lines: Lines,
    ticks: u64,
}

impl Screen {
    fn new(revision: Revision, sprites: &[&[u8]], regs: &[(u16, u8)]) -> Self {
        let mut ram = vec![0; 0x10000];
        for (n, data) in sprites.iter().enumerate() {
            ram[0x3F8 + n] = 0x0D + n as u8;
            ram[0x340 + 64 * n..][..data.len()].copy_from_slice(data);
        }
        let mut vic = Vic::new(revision);
        for &(reg, value) in regs {
            vic.write(reg, value);
        }
        Self {
            revision,
            vic,
            ram,
            lines: Lines::default(),
            ticks: 0,
        }
    }

    fn tick(&mut self) {
        let chargen = [0; 0x1000];
        let bank = VideoBank::new(&self.ram, &chargen, 0);
        self.vic.tick_video(self.ticks, &mut self.lines, bank);
        self.ticks += 1;
    }

    /// Ticks until IRQ is asserted (within two frames), returning the raster line and the cycle within it.
    fn until_irq(&mut self) -> (u16, u64) {
        while !self.lines.irq_vic {
            assert!(
                self.ticks < 2 * u64::from(self.revision.cycles_per_frame()),
                "no IRQ"
            );
            self.tick();
        }
        let raster =
            u16::from(self.vic.read(0xD011) & 0x80) << 1 | u16::from(self.vic.read(0xD012));
        let cycle = (self.ticks - 1) % u64::from(self.revision.cycles_per_line());
        (raster, cycle)
    }

    /// Ticks until the raster line and cycle reach `to`, returning where IRQ was asserted; each
    /// IRQ is acknowledged at once.
    fn irqs_until(&mut self, to: (u16, u64)) -> Vec<(u16, u64)> {
        let mut irqs = Vec::new();
        loop {
            self.tick();
            let raster =
                u16::from(self.vic.read(0xD011) & 0x80) << 1 | u16::from(self.vic.read(0xD012));
            let at = (
                raster,
                (self.ticks - 1) % u64::from(self.revision.cycles_per_line()),
            );
            if self.lines.irq_vic {
                irqs.push(at);
                self.vic.write(0xD019, 0x0F);
            }
            if at == to {
                return irqs;
            }
        }
    }
}

#[test]
fn overlapping_sprites_collide_on_their_first_shared_pixel() {
    // Both sprites start DMA on line $40 and draw from line $41; X $20 is the first pixel
    // drawn in cycle 18, one cycle after the cycle whose φ1 X it is (VICE x64sc).
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&[0x80], &[0x80]],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
            (0xD01A, 0x04),
        ],
    );
    assert_eq!(screen.until_irq(), (0x41, 18));
    // The raster latch is set too: the compare line 0 passed unmasked.
    assert_eq!(screen.vic.read(0xD019), 0xF5);
    assert_eq!(screen.vic.read(0xD01E), 0x03);
}

#[test]
fn collisions_interrupt_only_when_d01e_was_empty() {
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&[0x80, 0, 0].repeat(21), &[0x80, 0, 0].repeat(21)],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
            (0xD01A, 0x04),
        ],
    );
    // Line $42 collides again, but $D01E still holds the first collision.
    assert_eq!(screen.irqs_until((0x42, 40)), [(0x41, 18)]);
    assert_eq!(screen.vic.read(0xD01E), 0x03);
    // The read cleared it, so line $43 interrupts; a read just before the colliding pixel
    // clears after that cycle's pixels are drawn, losing line $44's collision.
    assert_eq!(screen.irqs_until((0x44, 17)), [(0x43, 18)]);
    screen.vic.read(0xD01E);
    assert_eq!(screen.irqs_until((0x45, 20)), [(0x45, 18)]);
    assert_eq!(screen.vic.read(0xD01E), 0x03);
}

/// Where sprites 0 and 1, on line $40 with `regs` written over that, first collide.
fn first_collision(sprites: [&[u8]; 2], regs: &[(u16, u8)]) -> Option<(u16, u64)> {
    first_collision_on(Revision::Mos6569, sprites, regs)
}

fn first_collision_on(
    revision: Revision,
    sprites: [&[u8]; 2],
    regs: &[(u16, u8)],
) -> Option<(u16, u64)> {
    let mut all = vec![
        (0xD001, 0x40),
        (0xD003, 0x40),
        (0xD015, 0x03),
        (0xD01A, 0x04),
    ];
    all.extend_from_slice(regs);
    let mut screen = Screen::new(revision, &sprites, &all);
    screen.irqs_until((0x43, 0)).first().copied()
}

#[test]
fn bit_n_of_d010_is_bit_8_of_sprite_n_x() {
    // X $108 is the first pixel drawn in cycle 47; without bit 8 they would meet at $08.
    let regs = [(0xD000, 0x08), (0xD002, 0x08), (0xD010, 0x03)];
    assert_eq!(first_collision([&[0x80], &[0x80]], &regs), Some((0x41, 47)));
}

#[test]
fn an_x_expanded_pixel_is_two_wide() {
    // Sprite 0's pixel at $27 also covers $28, the first pixel drawn in cycle 19.
    let regs = [(0xD000, 0x27), (0xD002, 0x28), (0xD01D, 0x01)];
    assert_eq!(first_collision([&[0x80], &[0x80]], &regs), Some((0x41, 19)));
    assert_eq!(first_collision([&[0x80], &[0x80]], &regs[..2]), None);
}

#[test]
fn a_multicolour_pixel_pair_is_two_wide() {
    // Bits 5–4 = %10 colour $25 + 2 and + 3 in multicolour, only + 2 in hires; the %00 pair
    // before them is transparent.
    let mc = |x1: u8, d01c: u8| {
        let regs = [(0xD000, 0x25), (0xD002, x1), (0xD01C, d01c)];
        first_collision([&[0x20], &[0x80]], &regs)
    };
    assert_eq!(mc(0x28, 0x01), Some((0x41, 19)));
    assert_eq!(mc(0x28, 0x00), None);
    assert_eq!(mc(0x25, 0x01), None);
    assert_eq!(mc(0x26, 0x01), None);
}

#[test]
fn multicolour_pairs_keep_their_phase_from_the_sprite_x() {
    // Sprite 0 shows %10 in bits 5–4 as the pair at X + 2 and + 3; sprite 1, already shifting
    // from X $20, probes a single pixel without triggering anything nearby.
    let probe = |x0: u8, pixel: u8| {
        let regs = [(0xD000, x0), (0xD002, 0x20), (0xD01C, 0x01)];
        first_collision([&[0x20], &[0x80 >> (pixel - 0x20)]], &regs)
    };
    assert_eq!(probe(0x25, 0x26), None);
    assert_eq!(probe(0x25, 0x27), Some((0x41, 18)));
    // From $24 the pair spans the cycle's last pixel, $27, without restarting there.
    assert_eq!(probe(0x24, 0x27), Some((0x41, 18)));
    assert_eq!(probe(0x24, 0x25), None);
}

#[test]
fn a_sprite_cannot_start_during_its_own_fetches() {
    // Sprite 1's pointer fetch (cycle 59, drawing X $170–$177) halts it from the 4th pixel,
    // X $173, until the last pixel of its data cycle, X $17F; sprite 0's fetches are earlier.
    // Both are displayed from line $40's display check: before its first data is in, sprite 1
    // shifts out the idle data loaded on line $3F.
    let both_at = |x: u8| {
        let regs = [(0xD000, x), (0xD002, x), (0xD010, 0x03)];
        first_collision([&[0x80], &[0x80]], &regs)
    };
    assert_eq!(both_at(0x72), Some((0x40, 60)));
    assert_eq!(both_at(0x73), None);
    assert_eq!(both_at(0x7E), None);
    assert_eq!(both_at(0x7F), Some((0x40, 61)));
}

#[test]
fn a_sprite_still_shifting_at_its_data_fetch_is_cut_off() {
    // Sprite 0 from X $158 is halted at $163 by its pointer fetch, holding its pixel, and
    // stops at the 3rd pixel of its data cycle, X $16A.
    let full = [0xFF; 63];
    let at = |x1: u8| {
        let regs = [(0xD000, 0x58), (0xD002, x1), (0xD010, 0x03)];
        first_collision([&full, &full], &regs)
    };
    assert_eq!(at(0x69), Some((0x41, 59)));
    assert_eq!(at(0x6A), None);
}

#[test]
fn a_sprite_running_out_leaves_the_others_shifting() {
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&[0x80], &[0, 0, 0x01], &[0x80]],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD004, 0x37),
            (0xD005, 0x40),
            (0xD015, 0x07),
            (0xD01A, 0x04),
        ],
    );
    assert_eq!(screen.until_irq(), (0x41, 20));
    assert_eq!(screen.vic.read(0xD01E), 0x06);
}

#[test]
fn the_character_rom_shows_through_banks_0_and_2() {
    // Every RAM byte holds the top nibble of its address; the ROM reads $CC.
    let ram: Vec<u8> = (0..0x10000).map(|addr: usize| (addr >> 12) as u8).collect();
    let chargen = [0xCC; 0x1000];
    let reads: Vec<[u8; 3]> = (0..4)
        .map(|n| {
            let bank = VideoBank::new(&ram, &chargen, n);
            [bank.read(0x0FFF), bank.read(0x1FFF), bank.read(0x2000)]
        })
        .collect();
    assert_eq!(
        reads,
        [
            [0x0, 0xCC, 0x2],
            [0x4, 0x5, 0x6],
            [0x8, 0xCC, 0xA],
            [0xC, 0xD, 0xE]
        ]
    );
}

#[test]
fn each_revision_starts_its_line_in_the_right_border() {
    // VICE x64sc cycle tables: cycle 0 draws from X $190 (6569) or $198 (6567), cycle 13 from
    // X 0; the 6567R8 draws $180–$187 twice, in cycles 61 and 62. Drawing lags a cycle.
    let cases = [
        (Revision::Mos6569, 0x1A0, (0x41, 3)),
        (Revision::Mos6567R8, 0x1A0, (0x41, 2)),
        (Revision::Mos6567R56A, 0x1A0, (0x41, 2)),
        (Revision::Mos6569, 0x18C, (0x41, 0)),
        (Revision::Mos6567R8, 0x18C, (0x40, 64)),
        (Revision::Mos6567R56A, 0x18C, (0x40, 63)),
    ];
    for (revision, x, at) in cases {
        let regs = [(0xD000, x as u8), (0xD002, x as u8), (0xD010, 0x03)];
        let collision = first_collision_on(revision, [&[0x80], &[0x80]], &regs);
        assert_eq!(collision, Some(at), "{revision:?} X ${x:03X}");
    }
}

#[test]
fn a_sprite_shows_all_24_pixels_from_its_x() {
    let regs = [(0xD000, 0x20), (0xD002, 0x37)];
    assert_eq!(
        first_collision([&[0, 0, 0x01], &[0x80]], &regs),
        Some((0x41, 20))
    );
}

#[test]
fn sprite_pointers_are_read_from_the_video_matrix_every_line() {
    // Sprite 0 points at an empty block from $03F8, at a full one from $07F8.
    let full = [0x80, 0, 0].repeat(21);
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&[], &full, &full],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
            (0xD01A, 0x04),
        ],
    );
    screen.ram[0x7F8..0x7FA].copy_from_slice(&[0x0F, 0x0E]);
    assert_eq!(screen.irqs_until((0x41, 40)), []);
    screen.vic.write(0xD018, 0x10);
    assert_eq!(screen.irqs_until((0x42, 40)), [(0x42, 18)]);
}

#[test]
fn a_sprite_is_21_lines_tall() {
    let full = [0x80, 0, 0].repeat(21);
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&full, &full],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
        ],
    );
    let colliding: Vec<u16> = (0x40..0x5A)
        .filter(|&line| {
            screen.irqs_until((line, 40));
            screen.vic.read(0xD01E) != 0
        })
        .collect();
    assert_eq!(colliding, (0x41..=0x55).collect::<Vec<_>>());
}

#[test]
fn a_sprite_displays_only_if_y_still_matches_in_the_display_check() {
    // Bauer 3.8.1: DMA starts in cycle 55 (0-based 54), but the display turns on in cycle 58
    // (57) only if Y still matches; moving sprite 0 away in between leaves it fetching unseen.
    let full = [0x80, 0, 0].repeat(21);
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&full, &full],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
            (0xD01A, 0x04),
        ],
    );
    screen.irqs_until((0x40, 55));
    screen.vic.write(0xD001, 0x80);
    assert_eq!(screen.irqs_until((0x50, 0)), []);
}

#[test]
fn a_sprite_displays_only_if_still_enabled_in_the_display_check() {
    // VICE x64sc also requires the enable bit then (Bauer's rule 4 omits it).
    let full = [0x80, 0, 0].repeat(21);
    let mut screen = Screen::new(
        Revision::Mos6569,
        &[&full, &full],
        &[
            (0xD000, 0x20),
            (0xD001, 0x40),
            (0xD002, 0x20),
            (0xD003, 0x40),
            (0xD015, 0x03),
            (0xD01A, 0x04),
        ],
    );
    screen.irqs_until((0x40, 55));
    // Sprite 2 stays out of range; only sprite 0's own bit counts.
    screen.vic.write(0xD015, 0x06);
    screen.irqs_until((0x40, 58));
    screen.vic.write(0xD015, 0x03);
    assert_eq!(screen.irqs_until((0x50, 0)), []);
}

#[test]
fn a_sprite_displayed_before_its_first_fetch_shows_idle_data() {
    // Displayed from X $164 on line $40 (the display check's 5th pixel), sprites 1 and 2 shift
    // out the idle data loaded on line $3F: $FF, the byte at $3FFF and $FF. Sprite 1's middle
    // byte starts at X $16C, so bit 5 is at $16E, where sprite 2 begins.
    let first = |idle: u8| {
        let mut screen = Screen::new(
            Revision::Mos6569,
            &[&[], &[], &[]],
            &[
                (0xD002, 0x64),
                (0xD003, 0x40),
                (0xD004, 0x6E),
                (0xD005, 0x40),
                (0xD010, 0x06),
                (0xD015, 0x06),
                (0xD01A, 0x04),
            ],
        );
        screen.ram[0x3FFF] = idle;
        screen.irqs_until((0x42, 0)).first().copied()
    };
    assert_eq!(first(0x20), Some((0x40, 59)));
    // Bits 7–6 come before sprite 2; the halt at $173 holds bit 1, so bit 0 never shows.
    assert_eq!(first(0xC1), None);
}
