//! §3.7: the PSID driver, seen from the tune. Tiny synthetic tunes record what their init and
//! play routines see into RAM. The machine runs on a stub KERNAL that only has what the driver
//! relies on: a reset to an idle loop, the `$FF48` IRQ entry (push A, X and Y, then
//! `JMP ($0314)`) and the NMI entry (`JMP ($0318)`).

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::psid::{DriverError, Warning};
use sidra_machine::vic::{self, Standard, Vic};
use sidra_machine::{Chips, Config, IDLE_LOOP, Machine, Observer, PowerLine, Roms, Sid};
use sidra_sidfile::{Format, SidFile};

#[derive(Clone)]
struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

/// The cycle of every SID write.
#[derive(Clone, Default)]
struct SidWrites(Vec<u64>);

impl Observer for SidWrites {
    fn sid_write(&mut self, cycle: u64, _: u8, _: u8, _: u8) {
        self.0.push(cycle);
    }
}

type C64 = Machine<Vic, Cia, Cia, NoSid, SidWrites>;

fn stub_kernal() -> Vec<u8> {
    let mut k = vec![0; 0x2000];
    let mut put = |at: u16, bytes: &[u8]| {
        let at = usize::from(at - 0xE000);
        k[at..at + bytes.len()].copy_from_slice(bytes);
    };
    let [idle_lo, idle_hi] = IDLE_LOOP.to_le_bytes();
    put(IDLE_LOOP, &[0x4C, idle_lo, idle_hi]);
    // The reset sets up the ports, leaves every timer running from a latch of $1234 with the
    // CIA1 timer A interrupt on, and puts the raster compare on line $137, as a KERNAL might.
    let mut reset = vec![
        0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00,
    ];
    for timer in [0xDC04_u16, 0xDC06, 0xDD04, 0xDD06] {
        let [lo, hi] = timer.to_le_bytes();
        reset.extend([0xA9, 0x34, 0x8D, lo, hi, 0xA9, 0x12, 0x8D, lo + 1, hi]);
        let [lo, hi] = (timer + if timer & 2 == 0 { 0x0A } else { 0x09 }).to_le_bytes();
        reset.extend([0xA9, 0x11, 0x8D, lo, hi]);
    }
    for (reg, value) in [(0xDC0D_u16, 0x81), (0xD011, 0x9B), (0xD012, 0x37)] {
        let [lo, hi] = reg.to_le_bytes();
        reset.extend([0xA9, value, 0x8D, lo, hi]);
    }
    reset.extend([0x4C, idle_lo, idle_hi]);
    put(0xFCE2, &reset);
    put(0xFE43, &[0x6C, 0x18, 0x03]);
    put(0xFF48, &[0x48, 0x8A, 0x48, 0x98, 0x48, 0x6C, 0x14, 0x03]);
    put(0xFFFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    k
}

fn booted(standard: Standard) -> C64 {
    let roms = Roms::new(&[0; 0x2000], &stub_kernal(), &[0; 0x1000]).unwrap();
    let config = Config {
        any_kernal: true,
        power_line: match standard {
            Standard::Pal => PowerLine::PAL,
            Standard::Ntsc => PowerLine::NTSC,
        },
        ..Config::default()
    };
    let chips = Chips {
        vic: Vic::new(standard.into()),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    let cpu = Cpu::new(Regs::default());
    let mut m = Machine::new(cpu, roms, config, chips, SidWrites::default()).unwrap();
    m.cold_boot(1_000).unwrap();
    m
}

/// A v2 PSID of `songs` songs loading `code` at `load`, with init and play inside it.
fn tune(load: u16, init: u16, play: u16, songs: u16, code: &[u8]) -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, load),
        (0x0A, init),
        (0x0C, play),
        (0x0E, songs),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend(code);
    b
}

/// Stores A, X, Y, P and `$01` as init sees them at `$F0–$F4`, then returns; play at +16 returns.
const RECORD_INIT: [u8; 17] = [
    0x08, 0x85, 0xF0, 0x86, 0xF1, 0x84, 0xF2, 0x68, 0x85, 0xF3, 0xA5, 0x01, 0x85, 0xF4, 0x60, 0xEA,
    0x60,
];

fn run_init(load: u16, song: u16) -> [u8; 5] {
    let file = SidFile::parse(&tune(load, load, load + 16, 4, &RECORD_INIT)).unwrap();
    let mut m = booted(Standard::Pal);
    m.ram_mut()[0xF0..0xF5].fill(0xAA);
    m.start_psid(&file, song, Standard::Pal).unwrap();
    m.run(1_000);
    m.ram()[0xF0..0xF5].try_into().unwrap()
}

#[test]
fn init_gets_song_minus_one_in_a_with_x_and_y_zero_and_interrupts_disabled() {
    let [a, x, y, p, _] = run_init(0x1000, 3);

    assert_eq!((a, x, y), (2, 0, 0));
    assert_ne!(p & 0x04, 0, "I flag");
}

#[test]
fn init_runs_with_01_set_from_its_address() {
    for (init, port) in [
        (0x1000, 0x37),
        (0x9FE0, 0x37),
        (0xA000, 0x36),
        (0xCFE0, 0x36),
        (0xD000, 0x34),
        (0xDFE0, 0x34),
        (0xE000, 0x35),
        (0xFFE0, 0x35),
    ] {
        assert_eq!(run_init(init, 1)[4], port, "init at {init:#06X}");
    }
}

/// Init returns; play at +1 stores the raster line (`$D012`, `$D011` bit 7) at `$F0–$F1` and
/// writes the SID.
const RECORD_RASTER: [u8; 15] = [
    0x60, 0xAD, 0x12, 0xD0, 0x85, 0xF0, 0xAD, 0x11, 0xD0, 0x85, 0xF1, 0x8D, 0x00, 0xD4, 0x60,
];

/// The machine after `frames` frames of `file`'s `song`, from the first play call.
fn play(file: &[u8], song: u16, standard: Standard, frames: u64) -> C64 {
    let file = SidFile::parse(file).unwrap();
    let mut m = booted(standard);
    m.start_psid(&file, song, standard).unwrap();
    let frame = vic::Revision::from(standard).cycles_per_frame();
    m.run(frames * u64::from(frame));
    m
}

/// Asserts that play was called `calls` times (one fewer if init's time pushed the first call
/// out), each call within `slack` cycles of a grid `period` cycles apart. Slack absorbs the idle
/// loop's interrupt latency (up to 3 cycles) and, for interrupts that land on a badline, the
/// VIC-II's DMA (up to 43). The first call may come late: an interrupt that came due before the
/// driver's CLI waits for it.
fn assert_cadence(m: &C64, calls: usize, period: u64, slack: u64) {
    let writes = &m.observer().0;
    assert!((calls - 1..=calls).contains(&writes.len()), "{writes:?}");
    let offsets: Vec<u64> = (0..)
        .zip(&writes[1..])
        .map(|(i, w)| w - i * period)
        .collect();
    let spread = offsets.iter().max().unwrap() - offsets.iter().min().unwrap();
    assert!(spread <= slack, "{writes:?}: spread {spread}");
}

#[test]
fn a_vbi_tune_is_played_once_a_frame_from_raster_line_0() {
    let file = tune(0x1000, 0x1000, 0x1001, 1, &RECORD_RASTER);

    for (standard, frame) in [(Standard::Pal, 19_656), (Standard::Ntsc, 17_095)] {
        let m = play(&file, 1, standard, 6);
        assert_cadence(&m, 6, frame, 3);
        assert!(m.ram()[0xF0] == 0 && m.ram()[0xF1] & 0x80 == 0);
    }
}

fn with_speed(mut file: Vec<u8>, speed: u32) -> Vec<u8> {
    file[0x12..0x16].copy_from_slice(&speed.to_be_bytes());
    file
}

#[test]
fn a_cia_tune_is_played_by_cia1_timer_a_at_60_hz() {
    let file = with_speed(tune(0x1000, 0x1000, 0x1001, 1, &RECORD_RASTER), 1);

    for (standard, period) in [(Standard::Pal, 0x4025 + 1), (Standard::Ntsc, 0x4295 + 1)] {
        let m = play(&file, 1, standard, 6);
        let frame = vic::Revision::from(standard).cycles_per_frame();
        assert_cadence(&m, (6 * frame / period) as usize, u64::from(period), 3 + 43);
    }
}

/// Init stores the byte at each of `addrs` at `$F0` up, then returns; play at +$80 returns.
fn recorder(addrs: &[u16]) -> Vec<u8> {
    let mut code = Vec::new();
    for (at, addr) in (0xF0..).zip(addrs) {
        let [lo, hi] = addr.to_le_bytes();
        code.extend([0xAD, lo, hi, 0x85, at]);
    }
    code.push(0x60);
    code.resize(0x81, 0x60);
    code
}

#[test]
fn init_finds_the_other_timers_stopped_at_ffff_and_02a6_set_from_the_clock() {
    let watched = [
        0xDC06, 0xDC07, 0xDC0F, 0xDD04, 0xDD05, 0xDD0E, 0xDD06, 0xDD07, 0xDD0F, 0xDC0E, 0x02A6,
    ];
    let file = SidFile::parse(&tune(0x1000, 0x1000, 0x1080, 1, &recorder(&watched))).unwrap();

    for (standard, pal) in [(Standard::Pal, 1), (Standard::Ntsc, 0)] {
        let mut m = booted(standard);
        m.ram_mut()[0x02A6] = 0xAA;
        m.start_psid(&file, 1, standard).unwrap();
        m.run(2_000);
        let seen = &m.ram()[0xF0..0xF0 + watched.len()];
        let stopped = |cr: u8| cr & 1 == 0;
        assert_eq!(seen[..2], [0xFF, 0xFF]);
        assert_eq!(seen[3..5], [0xFF, 0xFF]);
        assert_eq!(seen[6..8], [0xFF, 0xFF]);
        assert!(stopped(seen[2]) && stopped(seen[5]) && stopped(seen[8]));
        assert_eq!(seen[9] & 0x09, 0x01, "timer A runs continuously");
        assert_eq!(seen[10], pal);
    }
}

#[test]
fn play_survives_restore_whether_or_not_the_kernal_is_mapped() {
    for load in [0x1000, 0xE000] {
        let file = SidFile::parse(&tune(load, load, load + 1, 1, &RECORD_RASTER)).unwrap();
        let mut m = booted(Standard::Pal);
        m.start_psid(&file, 1, Standard::Pal).unwrap();
        m.run(30_000);
        m.set_restore(true);
        m.run(10_000);
        m.set_restore(false);
        m.run(4 * 19_656);
        assert_cadence(&m, 6, 19_656, 3);
    }
}

#[test]
fn play_waits_for_an_init_that_enables_interrupts_and_takes_two_frames() {
    // Init: zero $F2, CLI, spin about 41000 cycles, copy play's call count from $F2 to $F3,
    // return. Play at +$16 counts its calls in $F2.
    let code = [
        0xA9, 0x00, 0x85, 0xF2, 0x58, 0xA0, 0x20, 0xA2, 0x00, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8,
        0xA5, 0xF2, 0x85, 0xF3, 0x60, 0xEA, 0xEA, 0xE6, 0xF2, 0x60,
    ];
    for speed in [0, 1] {
        let file = with_speed(tune(0x1000, 0x1000, 0x1016, 1, &code), speed);
        let m = play(&file, 1, Standard::Pal, 4);
        assert_eq!(m.ram()[0xF3], 0, "play ran during init, speed {speed}");
        assert!(m.ram()[0xF2] > 0, "play never ran, speed {speed}");
    }
}

#[test]
fn a_tune_without_play_gets_its_interrupt_source_running_before_init_and_no_vectors() {
    // Init: store the $0314 it finds at $F0-$F1, zero $F2, point $0314 at its handler (+$28),
    // CLI, spin about 41000 cycles, copy the handler's call count from $F2 to $F3, return. The
    // handler acknowledges the VIC and CIA1, writes the SID, counts, and returns from the IRQ.
    let mut code = vec![
        0xAD, 0x14, 0x03, 0x85, 0xF0, 0xAD, 0x15, 0x03, 0x85, 0xF1, 0xA9, 0x00, 0x85, 0xF2, 0xA9,
        0x28, 0x8D, 0x14, 0x03, 0xA9, 0x10, 0x8D, 0x15, 0x03, 0x58, 0xA0, 0x20, 0xA2, 0x00, 0xCA,
        0xD0, 0xFD, 0x88, 0xD0, 0xF8, 0xA5, 0xF2, 0x85, 0xF3, 0x60,
    ];
    code.extend([
        0xA9, 0x01, 0x8D, 0x19, 0xD0, 0xAD, 0x0D, 0xDC, 0x8D, 0x00, 0xD4, 0xE6, 0xF2, 0x68, 0xA8,
        0x68, 0xAA, 0x68, 0x40,
    ]);
    for (speed, period, slack) in [(0, 19_656, 3), (1, 0x4025 + 1, 3 + 43)] {
        let file = SidFile::parse(&with_speed(tune(0x1000, 0x1000, 0, 1, &code), speed)).unwrap();
        let mut m = booted(Standard::Pal);
        let vector = m.ram()[0x0314..0x0316].to_vec();
        m.start_psid(&file, 1, Standard::Pal).unwrap();
        m.run(6 * 19_656);
        assert_eq!(m.ram()[0xF0..0xF2], vector, "speed {speed}");
        assert!(m.ram()[0xF3] > 0, "no interrupt during init, speed {speed}");
        let calls = m.observer().0.len();
        assert_cadence(&m, calls, period, slack);
    }
}

#[test]
fn the_driver_goes_where_the_header_says_or_in_the_highest_free_page() {
    // (load, image length, startPage, pageLength) -> page, whether it warns of no free page
    let cases = [
        (0x1000, 0x10, 0, 0, 0xCF, false),
        (0xC000, 0x1000, 0, 0, 0x9F, false),
        (0x1000, 0x10, 0x20, 0x10, 0x20, false),
        (0x1000, 0x10, 0xFF, 0, 0x04, true),
        (0x0800, 0xC800, 0, 0, 0x07, false),
        (0x0300, 0xCD00, 0, 0, 0x04, true),
    ];
    for (load, len, start, count, page, warned) in cases {
        let mut code = RECORD_RASTER.to_vec();
        code.resize(len, 0);
        let mut bytes = tune(load, load, load + 1, 1, &code);
        bytes[0x78] = start;
        bytes[0x79] = count;
        let file = SidFile::parse(&bytes).unwrap();
        let mut m = booted(Standard::Pal);
        let psid = m.start_psid(&file, 1, Standard::Pal).unwrap();
        m.run(3 * 19_656);
        let warnings: &[Warning] = if warned { &[Warning::NoFreePage] } else { &[] };
        assert_eq!(
            (psid.page(), psid.warnings()),
            (page, warnings),
            "load {load:#06X}"
        );
        assert!(!m.observer().0.is_empty(), "load {load:#06X} never played");
    }
}

#[test]
fn init_is_overdue_once_it_has_run_a_second_without_returning() {
    // Init spins forever when song 2 is chosen; play at +$06 returns.
    let code = [0xC9, 0x01, 0xF0, 0xFE, 0x60, 0xEA, 0x60];
    let file = SidFile::parse(&tune(0x1000, 0x1000, 0x1006, 2, &code)).unwrap();

    for (standard, second) in [(Standard::Pal, 985_248), (Standard::Ntsc, 1_022_730)] {
        let mut m = booted(standard);
        let psid = m.start_psid(&file, 2, standard).unwrap();
        m.run(second - 1);
        assert!(!psid.init_overdue(&m), "{standard:?} a cycle early");
        m.run(1);
        assert!(psid.init_overdue(&m), "{standard:?}");

        let mut m = booted(standard);
        let psid = m.start_psid(&file, 1, standard).unwrap();
        m.run(second);
        assert!(!psid.init_overdue(&m), "{standard:?} returned");
    }
}

#[test]
fn a_vbi_tune_for_the_other_standard_is_played_at_its_own_rate_by_cia1_timer_a() {
    // Flags bits 2-3: 01 PAL, 10 NTSC.
    for (flags, standard, period) in [
        (0x08, Standard::Pal, 0x3FFB + 1),
        (0x04, Standard::Ntsc, 0x5021 + 1),
    ] {
        let mut file = tune(0x1000, 0x1000, 0x1001, 1, &RECORD_RASTER);
        file[0x77] = flags;
        let m = play(&file, 1, standard, 6);
        let frame = vic::Revision::from(standard).cycles_per_frame();
        assert_cadence(&m, (6 * frame / period) as usize, u64::from(period), 3 + 43);
    }
}

#[test]
fn the_driver_refuses_rsid_tunes_and_songs_the_tune_does_not_have() {
    let mut rsid = tune(0x0000, 0x1000, 0, 1, &[0x00, 0x10, 0x60]);
    rsid[..4].copy_from_slice(b"RSID");
    let rsid = SidFile::parse(&rsid).unwrap();
    let psid = SidFile::parse(&tune(0x1000, 0x1000, 0x1001, 3, &RECORD_RASTER)).unwrap();
    let mut m = booted(Standard::Pal);
    let pc = m.cpu.regs.pc;

    assert_eq!(
        m.start_psid(&rsid, 1, Standard::Pal),
        Err(DriverError::Rsid)
    );
    for song in [0, 4] {
        assert_eq!(
            m.start_psid(&psid, song, Standard::Pal),
            Err(DriverError::NoSuchSong(song))
        );
    }
    assert_eq!(m.cpu.regs.pc, pc, "a refused tune leaves the machine alone");
    assert_eq!(
        DriverError::NoSuchSong(4).to_string(),
        "the tune has no song 4"
    );
    assert!(DriverError::Rsid.to_string().contains("RSID"));
}

#[test]
fn play_runs_with_01_set_from_its_address() {
    // Init at $1000 returns; play stores $01 at $F0.
    for (play, port) in [
        (0x9FE0, 0x37),
        (0xA000, 0x36),
        (0xD000, 0x34),
        (0xE000, 0x35),
    ] {
        let mut code = vec![0x60];
        code.resize(usize::from(play - 0x1000), 0xEA);
        code.extend([0xA5, 0x01, 0x85, 0xF0, 0x60]);
        let m = self::play(&tune(0x1000, 0x1000, play, 1, &code), 1, Standard::Pal, 2);
        assert_eq!(m.ram()[0xF0], port, "play at {play:#06X}");
    }
}

fn file(path: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../files")
        .join(path);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
#[ignore = "needs files/ROM and the tune corpus"]
fn every_top_level_corpus_psid_plays_its_start_song_on_the_real_kernal() {
    let roms = || {
        Roms::new(
            &file("ROM/basic.901226-01.bin"),
            &file("ROM/kernal.901227-03.bin"),
            &file("ROM/characters.901225-01.bin"),
        )
        .unwrap()
    };
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../files");
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".sid"))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let tune = SidFile::parse(&file(&name)).unwrap();
        if tune.format == Format::Rsid {
            continue;
        }
        let chips = Chips {
            vic: Vic::new(Standard::Pal.into()),
            cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
            cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
            sid: NoSid,
        };
        let cpu = Cpu::new(Regs::default());
        let mut m =
            Machine::new(cpu, roms(), Config::default(), chips, SidWrites::default()).unwrap();
        m.cold_boot(5_000_000).unwrap();
        let psid = m.start_psid(&tune, tune.start_song, Standard::Pal).unwrap();
        m.run(50 * 19_656);
        assert!(!psid.init_overdue(&m), "{name}: init still running");
        assert!(
            m.observer().0.len() >= 50,
            "{name}: {} SID writes",
            m.observer().0.len()
        );
    }
}
