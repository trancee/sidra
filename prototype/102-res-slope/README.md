# PROTOTYPE (issue 102): 6581 resonance slope (throwaway)

Question: what makes reSIDfp's RES 15 rise grow with fc (10.1 → 13.7 dB across fc 1024–1792) while sidra's stays flat at about 10 dB, and what drifted the fc 768/1024 peaks?

Run: copy `probe.rs` into `crates/sidra-sid/tests/zz_probe.rs`, then
`PROTO_TAU=<s> PROTO_RESK=<k> PROTO_FCV=<V> cargo test --release -p sidra-sid --test zz_probe probe -- --nocapture`.

- `PROTO_TAU`: a first-order lag (time constant in seconds) on the summer and resonance amp outputs (candidate a).
- `PROTO_RESK`: resonance feedback conductance scaled by `1 + k·fc/2047` (candidate b).
- `PROTO_FCV`: overrides fc_volts (candidate c).

Verdict (main 5f78a03 fitted values; RES 15 rise in dB, reSIDfp 10.1/10.6/11.8/13.7/13.3 at fc 1024/1280/1536/1792/2047):

| Config | 1024 | 1280 | 1536 | 1792 | 2047 | max err |
| --- | --- | --- | --- | --- | --- | --- |
| baseline | 9.8 | 10.0 | 10.4 | 10.7 | 10.1 | 3.2 |
| (a) τ 1 µs | 10.0 | 10.4 | 10.8 | 11.4 | 10.9 | 2.4 |
| (a) τ 2 µs | 10.3 | 11.0 | 11.1 | 12.4 | 11.2 | 2.1 (fc 2047 peak +14%) |
| (b) k 0.6 | 11.2 | 11.7 | 12.4 | 12.8 | 12.6 | 1.1 |
| (a)+(b) τ 1 µs, k 0.4 | 11.0 | 11.6 | 12.2 | 13.0 | 12.7 | 1.0 |
| (a)+(b) τ 1.5 µs, k 0.3 | 10.9 | 11.6 | 12.0 | 13.2 | 12.9 | 1.0 |

- (a) An op-amp lag steepens the rise toward high fc, the way a finite gain-bandwidth would, but alone it doesn't reach 1.5 dB, and above τ 2 µs it moves the fc 2047 peak.
- (b) fc-scaled resonance feedback raises the rise with fc and meets 1.5 dB. It also lifts low fc uniformly, which a refit's resonance-path parameters can take back.
- (c) Overriding fc_volts alone doesn't restore main's fc 768/1024 peaks (6.59 V: +36%/+31%). The drift comes from the joint refit of the VCR with fc_volts, not fc_volts by itself.
