# Crate layout, public API and CLI surface

Type: grilling
Status: resolved
Blocked by: 03, 04, 06, 10

## Question

How is the Rust workspace split (e.g. `cpu`, `c64` host, `sid`, `sidfile`, `cli`), what is the library's public API for loading a **SID file**, selecting a **Subtune**, configuring **SID model**/**Video standard**, and pulling audio samples, and which CLI commands/flags exist for real-time play and WAV render?

## Answer

Decided with the user (grilling, 2026-12-01). All recommendations accepted.

- **Name:** project `sidra`; crates prefixed `sidra-`.
- **Workspace:** `sidra-cpu` (6510), `sidra-sid` (6581/8580), `sidra-sidfile` (PSID/RSID parser + Songlengths), `sidra-machine` (bus, PLA, CIA, VIC timing, PSID driver, boot), `sidra-player` (high-level API + resampler), `sidra-cli` (native: cpal, hound, clap), `sidra-web` (wasm-bindgen + AudioWorklet glue), `xtask` (verification). Core crates (cpu, sid, sidfile, machine, player) are `no_std` + `alloc` with no platform dependencies.
- **System ROMs:** supplied by the caller as bytes, never embedded or redistributed (Commodore/Cloanto copyright). CLI reads them from a configurable directory (default `./files/ROM`, or `$SIDRA_ROMS`); the web player asks the user to supply KERNAL, BASIC and character ROM once and caches them in IndexedDB.
- **Resampler:** lives in `sidra-player`, hand-rolled for both stages (fixed FIR ÷8, then polyphase sinc); `rubato` dropped so the arithmetic is owned for ADR 0002 bit-identity. Supersedes the rubato part of [Rust audio stack and resampling](04-rust-audio-and-resampling.md); cpal/hound/rtrb remain for the native CLI.
- **Public API:** `SidFile::parse(&[u8])` → `Player::new(roms, config)` → `player.load(&tune, subtune)` → `player.render(&mut [f32]) -> frames`, plus `seek(time)`, an optional observer, and `config` (sample rate, **SID model** / **Video standard** overrides, chip revisions, seed, T0/T1 debug features). Multi-SID channel layout stays open on the map.
- **CLI:** `sidra play` (real time; subtune, model, PAL/NTSC, duration), `sidra render` (WAV; rate, duration, all subtunes), `sidra info`, `sidra dump` (T0 SID-write stream in VICE dump format), `sidra test` (testprog PRG with cycle limit → `$D7FF` exit code for T1).
- **Verification entry point:** `cargo xtask verify` fetches cached testprogs, checks pinned oracle tools, runs T0–T2.
- **Licence:** `MIT OR Apache-2.0`.
- **Toolchain:** Rust edition 2024, stable only; the browser path instantiates our own wasm module inside the AudioWorkletProcessor (no cpal nightly web backend).

Basis: [SID file player environment](03-sid-file-player-environment.md), [Rust audio stack and resampling](04-rust-audio-and-resampling.md), [Emulation scheduling architecture](06-emulation-scheduling-architecture.md), [Implementation language](10-implementation-language-for-wasm.md).
