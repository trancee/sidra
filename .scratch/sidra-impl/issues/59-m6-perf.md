# Add retained benchmarks and the 1-SID native budget

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Add retained benchmarks for the emulation and analog paths, record the machine with every baseline, and enforce the native 1-SID budget.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The benchmark reports × real time with 1 SID and records its machine and environment (U11).
- [ ] 1 SID reaches ≥ 20× real time on the Apple M4 Max.
- [ ] A > 10 % regression against the committed baseline fails the check (P4).

## Spec references

- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
