use sidra_sid::math;

const TOLERANCE: f64 = 1e-14;

fn grid(lo: f64, hi: f64, n: usize) -> impl Iterator<Item = f64> {
    (0..=n).map(move |i| lo + (hi - lo) * i as f64 / n as f64)
}

fn assert_close(name: &str, x: f64, got: f64, want: f64) {
    let err = if want == 0.0 {
        got.abs()
    } else {
        ((got - want) / want).abs()
    };
    assert!(
        err <= TOLERANCE,
        "{name}({x:e}) = {got:e}, want {want:e} (rel err {err:e})"
    );
}

#[test]
fn exp_matches_std_across_its_finite_range() {
    for x in grid(-708.0, 709.0, 100_000) {
        assert_close("exp", x, math::exp(x), x.exp());
    }
}

#[test]
fn exp_overflows_to_infinity_and_underflows_through_subnormals_to_zero() {
    assert_close("exp", 709.7, math::exp(709.7), 709.7f64.exp());
    assert_eq!(math::exp(710.0), f64::INFINITY);
    for x in grid(-745.0, -708.0, 10_000) {
        let (got, want) = (math::exp(x), x.exp());
        assert!(
            (got - want).abs() <= want * TOLERANCE + 2.0 * f64::from_bits(1),
            "exp({x}) = {got:e}, want {want:e}"
        );
    }
    assert_eq!(math::exp(-746.0), 0.0);
    assert!(math::exp(f64::NAN).is_nan());
}

#[test]
fn ln_matches_std_from_tiny_to_huge_and_near_one() {
    let log_spaced = grid(-300.0, 300.0, 100_000).map(|e| 10f64.powf(e));
    let near_one = grid(-1e-3, 1e-3, 10_000).map(|d| 1.0 + d);
    for x in log_spaced.chain(near_one).filter(|&x| x != 1.0) {
        assert_close("ln", x, math::ln(x), x.ln());
    }
}

#[test]
fn ln_of_one_is_zero_and_its_domain_edges_follow_ieee() {
    assert_eq!(math::ln(1.0), 0.0);
    assert_eq!(math::ln(0.0), f64::NEG_INFINITY);
    assert_eq!(math::ln(f64::INFINITY), f64::INFINITY);
    assert!(math::ln(-1.0).is_nan());
    assert!(math::ln(f64::NAN).is_nan());
}

#[test]
fn tanh_matches_std_including_tiny_arguments() {
    let linear = grid(-25.0, 25.0, 100_000);
    let tiny = grid(-300.0, -1.0, 10_000)
        .map(|e| 10f64.powf(e))
        .flat_map(|x| [x, -x]);
    for x in linear.chain(tiny) {
        assert_close("tanh", x, math::tanh(x), x.tanh());
    }
}

#[test]
fn sqrt_matches_std_from_tiny_to_huge() {
    for x in grid(-300.0, 300.0, 100_000).map(|e| 10f64.powf(e)) {
        assert_close("sqrt", x, math::sqrt(x), x.sqrt());
    }
}

#[test]
fn sqrt_domain_edges_follow_ieee() {
    assert_eq!(math::sqrt(0.0), 0.0);
    assert_eq!(math::sqrt(f64::INFINITY), f64::INFINITY);
    assert!(math::sqrt(-1.0).is_nan());
    assert!(math::sqrt(f64::NAN).is_nan());
}

#[test]
fn huge_arguments_saturate_instead_of_wrapping() {
    assert_eq!(math::exp(1e300), f64::INFINITY);
    assert_eq!(math::exp(-1e300), 0.0);
    assert_eq!(math::tanh(1e300), 1.0);
    assert_eq!(math::tanh(f64::NEG_INFINITY), -1.0);
    assert!(math::tanh(f64::NAN).is_nan());
}

/// Absolute error, since sin's relative error is unbounded at its zeros.
#[test]
fn sin_matches_std_over_a_thousand_radians_either_way() {
    for x in grid(-1000.0, 1000.0, 200_000).chain([1e-300, -0.0, 0.5, 1e-8]) {
        let err = (math::sin(x) - x.sin()).abs();
        assert!(
            err <= 1e-14,
            "sin({x:e}) = {:e}, want {:e}",
            math::sin(x),
            x.sin()
        );
    }
}

#[test]
fn sin_of_a_non_finite_argument_is_nan() {
    for x in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert!(math::sin(x).is_nan(), "sin({x})");
    }
}
