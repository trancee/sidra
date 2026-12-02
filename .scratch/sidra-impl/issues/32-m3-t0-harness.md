# Add the T0 harness and the exemptions file

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [31-m3-dump.md](31-m3-dump.md), [01-m0-milestone.md](01-m0-milestone.md)

## What

Generate and cache the `vsid -sounddev dump` references, compare them with `sidra dump` using the T0 equality rule, and use the deterministic subtune sample. Create `verification/t0-exemptions.toml`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Equality means the same (register, value) sequence with exact cycle gaps within each play call, allowing one constant offset per subtune (tests with synthetic streams).
- [ ] Tunes with more than 20 subtunes use the deterministic, evenly spaced sample that includes the start song.
- [ ] Exemptions are read per tune and subtune as `{reason, spec section, start offset}`.
- [ ] T0 runs from `cargo xtask verify` and passes on every single-SID PSID.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
