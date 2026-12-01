use perf_core::*;
use std::time::Instant;

/// Config codes as in the wasm/browser harness: bits 0-1 nsids, bit 2 fir64, bits 3-7 disabled M_* components,
/// bit 8 shared tables, bit 9 fast mode.
pub fn describe(code: u32) -> String {
    let off = (code >> 3) & M_ALL;
    let mut s = format!("{}SID fir{}", (code & 3).max(1), if code & 4 != 0 { 64 } else { 32 });
    for (b, n) in [(M_CPU, "cpu"), (M_VICCIA, "vic/cia"), (M_SIDDIG, "sid-dig"), (M_ANALOG, "sid-analog"), (M_RESAMP, "resampler")] {
        if off & b != 0 {
            s += &format!(" -{n}");
        }
    }
    if code & 256 != 0 {
        s += " shared-tables";
    }
    if code & 512 != 0 {
        s += " FAST";
    }
    s
}

fn run(m: &mut Machine, code: u32, secs: usize) {
    m.configure_code(code);
    let mut buf = [0f32; 128];
    for _ in 0..375 {
        m.render(&mut buf); // 1 s warm-up
    }
    let quanta = secs * OUT_RATE as usize / 128;
    let mut t = Vec::with_capacity(quanta);
    let (c0, i0) = (m.cycles, m.cpu_instructions());
    let (mut sum, mut sq) = (0f64, 0f64);
    let t0 = Instant::now();
    for _ in 0..quanta {
        let q = Instant::now();
        m.render(&mut buf);
        t.push(q.elapsed().as_secs_f64() * 1e3);
        for &x in &buf {
            sum += x as f64;
            sq += (x as f64) * (x as f64);
        }
    }
    let total = t0.elapsed().as_secs_f64();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = t.iter().sum::<f64>() / t.len() as f64;
    let cps = (m.cycles - c0) as f64 / total;
    let n = (quanta * 128) as f64;
    let rms = (sq / n - (sum / n) * (sum / n)).max(0.0).sqrt();
    println!(
        "native code={code:<4} {:<40} x{:6.1} RT  {:6.2} ns/cyc  quantum mean {:.4} p99 {:.4} max {:.4} ms  [rms {rms:.4} instr/cyc {:.2}]",
        describe(code), cps / PHI2_PAL as f64, 1e9 / cps, mean, t[t.len() * 99 / 100], t[t.len() - 1],
        (m.cpu_instructions() - i0) as f64 / (m.cycles - c0) as f64
    );
}

fn main() {
    let secs: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let t0 = Instant::now();
    let mut m = Machine::new(0x1234);
    println!("native construction (3 per-chip table sets + machine): {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
    for code in [1, 5, 3, 7, 3 | 256, 1 | 512, 3 | 512] {
        run(&mut m, code, secs);
    }
    for n in [1, 3] {
        for off in [M_RESAMP, M_ANALOG, M_ANALOG | M_SIDDIG, M_CPU, M_CPU | M_VICCIA, M_ALL & !M_RESAMP, M_ALL] {
            run(&mut m, n | off << 3, secs / 2);
        }
    }
}
