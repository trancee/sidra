# Issue 95 probes (throwaway)

- `dist95.rs` (+ `old_fitted.rs`, main's fit): the distortion stage alone, run as an xtask example.
  Outcome (`d95_*.txt`): theta and the freed leaks don't cause the full fit's distortion drop
  (16.7); the distortion Nelder–Mead is basin-sensitive (new filter + old levels 24.75, old
  filter + new levels 23.76, new + new 16.7; pre-fit level start 24.70), hence the multi-start.
- Staged filter fit (10 params, then theta + leaks) on the real captures: 0.676 with theta
  driven to 0 (leaks 1254/835, range 2.27), against 0.647 for the joint 13-param fit
  (theta 0.086). Theta is only found jointly; the joint fit leaves the voice range loosely
  identified (synthetic truth 1.7 recovered as about 2.0–2.2).
