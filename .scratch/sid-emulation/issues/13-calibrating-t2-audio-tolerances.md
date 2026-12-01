# Calibrating T2 audio tolerances against the reference oracles

Type: task
Status: claimed
Blocked by:

## Question

Set up the pinned oracles (brew VICE 3.10; `sidplayfp` CLI built from source against brew `libsidplayfp`, ROMs from `roms/`, `--delay=0`, pinned 6581 filter preset), render every **Subtune** in `roms/` with reSID and reSIDfp, compute the T2 metrics (aligned SNR, STFT log-spectral distance, per-voice envelope error), and record the reSID-vs-reSIDfp spread as the proposed T2 thresholds. Along the way answer the oracle open questions: does VICE 3.10 record WAV from CLI flags alone and flush on `-limitcycles`; what `addr` format and multi-SID encoding the `dump` log uses; whether any randomness remains in sidplayfp renders. Record tool versions, install locations and commands. AFK; tools go into a gitignored `.tools/` dir, not system-wide beyond brew bottles.
