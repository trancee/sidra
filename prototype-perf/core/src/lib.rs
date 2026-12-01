//! THROWAWAY perf-budget spike (issue 18). Not the real core: realistic per-cycle work shape only.
//! Per φ2 cycle: VIC stub + 2 CIA stubs + 6502 per-cycle state machine over a PLA-banked bus;
//! SIDs catch-up clocked per block (digital every cycle, 6581-style table-driven f64 analog every cycle,
//! board stage); player: FIR ÷8 then 16-tap × 256-phase polyphase sinc to 48 kHz, f32 out.
//! No FMA anywhere: Rust never contracts a*b+c (no `contract` fast-math flag) and we never call mul_add.
#![no_std]
extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

pub const PHI2_PAL: u32 = 985_248;
pub const OUT_RATE: u32 = 48_000;
pub const M_CPU: u32 = 1;
pub const M_VICCIA: u32 = 2;
pub const M_SIDDIG: u32 = 4;
pub const M_ANALOG: u32 = 8;
pub const M_RESAMP: u32 = 16;
pub const M_ALL: u32 = 31;
/// Fast mode (fidelity trade-off): analog stage evaluated every 4th cycle, output held.
pub const M_FAST: u32 = 32;
const BLOCK: usize = 128;
const T16: usize = 1 << 16;
const INV16: f64 = 1.0 / 65535.0;

// ---------------- own math (ADR 0002: no platform libm, table construction only) ----------------
const LN2: f64 = core::f64::consts::LN_2;
const PI: f64 = core::f64::consts::PI;

fn exp_own(x: f64) -> f64 {
    let x = if x > 700.0 { 700.0 } else if x < -700.0 { -700.0 } else { x };
    let kf = x / LN2;
    let k = if kf >= 0.0 { (kf + 0.5) as i64 } else { (kf - 0.5) as i64 };
    let r = x - k as f64 * LN2;
    let mut p = 1.0;
    let mut i = 14;
    while i > 0 {
        p = 1.0 + r * p / i as f64;
        i -= 1;
    }
    p * f64::from_bits(((k + 1023) as u64) << 52)
}
fn tanh_own(x: f64) -> f64 {
    let e = exp_own(2.0 * x);
    (e - 1.0) / (e + 1.0)
}
fn ln_own(x: f64) -> f64 {
    let e = ((x.to_bits() >> 52) & 0x7ff) as i64 - 1023;
    let mut y = e as f64 * LN2;
    for _ in 0..6 {
        let ey = exp_own(y);
        y += 2.0 * (x - ey) / (x + ey);
    }
    y
}
fn sqrt_own(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}
fn sin_own(x: f64) -> f64 {
    let kf = x / (2.0 * PI);
    let k = if kf >= 0.0 { (kf + 0.5) as i64 } else { (kf - 0.5) as i64 };
    let r = x - k as f64 * 2.0 * PI;
    let r2 = r * r;
    let (mut term, mut s) = (r, r);
    for i in 1..14 {
        term *= -r2 / ((2 * i) * (2 * i + 1)) as f64;
        s += term;
    }
    s
}
fn cos_own(x: f64) -> f64 {
    sin_own(x + PI / 2.0)
}
fn sinc(x: f64) -> f64 {
    if x > -1e-12 && x < 1e-12 { 1.0 } else { sin_own(PI * x) / (PI * x) }
}
fn blackman(t: f64) -> f64 {
    // t in [-1, 1]
    0.42 + 0.5 * cos_own(PI * t) + 0.08 * cos_own(2.0 * PI * t)
}

#[inline(always)]
fn idx(v: f64) -> usize {
    let i = (v * 65535.0) as i32;
    (if i < 0 { 0 } else if i > 65535 { 65535 } else { i }) as usize
}
#[inline(always)]
fn u16of(v: f64) -> u16 {
    idx(v) as u16
}

// ---------------- per-chip tables (built once at construction) ----------------
pub struct Tables {
    wave: Vec<u16>,     // 8 × 4096 combined waveforms
    dac_wave: Vec<f64>, // 4096
    dac_env: Vec<f64>,  // 256
    opamp_rev: Vec<u16>,
    vcr_kvg: Vec<u16>,
    vcr_ids: Vec<f64>,
    summer: Vec<u16>,   // 5 × 64K
    mixer: Vec<u16>,    // 8 × 64K
    gain_res: Vec<u16>, // 16 × 64K
    gain_vol: Vec<u16>, // 16 × 64K
    fc_dac: Vec<f64>,   // 2048
}

impl Tables {
    pub fn new(seed: u32) -> Self {
        let jitter = 1.0 + (seed % 7) as f64 * 1e-3;
        // pull-down model for combined waveforms: neighbour weights
        let mut wgt = [0.0f64; 12];
        for (d, w) in wgt.iter_mut().enumerate() {
            *w = exp_own(-(d as f64) * 0.9 * jitter);
        }
        let mut wave = vec![0u16; 8 * 4096];
        for sel in 0..8usize {
            for a in 0..4096u32 {
                let tri = ((if a & 0x800 != 0 { a ^ 0xfff } else { a }) << 1) & 0xfff;
                let saw = a;
                let raw = match sel & 3 {
                    0 => 0xfff,
                    1 => tri,
                    2 => saw,
                    _ => tri & saw | (tri & (saw >> 1)),
                };
                let combined = sel & 3 == 3 || (sel & 4 != 0 && sel & 3 != 0);
                let w = if combined {
                    let mut o = 0u32;
                    for b in 0..12 {
                        let mut s = 0.0;
                        let mut n = 0.0;
                        for j in 0..12 {
                            let d = if j > b { j - b } else { b - j };
                            s += if raw >> j & 1 != 0 { wgt[d] } else { 0.0 };
                            n += wgt[d];
                        }
                        if s / n > 0.55 && raw >> b & 1 != 0 {
                            o |= 1 << b;
                        }
                    }
                    o
                } else {
                    raw
                };
                wave[sel * 4096 + a as usize] = w as u16;
            }
        }
        let ladder = |bits: usize, i: usize| -> f64 {
            let (mut s, mut tot) = (0.0, 0.0);
            for k in 0..bits {
                let w = (1u32 << k) as f64 * (1.0 + 0.012 * (k as f64 - 6.0) * jitter);
                tot += w;
                if i >> k & 1 != 0 {
                    s += w;
                }
            }
            s / tot
        };
        let dac_wave = (0..4096).map(|i| ladder(12, i)).collect();
        let dac_env = (0..256).map(|i| ladder(8, i)).collect();
        let x = |i: usize| i as f64 * INV16;
        let opamp_rev = (0..T16).map(|i| u16of(0.5 - 0.45 * tanh_own(6.0 * (x(i) - 0.5)))).collect();
        let vcr_kvg = (0..T16).map(|i| u16of(0.15 + 0.7 * sqrt_own(x(i)))).collect();
        let vcr_ids = (0..T16)
            .map(|i| {
                let z = (x(i) - 0.2) * 20.0;
                let sp = if z > 30.0 { z } else { ln_own(1.0 + exp_own(z)) };
                sp * sp * 2e-3 * jitter
            })
            .collect();
        let mut summer = vec![0u16; 5 * T16];
        for n in 0..5 {
            for i in 0..T16 {
                summer[n * T16 + i] = u16of(0.5 - 0.48 * tanh_own(2.5 * (x(i) - 0.5) * (1.0 + 0.1 * n as f64)));
            }
        }
        let mut mixer = vec![0u16; 8 * T16];
        for n in 0..8 {
            for i in 0..T16 {
                mixer[n * T16 + i] = u16of(0.5 - 0.47 * tanh_own(2.0 * (x(i) - 0.5) * (1.0 + 0.05 * n as f64)));
            }
        }
        let mut gain_res = vec![0u16; 16 * T16];
        let mut gain_vol = vec![0u16; 16 * T16];
        for r in 0..16 {
            for i in 0..T16 {
                gain_res[r * T16 + i] = u16of(0.5 + (x(i) - 0.5) * (0.3 + 1.4 * r as f64 / 15.0));
                gain_vol[r * T16 + i] = u16of(0.5 + (x(i) - 0.5) * r as f64 / 15.0);
            }
        }
        let fc_dac = (0..2048)
            .map(|i| 0.05 + 0.9 * (1.0 - exp_own(-3.0 * i as f64 / 2047.0)) / (1.0 - exp_own(-3.0)))
            .collect();
        Tables { wave, dac_wave, dac_env, opamp_rev, vcr_kvg, vcr_ids, summer, mixer, gain_res, gain_vol, fc_dac }
    }
}

// ---------------- SID ----------------
const RATE: [u16; 16] = [9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251];
const EXP_PERIOD: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = if i >= 94 { 1 } else if i >= 54 { 2 } else if i >= 26 { 4 } else if i >= 14 { 8 } else if i >= 6 { 16 } else { 30 };
        i += 1;
    }
    t
};

#[derive(Clone, Copy, Default)]
struct Voice {
    acc: u32,
    freq: u32,
    pw: u32,
    ctrl: u8,
    ad: u8,
    sr: u8,
    env: u8,
    state: u8, // 0 attack, 1 decay/sustain, 2 release
    rate_ctr: u16,
    exp_ctr: u8,
    exp_period: u8,
    lfsr: u32,
    noise: u32,
}

impl Voice {
    #[inline(always)]
    fn env_clock(&mut self) {
        let r = match self.state {
            0 => self.ad >> 4,
            1 => self.ad & 15,
            _ => self.sr & 15,
        };
        self.rate_ctr = (self.rate_ctr + 1) & 0x7fff;
        if self.rate_ctr != RATE[r as usize] {
            return;
        }
        self.rate_ctr = 0;
        if self.state != 0 {
            self.exp_ctr += 1;
            if self.exp_ctr < self.exp_period {
                return;
            }
        }
        self.exp_ctr = 0;
        match self.state {
            0 => {
                self.env = self.env.wrapping_add(1);
                if self.env == 0xff {
                    self.state = 1;
                }
            }
            1 => {
                if self.env != (self.sr >> 4) * 17 {
                    self.env = self.env.wrapping_sub(1);
                }
            }
            _ => {
                if self.env != 0 {
                    self.env -= 1;
                }
            }
        }
        self.exp_period = EXP_PERIOD[self.env as usize];
    }
}

#[derive(Clone, Copy, Default)]
struct Integ {
    vx: f64,
    vc: f64,
}

#[derive(Clone)]
pub struct Sid {
    regs: [u8; 32],
    v: [Voice; 3],
    vhp: f64,
    vbp: f64,
    vlp: f64,
    ibp: Integ,
    ilp: Integ,
    vddt_vw_2: f64,
    lp_y: f64,
    hp_y: f64,
    hp_x: f64,
    lp_a: f64,
    hp_r: f64,
    last: u64,
    ph: u8,
    held: f64,
}

const KVDDT: f64 = 0.85;
const N_SNAKE: f64 = 2e-3;
const VCR_K: f64 = 1.0;

impl Sid {
    fn new(t: &Tables) -> Self {
        let fs = PHI2_PAL as f64;
        let mut s = Sid {
            regs: [0; 32],
            v: [Voice { lfsr: 0x7fffff, exp_period: 1, ..Default::default() }; 3],
            vhp: 0.5,
            vbp: 0.5,
            vlp: 0.5,
            ibp: Integ { vx: 0.5, vc: 0.0 },
            ilp: Integ { vx: 0.5, vc: 0.0 },
            vddt_vw_2: 0.0,
            lp_y: 0.0,
            hp_y: 0.0,
            hp_x: 0.0,
            lp_a: 1.0 - exp_own(-1.0 / (10e3 * 1e-9 * fs)),
            hp_r: exp_own(-2.0 * PI * 16.0 / fs),
            last: 0,
            ph: 0,
            held: 0.0,
        };
        s.set_fc(t);
        s
    }

    fn set_fc(&mut self, t: &Tables) {
        let fc = ((self.regs[0x16] as usize) << 3) | (self.regs[0x15] as usize & 7);
        let d = KVDDT - t.fc_dac[fc];
        self.vddt_vw_2 = d * d * 0.5;
    }

    pub fn write(&mut self, t: &Tables, r: u8, val: u8) {
        let r = (r & 0x1f) as usize;
        self.regs[r] = val;
        if r < 21 {
            let v = &mut self.v[r / 7];
            match r % 7 {
                0 => v.freq = (v.freq & 0xff00) | val as u32,
                1 => v.freq = (v.freq & 0xff) | (val as u32) << 8,
                2 => v.pw = (v.pw & 0xf00) | val as u32,
                3 => v.pw = (v.pw & 0xff) | ((val as u32 & 15) << 8),
                4 => {
                    let gate_on = val & 1 != 0 && v.ctrl & 1 == 0;
                    let gate_off = val & 1 == 0 && v.ctrl & 1 != 0;
                    if gate_on {
                        v.state = 0;
                    } else if gate_off {
                        v.state = 2;
                    }
                    if val & 8 != 0 {
                        v.acc = 0;
                        v.lfsr = 0x7fffff;
                    }
                    v.ctrl = val;
                }
                5 => v.ad = val,
                _ => v.sr = val,
            }
        } else if r == 0x15 || r == 0x16 {
            self.set_fc(t);
        }
    }

    fn read(&self, r: u8) -> u8 {
        match r & 0x1f {
            0x1b => (self.v[2].acc >> 16) as u8,
            0x1c => self.v[2].env,
            _ => 0,
        }
    }

    /// Inverting integrator: NMOS op-amp (finite gain) with snake transistor + VCR currents ∝ (vi - vx).
    #[inline(always)]
    fn integrate(s: &mut Integ, vi: f64, t: &Tables, vddt_vw_2: f64) -> f64 {
        let vgst = KVDDT - s.vx;
        let vgdt = KVDDT - vi;
        let i_snake = N_SNAKE * (vgst * vgst - vgdt * vgdt);
        let kvg = t.vcr_kvg[idx(vddt_vw_2 + 0.5 * vgdt * vgdt)] as f64 * INV16;
        let i_vcr = t.vcr_ids[idx(kvg - s.vx)] - t.vcr_ids[idx(kvg - vi)];
        s.vc += i_snake + i_vcr * VCR_K;
        s.vc = if s.vc > 1.0 { 1.0 } else if s.vc < -1.0 { -1.0 } else { s.vc };
        let vo = t.opamp_rev[idx(s.vc * 0.5 + 0.5)] as f64 * INV16;
        s.vx = 0.5 - 0.01 * (vo - 0.5);
        vo
    }

    /// One φ2 cycle: digital, then analog. Returns board-stage output.
    #[inline(always)]
    fn clock(&mut self, t: &Tables, mask: u32) -> f64 {
        if mask & M_SIDDIG != 0 {
            let mut rise = [false; 3];
            for (i, v) in self.v.iter_mut().enumerate() {
                if v.ctrl & 8 != 0 {
                    continue;
                }
                let prev = v.acc;
                v.acc = (v.acc + v.freq) & 0xffffff;
                let up = !prev & v.acc;
                rise[i] = up & 0x800000 != 0;
                if up & 0x080000 != 0 {
                    let bit0 = ((v.lfsr >> 22) ^ (v.lfsr >> 17)) & 1;
                    v.lfsr = ((v.lfsr << 1) | bit0) & 0x7fffff;
                    let l = v.lfsr;
                    v.noise = ((l >> 9) & 0x800) | ((l >> 8) & 0x400) | ((l >> 5) & 0x200) | ((l >> 3) & 0x100)
                        | ((l >> 2) & 0x080) | ((l << 1) & 0x040) | ((l << 3) & 0x020) | ((l << 4) & 0x010);
                }
            }
            for i in 0..3 {
                if self.v[i].ctrl & 2 != 0 && rise[(i + 2) % 3] {
                    self.v[i].acc = 0;
                }
            }
            for v in self.v.iter_mut() {
                v.env_clock();
            }
        }
        if mask & M_FAST != 0 {
            self.ph = (self.ph + 1) & 3;
            if self.ph != 0 {
                return self.held;
            }
        }
        let mut wo = [0u32; 3];
        for i in 0..3 {
            let v = &self.v[i];
            let sel = (v.ctrl >> 4) as usize;
            let ring = if v.ctrl & 4 != 0 { self.v[(i + 2) % 3].acc & 0x800000 } else { 0 };
            let a = ((v.acc ^ ring) >> 12) as usize;
            let mut w = if sel & 3 != 0 { t.wave[((sel & 7) << 12) | a] as u32 } else { 0 };
            if sel & 4 != 0 {
                let p = if (v.acc >> 12) >= v.pw { 0xfff } else { 0 };
                w = if sel & 3 != 0 { w & p } else { p };
            }
            if sel & 8 != 0 {
                w = if sel & 7 != 0 { w & v.noise } else { v.noise };
            }
            wo[i] = w;
        }
        if mask & M_ANALOG == 0 {
            let mut s = 0i32;
            for i in 0..3 {
                s += (wo[i] as i32 - 0x800) * self.v[i].env as i32;
            }
            return s as f64 * (1.0 / (2048.0 * 255.0 * 3.0));
        }
        // voice DACs
        let filt = self.regs[0x17];
        let mode = self.regs[0x18];
        let (mut vi, mut ni, mut vo, mut no) = (0.0, 0usize, 0.0, 0usize);
        for i in 0..3 {
            let vv = 0.5 + 0.4 * (t.dac_wave[wo[i] as usize] - 0.5) * t.dac_env[self.v[i].env as usize];
            if filt >> i & 1 != 0 {
                vi += vv;
                ni += 1;
            } else if !(i == 2 && mode & 0x80 != 0) {
                vo += vv;
                no += 1;
            }
        }
        // 6581-style SVF: inverting summer, two NMOS op-amp + VCR integrators
        self.vlp = Self::integrate(&mut self.ilp, self.vbp, t, self.vddt_vw_2);
        self.vbp = Self::integrate(&mut self.ibp, self.vhp, t, self.vddt_vw_2);
        let res = 1.0 - t.gain_res[((filt as usize >> 4) << 16) | idx(self.vbp)] as f64 * INV16;
        let n = ni + 2;
        self.vhp = t.summer[((n - 2) << 16) | idx((vi + res + self.vlp) / n as f64)] as f64 * INV16;
        if mode & 0x10 != 0 {
            vo += self.vlp;
            no += 1;
        }
        if mode & 0x20 != 0 {
            vo += self.vbp;
            no += 1;
        }
        if mode & 0x40 != 0 {
            vo += self.vhp;
            no += 1;
        }
        let vm = if no == 0 { 0.5 } else { vo / no as f64 };
        let vm = t.mixer[(no << 16) | idx(vm)] as usize;
        let out = t.gain_vol[(((mode & 15) as usize) << 16) | vm] as f64 * INV16;
        // board stage: 10k/1n low-pass + DC-blocking high-pass
        self.lp_y += self.lp_a * (out - self.lp_y);
        self.hp_y = self.hp_r * (self.hp_y + self.lp_y - self.hp_x);
        self.hp_x = self.lp_y;
        self.held = self.hp_y;
        self.hp_y
    }
}

// ---------------- VIC / CIA stubs ----------------
#[derive(Default)]
struct Vic {
    regs: [u8; 32],
    regs_hi: [u8; 32],
    raster: u16,
    cycle: u8,
    den_frame: bool,
    ba_low: bool,
    irq_flags: u8,
    irq: bool,
}
impl Vic {
    #[inline(always)]
    fn clock(&mut self) {
        self.cycle += 1;
        if self.cycle > 63 {
            self.cycle = 1;
            self.raster += 1;
            if self.raster == 312 {
                self.raster = 0;
            }
            let cmp = self.regs[0x12] as u16 | ((self.regs[0x11] as u16 & 0x80) << 1);
            if self.raster == cmp {
                self.irq_flags |= 1;
            }
            if self.raster == 0x30 {
                self.den_frame = self.regs[0x11] & 0x10 != 0;
            }
        }
        let badline = self.den_frame
            && self.raster >= 0x30
            && self.raster <= 0xf7
            && (self.raster & 7) as u8 == self.regs[0x11] & 7;
        self.ba_low = badline && self.cycle >= 12 && self.cycle <= 54;
        self.irq = self.irq_flags & self.regs[0x1a] & 15 != 0;
    }
    fn read(&mut self, r: u16) -> u8 {
        match r {
            0x11 => (self.regs[0x11] & 0x7f) | ((self.raster >> 1) as u8 & 0x80),
            0x12 => self.raster as u8,
            0x19 => self.irq_flags | if self.irq { 0x80 } else { 0 } | 0x70,
            _ => if r < 32 { self.regs[r as usize] } else { self.regs_hi[r as usize & 31] },
        }
    }
    fn write(&mut self, r: u16, v: u8) {
        if r == 0x19 {
            self.irq_flags &= !v;
        } else if r < 32 {
            self.regs[r as usize] = v;
        } else {
            self.regs_hi[r as usize & 31] = v;
        }
    }
}

#[derive(Default)]
struct Cia {
    ta: u16,
    tb: u16,
    la: u16,
    lb: u16,
    cra: u8,
    crb: u8,
    icr: u8,
    mask: u8,
    irq: bool,
    regs: [u8; 16],
}
impl Cia {
    #[inline(always)]
    fn clock(&mut self) {
        let mut ua = false;
        if self.cra & 1 != 0 {
            if self.ta == 0 {
                ua = true;
                self.ta = self.la;
                self.icr |= 1;
                if self.cra & 8 != 0 {
                    self.cra &= !1;
                }
            } else {
                self.ta -= 1;
            }
        }
        if self.crb & 1 != 0 && (self.crb & 0x60 == 0 || (self.crb & 0x60 == 0x40 && ua)) {
            if self.tb == 0 {
                self.tb = self.lb;
                self.icr |= 2;
                if self.crb & 8 != 0 {
                    self.crb &= !1;
                }
            } else {
                self.tb -= 1;
            }
        }
        self.irq = self.icr & self.mask & 0x1f != 0;
    }
    fn read(&mut self, r: u16) -> u8 {
        match r {
            4 => self.ta as u8,
            5 => (self.ta >> 8) as u8,
            6 => self.tb as u8,
            7 => (self.tb >> 8) as u8,
            0xd => {
                let v = self.icr | if self.irq { 0x80 } else { 0 };
                self.icr = 0;
                self.irq = false;
                v
            }
            0xe => self.cra,
            0xf => self.crb,
            _ => self.regs[r as usize],
        }
    }
    fn write(&mut self, r: u16, v: u8) {
        match r {
            4 => self.la = (self.la & 0xff00) | v as u16,
            5 => self.la = (self.la & 0xff) | (v as u16) << 8,
            6 => self.lb = (self.lb & 0xff00) | v as u16,
            7 => self.lb = (self.lb & 0xff) | (v as u16) << 8,
            0xd => {
                if v & 0x80 != 0 {
                    self.mask |= v & 0x1f;
                } else {
                    self.mask &= !(v & 0x1f);
                }
            }
            0xe => {
                if v & 0x10 != 0 {
                    self.ta = self.la;
                }
                self.cra = v & !0x10;
            }
            0xf => {
                if v & 0x10 != 0 {
                    self.tb = self.lb;
                }
                self.crb = v & !0x10;
            }
            _ => self.regs[r as usize] = v,
        }
    }
}

// ---------------- bus with PLA banking ----------------
const R_RAM: u8 = 0;
const R_BASIC: u8 = 1;
const R_KERNAL: u8 = 2;
const R_CHAR: u8 = 3;
const R_IO: u8 = 4;
const PLA: [[u8; 16]; 8] = {
    let mut t = [[R_RAM; 16]; 8];
    let mut m = 0;
    while m < 8 {
        let (lo, hi, ch) = (m & 1 != 0, m & 2 != 0, m & 4 != 0);
        if lo && hi {
            t[m][0xa] = R_BASIC;
            t[m][0xb] = R_BASIC;
        }
        if hi {
            t[m][0xe] = R_KERNAL;
            t[m][0xf] = R_KERNAL;
        }
        if lo || hi {
            t[m][0xd] = if ch { R_IO } else { R_CHAR };
        }
        m += 1;
    }
    t
};

pub struct Bus {
    ram: Vec<u8>,
    basic: Vec<u8>,
    kernal: Vec<u8>,
    chargen: Vec<u8>,
    color: Vec<u8>,
    port_dir: u8,
    port_val: u8,
    map: [u8; 16],
    vic: Vic,
    cia1: Cia,
    cia2: Cia,
    sids: Vec<Sid>,
    tables: Vec<Tables>,
    sid_map: [u8; 32],
    tab_of: [usize; 3],
    nsids: usize,
    mask: u32,
    mix: Vec<f64>, // per-SID block buffers, summed in fixed order (determinism)
    block_start: u64,
    cycle: u64,
    ba_low: bool,
    irq: bool,
}

impl Bus {
    fn update_map(&mut self) {
        self.map = PLA[((self.port_val | !self.port_dir) & 7) as usize];
    }
    fn catch_up(&mut self, i: usize, until: u64) {
        let Bus { sids, tables, mix, block_start, mask, tab_of, .. } = self;
        let s = &mut sids[i];
        let t = &tables[tab_of[i]];
        let m = &mut mix[i * BLOCK..(i + 1) * BLOCK];
        while s.last < until {
            m[(s.last - *block_start) as usize] = s.clock(t, *mask);
            s.last += 1;
        }
    }
    /// Lock-step catch-up of 3 chips: their loop-carried analog chains overlap (ILP).
    fn catch_up3(&mut self, until: u64) {
        let Bus { sids, tables, mix, block_start, mask, tab_of, .. } = self;
        let [s0, s1, s2] = &mut sids[..] else { return };
        let (t0, t1, t2) = (&tables[tab_of[0]], &tables[tab_of[1]], &tables[tab_of[2]]);
        let (m0, rest) = mix.split_at_mut(BLOCK);
        let (m1, m2) = rest.split_at_mut(BLOCK);
        let start = (s0.last - *block_start) as usize;
        let n = (until - s0.last) as usize;
        for k in start..start + n {
            m0[k] = s0.clock(t0, *mask);
            m1[k] = s1.clock(t1, *mask);
            m2[k] = s2.clock(t2, *mask);
        }
        s0.last = until;
        s1.last = until;
        s2.last = until;
    }
    #[inline(always)]
    fn read(&mut self, a: u16) -> u8 {
        match self.map[(a >> 12) as usize] {
            R_RAM => match a {
                0 => self.port_dir,
                1 => self.port_val | !self.port_dir & 0x17,
                _ => self.ram[a as usize],
            },
            R_BASIC => self.basic[(a & 0x1fff) as usize],
            R_KERNAL => self.kernal[(a & 0x1fff) as usize],
            R_CHAR => self.chargen[(a & 0xfff) as usize],
            _ => self.io_read(a),
        }
    }
    #[inline(always)]
    fn write(&mut self, a: u16, v: u8) {
        if a < 2 {
            if a == 0 { self.port_dir = v } else { self.port_val = v }
            self.update_map();
            self.ram[a as usize] = v;
        } else if self.map[(a >> 12) as usize] == R_IO {
            self.io_write(a, v);
        } else {
            self.ram[a as usize] = v;
        }
    }
    fn io_read(&mut self, a: u16) -> u8 {
        match (a >> 8) & 15 {
            0..=3 => self.vic.read(a & 0x3f),
            4..=7 => {
                let i = self.sid_map[((a >> 5) & 31) as usize] as usize;
                self.catch_up(i, self.cycle);
                self.sids[i].read(a as u8)
            }
            8..=11 => self.color[(a & 0x3ff) as usize],
            12 => self.cia1.read(a & 15),
            13 => self.cia2.read(a & 15),
            _ => 0xff,
        }
    }
    fn io_write(&mut self, a: u16, v: u8) {
        match (a >> 8) & 15 {
            0..=3 => self.vic.write(a & 0x3f, v),
            4..=7 => {
                let i = self.sid_map[((a >> 5) & 31) as usize] as usize;
                self.catch_up(i, self.cycle);
                self.sids[i].write(&self.tables[self.tab_of[i]], a as u8, v);
            }
            8..=11 => self.color[(a & 0x3ff) as usize] = v & 15,
            12 => self.cia1.write(a & 15, v),
            13 => self.cia2.write(a & 15, v),
            _ => {}
        }
    }
}

// ---------------- 6502 per-cycle state machine ----------------
#[derive(Clone, Copy, PartialEq)]
enum Mode { Imp, Acc, Imm, Zp, Zpx, Zpy, Abs, Absx, Absy, Indx, Indy, Rel, Jmp, JmpInd, Jsr, Rts, Rti, Brk, Push, Pull }
#[derive(Clone, Copy, PartialEq)]
#[allow(clippy::upper_case_acronyms)]
enum Op {
    LDA, LDX, LDY, STA, STX, STY, ADC, SBC, AND, ORA, EOR, CMP, CPX, CPY, BIT, INC, DEC, ASL, LSR, ROL, ROR,
    INX, INY, DEX, DEY, TAX, TAY, TXA, TYA, TSX, TXS, CLC, SEC, CLI, SEI, CLD, SED, CLV, NOP,
    BPL, BMI, BVC, BVS, BCC, BCS, BNE, BEQ, PHA, PHP, PLA, PLP, BRK,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind { Read, Write, Rmw }
#[derive(Clone, Copy)]
struct OpInfo { mode: Mode, op: Op, kind: Kind }

const fn decode(o: u8) -> (Mode, Op) {
    use Mode::*;
    use Op::*;
    match o {
        0x00 => (Brk, BRK), 0x20 => (Jsr, NOP), 0x40 => (Rti, NOP), 0x60 => (Rts, NOP),
        0x08 => (Push, PHP), 0x48 => (Push, PHA), 0x28 => (Pull, PLP), 0x68 => (Pull, PLA),
        0x4c => (Jmp, NOP), 0x6c => (JmpInd, NOP),
        0x88 => (Imp, DEY), 0xa8 => (Imp, TAY), 0xc8 => (Imp, INY), 0xe8 => (Imp, INX),
        0x18 => (Imp, CLC), 0x38 => (Imp, SEC), 0x58 => (Imp, CLI), 0x78 => (Imp, SEI),
        0x98 => (Imp, TYA), 0xb8 => (Imp, CLV), 0xd8 => (Imp, CLD), 0xf8 => (Imp, SED),
        0x8a => (Imp, TXA), 0xaa => (Imp, TAX), 0xca => (Imp, DEX), 0xea => (Imp, NOP),
        0x9a => (Imp, TXS), 0xba => (Imp, TSX),
        _ if o & 0x1f == 0x10 => (Rel, [BPL, BMI, BVC, BVS, BCC, BCS, BNE, BEQ][(o >> 5) as usize]),
        _ => {
            let aaa = (o >> 5) as usize;
            let bbb = ((o >> 2) & 7) as usize;
            match o & 3 {
                1 => {
                    let op = [ORA, AND, EOR, ADC, STA, LDA, CMP, SBC][aaa];
                    if matches!(op, STA) && bbb == 2 { (Imp, NOP) } else { ([Indx, Zp, Imm, Abs, Indy, Zpx, Absy, Absx][bbb], op) }
                }
                2 => {
                    let op = [ASL, ROL, LSR, ROR, STX, LDX, DEC, INC][aaa];
                    match bbb {
                        0 => if aaa == 5 { (Imm, LDX) } else { (Imp, NOP) },
                        1 => (Zp, op),
                        2 => if aaa < 4 { (Acc, op) } else { (Imp, NOP) },
                        3 => (Abs, op),
                        5 => (if aaa == 4 || aaa == 5 { Zpy } else { Zpx }, op),
                        7 => if aaa == 4 { (Imp, NOP) } else { (if aaa == 5 { Absy } else { Absx }, op) },
                        _ => (Imp, NOP),
                    }
                }
                0 => match (aaa, bbb) {
                    (1, 1) => (Zp, BIT), (1, 3) => (Abs, BIT),
                    (4, 1) => (Zp, STY), (4, 3) => (Abs, STY), (4, 5) => (Zpx, STY),
                    (5, 0) => (Imm, LDY), (5, 1) => (Zp, LDY), (5, 3) => (Abs, LDY), (5, 5) => (Zpx, LDY), (5, 7) => (Absx, LDY),
                    (6, 0) => (Imm, CPY), (6, 1) => (Zp, CPY), (6, 3) => (Abs, CPY),
                    (7, 0) => (Imm, CPX), (7, 1) => (Zp, CPX), (7, 3) => (Abs, CPX),
                    _ => (Imp, NOP),
                },
                _ => (Imp, NOP),
            }
        }
    }
}
static OPS: [OpInfo; 256] = {
    let mut t = [OpInfo { mode: Mode::Imp, op: Op::NOP, kind: Kind::Read }; 256];
    let mut i = 0;
    while i < 256 {
        let (mode, op) = decode(i as u8);
        let kind = match op {
            Op::STA | Op::STX | Op::STY => Kind::Write,
            Op::ASL | Op::LSR | Op::ROL | Op::ROR | Op::INC | Op::DEC => Kind::Rmw,
            _ => Kind::Read,
        };
        t[i] = OpInfo { mode, op, kind };
        i += 1;
    }
    t
};

const FC: u8 = 1;
const FZ: u8 = 2;
const FI: u8 = 4;
const FV: u8 = 0x40;
const FN: u8 = 0x80;

#[derive(Default)]
struct Cpu {
    pc: u16,
    a: u8,
    x: u8,
    y: u8,
    s: u8,
    p: u8,
    op: u8,
    t: u8,
    addr: u16,
    base: u16,
    data: u8,
    irq_prev: bool,
    irq_now: bool,
    in_irq: bool,
    pub instrs: u64,
}

// A read cycle stalls (retries next cycle) while BA is low; writes proceed.
macro_rules! rd {
    ($b:expr, $a:expr) => {{
        if $b.ba_low {
            return;
        }
        $b.read($a)
    }};
}

impl Cpu {
    #[inline(always)]
    fn nz(&mut self, v: u8) {
        self.p = (self.p & !(FN | FZ)) | (v & FN) | if v == 0 { FZ } else { 0 };
    }
    #[inline(always)]
    fn adc(&mut self, v: u8) {
        let s = self.a as u16 + v as u16 + (self.p & FC) as u16;
        let r = s as u8;
        let ov = !(self.a ^ v) & (self.a ^ r) & 0x80 != 0;
        self.p = (self.p & !(FC | FV)) | if s > 0xff { FC } else { 0 } | if ov { FV } else { 0 };
        self.a = r;
        self.nz(r);
    }
    #[inline(always)]
    fn cmp(&mut self, r: u8, v: u8) {
        let d = r.wrapping_sub(v);
        self.p = (self.p & !FC) | if r >= v { FC } else { 0 };
        self.nz(d);
    }
    #[inline(always)]
    fn alu(&mut self, op: Op, v: u8) {
        match op {
            Op::LDA => { self.a = v; self.nz(v) }
            Op::LDX => { self.x = v; self.nz(v) }
            Op::LDY => { self.y = v; self.nz(v) }
            Op::AND => { self.a &= v; self.nz(self.a) }
            Op::ORA => { self.a |= v; self.nz(self.a) }
            Op::EOR => { self.a ^= v; self.nz(self.a) }
            Op::ADC => self.adc(v),
            Op::SBC => self.adc(!v),
            Op::CMP => self.cmp(self.a, v),
            Op::CPX => self.cmp(self.x, v),
            Op::CPY => self.cmp(self.y, v),
            Op::BIT => self.p = (self.p & !(FN | FV | FZ)) | (v & (FN | FV)) | if self.a & v == 0 { FZ } else { 0 },
            _ => {}
        }
    }
    #[inline(always)]
    fn rmw(&mut self, op: Op, v: u8) -> u8 {
        let c = self.p & FC;
        let (r, nc) = match op {
            Op::ASL => (v << 1, v >> 7),
            Op::LSR => (v >> 1, v & 1),
            Op::ROL => (v << 1 | c, v >> 7),
            Op::ROR => (v >> 1 | c << 7, v & 1),
            Op::INC => (v.wrapping_add(1), c),
            _ => (v.wrapping_sub(1), c),
        };
        self.p = (self.p & !FC) | nc;
        self.nz(r);
        r
    }
    #[inline(always)]
    fn implied(&mut self, op: Op) {
        match op {
            Op::INX => { self.x = self.x.wrapping_add(1); self.nz(self.x) }
            Op::INY => { self.y = self.y.wrapping_add(1); self.nz(self.y) }
            Op::DEX => { self.x = self.x.wrapping_sub(1); self.nz(self.x) }
            Op::DEY => { self.y = self.y.wrapping_sub(1); self.nz(self.y) }
            Op::TAX => { self.x = self.a; self.nz(self.x) }
            Op::TAY => { self.y = self.a; self.nz(self.y) }
            Op::TXA => { self.a = self.x; self.nz(self.a) }
            Op::TYA => { self.a = self.y; self.nz(self.a) }
            Op::TSX => { self.x = self.s; self.nz(self.x) }
            Op::TXS => self.s = self.x,
            Op::CLC => self.p &= !FC,
            Op::SEC => self.p |= FC,
            Op::CLI => self.p &= !FI,
            Op::SEI => self.p |= FI,
            Op::CLD => self.p &= !8,
            Op::SED => self.p |= 8,
            Op::CLV => self.p &= !FV,
            _ => {}
        }
    }
    #[inline(always)]
    fn cond(&self, op: Op) -> bool {
        match op {
            Op::BPL => self.p & FN == 0,
            Op::BMI => self.p & FN != 0,
            Op::BVC => self.p & FV == 0,
            Op::BVS => self.p & FV != 0,
            Op::BCC => self.p & FC == 0,
            Op::BCS => self.p & FC != 0,
            Op::BNE => self.p & FZ == 0,
            _ => self.p & FZ != 0,
        }
    }
    #[inline(always)]
    fn operand(&mut self, b: &mut Bus, i: OpInfo) {
        match (i.kind, self.t) {
            (Kind::Read, _) => {
                let v = rd!(b, self.addr);
                self.alu(i.op, v);
                self.t = 0;
            }
            (Kind::Write, _) => {
                let v = match i.op { Op::STA => self.a, Op::STX => self.x, _ => self.y };
                b.write(self.addr, v);
                self.t = 0;
            }
            (Kind::Rmw, 10) => {
                self.data = rd!(b, self.addr);
                self.t = 11;
            }
            (Kind::Rmw, 11) => {
                b.write(self.addr, self.data);
                self.data = self.rmw(i.op, self.data);
                self.t = 12;
            }
            (Kind::Rmw, _) => {
                b.write(self.addr, self.data);
                self.t = 0;
            }
        }
    }

    #[inline(always)]
    fn step(&mut self, b: &mut Bus) {
        self.irq_prev = self.irq_now;
        self.irq_now = b.irq;
        if self.t == 0 {
            if self.irq_prev && self.p & FI == 0 {
                rd!(b, self.pc);
                self.op = 0;
                self.in_irq = true;
            } else {
                self.op = rd!(b, self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.in_irq = false;
            }
            self.instrs += 1;
            self.t = 1;
            return;
        }
        let i = OPS[self.op as usize];
        let pc = self.pc;
        let stk = 0x100 | self.s as u16;
        match i.mode {
            Mode::Imp => {
                rd!(b, pc);
                self.implied(i.op);
                self.t = 0;
            }
            Mode::Acc => {
                rd!(b, pc);
                self.a = self.rmw(i.op, self.a);
                self.t = 0;
            }
            Mode::Imm => {
                let v = rd!(b, pc);
                self.pc = pc.wrapping_add(1);
                self.alu(i.op, v);
                self.t = 0;
            }
            Mode::Zp => {
                if self.t == 1 {
                    self.addr = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 10;
                } else {
                    self.operand(b, i)
                }
            }
            Mode::Zpx | Mode::Zpy => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    rd!(b, self.base);
                    let ix = if i.mode == Mode::Zpx { self.x } else { self.y };
                    self.addr = (self.base + ix as u16) & 0xff;
                    self.t = 10;
                }
                _ => self.operand(b, i),
            },
            Mode::Abs => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    let hi = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.addr = self.base | hi << 8;
                    self.t = 10;
                }
                _ => self.operand(b, i),
            },
            Mode::Absx | Mode::Absy => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    let hi = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    let base = self.base | hi << 8;
                    let ix = if i.mode == Mode::Absx { self.x } else { self.y };
                    self.addr = base.wrapping_add(ix as u16);
                    if i.kind == Kind::Read && (base ^ self.addr) & 0xff00 == 0 {
                        self.t = 10;
                    } else {
                        self.base = (base & 0xff00) | (self.addr & 0xff);
                        self.t = 3;
                    }
                }
                3 => {
                    rd!(b, self.base);
                    self.t = 10;
                }
                _ => self.operand(b, i),
            },
            Mode::Indx => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    rd!(b, self.base);
                    self.base = (self.base + self.x as u16) & 0xff;
                    self.t = 3;
                }
                3 => {
                    self.data = rd!(b, self.base);
                    self.t = 4;
                }
                4 => {
                    let hi = rd!(b, (self.base + 1) & 0xff) as u16;
                    self.addr = self.data as u16 | hi << 8;
                    self.t = 10;
                }
                _ => self.operand(b, i),
            },
            Mode::Indy => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    self.data = rd!(b, self.base);
                    self.t = 3;
                }
                3 => {
                    let hi = rd!(b, (self.base + 1) & 0xff) as u16;
                    let base = self.data as u16 | hi << 8;
                    self.addr = base.wrapping_add(self.y as u16);
                    if i.kind == Kind::Read && (base ^ self.addr) & 0xff00 == 0 {
                        self.t = 10;
                    } else {
                        self.base = (base & 0xff00) | (self.addr & 0xff);
                        self.t = 4;
                    }
                }
                4 => {
                    rd!(b, self.base);
                    self.t = 10;
                }
                _ => self.operand(b, i),
            },
            Mode::Rel => match self.t {
                1 => {
                    let off = rd!(b, pc) as i8;
                    self.pc = pc.wrapping_add(1);
                    if self.cond(i.op) {
                        self.addr = self.pc.wrapping_add(off as u16);
                        self.t = 2;
                    } else {
                        self.t = 0;
                    }
                }
                2 => {
                    rd!(b, pc);
                    if (pc ^ self.addr) & 0xff00 != 0 {
                        self.t = 3;
                    } else {
                        self.pc = self.addr;
                        self.t = 0;
                    }
                }
                _ => {
                    rd!(b, (pc & 0xff00) | (self.addr & 0xff));
                    self.pc = self.addr;
                    self.t = 0;
                }
            },
            Mode::Jmp => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                _ => {
                    let hi = rd!(b, pc) as u16;
                    self.pc = self.base | hi << 8;
                    self.t = 0;
                }
            },
            Mode::JmpInd => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    let hi = rd!(b, pc) as u16;
                    self.addr = self.base | hi << 8;
                    self.t = 3;
                }
                3 => {
                    self.data = rd!(b, self.addr);
                    self.t = 4;
                }
                _ => {
                    let hi = rd!(b, (self.addr & 0xff00) | (self.addr.wrapping_add(1) & 0xff)) as u16;
                    self.pc = self.data as u16 | hi << 8;
                    self.t = 0;
                }
            },
            Mode::Jsr => match self.t {
                1 => {
                    self.base = rd!(b, pc) as u16;
                    self.pc = pc.wrapping_add(1);
                    self.t = 2;
                }
                2 => {
                    rd!(b, stk);
                    self.t = 3;
                }
                3 => {
                    b.write(stk, (pc >> 8) as u8);
                    self.s = self.s.wrapping_sub(1);
                    self.t = 4;
                }
                4 => {
                    b.write(stk, pc as u8);
                    self.s = self.s.wrapping_sub(1);
                    self.t = 5;
                }
                _ => {
                    let hi = rd!(b, pc) as u16;
                    self.pc = self.base | hi << 8;
                    self.t = 0;
                }
            },
            Mode::Rts => match self.t {
                1 => {
                    rd!(b, pc);
                    self.t = 2;
                }
                2 => {
                    rd!(b, stk);
                    self.s = self.s.wrapping_add(1);
                    self.t = 3;
                }
                3 => {
                    self.base = rd!(b, stk) as u16;
                    self.s = self.s.wrapping_add(1);
                    self.t = 4;
                }
                4 => {
                    let hi = rd!(b, stk) as u16;
                    self.pc = self.base | hi << 8;
                    self.t = 5;
                }
                _ => {
                    rd!(b, pc);
                    self.pc = pc.wrapping_add(1);
                    self.t = 0;
                }
            },
            Mode::Rti => match self.t {
                1 => {
                    rd!(b, pc);
                    self.t = 2;
                }
                2 => {
                    rd!(b, stk);
                    self.s = self.s.wrapping_add(1);
                    self.t = 3;
                }
                3 => {
                    self.p = (rd!(b, stk) | 0x20) & !0x10;
                    self.s = self.s.wrapping_add(1);
                    self.t = 4;
                }
                4 => {
                    self.base = rd!(b, stk) as u16;
                    self.s = self.s.wrapping_add(1);
                    self.t = 5;
                }
                _ => {
                    let hi = rd!(b, stk) as u16;
                    self.pc = self.base | hi << 8;
                    self.t = 0;
                }
            },
            Mode::Brk => match self.t {
                1 => {
                    rd!(b, pc);
                    if !self.in_irq {
                        self.pc = pc.wrapping_add(1);
                    }
                    self.t = 2;
                }
                2 => {
                    b.write(stk, (pc >> 8) as u8);
                    self.s = self.s.wrapping_sub(1);
                    self.t = 3;
                }
                3 => {
                    b.write(stk, pc as u8);
                    self.s = self.s.wrapping_sub(1);
                    self.t = 4;
                }
                4 => {
                    b.write(stk, self.p | if self.in_irq { 0x20 } else { 0x30 });
                    self.s = self.s.wrapping_sub(1);
                    self.t = 5;
                }
                5 => {
                    self.base = rd!(b, 0xfffe) as u16;
                    self.p |= FI;
                    self.t = 6;
                }
                _ => {
                    let hi = rd!(b, 0xffff) as u16;
                    self.pc = self.base | hi << 8;
                    self.t = 0;
                }
            },
            Mode::Push => match self.t {
                1 => {
                    rd!(b, pc);
                    self.t = 2;
                }
                _ => {
                    b.write(stk, if i.op == Op::PHA { self.a } else { self.p | 0x30 });
                    self.s = self.s.wrapping_sub(1);
                    self.t = 0;
                }
            },
            Mode::Pull => match self.t {
                1 => {
                    rd!(b, pc);
                    self.t = 2;
                }
                2 => {
                    rd!(b, stk);
                    self.s = self.s.wrapping_add(1);
                    self.t = 3;
                }
                _ => {
                    let v = rd!(b, 0x100 | self.s as u16);
                    if i.op == Op::PLA {
                        self.a = v;
                        self.nz(v);
                    } else {
                        self.p = (v | 0x20) & !0x10;
                    }
                    self.t = 0;
                }
            },
        }
    }
}

// ---------------- player: FIR ÷8 + polyphase sinc ----------------
struct Fir {
    h: Vec<f64>,
    buf: Vec<f64>,
}
impl Fir {
    fn new(taps: usize) -> Self {
        let fc = 20_000.0 / PHI2_PAL as f64;
        let mut h: Vec<f64> = (0..taps)
            .map(|k| {
                let t = k as f64 - (taps - 1) as f64 / 2.0;
                2.0 * fc * sinc(2.0 * fc * t) * blackman(t / ((taps + 1) as f64 / 2.0))
            })
            .collect();
        let s: f64 = h.iter().sum();
        h.iter_mut().for_each(|x| *x /= s);
        Fir { h, buf: vec![0.0; taps - 1] }
    }
    fn process(&mut self, x: &[f64], out: &mut Vec<f64>) {
        let n = self.h.len();
        self.buf.extend_from_slice(x);
        let mut j = 0;
        while j < x.len() {
            let w = &self.buf[j..j + n];
            // 4 fixed partial sums: vectorisable, order fixed → deterministic
            let (mut s0, mut s1, mut s2, mut s3) = (0.0, 0.0, 0.0, 0.0);
            for (hc, wc) in self.h.chunks_exact(4).zip(w.chunks_exact(4)) {
                s0 += hc[0] * wc[0];
                s1 += hc[1] * wc[1];
                s2 += hc[2] * wc[2];
                s3 += hc[3] * wc[3];
            }
            out.push((s0 + s1) + (s2 + s3));
            j += 8;
        }
        let keep = self.buf.len() - (n - 1);
        self.buf.copy_within(keep.., 0);
        self.buf.truncate(n - 1);
    }
}

const PH: usize = 256;
const ST: usize = 16;
struct Sinc {
    h: Vec<f64>,
    step: u64,
    pos: u64,
}
impl Sinc {
    fn new() -> Self {
        let fin = PHI2_PAL as f64 / 8.0;
        let fc = 20_000.0 / fin;
        let mut h = vec![0.0; (PH + 1) * ST];
        for p in 0..=PH {
            let frac = p as f64 / PH as f64;
            let mut s = 0.0;
            for k in 0..ST {
                let t = k as f64 - (ST / 2 - 1) as f64 - frac;
                let v = 2.0 * fc * sinc(2.0 * fc * t) * blackman(t / (ST / 2) as f64);
                h[p * ST + k] = v;
                s += v;
            }
            for k in 0..ST {
                h[p * ST + k] /= s;
            }
        }
        let step = ((PHI2_PAL as u64) << 32) / (8 * OUT_RATE as u64);
        Sinc { h, step, pos: 0 }
    }
    #[inline(always)]
    fn sample(&self, mid: &[f64]) -> f64 {
        let i = (self.pos >> 32) as usize;
        let fr = self.pos & 0xffff_ffff;
        let ph = (fr >> 24) as usize;
        let f = ((fr >> 8) & 0xffff) as f64 * (1.0 / 65536.0);
        let h0 = &self.h[ph * ST..ph * ST + ST];
        let h1 = &self.h[(ph + 1) * ST..(ph + 1) * ST + ST];
        let x = &mid[i..i + ST];
        let mut s = 0.0;
        for k in 0..ST {
            s += (h0[k] + f * (h1[k] - h0[k])) * x[k];
        }
        s
    }
}

// ---------------- machine ----------------
pub struct Machine {
    cpu: Cpu,
    bus: Bus,
    fir: Fir,
    sinc: Sinc,
    mid: Vec<f64>,
    sum: Vec<f64>,
    pub cycles: u64,
}

const PROGRAM: &[(u16, &[u8])] = &[
    (0x1000, &[
        0x78, 0xa9, 0x35, 0x85, 0x01, 0xa9, 0x00, 0x8d, 0xfe, 0xff, 0xa9, 0x11, 0x8d, 0xff, 0xff,
        0xa9, 0x7f, 0x8d, 0x0d, 0xdc, 0xa9, 0x81, 0x8d, 0x0d, 0xdc,
        0xa9, 0xc7, 0x8d, 0x04, 0xdc, 0xa9, 0x4c, 0x8d, 0x05, 0xdc, 0xa9, 0x11, 0x8d, 0x0e, 0xdc,
        0x58,
        // main: LDX #0; LDA $2000,X; ADC $2100,X; STA $2200,X; INX; BNE; INC $FB; JMP main
        0xa2, 0x00, 0xbd, 0x00, 0x20, 0x7d, 0x00, 0x21, 0x9d, 0x00, 0x22, 0xe8, 0xd0, 0xf4,
        0xe6, 0xfb, 0x4c, 0x29, 0x10,
    ]),
    (0x1100, &[
        0x48, 0x8a, 0x48, 0x98, 0x48, 0xad, 0x0d, 0xdc, 0xe6, 0xfc, 0xa6, 0x02,
        // voice loop
        0xbc, 0x00, 0x12, 0xa5, 0xfc, 0x0a, 0x7d, 0x10, 0x12, 0x99, 0x00, 0xd4,
        0xa5, 0xfc, 0x4a, 0x7d, 0x20, 0x12, 0x99, 0x01, 0xd4,
        0xa5, 0xfc, 0x99, 0x02, 0xd4,
        0xa5, 0xfc, 0x29, 0x10, 0xf0, 0x02, 0xa9, 0x01, 0x1d, 0x30, 0x12, 0x99, 0x04, 0xd4,
        0xca, 0x10, 0xd5,
        // cutoff per SID
        0xa6, 0x04, 0xbc, 0x40, 0x12, 0xa5, 0xfc, 0x99, 0x16, 0xd4, 0xca, 0x10, 0xf5,
        0x68, 0xa8, 0x68, 0xaa, 0x68, 0x40,
    ]),
    (0x1200, &[0, 7, 14, 32, 39, 46, 64, 71, 78]),
    (0x1210, &[0x10, 0x22, 0x35, 0x13, 0x27, 0x31, 0x09, 0x44, 0x52]),
    (0x1220, &[0x08, 0x0c, 0x11, 0x06, 0x0a, 0x15, 0x04, 0x09, 0x1a]),
    (0x1230, &[0x40, 0x20, 0x10, 0x80, 0x30, 0x50, 0x60, 0x20, 0x40]),
    (0x1240, &[0x00, 0x20, 0x40]),
];

impl Machine {
    pub fn new(seed: u32) -> Self {
        let tables: Vec<Tables> = (0..3).map(|i| Tables::new(seed.wrapping_add(i))).collect();
        let sids = tables.iter().map(Sid::new).collect();
        let mut ram = vec![0u8; 65536];
        let mut x = seed | 1;
        for b in ram.iter_mut() {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *b = x as u8;
        }
        for (a, bytes) in PROGRAM {
            ram[*a as usize..*a as usize + bytes.len()].copy_from_slice(bytes);
        }
        let rom = |n: usize, k: u8| (0..n).map(|i| (i as u8).wrapping_mul(k)).collect::<Vec<u8>>();
        let mut bus = Bus {
            ram,
            basic: rom(8192, 3),
            kernal: rom(8192, 5),
            chargen: rom(4096, 7),
            color: vec![0; 1024],
            port_dir: 0x2f,
            port_val: 0x37,
            map: [0; 16],
            vic: Vic::default(),
            cia1: Cia::default(),
            cia2: Cia::default(),
            sids,
            tables,
            sid_map: [0; 32],
            tab_of: [0, 1, 2],
            nsids: 1,
            mask: M_ALL,
            mix: vec![0.0; 3 * BLOCK],
            block_start: 0,
            cycle: 0,
            ba_low: false,
            irq: false,
        };
        bus.update_map();
        bus.vic.regs[0x11] = 0x1b; // DEN, yscroll 3 → badlines
        bus.vic.regs[0x12] = 0xff;
        // CIA2 timer B free-running (no NMI), like a busy system
        bus.cia2.write(6, 0x34);
        bus.cia2.write(7, 0x12);
        bus.cia2.write(0xf, 0x11);
        let cpu = Cpu { pc: 0x1000, s: 0xff, p: 0x24, ..Default::default() };
        let mut m = Machine { cpu, bus, fir: Fir::new(32), sinc: Sinc::new(), mid: Vec::new(), sum: vec![0.0; BLOCK], cycles: 0 };
        m.configure(1, 32, M_ALL);
        m
    }

    pub fn configure(&mut self, nsids: usize, taps: usize, mask: u32) {
        self.configure_ex(nsids, taps, mask, false)
    }

    /// `shared`: all chips use table set 0 (same model/calibration) instead of per-chip tables.
    pub fn configure_ex(&mut self, nsids: usize, taps: usize, mask: u32, shared: bool) {
        let b = &mut self.bus;
        b.tab_of = if shared { [0, 0, 0] } else { [0, 1, 2] };
        b.nsids = nsids.clamp(1, 3);
        b.mask = mask;
        for (k, e) in b.sid_map.iter_mut().enumerate() {
            *e = if b.nsids == 3 && k == 1 { 1 } else if b.nsids == 3 && k == 2 { 2 } else { 0 };
        }
        b.ram[2] = (3 * b.nsids - 1) as u8;
        b.ram[4] = (b.nsids - 1) as u8;
        let now = b.cycle;
        let tab_of = b.tab_of;
        for i in 0..3 {
            let Bus { sids, tables, .. } = &mut *b;
            let (s, t) = (&mut sids[i], &tables[tab_of[i]]);
            s.last = now;
            for (r, v) in [(0x05, 0x22), (0x06, 0xa8), (0x0c, 0x22), (0x0d, 0xa8), (0x13, 0x22), (0x14, 0xa8),
                (0x00, 0x00), (0x01, 0x11), (0x07, 0x00), (0x08, 0x16), (0x0e, 0x00), (0x0f, 0x1d),
                (0x03, 0x08), (0x0a, 0x08), (0x11, 0x08), (0x04, 0x41), (0x0b, 0x21), (0x12, 0x11),
                (0x15, 0x00), (0x16, 0x40), (0x17, 0xf7), (0x18, 0x1f)] {
                s.write(t, r, v);
            }
        }
        self.fir = Fir::new(taps);
        self.mid.clear();
        self.sinc.pos = 0;
    }

    /// Decodes the harness "cost" code: bits 0-1 nsids, bit 2 → 64 taps (else 32), bits 3-7 = components
    /// disabled (M_* bits), bit 8 = shared tables, bit 9 = fast mode.
    pub fn configure_code(&mut self, code: u32) {
        let nsids = (code & 3).max(1) as usize;
        let taps = if code & 4 != 0 { 64 } else { 32 };
        let mask = (M_ALL ^ ((code >> 3) & M_ALL)) | if code & 512 != 0 { M_FAST } else { 0 };
        self.configure_ex(nsids, taps, mask, code & 256 != 0);
    }

    fn run_block(&mut self) {
        let b = &mut self.bus;
        b.block_start = b.cycle;
        let m = b.mask;
        for _ in 0..BLOCK {
            if m & M_VICCIA != 0 {
                b.vic.clock();
                b.cia1.clock();
                b.cia2.clock();
                b.ba_low = b.vic.ba_low;
                b.irq = b.vic.irq | b.cia1.irq;
            }
            if m & M_CPU != 0 {
                self.cpu.step(b);
            }
            b.cycle += 1;
        }
        let end = b.cycle;
        if b.nsids == 3 && b.sids[0].last == b.sids[1].last && b.sids[1].last == b.sids[2].last {
            b.catch_up3(end);
        } else {
            for i in 0..b.nsids {
                b.catch_up(i, end);
            }
        }
        self.sum.copy_from_slice(&b.mix[..BLOCK]);
        for i in 1..b.nsids {
            for (s, x) in self.sum.iter_mut().zip(&b.mix[i * BLOCK..(i + 1) * BLOCK]) {
                *s += *x;
            }
        }
        if m & M_RESAMP != 0 {
            self.fir.process(&self.sum, &mut self.mid);
        } else {
            self.mid.extend(self.sum.iter().step_by(8));
        }
        self.cycles += BLOCK as u64;
    }

    pub fn render(&mut self, out: &mut [f32]) -> usize {
        let resamp = self.bus.mask & M_RESAMP != 0;
        for o in out.iter_mut() {
            while ((self.sinc.pos >> 32) as usize) + ST > self.mid.len() {
                self.run_block();
            }
            let y = if resamp { self.sinc.sample(&self.mid) } else { self.mid[(self.sinc.pos >> 32) as usize] };
            *o = y as f32;
            self.sinc.pos += self.sinc.step;
        }
        let used = (self.sinc.pos >> 32) as usize;
        self.mid.copy_within(used.., 0);
        self.mid.truncate(self.mid.len() - used);
        self.sinc.pos -= (used as u64) << 32;
        out.len()
    }

    pub fn cpu_instructions(&self) -> u64 {
        self.cpu.instrs
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::Machine;
    use alloc::boxed::Box;
    use alloc::vec;
    use core::alloc::{GlobalAlloc, Layout};

    struct Bump;
    static mut NEXT: usize = 0;
    static mut END: usize = 0;
    unsafe impl GlobalAlloc for Bump {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            unsafe {
                let start = (NEXT + l.align() - 1) & !(l.align() - 1);
                let end = start + l.size();
                if end > END || NEXT == 0 {
                    let pages = l.size().div_ceil(65536) + 1;
                    let p = core::arch::wasm32::memory_grow(0, pages);
                    if p == usize::MAX {
                        return core::ptr::null_mut();
                    }
                    NEXT = p * 65536;
                    END = NEXT + pages * 65536;
                    return self.alloc(l);
                }
                NEXT = end;
                start as *mut u8
            }
        }
        unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
        // Spike: Vec growth would leak with a pure bump allocator; realloc in place when it's the last block.
        unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
            unsafe {
                if p as usize + l.size() == NEXT && p as usize + new <= END {
                    NEXT = p as usize + new;
                    return p;
                }
                let q = self.alloc(Layout::from_size_align_unchecked(new, l.align()));
                if !q.is_null() {
                    core::ptr::copy_nonoverlapping(p, q, l.size().min(new));
                }
                q
            }
        }
    }
    #[global_allocator]
    static A: Bump = Bump;

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        core::arch::wasm32::unreachable()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn core_new(seed: u32) -> *mut Machine {
        Box::into_raw(Box::new(Machine::new(seed)))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn core_buf(frames: usize) -> *mut f32 {
        Box::leak(vec![0f32; frames].into_boxed_slice()).as_mut_ptr()
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn core_render(c: *mut Machine, buf: *mut f32, frames: usize) -> usize {
        unsafe { (*c).render(core::slice::from_raw_parts_mut(buf, frames)) }
    }
    /// Harness compatibility with prototype/browser-player: "cost" is the config code (see `configure_code`).
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn core_set_cost(c: *mut Machine, code: u32) {
        unsafe { (*c).configure_code(code) }
    }
}
