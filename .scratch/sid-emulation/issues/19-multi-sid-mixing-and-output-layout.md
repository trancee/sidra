# Multi-SID mixing and output channel layout

Type: grilling
Status: claimed
Blocked by:

## Question

After each chip's board stage, how does `sidra-player` mix 1/2/3 **SID**s into its output: mono vs stereo output by default, pan positions for 2SID/3SID (and whether the HVSC v5 multiSidConfig/header can express placement), per-chip gain and headroom so 3SID never clips, how mixed **SID models** within one tune are handled (per-chip model from v3/v4 header, fallback to SID1's model), what `render(&mut [f32])` returns in each case (channel count, interleaving), and how `sidra render`/`sidra dump` and T2 stems treat multiple chips?
