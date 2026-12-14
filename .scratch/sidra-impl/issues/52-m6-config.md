# Add the config file, ROM lookup and precedence

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Read `$XDG_CONFIG_HOME/sidra/config.toml` (falling back to `~/.config/sidra/config.toml`) with the keys of spec §3.14. Apply the precedence flags > environment > config > built-in defaults, and the ROM lookup.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The ROM directory resolves `--roms`, `$SIDRA_ROMS`, config, then `./files/ROM` (tests).
- [x] The config has a versioned schema (C6) and is validated at the boundary (S2, U10).
- [x] Config concepts and defaults are defined once and shared with the API (C3).

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

## Progress (2026-12)

Resolved. Decisions (user):
- **Keys in schema v1:** only keys with consumers: `roms`, `rate`, `filter`, `combined`. `songlengths`, `device` and `fidelity` join with issues 53, 55 and 57. Unknown keys are errors.
- **Version (C6):** `version = 1` is required. A missing or other value is an error, checked before any other key.
- **Errors (S2, U10):** malformed, truncated, oversized (> 64 KiB), non-UTF-8, wrong type, out-of-range, unknown key, bad version, or unreadable → exit 2. The message names the file and the key. A missing file means no settings.
- **Paths:** `roms` is relative to the config file's directory; a leading `~/` is `$HOME`.
- **Presets:** `filter` / `combined` are single presets for every chip; per chip only via flags. The availability check (only the default until M7) applies to the effective value, so a flag can override a config preset.
- **Shared definitions (C3):** `sidra_player::Config::{RATES, DEFAULT_RATE}` and the `Preset` trait with `FilterPreset` / `CombinedPreset`. CLI flags and config both validate through them.
- `xtask t2` pins `--rate 48000` so a user config cannot change the T2 renders. The CLI tests isolate `XDG_CONFIG_HOME`.

Tests: `crates/sidra-cli/tests/config.rs`
- ROM precedence
- XDG / `~/.config` location
- relative and `~` paths
- rate and presets with flag override
- invalid configs
- unreadable config and no `$HOME`
