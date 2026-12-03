# M2: Bus, PLA, CIAs, VIC timing and cold boot

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md), [18-m2-bus-pla.md](18-m2-bus-pla.md), [19-m2-cia-timers.md](19-m2-cia-timers.md), [20-m2-cia-races.md](20-m2-cia-races.md), [21-m2-vic-timing.md](21-m2-vic-timing.md), [22-m2-cold-boot.md](22-m2-cold-boot.md), [23-m2-lorenz.md](23-m2-lorenz.md), [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md), [81-m2-cia-tod.md](81-m2-cia-tod.md), [82-m2-cia-serial-port.md](82-m2-cia-serial-port.md), [83-m2-unstable-stores.md](83-m2-unstable-stores.md), [84-m2-testprog-stragglers.md](84-m2-testprog-stragglers.md), [25-m2-approve-exemptions.md](25-m2-approve-exemptions.md)

## What

Milestone issue for M2. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T1: Lorenz 2.15 passes, apart from the entries excluded in `verification/suites.toml`.
- [ ] T1: the VICE CPU, CIA and interrupt exitcode testprogs pass on both the old and the new CIA, apart from the excluded entries.
- [ ] A cold boot reaches `READY.`
- [ ] Every in-scope exemption has the user's explicit approval ([25-m2-approve-exemptions.md](25-m2-approve-exemptions.md)).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §3.4 VIC-II timing (headless)](../../sid-emulation/spec.md#34-vic-ii-timing-headless)
- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
