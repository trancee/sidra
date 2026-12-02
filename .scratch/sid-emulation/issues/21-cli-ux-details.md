# CLI UX details for sidra play/render/info

Type: grilling
Status: resolved
Blocked by: 20

## Question

What does the native CLI feel like beyond its command list: interactive keys during `sidra play` (subtune next/prev, seek, pause, mute voice/chip, fidelity toggle), the metadata and status line shown, output device listing and selection, a config file (location, precedence vs flags/env), exit codes, and the exact flag set of `render`/`info` (duration, sample rate, model/clock overrides, pan, stems)?

## Answer

Resolved by grilling (2026-12-02). Every recommendation was accepted except one: the user replaced `n`/`p` with the cursor keys.

1. **Keys during `play`** (only when attached to a terminal):
   - `q` quits; `space` pauses.
   - `↓`/`↑` go to the next or previous subtune.
   - `←`/`→` seek ±10 s. Seeking back restores the subtune's start snapshot and fast-forwards.
   - `1`/`2`/`3` mute a voice on the selected chip; `c` cycles the selected chip.
   - `f` toggles Fidelity, `l` toggles loop, and `?` shows help.
2. **Display:** a header block shows title, author, release, format and version, each chip's model and address, the clock, the current subtune out of the total, and the song length with its source. Below it, one updating status line shows elapsed / length, Fidelity, emulation speed as a multiple of real time, and which voices are muted. `--quiet` hides all of it.
3. **Audio device:** `sidra devices` lists devices. `play --device NAME|INDEX` selects one, defaulting to the system device. Output runs at the device's own sample rate and the player resamples to it.
4. **Config file:** `$XDG_CONFIG_HOME/sidra/config.toml`, falling back to `~/.config/sidra/config.toml`. It holds only defaults for `roms`, `songlengths`, `device`, `fidelity` and `rate`. Precedence is flags, then environment, then config file, then built-in defaults.
5. **Exit codes:** 0 success, 1 runtime error, 2 usage error, 3 invalid input (tune, ROM or database). For `sidra test`: 0 pass, 1 fail, 4 cycle limit reached.
6. **`render` flags:**
   - `TUNE`
   - `-o FILE` (`-` writes to stdout) or `--out-dir DIR`
   - `-s N|all`: defaults to the start song; `all` writes `<name>-NN.wav`
   - `--duration`, `--fade`, `--rate` (default 48000), `--format s16|s24|f32` (default `s16`)
   - `--model [chip=]6581|8580` (repeatable), `--clock pal|ntsc`, `--fidelity full|fast` (default `full`)
   - `--mono`, `--stems`, `--songlengths`, `--roms`
7. **`info`:** human-readable text by default; `--json` produces a stable, versioned schema. It shows the header fields and MD5, the load range and the PSID driver's location, SID addresses, models and panning, and each subtune's length with its source.
8. **`play` flags:** the same as `render` minus the output options, plus `--device`, `--loop` and `--quiet`.
9. **Pan override:** none in v1. The file's panning is honoured, and `--mono` is the only override.
