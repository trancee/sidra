"""Tests for metrics.py. Run with `.tools/venv/bin/python -m unittest discover scripts/t2-calibrate`."""
import unittest

import numpy as np

import metrics as M

PPM = 1e-6


class FitLine(unittest.TestCase):
    def test_a_slope_outside_the_band_around_the_prior_loses_to_an_in_band_one(self):
        # Issue 107: musical repetition lines window lags up on a wrong slope (Last_Ninja_3 #9 at
        # -61 ppm) more often than on the engine pair's clock drift (+219 ppm).
        m = (np.arange(10) + 0.5) * M.FS
        true = np.isin(np.arange(10), [0, 3, 6, 9])
        k = np.where(true, -540 + 219 * PPM * m, -500 - 61 * PPM * m)

        inliers = M.fit_line(m, k, prior=219 * PPM, band=50 * PPM)

        np.testing.assert_array_equal(inliers, true)


def bursts(delay_ms):
    """Ten 1 kHz tone bursts (200 ms on, 300 ms off) over 5 s, delayed by `delay_ms`."""
    t = np.arange(5 * M.FS) / M.FS - delay_ms / 1000
    return np.where((t >= 0) & (t % 0.5 < 0.2), np.sin(2 * np.pi * 1000 * t), 0.0)


class EnvelopeLag(unittest.TestCase):
    # Issue 113: sidplayfp's PSID driver offsets single voices by 1-3 ms against vsid's timing, which sidra follows.
    def test_finds_a_voice_delayed_by_3_ms(self):
        lag = M.envelope_lag(bursts(0), bursts(3))

        self.assertEqual(lag, -144)

    def test_ignores_a_delay_beyond_5_ms(self):
        lag = M.envelope_lag(bursts(0), bursts(8))

        self.assertLessEqual(abs(lag), 240)


if __name__ == "__main__":
    unittest.main()
