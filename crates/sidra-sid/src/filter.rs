//! The filter, mixer and volume stage, stepped once per φ2 cycle in volts (spec §3.10).
//!
//! The per-cycle step runs on table lookups and arithmetic alone; `tables` builds the tables
//! from `crate::math` at construction (`cargo xtask check-structure`).

mod tables;

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::registry::{Filter as Params, MIXER_INPUTS, Resistors};

/// The φ2 period of a PAL C64, in seconds: every chip's until `Sid::set_clock`.
pub(crate) const PAL_DT: f64 = 1.0 / 985_248.0;

/// `$D418` bits 4–6 select the LP, BP and HP outputs; bit 7 disconnects unfiltered voice 3.
const LP: u8 = 0x10;
const BP: u8 = 0x20;
const HP: u8 = 0x40;
const VOICE3_OFF: u8 = 0x80;

/// A function sampled on a uniform grid, interpolated linearly and clamped at both ends.
#[derive(Clone, Debug)]
pub(crate) struct Table {
    lo: f64,
    scale: f64,
    y: Vec<f64>,
}

impl Table {
    fn at(&self, x: f64) -> f64 {
        let last = self.y.len() - 1;
        let p = ((x - self.lo) * self.scale).clamp(0.0, last as f64);
        let i = (p as usize).min(last - 1);
        let (y0, y1) = (self.y[i], self.y[i + 1]);
        y0 + (y1 - y0) * (p - i as f64)
    }
}

/// The NMOS inverter op-amp's transfer curve and its slope, by input voltage.
#[derive(Clone, Debug)]
struct Amp {
    out: Table,
    slope: Table,
    centre: f64,
    gain: f64,
}

impl Amp {
    /// The input voltage of an inverter with feedback conductance `feedback` whose input node
    /// also sums `inputs` (volts, siemens): two Newton steps from the linearised amp's solution.
    fn solve(&self, inputs: &[(f64, f64)], feedback: f64) -> f64 {
        let conductance: f64 = inputs.iter().map(|&(_, g)| g).sum();
        let driven: f64 = inputs.iter().map(|&(v, g)| g * v).sum();
        let (c, gain) = (self.centre, self.gain);
        let mut vx =
            (driven + feedback * c * (1.0 + gain)) / (conductance + feedback * (1.0 + gain));
        for _ in 0..2 {
            let f = driven - conductance * vx + feedback * (self.out.at(vx) - vx);
            let df = -conductance + feedback * (self.slope.at(vx) - 1.0);
            vx -= f / df;
        }
        vx
    }
}

/// An inverter op-amp's input node and output.
#[derive(Clone, Copy, Debug)]
struct Node {
    vx: f64,
    out: f64,
}

/// An integrator: its capacitor voltage and its inverter's input and output.
#[derive(Clone, Copy, Debug)]
struct Integrator {
    vc: f64,
    node: Node,
}

/// The 6581's die-structured filter state (`registry::DieFilter`).
#[derive(Clone, Debug)]
pub(crate) struct Die {
    /// The mixer amp by its connected-input count.
    mixer: [Amp; MIXER_INPUTS],
    vol_amp: Amp,
    /// The resonance amp, the HP summer and the integrators.
    filter_amp: Amp,
    /// PROTOTYPE: the integrators' amp.
    int_amp: Amp,
    /// The filter amp's `vx − A(vx)` inverted: an integrator's input voltage by its capacitor voltage.
    integrator: Table,
    /// The EKV interpolation function `ln²(1 + e^(u/2))` by normalised voltage `u`.
    ekv: Table,
    /// The VCR gate voltage from FC, by 11-bit cutoff.
    vfc: Vec<f64>,
    vcr_vt: f64,
    vcr_n: f64,
    vcr_ut: f64,
    vcr_theta: f64,
    vcr_is: f64,
    /// PROTOTYPE: the triode leak's pinch voltage and specific current (0 = linear leak).
    leak_vp: f64,
    leak_is: f64,
    cap: f64,
    /// The φ2 period, in seconds.
    dt: f64,
    /// The op-amps' response time, in seconds, and the share of a step they follow per φ2
    /// period.
    opamp_tau: f64,
    follow: f64,
    /// The resonance conductance's growth per 11-bit cutoff code, on the resonance amp's output
    /// above its running average `res_dc`, which follows within `settle` per φ2 period.
    res_slope: f64,
    res_dc: f64,
    settle: f64,
    /// EXT IN's bias, in volts.
    ext: f64,
    r: Resistors,
    /// The voice input and resonance feedback resistors, in kΩ.
    voice: f64,
    res_feedback: f64,
    res: Node,
    hp: Node,
    bp: Integrator,
    lp: Integrator,
    mix: Node,
    vol: Node,
}

/// An ideal linear state-variable filter (`registry::Svf`).
#[derive(Clone, Debug)]
pub(crate) struct Linear {
    /// The integrator coefficient 2πf·dt by 11-bit cutoff.
    w: Vec<f64>,
    /// The φ2 period `w` is for, in seconds.
    dt: f64,
    /// The damping 1/Q by RES.
    damping: [f64; 16],
    centre: f64,
    hp: f64,
    bp: f64,
    lp: f64,
}

/// One model's filter, mixer and volume stage.
#[derive(Clone, Debug)]
pub(crate) enum Filter {
    Die(Box<Die>),
    Linear(Linear),
}

/// The filter registers: cutoff, resonance and routing, and mode and volume.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Registers {
    /// The 11-bit cutoff from `$D415/$D416`.
    pub fc: u16,
    /// `$D417`: RES (bits 4–7) and FILT1–3/EXT (bits 0–3).
    pub res_filt: u8,
    /// `$D418`: 3OFF, mode and volume.
    pub mode_vol: u8,
}

impl Filter {
    pub(crate) fn new(params: &Params) -> Self {
        match params {
            Params::Die(die) => Self::Die(Box::new(tables::die(die))),
            Params::Linear(svf) => Self::Linear(tables::linear(&svf.value)),
        }
    }

    /// Integrates at a φ2 period of `dt` seconds from the next cycle; the state carries over.
    pub(crate) fn set_dt(&mut self, dt: f64) {
        match self {
            Self::Die(die) => {
                die.dt = dt;
                die.follow = tables::follow(die.opamp_tau, dt);
                die.settle = tables::follow(tables::RES_DC_TAU, dt);
            }
            Self::Linear(linear) => {
                let scale = dt / linear.dt;
                linear.w.iter_mut().for_each(|w| *w *= scale);
                linear.dt = dt;
            }
        }
    }

    /// One φ2 cycle with voice outputs `voices` (volts); returns the audio output in volts.
    pub(crate) fn clock(&mut self, voices: [f64; 3], regs: Registers) -> f64 {
        match self {
            Self::Die(die) => die.clock(voices, regs),
            Self::Linear(linear) => linear.clock(voices, regs),
        }
    }
}

/// Each voice (and EXT IN) to the filter or to the direct path, by `$D417` FILT bits; voice 3's
/// direct path is cut by 3OFF.
fn route(voices: [f64; 3], ext: f64, regs: Registers) -> ([Option<f64>; 4], [Option<f64>; 4]) {
    let inputs = [voices[0], voices[1], voices[2], ext];
    let filtered = core::array::from_fn(|i| (regs.res_filt >> i & 1 != 0).then_some(inputs[i]));
    let direct = core::array::from_fn(|i| {
        let cut = i == 2 && regs.mode_vol & VOICE3_OFF != 0;
        (regs.res_filt >> i & 1 == 0 && !cut).then_some(inputs[i])
    });
    (filtered, direct)
}

/// Siemens of `kohm` kΩ.
fn g(kohm: f64) -> f64 {
    1.0 / (kohm * 1e3)
}

impl Die {
    fn clock(&mut self, voices: [f64; 3], regs: Registers) -> f64 {
        let r = self.r;
        let (filtered, direct) = route(voices, self.ext, regs);

        // Resonance: BP through the RES switches, which conduct on a 0 bit.
        let res = regs.res_filt >> 4;
        // Up to four direct inputs and three modes into the mixer.
        let mut inputs = [(0.0, 0.0); 8];
        let mut n = 0;
        for (bit, &kohm) in r.res.iter().enumerate() {
            if res >> bit & 1 == 0 {
                inputs[n] = (self.bp.node.out, g(kohm));
                n += 1;
            }
        }
        let res = Self::node(&self.filter_amp, &inputs[..n], g(self.res_feedback));
        self.res = self.lag(self.res, res);

        // HP summer: the filtered voices, LP and the resonance feedback.
        n = 0;
        for v in filtered.into_iter().flatten() {
            inputs[n] = (v, g(self.voice));
            n += 1;
        }
        inputs[n] = (self.lp.node.out, g(r.hp_lp));
        inputs[n + 1] = (self.res.out, g(r.hp_res));
        // The slope's current, g·(out − res_dc), as a pair whose conductances cancel: it leaves
        // the summer's DC equilibrium, and so the filter's DC level, independent of FC.
        let slope = g(r.hp_res) * self.res_slope * f64::from(regs.fc);
        self.res_dc += self.settle * (self.res.out - self.res_dc);
        inputs[n + 2] = (self.res.out, slope);
        inputs[n + 3] = (self.res_dc, -slope);
        let hp = Self::node(&self.filter_amp, &inputs[..n + 4], g(r.hp_feedback));
        self.hp = self.lag(self.hp, hp);

        let vfc = self.vfc[usize::from(regs.fc)];
        self.bp = self.integrate(self.bp, self.hp.out, vfc, r.bp_gate, r.bp_leak);
        self.lp = self.integrate(self.lp, self.bp.node.out, vfc, r.lp_gate, r.lp_leak);

        // Mixer: the direct voices and the selected filter outputs.
        n = 0;
        for v in direct.into_iter().flatten() {
            inputs[n] = (v, g(r.direct));
            n += 1;
        }
        for (mode, out) in [
            (LP, self.lp.node.out),
            (BP, self.bp.node.out),
            (HP, self.hp.out),
        ] {
            if regs.mode_vol & mode != 0 {
                inputs[n] = (out, g(r.mode));
                n += 1;
            }
        }
        self.mix = Self::node(&self.mixer[n], &inputs[..n], g(r.mix_feedback));

        // Volume: the mixer output through the VOL switches, which conduct on a 1 bit.
        n = 0;
        for (bit, &kohm) in r.vol.iter().enumerate() {
            if regs.mode_vol >> bit & 1 != 0 {
                inputs[n] = (self.mix.out, g(kohm));
                n += 1;
            }
        }
        self.vol = Self::node(&self.vol_amp, &inputs[..n], g(r.vol_feedback));
        self.vol.out
    }

    /// An op-amp's output moving from `from` toward its settled `to` within one φ2 period.
    fn lag(&self, from: Node, to: Node) -> Node {
        Node {
            out: from.out + self.follow * (to.out - from.out),
            ..to
        }
    }

    fn node(amp: &Amp, inputs: &[(f64, f64)], feedback: f64) -> Node {
        let vx = amp.solve(inputs, feedback);
        Node {
            vx,
            out: amp.out.at(vx),
        }
    }

    /// One integrator: the VCR (gate `(to FC, to input)` divider) and its leak resistor charge
    /// the capacitor from input `vin`; the amp's input follows from the capacitor voltage.
    fn integrate(
        &self,
        mut state: Integrator,
        vin: f64,
        vfc: f64,
        gate: (f64, f64),
        leak: f64,
    ) -> Integrator {
        let vx = state.node.vx;
        let tap = if crate::proto::get(&crate::proto::GATE_VX) > 0.0 { vx } else { vin };
        let vg = (vfc * gate.1 + tap * gate.0) / (gate.0 + gate.1);
        let vp = (vg - self.vcr_vt) / self.vcr_n;
        let ut = self.vcr_ut;
        // Mobility degradation: the gate's overdrive above the source lowers the channel's
        // conductance.
        let overdrive = (vp - vx.min(vin)).max(0.0);
        let vcr = self.vcr_is * (self.ekv.at((vp - vx) / ut) - self.ekv.at((vp - vin) / ut))
            / (1.0 + self.vcr_theta * overdrive);
        let leak = if self.leak_is > 0.0 {
            self.leak_is * (self.ekv.at((self.leak_vp - vx) / ut) - self.ekv.at((self.leak_vp - vin) / ut))
        } else {
            (vin - vx) * g(leak)
        };
        if gate == self.r.bp_gate && crate::proto::get(&crate::proto::TRACE_ON) > 0.0 {
            let i = |vin: f64| {
                let tap = if crate::proto::get(&crate::proto::GATE_VX) > 0.0 { vx } else { vin };
                let vg = (vfc * gate.1 + tap * gate.0) / (gate.0 + gate.1);
                let vp = (vg - self.vcr_vt) / self.vcr_n;
                let overdrive = (vp - vx.min(vin)).max(0.0);
                self.vcr_is * (self.ekv.at((vp - vx) / ut) - self.ekv.at((vp - vin) / ut)) / (1.0 + self.vcr_theta * overdrive)
            };
            let g = (i(vin + 1e-3) - i(vin - 1e-3)) / 2e-3;
            crate::proto::record(g, vin, vx, vp - vx);
        }
        let current = vcr + leak;
        state.vc += current * self.dt / self.cap;
        let vx = self.integrator.at(state.vc);
        state.node = Node {
            vx,
            out: self.int_amp.out.at(vx),
        };
        state
    }
}

impl Linear {
    fn clock(&mut self, voices: [f64; 3], regs: Registers) -> f64 {
        let (filtered, direct) = route(voices, self.centre, regs);
        let ac = |v: Option<f64>| v.map_or(0.0, |v| v - self.centre);
        // The summer inverts, as on the 6581 die.
        let input: f64 = -filtered.into_iter().map(ac).sum::<f64>();
        let w = self.w[usize::from(regs.fc)];
        self.hp = input - self.lp - self.damping[usize::from(regs.res_filt >> 4)] * self.bp;
        self.bp += w * self.hp;
        self.lp += w * self.bp;
        let mut mix: f64 = direct.into_iter().map(ac).sum();
        for (mode, out) in [(LP, self.lp), (BP, self.bp), (HP, self.hp)] {
            if regs.mode_vol & mode != 0 {
                mix += out;
            }
        }
        self.centre + mix * f64::from(regs.mode_vol & 0x0F) / 15.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{DIE_6581_FILTER, MIXER_REFERENCE};

    #[test]
    fn a_table_interpolates_between_samples_and_clamps_at_both_ends() {
        let square = tables::sample(0.0, 2.0, 3, |x| x * x);

        let at = [-1.0, 0.5, 1.5, 2.0, 5.0].map(|x| square.at(x));

        assert_eq!(at, [0.0, 0.5, 2.5, 4.0, 4.0]);
    }

    /// The filter amp drives the resonance amp, the summer and the integrators; the mixer and
    /// volume stay on the output amp, so a filter amp with a narrow swing bounds the filtered
    /// path but not the direct one.
    #[test]
    fn the_filter_amp_bounds_the_filtered_path_but_not_the_direct_path() {
        let mut die = DIE_6581_FILTER;
        die.filter_amp.value.swing = 0.05;
        let peak = |res_filt: u8| {
            let mut filter = Filter::new(&Params::Die(die));
            let regs = Registers {
                fc: 0x7FF,
                res_filt,
                mode_vol: LP | BP | HP | 0x0F,
            };
            let centre = die.mixer.value[MIXER_REFERENCE].centre;
            let (mut lo, mut hi) = (f64::MAX, f64::MIN);
            for i in 0..40_000 {
                let v = centre + if i / 2000 % 2 == 0 { 1.0 } else { -1.0 };
                let out = filter.clock([v, centre, centre], regs);
                if i >= 20_000 {
                    (lo, hi) = (lo.min(out), hi.max(out));
                }
            }
            (hi - lo) / 2.0
        };

        let (filtered, direct) = (peak(0x01), peak(0x00));

        // Relative, so the fitted mixer and volume gains don't move the bound.
        assert!(filtered * 10.0 < direct, "{filtered} {direct}");
    }

    /// The settled output with silent voices at the mixer amp's centre.
    fn settled(die: crate::registry::DieFilter, res_filt: u8, mode_vol: u8) -> f64 {
        let mut filter = Filter::new(&Params::Die(die));
        let regs = Registers {
            fc: 0x400,
            res_filt,
            mode_vol,
        };
        let centre = die.mixer.value[MIXER_REFERENCE].centre;
        let mut out = 0.0;
        for _ in 0..20_000 {
            out = filter.clock([centre; 3], regs);
        }
        out
    }

    /// The volume amp biases itself apart from the mixer amp, so a volume step moves the
    /// output's DC even with nothing routed into the mixer.
    #[test]
    fn a_volume_step_moves_the_dc_of_an_empty_mixer_by_the_volume_amps_offset() {
        let mut die = DIE_6581_FILTER;
        die.vol_amp.value.centre = die.mixer.value[MIXER_REFERENCE].centre + 1.0;

        let step = settled(die, 0x0F, 0x0F) - settled(die, 0x0F, 0x00);

        assert!(step > 0.5, "{step}");
    }

    /// EXT IN sits at its bias, not at the mixer amp's centre: routed to the mixer it shifts
    /// the output's DC; routed to the filter with no mode selected it doesn't reach it. The
    /// mixer amp's gain is pinned so the shift doesn't follow the fit.
    #[test]
    fn ext_in_routed_direct_shifts_the_dc_by_its_bias() {
        let mut die = DIE_6581_FILTER;
        let mut amp = die.mixer.value[MIXER_REFERENCE];
        amp.gain = 6.0;
        die.mixer.value = [amp; MIXER_INPUTS];
        die.ext_in.value = amp.centre + 1.0;

        let shift = settled(die, 0x00, 0x0F) - settled(die, 0x08, 0x0F);

        assert!(shift > 0.5, "{shift}");
    }

    /// Driven past its knee, the mixer amp's tail still carries a direct voice to the output;
    /// with no tail the saturated amp holds it flat.
    #[test]
    fn a_saturated_mixer_amp_follows_a_direct_voice_by_its_tail() {
        let swing = |tail: f64| {
            let mut die = DIE_6581_FILTER;
            die.mixer.value = [crate::registry::Amp {
                centre: 6.0,
                gain: 50.0,
                swing: 1.0,
                tail,
            }; MIXER_INPUTS];
            // EXT IN routed direct at the centre, so the voice alone drives the amp.
            die.ext_in.value = 6.0;
            let level = |v: f64| {
                let mut filter = Filter::new(&Params::Die(die));
                let regs = Registers {
                    fc: 0x400,
                    res_filt: 0x00,
                    mode_vol: 0x0F,
                };
                let mut out = 0.0;
                for _ in 0..1000 {
                    out = filter.clock([v, 6.0, 6.0], regs);
                }
                out
            };
            (level(10.0) - level(9.0)).abs()
        };

        let (flat, tail) = (swing(0.0), swing(0.2));

        assert!(flat < 1e-3, "{flat}");
        assert!(tail > 0.02, "{tail}");
    }

    /// The amp's input node obeys KCL to 1 µV, even when the inputs drive it into saturation.
    #[test]
    fn the_amp_solve_meets_kcl_in_and_out_of_saturation() {
        let [.., amp] = tables::die(&DIE_6581_FILTER).mixer;
        let feedback = g(330.0);
        for inputs in [
            [(5.0, g(233.67)), (6.5, g(233.67))],
            [(0.5, g(10.0)), (0.0, g(10.0))],
            [(11.5, g(10.0)), (12.0, g(10.0))],
        ] {
            let vx = amp.solve(&inputs, feedback);

            let current: f64 = inputs.iter().map(|&(v, g)| g * (v - vx)).sum();
            let residual = (current + feedback * (amp.out.at(vx) - vx)) / feedback;
            assert!(residual.abs() < 1e-6, "{inputs:?} {vx} {residual}");
        }
    }
}
