# Add the config file, ROM lookup and precedence

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Read `$XDG_CONFIG_HOME/sidra/config.toml` (falling back to `~/.config/sidra/config.toml`) with the keys of spec §3.14. Apply the precedence flags > environment > config > built-in defaults, and the ROM lookup.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The ROM directory resolves `--roms`, `$SIDRA_ROMS`, config, then `./files/ROM` (tests).
- [ ] The config has a versioned schema (C6) and is validated at the boundary (S2, U10).
- [ ] Config concepts and defaults are defined once and shared with the API (C3).

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
