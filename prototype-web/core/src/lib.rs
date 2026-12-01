//! Throwaway dummy cycle-stepped core for the browser-player spike (issue 15).
//! Shape only: per φ2 cycle a 6502-ish state machine step + a SID-ish step, boxcar-decimated to 48 kHz.
#![no_std]
extern crate alloc;

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

pub const PHI2_PAL: u32 = 985_248;
pub const OUT_RATE: u32 = 48_000;
const TANH_N: usize = 2048;
const TANH_RANGE: f64 = 4.0;
const RATE_PERIOD: [u16; 16] = [9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251];

struct Cpu {
    pc: u16,
    a: u8,
    x: u8,
    state: u8,
    op: u8,
    lo: u8,
    addr: u16,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    acc: u32,
    freq: u32,
    pw: u16,
    ctrl: u8,
    ad: u8,
    sr: u8,
    env: u8,
    env_phase: u8, // 0 attack, 1 decay/sustain, 2 release
    rate_ctr: u16,
    lfsr: u32,
    prev_bit19: bool,
}

struct Sid {
    v: [Voice; 3],
    regs: [u8; 32],
    hp: f64,
    bp: f64,
    lp: f64,
    out: f64,
    tanh: Vec<f64>,
}

pub struct Core {
    mem: Box<[u8; 65536]>,
    cpu: Cpu,
    sid: Sid,
    cost: u32,
    frac: u32,
    sum: f64,
    count: u32,
    pub cycles: u64,
}

fn tanh_approx(x: f64) -> f64 {
    // Rational approximation; own code (ADR 0002: no platform libm).
    let x = if x > 3.0 { 3.0 } else if x < -3.0 { -3.0 } else { x };
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

impl Core {
    pub fn new(seed: u32) -> Self {
        let mut mem: Box<[u8; 65536]> = vec![0u8; 65536].into_boxed_slice().try_into().unwrap();
        let mut s = seed | 1;
        for b in mem.iter_mut() {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            *b = (s >> 7) as u8;
        }
        let tanh = (0..TANH_N)
            .map(|i| tanh_approx((i as f64 / (TANH_N - 1) as f64) * 2.0 * TANH_RANGE - TANH_RANGE))
            .collect();
        let mut sid = Sid { v: [Voice::default(); 3], regs: [0; 32], hp: 0.0, bp: 0.0, lp: 0.0, out: 0.0, tanh };
        for (i, v) in sid.v.iter_mut().enumerate() {
            v.lfsr = 0x7f_fff8 ^ (i as u32);
            v.freq = 0x1000 + 0x700 * i as u32;
            v.ctrl = [0x11, 0x21, 0x41][i];
            v.ad = 0x22;
            v.sr = 0xa8;
            v.pw = 0x800;
        }
        sid.regs[21] = 0x00;
        sid.regs[22] = 0x40;
        sid.regs[23] = 0xf7;
        Core {
            mem,
            cpu: Cpu { pc: 0x1000, a: 0, x: 0, state: 0, op: 0, lo: 0, addr: 0 },
            sid,
            cost: 1,
            frac: 0,
            sum: 0.0,
            count: 0,
            cycles: 0,
        }
    }

    pub fn set_cost(&mut self, cost: u32) {
        self.cost = cost.max(1);
    }

    #[inline(always)]
    fn cpu_step(&mut self) {
        let c = &mut self.cpu;
        match c.state {
            0 => {
                c.op = self.mem[c.pc as usize];
                c.pc = c.pc.wrapping_add(1);
                c.state = 1;
            }
            1 => {
                c.lo = self.mem[c.pc as usize];
                c.pc = c.pc.wrapping_add(1);
                c.state = if c.op & 3 == 0 {
                    c.a = c.a.wrapping_add(c.lo);
                    0
                } else {
                    2
                };
            }
            2 => {
                let hi = self.mem[c.pc as usize];
                c.pc = c.pc.wrapping_add(1);
                c.addr = (hi as u16) << 8 | c.lo as u16;
                c.state = 3;
            }
            _ => {
                if c.op & 0xc0 == 0xc0 {
                    let (r, v) = (c.lo & 0x1f, c.a);
                    c.state = 0;
                    self.sid_write(r, v);
                } else {
                    let v = self.mem[c.addr as usize];
                    c.a = c.a.wrapping_add(v) ^ c.x;
                    c.x = c.x.wrapping_add(1);
                    if c.op & 0x30 == 0x30 {
                        c.pc = c.addr; // jump
                    }
                    c.state = 0;
                }
            }
        }
    }

    fn sid_write(&mut self, r: u8, val: u8) {
        let s = &mut self.sid;
        s.regs[r as usize] = val;
        if r < 21 {
            let v = &mut s.v[(r / 7) as usize];
            match r % 7 {
                0 => v.freq = (v.freq & 0xff00) | val as u32,
                1 => v.freq = (v.freq & 0x00ff) | (val as u32) << 8,
                2 => v.pw = (v.pw & 0xf00) | val as u16,
                3 => v.pw = (v.pw & 0x0ff) | ((val as u16 & 0xf) << 8),
                4 => {
                    let gate_on = val & 1 != 0 && v.ctrl & 1 == 0;
                    let gate_off = val & 1 == 0 && v.ctrl & 1 != 0;
                    v.ctrl = val;
                    if gate_on {
                        v.env_phase = 0;
                    } else if gate_off {
                        v.env_phase = 2;
                    }
                }
                5 => v.ad = val,
                _ => v.sr = val,
            }
        }
    }

    #[inline(always)]
    fn sid_step(&mut self) {
        let s = &mut self.sid;
        let mut mix: i32 = 0;
        for v in s.v.iter_mut() {
            v.acc = (v.acc + v.freq) & 0xff_ffff;
            let bit19 = v.acc & 0x8_0000 != 0;
            if bit19 && !v.prev_bit19 {
                let fb = ((v.lfsr >> 22) ^ (v.lfsr >> 17)) & 1;
                v.lfsr = ((v.lfsr << 1) | fb) & 0x7f_ffff;
            }
            v.prev_bit19 = bit19;
            let top = v.acc >> 12;
            let wave: u32 = match v.ctrl >> 4 {
                1 => {
                    let t = if v.acc & 0x80_0000 != 0 { !v.acc } else { v.acc };
                    (t >> 11) & 0xfff
                }
                2 => top,
                4 => if top >= v.pw as u32 { 0xfff } else { 0 },
                8 => (v.lfsr >> 11) & 0xfff,
                _ => top & ((v.acc >> 11) & 0xfff),
            };
            let period = match v.env_phase {
                0 => RATE_PERIOD[(v.ad >> 4) as usize],
                1 => RATE_PERIOD[(v.ad & 15) as usize],
                _ => RATE_PERIOD[(v.sr & 15) as usize],
            };
            v.rate_ctr += 1;
            if v.rate_ctr >= period {
                v.rate_ctr = 0;
                match v.env_phase {
                    0 => {
                        if v.env == 0xff {
                            v.env_phase = 1;
                        } else {
                            v.env += 1;
                        }
                    }
                    1 => {
                        if v.env > (v.sr >> 4) * 0x11 {
                            v.env -= 1;
                        }
                    }
                    _ => v.env = v.env.saturating_sub(1),
                }
            }
            mix += (wave as i32 - 0x800) * v.env as i32;
        }
        let input = mix as f64 * (1.0 / (2048.0 * 255.0 * 3.0));
        let fc = ((s.regs[22] as u32) << 3 | (s.regs[21] & 7) as u32) as f64;
        let f = 0.002 + fc * (0.25 / 2048.0);
        let q = 1.4 - (s.regs[23] >> 4) as f64 * (1.2 / 15.0);
        s.hp = input - s.lp - q * s.bp;
        s.bp += f * s.hp;
        s.lp += f * s.bp;
        let idx = (s.bp + TANH_RANGE) * ((TANH_N - 1) as f64 / (2.0 * TANH_RANGE));
        let idx = if idx < 0.0 { 0 } else if idx > (TANH_N - 1) as f64 { TANH_N - 1 } else { idx as usize };
        s.bp = s.tanh[idx];
        s.out = s.lp + 0.5 * s.bp;
    }

    /// Pull-driven: run φ2 cycles until `out` is filled at 48 kHz. Returns frames written.
    pub fn render(&mut self, out: &mut [f32]) -> usize {
        for o in out.iter_mut() {
            loop {
                for _ in 0..self.cost {
                    self.cpu_step();
                    self.sid_step();
                }
                self.cycles += 1;
                self.sum += self.sid.out;
                self.count += 1;
                self.frac += OUT_RATE;
                if self.frac >= PHI2_PAL {
                    self.frac -= PHI2_PAL;
                    *o = (self.sum / self.count as f64) as f32 * 0.5;
                    self.sum = 0.0;
                    self.count = 0;
                    break;
                }
            }
        }
        out.len()
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::Core;
    use alloc::boxed::Box;
    use alloc::vec;
    use core::alloc::{GlobalAlloc, Layout};

    // Bump allocator: the spike never frees anything that matters.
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
    }
    #[global_allocator]
    static A: Bump = Bump;

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        core::arch::wasm32::unreachable()
    }

    // Raw C-ABI exports instead of wasm-bindgen: AudioWorkletGlobalScope lacks TextDecoder/fetch/URL
    // that generated glue relies on, so the worklet talks to the module through plain numbers.
    #[unsafe(no_mangle)]
    pub extern "C" fn core_new(seed: u32) -> *mut Core {
        Box::into_raw(Box::new(Core::new(seed)))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn core_buf(frames: usize) -> *mut f32 {
        Box::leak(vec![0f32; frames].into_boxed_slice()).as_mut_ptr()
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn core_render(c: *mut Core, buf: *mut f32, frames: usize) -> usize {
        unsafe { (*c).render(core::slice::from_raw_parts_mut(buf, frames)) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn core_set_cost(c: *mut Core, cost: u32) {
        unsafe { (*c).set_cost(cost) }
    }
}
