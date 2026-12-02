# Run the VICE SID testprogs for the 6581

Type: slice
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [37-m4-readback.md](37-m4-readback.md)

## What

Add the SID exitcode testprogs to the T1 runner for the 6581 and make them pass.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every 6581 SID exitcode test passes in `cargo xtask verify` T1, apart from the `suites.toml` exclusions.
- [ ] Values taken from the testprog tables are tagged `documented` and cite the testprog README and revision (U9).
- [ ] Any in-scope exemption is listed with its reason and left for user approval.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
