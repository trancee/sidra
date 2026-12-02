# Set up the Cargo workspace and toolchain pin

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: none

## What

Create the workspace with the eight crates of spec §2.1 as empty skeletons. The core crates are `no_std` + `alloc`. Add the `rust-toolchain.toml` pin and the license metadata.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `cargo build --workspace` passes natively.
- [ ] The core crates (`sidra-cpu`, `sidra-sid`, `sidra-sidfile`, `sidra-machine`, `sidra-player`) build for `wasm32-unknown-unknown` and declare `#![no_std]` with `alloc`.
- [ ] `rust-toolchain.toml` pins stable Rust (edition 2024) with the native and `wasm32-unknown-unknown` targets; `Cargo.lock` is committed.
- [ ] Every crate declares `MIT OR Apache-2.0`, and a scripted license check fails on an incompatible dependency license (L3, E3).
- [ ] The core crates have no platform dependencies (C2).

## Spec references

- [spec §2.1 Workspace](../../sid-emulation/spec.md#21-workspace)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [Implementation language](../../sid-emulation/issues/10-implementation-language-for-wasm.md)
