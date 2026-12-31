//! Arc tangent and arc sine with the bits of Java's `StrictMath`, on every computer. That is fdlibm, written after the crate `libm`, see NOTICE.

/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunSoft, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 */

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const PI_REST: f64 = f64::from_bits(0x3ca1_a626_3314_5c07);
const HALF_PI_REST: f64 = f64::from_bits(0x3c91_a626_3314_5c07);

/// The arc tangents of 0.5, 1, 1.5 and infinity
const NEAR: [(f64, f64); 4] = [
    (f64::from_bits(0x3fdd_ac67_0561_bb4f), f64::from_bits(0x3c7a_2b7f_222f_65e2)),
    (f64::from_bits(0x3fe9_21fb_5444_2d18), f64::from_bits(0x3c81_a626_3314_5c07)),
    (f64::from_bits(0x3fef_730b_d281_f69b), f64::from_bits(0x3c70_0788_7af0_cbbd)),
    (f64::from_bits(0x3ff9_21fb_5444_2d18), f64::from_bits(0x3c91_a626_3314_5c07)),
];

/// Every second part of the series, from the last to the first
#[rustfmt::skip]
const ODD: [f64; 6] = [
    f64::from_bits(0x3fd5_5555_5555_550d),
    f64::from_bits(0x3fc2_4924_9200_83ff),
    f64::from_bits(0x3fb7_45cd_c54c_206e),
    f64::from_bits(0x3fb1_0d66_a0d0_3d51),
    f64::from_bits(0x3fa9_7b4b_2476_0deb),
    f64::from_bits(0x3f90_ad3a_e322_da11),
];
#[rustfmt::skip]
const EVEN: [f64; 5] = [
    f64::from_bits(0xbfc9_9999_9998_ebc4),
    f64::from_bits(0xbfbc_71c6_fe23_1671),
    f64::from_bits(0xbfb3_b0f2_af74_9a6d),
    f64::from_bits(0xbfad_de2d_52de_fd9a),
    f64::from_bits(0xbfa2_b444_2c6a_6c2f),
];
#[rustfmt::skip]
const SINE_ABOVE: [f64; 6] = [
    f64::from_bits(0x3fc5_5555_5555_5555),
    f64::from_bits(0xbfd4_d612_03eb_6f7d),
    f64::from_bits(0x3fc9_c155_0e88_4455),
    f64::from_bits(0xbfa4_8228_b568_8f3b),
    f64::from_bits(0x3f49_efe0_7501_b288),
    f64::from_bits(0x3f02_3de1_0dfd_f709),
];
#[rustfmt::skip]
const SINE_BELOW: [f64; 4] = [
    f64::from_bits(0xc003_3a27_1c8a_2d4b),
    f64::from_bits(0x4000_2ae5_9c59_8ac8),
    f64::from_bits(0xbfe6_066c_1b8d_0159),
    f64::from_bits(0x3fb3_b8c5_b12e_9282),
];

/// `a[0] + x * (a[1] + x * (a[2] + ...))`
fn series(parts: &[f64], x: f64) -> f64 {
    parts.iter().rev().copied().reduce(|sum, it| it + x * sum).unwrap_or_default()
}

/// The upper half, which says about how large it is
fn high(value: f64) -> u32 {
    (value.abs().to_bits() >> 32) as u32
}

fn atan(value: f64) -> f64 {
    let size = high(value);
    if value.is_nan() || size < 0x3e20_0000 {
        return value;
    }
    if size >= 0x4410_0000 {
        return FRAC_PI_2.copysign(value);
    }
    let x = value.abs();
    let (x, near) = if size < 0x3fdc_0000 {
        (value, None)
    } else if size < 0x3fe6_0000 {
        ((2.0 * x - 1.0) / (2.0 + x), NEAR.first())
    } else if size < 0x3ff3_0000 {
        ((x - 1.0) / (x + 1.0), NEAR.get(1))
    } else if size < 0x4003_8000 {
        ((x - 1.5) / (1.0 + 1.5 * x), NEAR.get(2))
    } else {
        (-1.0 / x, NEAR.last())
    };
    let z = x * x;
    let w = z * z;
    let sum = x * (z * series(&ODD, w) + w * series(&EVEN, w));
    match near {
        None => x - sum,
        Some((near, rest)) => (near - ((sum - rest) - x)).copysign(value),
    }
}

pub(crate) fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return x + y; // Which keeps the bits of what isn't a number
    }
    if y == 0.0 {
        return if x.is_sign_negative() { PI.copysign(y) } else { y };
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    let angle = match (x.is_infinite(), y.is_infinite()) {
        (true, true) if x > 0.0 => FRAC_PI_4,
        (true, true) => 3.0 * FRAC_PI_4,
        (true, false) if x > 0.0 => 0.0,
        (true, false) => PI,
        (false, true) => FRAC_PI_2,
        (false, false) => {
            // How many times larger one is, as a power of two
            let more = (high(y) as i32 - high(x) as i32) >> 20;
            let angle = match more {
                61.. => FRAC_PI_2 + 0.5 * PI_REST,
                ..-60 if x < 0.0 => 0.0,
                _ => atan((y / x).abs()),
            };
            if x > 0.0 { angle } else { PI - (angle - PI_REST) }
        }
    };
    angle.copysign(y)
}

pub(crate) fn asin(value: f64) -> f64 {
    let ratio = |z: f64| z * series(&SINE_ABOVE, z) / (1.0 + z * series(&SINE_BELOW, z));
    let size = high(value);
    let x = value.abs();
    if x.is_nan() || x > 1.0 {
        return if x.is_nan() { value + value } else { f64::NAN };
    }
    if x == 1.0 {
        return FRAC_PI_2.copysign(value);
    }
    if size < 0x3e40_0000 {
        return value;
    }
    if size < 0x3fe0_0000 {
        return value + value * ratio(value * value);
    }
    let z = (1.0 - x) * 0.5;
    let (root, ratio) = (z.sqrt(), ratio(z));
    let angle = if size >= 0x3fef_3333 {
        FRAC_PI_2 - (2.0 * (root + root * ratio) - HALF_PI_REST)
    } else {
        let part = f64::from_bits(root.to_bits() & !0xffff_ffff);
        let rest = (z - part * part) / (root + part);
        FRAC_PI_4 - ((2.0 * root * ratio - (HALF_PI_REST - 2.0 * rest)) - (FRAC_PI_4 - 2.0 * part))
    };
    angle.copysign(value)
}

#[cfg(test)]
mod tests {
    use super::{asin, atan2};

    /// The answers come from `StrictMath` of Java 27
    #[test]
    fn has_the_bits_of_java() {
        let mut state = 1_u64;
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut next = || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut it = state;
            it = (it ^ (it >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            it = (it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            it ^ (it >> 31)
        };
        for turn in 0..200_000 {
            let of = |it: u64| match turn % 4 {
                0 => f64::from_bits(it),
                1 => ((it as i64) >> 40) as f64 * 1e-5,
                2 => ((it as i64) >> 61) as f64,
                _ => ((it as i64) >> 11) as f64 * 1.110_223_024_625_156_5e-16,
            };
            let (y, x) = (of(next()), of(next()));
            for it in [atan2(y, x), asin(y), asin(y * 1e-3)] {
                hash = (hash ^ if it.is_nan() { 0 } else { it.to_bits() }).wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(hash, HASH);
    }

    const HASH: u64 = 0x2dbf_f6fa_a967_b7b4;
}
