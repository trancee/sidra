//! Hashes `sidra_sid::math` over a fixed input grid, and the resampler, the dither and a SID
//! bank's audio (chip, board stage and resampler) over fixed inputs.
//! The same hash computed natively and in wasm32 proves both are bit-identical across targets
//! (ADR 0002).

use sidra_machine::Sid as _;
use sidra_player::{Dither, Resampler, SidBank};
use sidra_sid::Model;
use sidra_sid::math;

const STEPS: u32 = 20_000;

/// FNV-1a 64 over the bit patterns of every output.
struct Fnv(u64);

impl Fnv {
    fn add(&mut self, x: f64) {
        for byte in x.to_bits().to_le_bytes() {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

fn grid(lo: f64, hi: f64) -> impl Iterator<Item = f64> {
    (0..=STEPS).map(move |i| lo + (hi - lo) * i as f64 / STEPS as f64)
}

/// The hash of every function over its grid, plus the IEEE edge inputs.
pub fn hash() -> u64 {
    let mut fnv = Fnv(0xCBF2_9CE4_8422_2325);
    let edges = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ];
    for x in grid(-746.0, 710.0).chain(edges) {
        fnv.add(math::exp(x));
    }
    for x in grid(-700.0, 700.0).map(math::exp).chain(edges) {
        fnv.add(math::ln(x));
        fnv.add(math::sqrt(x));
    }
    for x in grid(-20.0, 20.0).chain(grid(-1e-6, 1e-6)).chain(edges) {
        fnv.add(math::tanh(x));
    }
    for x in grid(-1000.0, 1000.0).chain(edges) {
        fnv.add(math::sin(x));
    }
    // A pseudo-random full-scale signal through both clocks and both common rates.
    let mut seed = 1_u32;
    let input: Vec<f32> = (0..50_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
        })
        .collect();
    for (clock, rate) in [(985_248, 48_000), (1_022_730, 44_100)] {
        let mut out = Vec::new();
        Resampler::new(clock, rate).push(&input, &mut out);
        for y in out {
            fnv.add(f64::from(y));
        }
    }
    let mut dither = Dither::new(seed.into());
    for &x in &input {
        fnv.add(f64::from(dither.quantise(x)));
    }
    // A filtered pulse and a saw through each model's board stage and the resampler.
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut bank = SidBank::new(&[model]);
        bank.start_audio(985_248, 48_000);
        for (reg, value) in [
            (0x01, 0x10),
            (0x03, 0x08),
            (0x05, 0x09),
            (0x06, 0xF0),
            (0x04, 0x41),
            (0x08, 0x07),
            (0x0C, 0x22),
            (0x0D, 0xC8),
            (0x0B, 0x21),
            (0x15, 0x03),
            (0x16, 0x40),
            (0x17, 0xF1),
            (0x18, 0x1F),
        ] {
            bank.write(0, reg, value);
        }
        bank.catch_up(100_000);
        let mut frames = vec![0.0; 2 * 5000];
        let n = bank.take_frames(&mut frames);
        for &y in &frames[..2 * n] {
            fnv.add(f64::from(y));
        }
    }
    fnv.0
}

/// The wasm32 entry point; JavaScript receives the u64 as a BigInt.
#[unsafe(no_mangle)]
pub extern "C" fn det_hash() -> u64 {
    hash()
}
