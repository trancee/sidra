# PROTOTYPE — issue 88 combined-waveform diagnosis (throwaway)

Question: why does the symmetric neighbour pull-down miss 40 dB OSC3 SNR on the 6581?

- `xtask/examples/probe88.rs` replays the Combined stimulus and tabulates oracle OSC3 per
  12-bit AND (`TABLE=.cache/diag88`), and checks determinism.
- `families.py`, `asym2.py`, `sq.py`: parametric pull-down families; `separable.py`: per-bit LP;
  `network.py`, `star.py`, `chainstar.py`: resistive bit-line networks.

Verdict:
- OSC3 is a deterministic function of the AND for every combination (0 ambiguous keys).
- saw+tri: asymmetric pull-down (separate strength/falloff for zeros above vs below) is exact
  (0 / 73 656 samples). Symmetric: 2 533 wrong.
- pulse+tri: every OSC3 bit is linearly separable (exact with a full weight matrix), but compact
  families plateau: symmetric 14.8 dB, asymmetric/power-law ~18 dB, chain+shared-pulse-node
  network 22.5 dB. Deferred to a follow-up issue.
- pulse+saw and pulse+saw+tri: plain AND is exact.
