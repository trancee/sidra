//! Hashes `sidra_sid::math` over a fixed input grid. The same hash computed natively and in
//! wasm32 proves the functions are bit-identical across targets (ADR 0002).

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
    fnv.0
}

/// The wasm32 entry point; JavaScript receives the u64 as a BigInt.
#[unsafe(no_mangle)]
pub extern "C" fn det_hash() -> u64 {
    hash()
}
