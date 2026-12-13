# Issue 96 prototype (throwaway)

Verdict: KN=2,3,2,2,1,2,0,4 -> 0 bad cells on all 6581 env_test rows (baseline main: 117).

Model: decay/release steps that go through the exponential divider (period > 1) land 3 cycles
after the prescaler match and take the *current* direction; steps that bypass it (attack, or
period 1) land 2 cycles after and take the direction latched at the match. No delayed step is
queued while frozen at zero. Gate-off rate hold 2 (was 1).

Knobs: 0 attack delay, 1 divider-path delay, 2 gate-on hold, 3 gate-off hold, 4 skip-when-frozen,
5 direction source, 6 up-steps use attack delay, 7 delay selector (4 = period 1 -> attack delay).
