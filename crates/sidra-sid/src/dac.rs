//! R/2R ladder DAC transfer tables (spec §3.10).

use crate::registry::Ladder;
use alloc::vec::Vec;

/// The output of a `bits`-bit `ladder` for every input code, normalised so all ones gives 1.
/// Code 0 gives 0: every driver is at ground.
pub fn table(ladder: &Ladder, bits: u32) -> Vec<f64> {
    let full = output(ladder, bits, (1 << bits) - 1);
    (0..1u32 << bits)
        .map(|code| output(ladder, bits, code) / full)
        .collect()
}

/// The ladder's output node voltage for `code`, with bit drivers at 0 or 1, solved by folding
/// a Thévenin equivalent from the LSB end to the MSB node.
fn output(ladder: &Ladder, bits: u32, code: u32) -> f64 {
    let leg = |bit: u32| f64::from(code >> bit & 1);
    // An open LSB end starts with the LSB leg alone; a terminated one with a 2R leg to ground.
    let (mut v, mut r, first) = if ladder.terminated {
        (0.0, ladder.two_r - ladder.r, 0)
    } else {
        (leg(0), ladder.two_r, 1)
    };
    for bit in first..bits {
        let (g_chain, g_leg) = (1.0 / (r + ladder.r), 1.0 / ladder.two_r);
        v = (v * g_chain + leg(bit) * g_leg) / (g_chain + g_leg);
        r = 1.0 / (g_chain + g_leg);
    }
    v
}
