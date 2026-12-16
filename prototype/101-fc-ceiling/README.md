# PROTOTYPE (issue 101): VCR gate ceiling — throwaway

Question: what makes the 6581 cutoff flatten at the top (reSIDfp: 15.6 kHz at fc 1792 and 2047; sidra: 19.5 kHz at 2047)?

Run: copy `probe.rs` into `crates/sidra-sid/tests/zz_probe.rs`, then
`PROTO_CEIL=6.0,0 cargo test --release --test zz_probe probe -- --nocapture` (`ceiling,knee`; knee 0 is a hard min).

Verdict:
- A hard ceiling on the VCR gate drive at 6.0–6.05 V matches reSIDfp's BP peak at every fc, codes ≤ 1792 unchanged. Soft knees (0.1–0.3 V) bend fc 1024–1280 down.
- θ (mobility) lowers the whole curve; it can't flatten only the top.
- The RES 15 rise (reSIDfp 10.1 → 13.7 dB across fc 1024–2047, sidra flat ≈ 10 dB) is unaffected by the ceiling or θ; amp gain, hp_res and hp_feedback shift it uniformly. Left for issue 102.
