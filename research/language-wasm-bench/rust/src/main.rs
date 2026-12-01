fn main() {
    let n: u64 = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(500_000_000);
    let t = std::time::Instant::now();
    let r = bench6502::run(n);
    let dt = t.elapsed().as_secs_f64();
    println!("rust-native chk={} {:.3}s {:.1} Mcyc/s", r, dt, n as f64 / dt / 1e6);
}
