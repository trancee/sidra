# M6: Real-time play, info, song lengths and the rest of the CLI

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [51-m6-render-flags.md](51-m6-render-flags.md), [52-m6-config.md](52-m6-config.md), [53-m6-songlengths.md](53-m6-songlengths.md), [54-m6-info.md](54-m6-info.md), [55-m6-realtime.md](55-m6-realtime.md), [56-m6-play-ui.md](56-m6-play-ui.md), [57-m6-fidelity-fast.md](57-m6-fidelity-fast.md), [58-m6-fast-bound.md](58-m6-fast-bound.md), [59-m6-perf.md](59-m6-perf.md)

## What

Milestone issue for M6. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] The CLI acceptance tests pass (every command, flag, key and exit code in spec §3.14).
- [ ] Native performance is ≥ 20× real time with 1 SID on the Apple M4 Max, measured by the retained benchmark.
- [ ] Required output: the Fast-mode T2 bound is set before this milestone closes ([58-m6-fast-bound.md](58-m6-fast-bound.md)).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
