//! The headless VIC-II: frame geometry, raster IRQ and BA timing per revision, checked against
//! the cycle diagrams in `docs/vic-ii.txt` (Bauer, cycles numbered from 1 there; 0-based here).

use sidra_machine::vic::{Revision, Standard, Vic};
use sidra_machine::{Chip, Lines};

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
