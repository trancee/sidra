use dummy_core::{Core, OUT_RATE, PHI2_PAL};
use std::time::Instant;

fn main() {
    let secs: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    for cost in [1u32, 2, 4, 8] {
        let mut c = Core::new(0x1234);
        c.set_cost(cost);
        let mut buf = [0f32; 128];
        let quanta = secs * OUT_RATE as usize / 128;
        let mut t = Vec::with_capacity(quanta);
        let t0 = Instant::now();
        for _ in 0..quanta {
            let q = Instant::now();
            c.render(&mut buf);
            t.push(q.elapsed().as_secs_f64() * 1e3);
        }
        let total = t0.elapsed().as_secs_f64();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mean = t.iter().sum::<f64>() / t.len() as f64;
        let budget = 128.0 / OUT_RATE as f64 * 1e3;
        let cps = c.cycles as f64 * cost as f64 / total;
        println!(
            "native cost={cost}: {:.1} Mcyc/s (x{:.1} real-time), quantum mean {:.4} ms p99 {:.4} max {:.4}, headroom {:.1}x  [{}]",
            cps / 1e6, cps / PHI2_PAL as f64, mean, t[t.len() * 99 / 100], t[t.len() - 1], budget / mean, buf[0]
        );
    }
}
