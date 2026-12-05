use sidra_sid::{Board, BoardKind, Model};

#[test]
fn the_board_follows_the_model_by_default() {
    assert_eq!(BoardKind::for_model(Model::Mos6581), BoardKind::B250407);
    assert_eq!(BoardKind::for_model(Model::Mos8580), BoardKind::B250469);
}

#[test]
fn any_board_can_override_the_default() {
    let board = Board::new(BoardKind::B250469);

    assert_eq!(board.kind(), BoardKind::B250469);
}

/// PAL φ2, the rate `Board::clock` runs at.
const CLOCK: f64 = 985_248.0;

/// The board's gain in dB for a 0.1 V sine at `freq` riding on a `dc` volt chip level, measured
/// by correlation over whole periods after the DC-blocking high-pass has settled.
fn gain_db(kind: BoardKind, freq: f64, dc: f64) -> f64 {
    let mut board = Board::new(kind);
    let amplitude = 0.1;
    let sine = |n: usize| (2.0 * core::f64::consts::PI * freq * n as f64 / CLOCK).sin();
    let cosine = |n: usize| (2.0 * core::f64::consts::PI * freq * n as f64 / CLOCK).cos();
    let settle = (0.2 * CLOCK) as usize;
    let periods = (freq * 0.25).ceil().max(1.0);
    let span = (periods * CLOCK / freq) as usize;
    let (mut s, mut c) = (0.0, 0.0);
    for n in 0..settle + span {
        let out = f64::from(board.clock((dc + amplitude * sine(n)) as f32));
        if n >= settle {
            s += out * sine(n);
            c += out * cosine(n);
        }
    }
    let measured = 2.0 * (s * s + c * c).sqrt() / span as f64;
    20.0 * (measured / amplitude).log10()
}

#[test]
fn the_board_passes_1_khz_flat_and_its_corners_are_3_db_down_at_16_hz_and_16_khz() {
    for kind in [BoardKind::B250407, BoardKind::B250425, BoardKind::B250469] {
        let pass = gain_db(kind, 1000.0, 5.0);
        let low = gain_db(kind, 16.0, 5.0);
        let high = gain_db(kind, 16_000.0, 5.0);

        assert!(pass.abs() < 0.1, "{kind:?} 1 kHz: {pass} dB");
        assert!((low + 3.0).abs() < 0.5, "{kind:?} 16 Hz: {low} dB");
        assert!((high + 3.0).abs() < 0.5, "{kind:?} 16 kHz: {high} dB");
    }
}

#[test]
fn a_steady_chip_level_settles_to_0_v_at_the_board_output() {
    for kind in [BoardKind::B250407, BoardKind::B250469] {
        let mut board = Board::new(kind);

        let out = (0..CLOCK as usize).map(|_| board.clock(5.0)).last();

        assert!(out.is_some_and(|v| v.abs() < 1e-3), "{kind:?} {out:?}");
    }
}

/// The emitter follower conducts only above its base-emitter drop: a sine centred on it loses
/// its lower half.
#[test]
fn the_emitter_follower_cuts_off_a_signal_below_its_base_emitter_drop() {
    for kind in [BoardKind::B250407, BoardKind::B250469] {
        let cut = gain_db(kind, 1000.0, 0.65);

        assert!((cut + 6.0).abs() < 1.0, "{kind:?} {cut} dB");
    }
}
