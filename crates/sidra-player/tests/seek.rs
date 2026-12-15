//! `Player::seek` and `Player::position` (spec §3.14 `play` keys): seeking lands exactly where
//! playing from the start would be.

use sidra_machine::Roms;
use sidra_player::{Config, Player};
use sidra_sidfile::SidFile;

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

/// A PSID at `$1000` whose init starts a saw on voice 1 and whose play routine raises its
/// pitch every frame, so every moment sounds different.
fn sweep_tune() -> SidFile {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, 0),
        (0x0A, 0x1000),
        (0x0C, 0x1015),
        (0x0E, 1),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend([0x00, 0x10]); // load address
    for (reg, value) in [(0x18, 0x0F), (0x06, 0xF0), (0x01, 0x10), (0x04, 0x21)] {
        b.extend([0xA9, value, 0x8D, reg, 0xD4]); // LDA #value; STA $D4reg
    }
    b.push(0x60); // init: RTS
    b.extend([0xEE, 0x01, 0xD4, 0x60]); // play: INC $D401; RTS
    SidFile::parse(&b).unwrap()
}

fn player() -> Player {
    let mut player = Player::new(roms(), Config::default());
    player.load(&sweep_tune(), 1).unwrap();
    player
}

fn render(player: &mut Player, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; 2 * frames];
    player.render(&mut out);
    out
}

/// Frames 3000..5000 of the tune played from the start (two PAL frames' worth of play calls
/// apart at 48 kHz).
fn reference() -> Vec<f32> {
    render(&mut player(), 5000).split_off(2 * 3000)
}

#[test]
fn seeking_forward_sounds_exactly_like_playing_on_to_there() {
    let mut player = player();

    player.seek(3000);

    assert_eq!(player.position(), 3000);
    assert_eq!(render(&mut player, 2000), reference());
}

#[test]
fn seeking_back_sounds_exactly_like_playing_from_the_start() {
    let mut player = player();
    render(&mut player, 4500);

    player.seek(3000);

    assert_eq!(player.position(), 3000);
    assert_eq!(render(&mut player, 2000), reference());
}

#[test]
fn a_voice_muted_before_seeking_back_stays_muted() {
    let mut muted_from_load = player();
    muted_from_load.set_muted(0, 0, true);
    let mut player = player();
    player.set_muted(0, 0, true);
    render(&mut player, 4500);

    player.seek(3000);

    assert_eq!(
        render(&mut player, 2000),
        render(&mut muted_from_load, 5000).split_off(2 * 3000)
    );
}

#[test]
fn before_a_tune_is_loaded_seeking_back_keeps_the_silence_position() {
    let mut player = Player::new(roms(), Config::default());
    render(&mut player, 100);

    player.seek(10);

    assert_eq!(player.position(), 100);
}
