// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exponentials, logarithms and powers, computed here.
//!
//! The standard library takes `exp`, `ln` and `powf` from the operating
//! system's maths library, and Windows and Linux round them differently, so
//! the same training gave slightly different networks on each. These use only
//! addition, subtraction, multiplication, division and rounding to a whole
//! number, which every machine does the same way, so training gives the same
//! network anywhere.
//!
//! `exp` and `ln` are written once and made for both `f32` and `f64`. The method is the
//! usual one: split off a power of two, then sum a short series that converges
//! fast on what is left. Each series stops once its next term is below the
//! type's rounding: for `exp` the remainder is at most half of ln 2, for `ln`
//! the series variable at most 0.172.

macro_rules! functions {
    ($float:ident, $bits:ty, $mantissa:literal, $bias:literal, $shifter:literal,
     $ln2_high:literal, $ln2_low:literal, $exp_terms:literal, $ln_terms:literal) => {
        use core::$float::consts::{LOG2_E, SQRT_2};

        /// Adding this to a whole number below half its size leaves the
        /// number in the lowest bits: 1.5 times two to the mantissa's length.
        const SHIFTER: $float = $shifter;

        /// A whole number held in a float, as an integer, exactly.
        fn whole(value: $float) -> i32 {
            let shifted = i128::from((value + SHIFTER).to_bits());
            i32::try_from(shifted - i128::from(SHIFTER.to_bits())).unwrap_or(0)
        }

        /// `value` times two to a whole power, exactly unless the result is
        /// too small for the usual layout.
        fn scale(value: $float, power: i32) -> $float {
            // One power of two cannot hold every factor, so two steps.
            let step = |value: $float, power: i32| {
                let biased = <$bits>::try_from(power + $bias).unwrap_or(0);
                value * $float::from_bits(biased << $mantissa)
            };
            let half = power / 2;
            step(step(value, half), power - half)
        }

        /// A whole number, as a float.
        fn float(number: i32) -> $float {
            $float::from(i16::try_from(number).unwrap_or(0))
        }

        /// e to the power `x`.
        #[must_use]
        pub fn exp(x: $float) -> $float {
            let ln2 = $ln2_high + $ln2_low;
            if x.is_nan() {
                return x;
            }
            if x > float($bias + 1) * ln2 {
                return $float::INFINITY;
            }
            if x < -float($bias + $mantissa + 2) * ln2 {
                return 0.0;
            }
            // x = k ln 2 + r, with r at most half of ln 2 either way. The
            // high part of ln 2 ends in zero bits, so k times it is exact.
            let k = (x * LOG2_E).round();
            let r = (x - k * $ln2_high) - k * $ln2_low;
            let mut term: $float = 1.0;
            let mut sum: $float = 1.0;
            for n in 1..=$exp_terms {
                term = term * r / $float::from(n);
                sum += term;
            }
            scale(sum, whole(k))
        }

        /// The natural logarithm of `x`.
        #[must_use]
        pub fn ln(x: $float) -> $float {
            if x.is_nan() || x < 0.0 {
                return $float::NAN;
            }
            if x <= 0.0 {
                return $float::NEG_INFINITY;
            }
            if x.is_infinite() {
                return x;
            }
            // Bring numbers too small for the usual layout into it.
            let (x, shift) = if x < $float::MIN_POSITIVE {
                (scale(x, $mantissa + 1), $mantissa + 1)
            } else {
                (x, 0)
            };
            // x = m 2^e, with m between 1/sqrt 2 and sqrt 2.
            let bits = x.to_bits();
            let field: $bits = (1 << $mantissa) - 1;
            let exponent = i32::try_from(bits >> $mantissa).unwrap_or(0);
            let mut power = exponent - $bias - shift;
            let one: $bits = $bias << $mantissa;
            let mut m = $float::from_bits((bits & field) | one);
            if m > SQRT_2 {
                m /= 2.0;
                power += 1;
            }
            // ln m = 2 atanh s, with s = (m - 1) / (m + 1), at most 0.172.
            let s = (m - 1.0) / (m + 1.0);
            let square = s * s;
            let mut odd = s;
            let mut sum: $float = 0.0;
            for n in 0..$ln_terms {
                sum += odd / $float::from(2 * n + 1);
                odd *= square;
            }
            let power = float(power);
            power * $ln2_high + (power * $ln2_low + 2.0 * sum)
        }
    };
}

/// For `f32`.
pub mod single {
    functions!(
        f32,
        u32,
        23,
        127,
        12_582_912.0,
        0.693_145_75,
        1.428_606_8e-6,
        8_u8,
        6_u8
    );

    /// `base` to the power `power`, for a positive base.
    #[must_use]
    pub fn pow(base: f32, power: f32) -> f32 {
        exp(power * ln(base))
    }
}

/// For `f64`.
pub mod double {
    functions!(
        f64,
        u64,
        52,
        1023,
        6_755_399_441_055_744.0,
        0.693_147_180_369_123_8,
        1.908_214_929_270_587_7e-10,
        15_u8,
        12_u8
    );

    /// ln(1 + `x`), accurate for small `x` too.
    #[must_use]
    pub fn ln_1p(x: f64) -> f64 {
        if x.abs() < 1e-4 {
            // The first terms of its series; the rest are below rounding.
            x - x * x / 2.0 + x * x * x / 3.0 - x * x * x * x / 4.0
        } else {
            ln(1.0 + x)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{double, single};

    /// How far apart two numbers are, as a share of the larger.
    fn apart(a: f64, b: f64) -> f64 {
        (a - b).abs() / a.abs().max(b.abs()).max(f64::MIN_POSITIVE)
    }

    #[test]
    fn agree_with_the_standard_library() {
        let mut x = -740.0_f64;
        while x < 709.0 {
            assert!(apart(double::exp(x), x.exp()) < 1e-15, "exp {x}");
            x += 0.37;
        }
        let mut x = 1e-310_f64;
        while x < 1e300 {
            assert!(
                (double::ln(x) - x.ln()).abs() < 1e-15 * x.ln().abs().max(1.0),
                "ln {x}"
            );
            x *= 3.7;
        }
        for x in [0.0_f64, 1e-12, 1e-5, 0.3, 1.0, 1e9] {
            assert!(apart(double::ln_1p(x), x.ln_1p()) < 1e-15, "ln_1p {x}");
        }
        let mut x = -100.0_f32;
        while x < 88.0 {
            let ours = f64::from(single::exp(x));
            assert!(apart(ours, f64::from(x.exp())) < 3e-7, "exp {x}");
            x += 0.173;
        }
        let mut x = 1e-40_f32;
        while x < 1e38 {
            let difference = f64::from(single::ln(x) - x.ln()).abs();
            assert!(
                difference < 3e-7 * f64::from(x.ln().abs().max(1.0)),
                "ln {x}"
            );
            x *= 2.9;
        }
        for (base, power) in [(0.998_f32, 300.0), (0.05, 0.25), (2.0, 10.0), (0.5, -3.0)] {
            let ours = f64::from(single::pow(base, power));
            assert!(
                apart(ours, f64::from(base.powf(power))) < 3e-7,
                "pow {base} {power}"
            );
        }
    }

    #[test]
    fn handle_the_edges() {
        assert!(double::exp(f64::NAN).is_nan());
        assert_eq!(double::exp(800.0), f64::INFINITY);
        assert_eq!(double::exp(-800.0), 0.0);
        assert_eq!(double::exp(0.0), 1.0);
        assert!(double::ln(-1.0).is_nan());
        assert!(double::ln(f64::NAN).is_nan());
        assert_eq!(double::ln(0.0), f64::NEG_INFINITY);
        assert_eq!(double::ln(f64::INFINITY), f64::INFINITY);
        assert_eq!(double::ln(1.0), 0.0);
        assert_eq!(single::exp(100.0), f32::INFINITY);
        assert_eq!(single::exp(-120.0), 0.0);
        assert!(single::exp(-100.0) > 0.0);
    }

    #[test]
    fn give_the_same_bits_everywhere() {
        // Taken from a run on Windows. The point of this file is that Linux
        // and macOS give exactly these, and CI runs the tests on all three.
        // (The correctly rounded e is ...5769: one unit in the last place.)
        assert_eq!(double::exp(1.0).to_bits(), 0x4005_bf0a_8b14_5768);
        assert_eq!(double::ln(10.0).to_bits(), 0x4002_6bb1_bbb5_5516);
        assert_eq!(single::pow(0.998, 300.0).to_bits(), 0x3f0c_6998);
        assert_eq!(single::exp(-2.5).to_bits(), 0x3da8_1c2e);
    }
}
