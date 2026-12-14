//! Shared fixtures: synthetic ROMs and a one-voice PSID.

use std::path::PathBuf;

/// A fresh scratch directory holding synthetic ROMs under the standard names and a PSID whose
/// init starts a sustained saw on voice 1 at full volume.
pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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
    std::fs::write(dir.join("basic.901226-01.bin"), [0; 0x2000]).unwrap();
    std::fs::write(dir.join("kernal.901227-03.bin"), kernal).unwrap();
    std::fs::write(dir.join("characters.901225-01.bin"), [0; 0x1000]).unwrap();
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
    std::fs::write(dir.join("saw.sid"), b).unwrap();
    dir
}
