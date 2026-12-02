# Set up the Cargo workspace and toolchain pin

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: none

## What

Create the workspace with the eight crates of spec §2.1 as empty skeletons. The core crates are `no_std` + `alloc`. Add the `rust-toolchain.toml` pin and the license metadata.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `cargo build --workspace` passes natively.
- [x] The core crates (`sidra-cpu`, `sidra-sid`, `sidra-sidfile`, `sidra-machine`, `sidra-player`) build for `wasm32-unknown-unknown` and declare `#![no_std]` with `alloc`.
- [x] `rust-toolchain.toml` pins stable Rust (edition 2024) with the native and `wasm32-unknown-unknown` targets; `Cargo.lock` is committed.
- [x] Every crate declares `MIT OR Apache-2.0`, and a scripted license check fails on an incompatible dependency license (L3, E3).
- [x] The core crates have no platform dependencies (C2).

## Spec references

- [spec §2.1 Workspace](../../sid-emulation/spec.md#21-workspace)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [Implementation language](../../sid-emulation/issues/10-implementation-language-for-wasm.md)

## Resolution

Resolved on branch `feat/m0-workspace` (2026-12-02). The workspace has the 8 crates under `crates/` plus `xtask`. `cargo xtask check` runs three checks, each covered by a test in `xtask/tests/workspace.rs`:
- **`check-toolchain`:** `rust-toolchain.toml` pins `stable` with the `wasm32-unknown-unknown` and `thumbv7em-none-eabihf` targets, and every crate inherits edition 2024.
- **`check-core`:** the 5 core crates build for both targets. `thumbv7em-none-eabihf` has no `std`, so the build proves `#![no_std]` and that there are no platform dependencies. Removing `#![no_std]` makes this check fail.
- **`check-licenses`:** every crate is `MIT OR Apache-2.0`, and `cargo-deny` checks dependencies against the allow-list in `deny.toml`. A fixture with a GPL dependency is rejected.
