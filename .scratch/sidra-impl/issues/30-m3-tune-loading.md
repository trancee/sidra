# Load PSID tunes into the booted machine and switch subtunes

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [29-m3-psid-driver.md](29-m3-psid-driver.md), [28-m3-sidfile-v5.md](28-m3-sidfile-v5.md)

## What

After the cold boot, load the payload, install the driver and call init for the chosen subtune. A subtune change restores the post-boot snapshot. Default CIA and VIC revisions follow spec §3.3 and §3.4.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Loading a tune boots once; changing subtune restores the post-boot snapshot and is bit-identical to a fresh boot plus load (test).
- [ ] The default CIA follows the effective model of SID #1 (6526 with a 6581, 6526A with an 8580), and an explicit CIA override wins (test).
- [ ] The VIC revision defaults from the video standard; Supremacy (clock "unknown") runs as PAL.
- [ ] Init output is rendered from the first cycle (observer test).

## Spec references

- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §3.4 VIC-II timing (headless)](../../sid-emulation/spec.md#34-vic-ii-timing-headless)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
