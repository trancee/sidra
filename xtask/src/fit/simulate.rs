//! Runs a fit stimulus through sidra's Sid and Board, recorded like the oracle harness.

use super::{Command, Stimulus};
use sidra_sid::registry::{self, Params};
use sidra_sid::{Board, BoardKind, Sid};

/// sidra's response to a stimulus, one record per φ2 cycle.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The board's output, in volts.
    pub output: Vec<f64>,
    pub osc3: Vec<u8>,
    pub env3: Vec<u8>,
    /// Voice 3's 12-bit waveform output, whose top 8 bits OSC3 reads.
    pub wave3: Vec<u16>,
}

/// Replays `stimulus`: each cycle clocks the chip and the board once, then reads OSC3 and ENV3,
/// in the harness's order.
///
/// The chip's filter keeps its PAL step at every clock: the oracle's filter steps per cycle,
/// so its cutoffs scale with the φ2 clock (issue 89), where the real chip's, and sidra's in
/// play, stay in hertz. The board runs at the stimulus's clock, as the oracle's does.
pub fn simulate(params: &Params, board: &registry::Board, stimulus: &Stimulus) -> Run {
    let mut sid = Sid::with_params(stimulus.model, params);
    let mut stage = Board::with_params(BoardKind::for_model(stimulus.model), board);
    stage.set_clock(stimulus.clock);
    let cycles = stimulus.cycles() as usize;
    let mut run = Run {
        output: Vec::with_capacity(cycles),
        osc3: Vec::with_capacity(cycles),
        env3: Vec::with_capacity(cycles),
        wave3: Vec::with_capacity(cycles),
    };
    for command in &stimulus.commands {
        match *command {
            Command::Write(reg, value) => sid.write(reg, value),
            Command::Clock(n) => {
                for _ in 0..n {
                    sid.clock(1);
                    run.output.push(f64::from(stage.clock(sid.output())));
                    run.osc3.push(sid.read(0x1B));
                    run.env3.push(sid.read(0x1C));
                    run.wave3.push(sid.waveform(2));
                }
            }
        }
    }
    run
}
