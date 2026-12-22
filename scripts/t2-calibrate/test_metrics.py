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


if __name__ == "__main__":
    unittest.main()
