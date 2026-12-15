//! §3.7: the PSID driver, seen from the tune. Tiny synthetic tunes record what their init and
//! play routines see into RAM. The machine runs on a stub KERNAL that only has what the driver
//! relies on: a reset to an idle loop, the `$FF48` IRQ entry (push A, X and Y, then
//! `JMP ($0314)`) and the NMI entry (`JMP ($0318)`).

mod common;

use common::{C64, NoSid, SidWrites, booted, tune};
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::psid::{DriverError, Warning, driver_page};
use sidra_machine::vic::{self, Standard, Vic};
use sidra_machine::{Chips, Config, Machine, Roms};
use sidra_sidfile::{Format, SidFile};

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
    m.run(40_000);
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
        // The interrupt is raised on line 0; play first reads line 1, as under vsid.
        assert!(m.ram()[0xF0] == 1 && m.ram()[0xF1] & 0x80 == 0);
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
        assert_cadence(&m, played(frame, period), u64::from(period), 3 + 43);
    }
}

/// Play calls a CIA-timed tune gets in 6 frames: the first goes to the driver's wait for the
/// frame position of init.
fn played(frame: u32, period: u32) -> usize {
    (5 * frame / period) as usize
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
        m.run(40_000);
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
fn init_finds_ram_as_vsid_leaves_it_rather_than_as_the_boot_left_it() {
    // Measured with VICE 3.10's vsid: zeros below `$0800`, then `$FF` in the low half of every
    // page and `$00` in the high half, with no 16K inversion.
    let expected = [
        (0x0002, 0x00),
        (0x002B, 0x00),
        (0x0300, 0x00),
        (0x0400, 0x00),
        (0x07FF, 0x00),
        (0x0800, 0xFF),
        (0x087F, 0xFF),
        (0x0880, 0x00),
        (0x4000, 0xFF),
        (0x40FF, 0x00),
        (0x9F0F, 0xFF),
    ];
    let watched: Vec<u16> = expected.iter().map(|&(addr, _)| addr).collect();
    let file = SidFile::parse(&tune(0x1000, 0x1000, 0x1080, 1, &recorder(&watched))).unwrap();
    let mut m = booted(Standard::Pal);
    m.ram_mut()[0x0002..0x1000].fill(0xAA);
    m.ram_mut()[0x1100..0xA000].fill(0xAA);

    m.start_psid(&file, 1, Standard::Pal).unwrap();
    m.run(40_000);

    let seen = &m.ram()[0xF0..0xF0 + watched.len()];
    let want: Vec<u8> = expected.iter().map(|&(_, value)| value).collect();
    assert_eq!(seen, want);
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
fn play_is_called_during_an_init_that_enables_interrupts_and_takes_two_frames() {
    // Init: zero $F2, CLI, spin about 41000 cycles, copy play's call count from $F2 to $F3,
    // return. Play at +$16 counts its calls in $F2.
    let code = [
        0xA9, 0x00, 0x85, 0xF2, 0x58, 0xA0, 0x20, 0xA2, 0x00, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8,
        0xA5, 0xF2, 0x85, 0xF3, 0x60, 0xEA, 0xEA, 0xE6, 0xF2, 0x60,
    ];
    for speed in [0, 1] {
        let file = with_speed(tune(0x1000, 0x1000, 0x1016, 1, &code), speed);
        let m = play(&file, 1, Standard::Pal, 4);
        assert!(m.ram()[0xF3] > 0, "play waited for init, speed {speed}");
    }
}

/// Init writes the SID, runs `body`, writes it again and returns; play at +$80 writes it.
fn around_init(body: &[u8]) -> Vec<u8> {
    let mut code = vec![0x8D, 0x00, 0xD4];
    code.extend(body);
    code.extend([0x8D, 0x01, 0xD4, 0x60]);
    code.resize(0x80, 0xEA);
    code.extend([0x8D, 0x02, 0xD4, 0x60]);
    code
}

/// About 41000 cycles of nested countdown.
const SPIN: [u8; 10] = [0xA0, 0x20, 0xA2, 0x00, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xFA];

/// Init returns; play at +$100 writes the SID, runs `body`, writes it again and returns.
fn around_play(body: &[u8]) -> Vec<u8> {
    let mut code = vec![0x60];
    code.resize(0x100, 0xEA);
    code.extend([0x8D, 0x01, 0xD4]);
    code.extend(body);
    code.extend([0x8D, 0x02, 0xD4, 0x60]);
    code
}

/// The gaps between play's first SID writes in `frames` PAL frames of `body`.
fn play_gaps(body: &[u8], speed: u32, frames: u64) -> Vec<u64> {
    let file = with_speed(tune(0x1000, 0x1000, 0x1100, 1, &around_play(body)), speed);
    let m = play(&file, 1, Standard::Pal, frames);
    let starts: Vec<u64> = m.observer().0.iter().step_by(2).copied().collect();
    starts.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn an_interrupt_that_comes_due_while_play_runs_is_dropped() {
    // Play runs about 20000 cycles, longer than a period: measured with VICE 3.10 on PAL, vsid
    // acknowledges only once play returns, so it calls play every other period.
    let long = [0xA2, 0x10, 0xA0, 0xA0, 0x88, 0xD0, 0xFD, 0xCA, 0xD0, 0xFA];
    for (speed, gaps) in [
        (0, [39_313, 39_310, 39_313, 39_313]),
        (1, [32_844, 32_844, 32_843, 32_844]),
    ] {
        assert_eq!(play_gaps(&long, speed, 12)[..4], gaps, "speed {speed}");
    }
}

#[test]
fn a_play_that_enables_interrupts_is_reentered_at_once() {
    // CLI, about 1300 cycles of countdown, SEI: measured with VICE 3.10 on PAL, the interrupt
    // play is serving is still unacknowledged, so play is called again 68 cycles in.
    let reentrant = [
        0x58, 0xA2, 0x01, 0xA0, 0x00, 0x88, 0xD0, 0xFD, 0xCA, 0xD0, 0xFA, 0x78,
    ];
    for speed in [0, 1] {
        let file = with_speed(
            tune(0x1000, 0x1000, 0x1100, 1, &around_play(&reentrant)),
            speed,
        );
        let m = play(&file, 1, Standard::Pal, 3);
        let writes = &m.observer().0;
        assert_eq!(writes[1] - writes[0], 68, "speed {speed}");
    }
}

#[test]
fn play_calls_fall_where_vsids_do_around_init() {
    // The gaps between SID writes, measured with VICE 3.10 on PAL: the play interrupt runs from
    // before init, so one that came due during a long init is served as soon as it returns.
    // So is the interrupt's phase against the idle loop.
    let cases: [(&[u8], u32, [u64; 4]); 4] = [
        (&[], 0, [4, 19_146, 19_658, 19_655]),
        (&[], 1, [4, 16_416, 16_423, 16_421]),
        (&SPIN, 0, [43_374, 86, 15_002, 19_658]),
        (&SPIN, 1, [43_374, 86, 5_806, 16_463]),
    ];
    for (body, speed, gaps) in cases {
        let file = with_speed(tune(0x1000, 0x1000, 0x1080, 1, &around_init(body)), speed);
        let m = play(&file, 1, Standard::Pal, 5);
        let writes = &m.observer().0;
        let seen: Vec<u64> = writes.windows(2).take(4).map(|w| w[1] - w[0]).collect();
        assert_eq!(seen, gaps, "{} body bytes, speed {speed}", body.len());
    }
}

#[test]
fn an_init_that_enables_interrupts_returns_when_vsids_does() {
    // CLI, then the spin: measured with VICE 3.10 on PAL, init returns 43637 cycles after it
    // starts, its play calls having taken the KERNAL's `$FF48` path, and play comes next where
    // vsid calls it.
    let mut body = vec![0x58];
    body.extend(SPIN);
    for (speed, next) in [(0, 14_825), (1, 5_629)] {
        let file = with_speed(tune(0x1000, 0x1000, 0x1080, 1, &around_init(&body)), speed);
        let m = play(&file, 1, Standard::Pal, 4);
        let writes = &m.observer().0;
        assert_eq!(
            [writes[3] - writes[0], writes[4] - writes[3]],
            [43_637, next],
            "speed {speed}"
        );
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
fn the_driver_goes_where_the_header_says_or_in_the_highest_free_page_known_before_booting() {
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
            driver_page(&file),
            (page, warnings.to_vec()),
            "load {load:#06X}, without booting"
        );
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
        assert_cadence(&m, played(frame, period), u64::from(period), 3 + 43);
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
fn play_runs_with_01_and_a_set_from_its_address_whatever_init_left() {
    // Init at $1000 banks the KERNAL out and returns; play stores A, X and $01 at $F0-$F2.
    for (play, port) in [
        (0x9FE0, 0x37),
        (0xA000, 0x36),
        (0xD000, 0x34),
        (0xE000, 0x35),
    ] {
        let mut code = vec![0xA9, 0x35, 0x85, 0x01, 0x60];
        code.resize(usize::from(play - 0x1000), 0xEA);
        code.extend([0x85, 0xF0, 0x86, 0xF1, 0xA5, 0x01, 0x85, 0xF2, 0x60]);
        let m = self::play(&tune(0x1000, 0x1000, play, 1, &code), 1, Standard::Pal, 2);
        // X is the stack pointer the KERNAL's IRQ entry finds, as under vsid.
        assert_eq!(
            m.ram()[0xF0..0xF3],
            [port, 0xF9, port],
            "play at {play:#06X}"
        );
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

/// Init waits `wait` cycles (at least 2), stores the raster line (`$D012`) at `$F0` and returns;
/// play at +$80 returns.
fn raster_after(wait: u16) -> Vec<u8> {
    let mut code = Vec::new();
    if wait % 2 == 1 {
        code.extend([0x24, 0x02]);
    }
    code.resize(code.len() + usize::from((wait - 3 * (wait % 2)) / 2), 0xEA);
    code.extend([0xAD, 0x12, 0xD0, 0x85, 0xF0, 0x60]);
    code.resize(0x80, 0xEA);
    code.push(0x60);
    code
}

/// The raster line init reads `wait` cycles in, on a machine that ran `extra` instructions past
/// `READY.` before the driver took over.
fn line_after(standard: Standard, speed: u32, song: u16, wait: u16, extra: usize) -> u8 {
    let file = with_speed(
        tune(0x1000, 0x1000, 0x1080, 255, &raster_after(wait)),
        speed,
    );
    let mut m = booted(standard);
    for _ in 0..extra {
        m.run_until(10, |_| true);
    }
    m.start_psid(&SidFile::parse(&file).unwrap(), song, standard)
        .unwrap();
    m.run(2 * u64::from(vic::Revision::from(standard).cycles_per_frame()));
    m.ram()[0xF0]
}

/// Where in the frame vsid's driver calls init, measured with VICE 3.10: the wait at which init's
/// raster read first sees the next line. It moves with the song and its speed bit.
const VSID_INIT: [(Standard, u32, u16, u16, u8); 13] = [
    (Standard::Pal, 0, 1, 59, 9),
    (Standard::Pal, 0, 2, 49, 9),
    (Standard::Pal, 0, 9, 39, 10),
    (Standard::Pal, 0, 17, 19, 11),
    (Standard::Pal, 0, 32, 55, 14),
    (Standard::Pal, 0, 33, 54, 14),
    (Standard::Pal, 0, 255, 54, 14),
    (Standard::Pal, 0xFFFF_FFFF, 1, 55, 9),
    (Standard::Pal, 0xAA55_0FF0, 5, 15, 9),
    (Standard::Pal, 0xAA55_0FF0, 13, 62, 11),
    (Standard::Ntsc, 0, 1, 16, 8),
    (Standard::Ntsc, 0, 2, 6, 8),
    (Standard::Ntsc, 0, 40, 21, 13),
];

#[test]
fn init_starts_where_vsids_driver_starts_it_in_the_frame() {
    for (standard, speed, song, wait, line) in VSID_INIT {
        let seen = [wait - 1, wait].map(|wait| line_after(standard, speed, song, wait, 0));
        assert_eq!(
            seen,
            [line, line + 1],
            "{standard:?} {speed:#X} song {song}"
        );
    }
}

/// The raster line song 1's init at `init` reads `wait` cycles in, with play at `play` (0: none).
fn line_with(standard: Standard, init: u16, play: u16, wait: u16) -> u8 {
    let load = if play == 0 { init } else { init.min(play) };
    let mut code = vec![0; usize::from(init.max(play) - load) + 0x81];
    let at = usize::from(init - load);
    let body = raster_after(wait);
    code[at..at + body.len()].copy_from_slice(&body);
    if play != 0 {
        code[usize::from(play - load)] = 0x60;
    }
    let mut m = booted(standard);
    m.start_psid(
        &SidFile::parse(&tune(load, init, play, 1, &code)).unwrap(),
        1,
        standard,
    )
    .unwrap();
    m.run(2 * u64::from(vic::Revision::from(standard).cycles_per_frame()));
    m.ram()[0xF0]
}

/// How many cycles earlier than with init at $1000 and play at $1100 vsid's driver calls song 1's
/// init, measured with VICE 3.10: it banks in init's and play's memory configurations first.
const VSID_INIT_BANKS: [(Standard, u16, u16, u16); 12] = [
    (Standard::Pal, 0x1000, 0, 60),
    (Standard::Pal, 0xA000, 0, 61),
    (Standard::Pal, 0xE000, 0, 72),
    (Standard::Pal, 0x1000, 0xA100, 2),
    (Standard::Pal, 0x1000, 0xD100, 7),
    (Standard::Pal, 0x1000, 0xE100, 13),
    (Standard::Pal, 0xA000, 0x1100, 1),
    (Standard::Pal, 0xA000, 0xA100, 2),
    (Standard::Pal, 0xE000, 0x1100, 12),
    (Standard::Pal, 0xE000, 0xE100, 24),
    (Standard::Ntsc, 0xE000, 0, 72),
    (Standard::Ntsc, 0xE000, 0x1100, 12),
];

#[test]
fn init_starts_earlier_the_more_banking_init_and_play_need() {
    for (standard, init, play, earlier) in VSID_INIT_BANKS {
        let (wait, line) = match standard {
            Standard::Pal => (59 + earlier, 9),
            Standard::Ntsc => (16 + earlier, 8),
        };
        let seen = [wait - 1, wait].map(|wait| line_with(standard, init, play, wait));
        assert_eq!(
            seen,
            [line, line + 1],
            "{standard:?} init {init:04X} play {play:04X}"
        );
    }
}

#[test]
fn init_starts_at_the_same_cycle_whenever_the_driver_takes_over() {
    // The stub's idle loop is a 3-cycle JMP: 21 instructions cover every phase of the 7-cycle
    // raster poll and of a 63-cycle line.
    for extra in 1..=21 {
        let seen = [58, 59].map(|wait| line_after(Standard::Pal, 0, 1, wait, extra));
        assert_eq!(seen, [9, 10], "{extra} instructions past READY.");
    }
}
