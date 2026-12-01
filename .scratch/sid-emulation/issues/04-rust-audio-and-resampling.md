# Rust audio stack and resampling from the SID clock

Type: research
Status: open
Blocked by:

## Question

Which Rust crates and techniques fit real-time playback and WAV rendering of a ~985 kHz (PAL) / ~1.023 MHz (NTSC) per-cycle SID output: audio output (cpal and alternatives on macOS/Linux/Windows), WAV writing (hound etc.), high-quality band-limited resampling to 44.1/48 kHz (polyphase sinc FIR, existing crates like rubato vs hand-rolled, cost per sample), and the threading/buffering pattern between an emulation thread and the audio callback (lock-free ring buffers, underrun handling, clock drift)? Include licence of each candidate crate.
