//! `Player::render` (spec §2.2, §3.11): one SID, centered, as interleaved stereo frames.

use sidra_machine::Roms;
use sidra_machine::psid::DriverError;
use sidra_machine::session::{LoadError, Overrides};
use sidra_machine::vic::Standard;
use sidra_player::{Config, Player};
use sidra_sidfile::{SidFile, SidModel};

/// Synthetic ROMs: a rev 3 KERNAL whose RESET sets the stack and ports and lands on the
/// key-wait loop, with the IRQ entry the PSID driver uses.
fn roms() -> Roms {
    let mut kernal = vec![0; 0x2000];
    let mut put = |at: usize, bytes: &[u8]| kernal[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x1F80, &[0x03]); // KERNAL revision 3
    put(0x05CD, &[0x4C, 0xCD, 0xE5]); // $E5CD: JMP $E5CD, the key-wait loop
    // $FCE2: LDX #$FF; TXS; LDA #$37; STA $01; LDA #$2F; STA $00; JMP $E5CD
    put(
        0x1CE2,
        &[
            0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00, 0x4C, 0xCD, 0xE5,
        ],
    );
    put(0x1E43, &[0x6C, 0x18, 0x03]); // NMI: JMP ($0318)
    put(0x1F48, &[0x48, 0x8A, 0x48, 0x98, 0x48, 0x6C, 0x14, 0x03]); // IRQ: push A, X, Y; JMP ($0314)
    put(0x1FFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap()
}

/// A PSID at `$1000` whose init starts a sustained saw on voice 1 at full volume; play does
/// nothing.
fn saw_tune() -> SidFile {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, 0),
        (0x0A, 0x1000),
        (0x0C, 0x1014),
        (0x0E, 1),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend([0x00, 0x10]); // load address
    for (reg, value) in [(0x18, 0x0F), (0x06, 0xF0), (0x01, 0x10), (0x04, 0x21)] {
        b.extend([0xA9, value, 0x8D, reg, 0xD4]); // LDA #value; STA $D4reg
    }
    b.extend([0x60, 0x60]); // init's RTS, then play: RTS
    SidFile::parse(&b).unwrap()
}

fn player_with(config: Config) -> Player {
    let mut player = Player::new(roms(), config);
    player.load(&saw_tune(), 1).unwrap();
    player
}

fn player() -> Player {
    player_with(Config::default())
}

#[test]
fn one_sid_renders_the_same_interleaved_frames_to_both_channels() {
    for (standard, model) in [
        (Standard::Pal, SidModel::Mos6581),
        (Standard::Ntsc, SidModel::Mos8580),
    ] {
        let mut player = player_with(Config {
            rate: 44_100,
            overrides: Overrides {
                standard: Some(standard),
                sid_model: Some(model),
                ..Overrides::default()
            },
            ..Config::default()
        });
        let mut out = vec![f32::NAN; 2 * 4410];
        assert_eq!(player.render(&mut out), 4410);
        for [left, right] in out.as_chunks::<2>().0 {
            assert_eq!(left.to_bits(), right.to_bits());
        }
        // The saw is audible after the board's and resampler's start-up.
        let tail = &out[2 * 2205..];
        let rms = (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
        assert!(rms > 0.01, "{model:?}: rms {rms}");
    }
}

#[test]
fn a_rising_saw_renders_as_a_rising_ramp_like_the_t2_reference() {
    let mut player = player();
    let mut out = vec![0.0; 2 * 9600];
    player.render(&mut out);
    // The T2 reference renders this saw (about 240 Hz) with 94 % of its 48 kHz steps rising.
    let left: Vec<f32> = out.as_chunks::<2>().0[4800..]
        .iter()
        .map(|f| f[0])
        .collect();
    let rising = left.windows(2).filter(|w| w[1] > w[0]).count();
    assert!(
        rising * 10 > left.len() * 9,
        "{rising} of {} rise",
        left.len()
    );
}

#[test]
fn a_muted_voice_renders_silence_until_unmuted() {
    let rms = |player: &mut Player| {
        let mut out = vec![0.0; 2 * 4800];
        player.render(&mut out);
        // The left channel past settling, less its least-squares line: the volume step's
        // DC settling through the output high-pass is a slow ramp, not sound.
        let tail: Vec<f32> = out.as_chunks::<2>().0[2400..]
            .iter()
            .map(|f| f[0])
            .collect();
        let n = tail.len() as f32;
        let mid = (n - 1.0) / 2.0;
        let mean = tail.iter().sum::<f32>() / n;
        let slope = tail
            .iter()
            .enumerate()
            .map(|(i, x)| (i as f32 - mid) * (x - mean))
            .sum::<f32>()
            / tail
                .iter()
                .enumerate()
                .map(|(i, _)| (i as f32 - mid).powi(2))
                .sum::<f32>();
        let residual = |(i, x): (usize, &f32)| x - mean - slope * (i as f32 - mid);
        (tail
            .iter()
            .enumerate()
            .map(|p| residual(p).powi(2))
            .sum::<f32>()
            / n)
            .sqrt()
    };
    let mut player = player();
    player.set_muted(0, 0, true);
    player.set_muted(1, 0, true); // no second chip: ignored
    let muted = rms(&mut player);
    player.set_muted(0, 0, false);
    let unmuted = rms(&mut player);
    // Muted, nothing but the settling ramp remains.
    assert!(muted * 10.0 < unmuted, "muted {muted}, unmuted {unmuted}");
}

#[test]
fn a_song_the_tune_lacks_is_refused_and_leaves_no_tune_loaded() {
    let mut player = Player::new(roms(), Config::default());
    assert_eq!(
        player.load(&saw_tune(), 2),
        Err(LoadError::Driver(DriverError::NoSuchSong(2)))
    );
    let mut out = [f32::NAN; 2];
    player.render(&mut out);
    assert_eq!(out, [0.0; 2]);
}

#[test]
fn a_player_without_a_tune_renders_silence() {
    let mut player = Player::new(roms(), Config::default());
    player.set_muted(0, 0, true);
    let mut out = [f32::NAN; 2 * 100];
    assert_eq!(player.render(&mut out), 100);
    assert_eq!(out, [0.0; 2 * 100]);
}

#[test]
fn dithered_16_bit_renders_repeat_byte_for_byte_with_the_same_seed() {
    let render = |seed| {
        let mut player = player_with(Config {
            seed,
            ..Config::default()
        });
        let mut out = vec![0; 2 * 2000];
        assert_eq!(player.render_s16(&mut out), 2000);
        out
    };
    let first = render(1);
    assert_eq!(first, render(1));
    assert_ne!(first, render(2));
    assert!(first.iter().any(|&s| s.unsigned_abs() > 1000));
}

#[test]
fn rendering_in_chunks_gives_the_same_samples_as_in_one_go() {
    let mut whole = vec![0.0f32; 2 * 3000];
    player().render(&mut whole);
    let mut chunked = vec![0.0f32; 2 * 3000];
    let mut player = player();
    let mut at = 0;
    for frames in [1, 999, 1500, 500] {
        assert_eq!(player.render(&mut chunked[at..at + 2 * frames]), frames);
        at += 2 * frames;
    }
    assert_eq!(
        whole.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        chunked.iter().map(|x| x.to_bits()).collect::<Vec<_>>()
    );
}
