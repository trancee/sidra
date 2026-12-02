# Add the power-on state, KERNAL cold boot and post-boot snapshot

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [18-m2-bus-pla.md](18-m2-bus-pla.md), [19-m2-cia-timers.md](19-m2-cia-timers.md), [21-m2-vic-timing.md](21-m2-vic-timing.md)

## What

Apply the documented VICE x64sc power-on defaults (RAM pattern, `$01` fade, CIA/VIC reset state) as overridable parameters. Cold-boot KERNAL rev 3 to `READY.` and take a snapshot that can be restored bit-identically.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] A cold boot with the ROMs in `files/ROM/` reaches the BASIC idle loop and shows `READY.` in screen RAM (test).
- [ ] RAM is randomized only when an explicit seed is given.
- [ ] KERNAL rev 1 is not the default.
- [ ] Restoring the post-boot snapshot and running N cycles is bit-identical to a fresh cold boot followed by the same N cycles (test).
- [ ] Missing or malformed ROMs give a clear error (S2).

## Spec references

- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
