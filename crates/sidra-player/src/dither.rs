//! 16-bit quantisation with TPDF dither from a seeded PRNG, so dithered output is
//! bit-identical on every target (spec §2.4).

/// Quantises f32 samples (full scale ±1.0) to i16 with triangular dither of ±1 LSB.
#[derive(Clone, Debug)]
pub struct Dither {
    /// SplitMix64's state.
    state: u64,
}

impl Dither {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// `x` scaled by 32768, plus the difference of two uniform ±0.5 LSB draws, rounded and
    /// clamped to the i16 range; NaN gives 0.
    pub fn quantise(&mut self, x: f32) -> i16 {
        let dither = self.uniform() - self.uniform();
        let y = f64::from(x) * 32768.0 + dither;
        // Round half away from zero without libm: truncate y ± 0.5.
        let rounded = if y < 0.0 { y - 0.5 } else { y + 0.5 };
        // `as` saturates and maps NaN to 0.
        rounded as i16
    }

    /// A uniform draw in [0, 1) from SplitMix64's next output's top 53 bits.
    fn uniform(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}
