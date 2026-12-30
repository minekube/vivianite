//! Sines and cosines with the bits of Java's `StrictMath`, on every computer.
//!
//! That is fdlibm 5.3 with its own sums and shortcuts. Newer versions of it, such as the one in the crate `libm`, are as exact but give another last bit now and then.
//! `reduce_large` is written after the one in `libm`, see NOTICE.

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

const HALF_PI_1: f64 = f64::from_bits(0x3ff9_21fb_5440_0000);
const HALF_PI_1_REST: f64 = f64::from_bits(0x3dd0_b461_1a62_6331);
const HALF_PI_2: f64 = f64::from_bits(0x3dd0_b461_1a60_0000);
const HALF_PI_2_REST: f64 = f64::from_bits(0x3ba3_198a_2e03_7073);
const HALF_PI_3: f64 = f64::from_bits(0x3ba3_198a_2e00_0000);
const HALF_PI_3_REST: f64 = f64::from_bits(0x397b_839a_2520_49c1);
const TWO_OVER_PI: f64 = f64::from_bits(0x3fe4_5f30_6dc9_c883);
/// 2^24 and its inverse
const CHUNK: f64 = 16_777_216.0;
const PART: f64 = 1.0 / CHUNK;

/// 2 / pi in pieces of 24 bits
#[rustfmt::skip]
const TWO_OVER_PI_BITS: [i32; 66] = [
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163, 0xABDEBB, 0xC561B7,
    0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129, 0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C,
    0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C, 0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11,
    0x8B5A0A, 0x6D1F6D, 0x367ECF, 0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7,
    0x8A5292, 0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3, 0x91615E,
    0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA, 0x73A8C9, 0x60E27B, 0xC08C6B,
];

/// pi / 2 in pieces of 24 bits
const HALF_PI_BITS: [f64; 8] = [
    f64::from_bits(0x3ff9_21fb_4000_0000),
    f64::from_bits(0x3e74_442d_0000_0000),
    f64::from_bits(0x3cf8_4698_8000_0000),
    f64::from_bits(0x3b78_cc51_6000_0000),
    f64::from_bits(0x39f0_1b83_8000_0000),
    f64::from_bits(0x387a_2520_4000_0000),
    f64::from_bits(0x36e3_8222_8000_0000),
    f64::from_bits(0x3569_f31d_0000_0000),
];

pub(crate) fn sin(value: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    if high(value) <= 0x3fe9_21fb {
        return sin_of_part(value, None);
    }
    let (quarter, it, rest) = reduce(value);
    match quarter & 3 {
        0 => sin_of_part(it, Some(rest)),
        1 => cos_of_part(it, rest),
        2 => -sin_of_part(it, Some(rest)),
        _ => -cos_of_part(it, rest),
    }
}

pub(crate) fn cos(value: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    if high(value) <= 0x3fe9_21fb {
        return cos_of_part(value, 0.0);
    }
    let (quarter, it, rest) = reduce(value);
    match quarter & 3 {
        0 => cos_of_part(it, rest),
        1 => -sin_of_part(it, Some(rest)),
        2 => -cos_of_part(it, rest),
        _ => sin_of_part(it, Some(rest)),
    }
}

/// The upper half without the sign, by which fdlibm compares
#[allow(clippy::cast_possible_truncation)]
fn high(value: f64) -> u32 {
    (value.to_bits() >> 32) as u32 & 0x7fff_ffff
}

/// `__kernel_sin`, up to pi / 4
fn sin_of_part(x: f64, rest: Option<f64>) -> f64 {
    if high(x) < 0x3e40_0000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = 8.333_333_333_322_49e-3
        + z * (-1.984_126_982_985_795e-4
            + z * (2.755_731_370_707_006_8e-6 + z * (-2.505_076_025_340_686_3e-8 + z * 1.589_690_995_211_55e-10)));
    const FIRST: f64 = -1.666_666_666_666_663_2e-1;
    match rest {
        None => x + v * (FIRST + z * r),
        Some(y) => x - ((z * (0.5 * y - v * r) - y) - v * FIRST),
    }
}

/// `__kernel_cos`, up to pi / 4
fn cos_of_part(x: f64, y: f64) -> f64 {
    let high = high(x);
    if high < 0x3e40_0000 {
        return 1.0;
    }
    let z = x * x;
    let r = z
        * (4.166_666_666_666_66e-2
            + z * (-1.388_888_888_887_411e-3
                + z * (2.480_158_728_947_673e-5
                    + z * (-2.755_731_435_139_066_3e-7 + z * (2.087_572_321_298_175e-9 + z * -1.135_964_755_778_819_5e-11)))));
    if high < 0x3fd3_3333 {
        return 1.0 - (0.5 * z - (z * r - x * y));
    }
    let part = if high > 0x3fe9_0000 { 0.28125 } else { f64::from_bits(u64::from(high - 0x0020_0000) << 32) };
    let half = 0.5 * z - part;
    let a = 1.0 - part;
    a - (half - (z * r - x * y))
}

/// `__ieee754_rem_pio2`: how many quarters of a circle are in it, and what is left in two parts
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn reduce(value: f64) -> (i32, f64, f64) {
    let size = high(value);
    let sign = value.signum();
    let x = value.abs();
    if size < 0x4002_d97c {
        let mut z = x - HALF_PI_1;
        let rest = if size == 0x3ff9_21fb {
            z -= HALF_PI_2; // Close to pi / 2, where more bits are needed
            HALF_PI_2_REST
        } else {
            HALF_PI_1_REST
        };
        let it = z - rest;
        let rest = (z - it) - rest;
        return (sign as i32, it * sign, rest * sign);
    }
    if size > 0x4139_21fb {
        let (count, it, rest) = reduce_large(x);
        return (count * sign as i32, it * sign, rest * sign);
    }
    let count = (x * TWO_OVER_PI + 0.5) as i32;
    let times = f64::from(count);
    let mut r = x - times * HALF_PI_1;
    let mut w = times * HALF_PI_1_REST;
    let mut it = r - w;
    if count >= 32 || size == high(times * core::f64::consts::FRAC_PI_2) {
        let lost = |it: f64| (size >> 20) as i32 - (high(it) >> 20) as i32;
        for (enough, one, rest) in [(16, HALF_PI_2, HALF_PI_2_REST), (49, HALF_PI_3, HALF_PI_3_REST)] {
            if lost(it) <= enough {
                break;
            }
            let t = r;
            w = times * one;
            r = t - w;
            w = times * rest - ((t - r) - w);
            it = r - w;
        }
    }
    (count * sign as i32, it * sign, ((r - it) - w) * sign)
}

/// What fdlibm has in its arrays. Nothing is ever outside, which the compiler can't know.
struct Row<T>([T; 20]);

impl<T: Copy + Default> Row<T> {
    fn new() -> Self {
        Self([T::default(); 20])
    }

    fn at(&self, place: usize) -> T {
        self.0.get(place).copied().unwrap_or_default()
    }

    fn set(&mut self, place: usize, value: T) {
        if let Some(it) = self.0.get_mut(place) {
            *it = value;
        }
    }
}

/// 2 to the power of a small number
fn power(of: i32) -> f64 {
    f64::from_bits(u64::try_from(1023 + of).unwrap_or(0) << 52)
}

/// `__kernel_rem_pio2` for numbers that are too large to subtract from: multiplies with only those bits of 2 / pi that matter
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)]
fn reduce_large(value: f64) -> (i32, f64, f64) {
    const TERMS: usize = 4;
    let bits_of = |place: Option<usize>| f64::from(place.and_then(|it| TWO_OVER_PI_BITS.get(it)).copied().unwrap_or(0));

    // The number in pieces of 24 bits
    let exponent = (high(value) >> 20) as i32 - 1046;
    let mut left = f64::from_bits(value.to_bits().wrapping_sub((exponent as u64) << 52));
    let mut x = [0.0; 3];
    for it in &mut x {
        *it = left.trunc();
        left = (left - *it) * CHUNK;
    }
    let last = x.iter().rposition(|it| *it != 0.0).unwrap_or(0);

    let skipped = ((exponent - 3) / 24).max(0);
    let mut q0 = exponent - 24 * (skipped + 1);
    let skipped = skipped as usize;
    let product = |place: usize| {
        let mut sum = 0.0;
        for (j, it) in x.iter().enumerate().take(last + 1) {
            sum += it * bits_of((skipped + place).checked_sub(j));
        }
        sum
    };
    let mut q = Row::<f64>::new();
    for place in 0..=TERMS {
        q.set(place, product(place));
    }

    let mut chunks = Row::<i32>::new();
    let mut end = TERMS;
    let (mut z, count, half) = loop {
        let mut z = q.at(end);
        for (place, j) in (1..=end).rev().enumerate() {
            let upper = f64::from((PART * z) as i32);
            chunks.set(place, (z - CHUNK * upper) as i32);
            z = q.at(j - 1) + upper;
        }
        z *= power(q0);
        z -= 8.0 * (z * 0.125).floor();
        let mut count = z as i32;
        z -= f64::from(count);
        let mut half = 0;
        if q0 > 0 {
            let top = chunks.at(end - 1);
            let more = top >> (24 - q0);
            count += more;
            chunks.set(end - 1, top - (more << (24 - q0)));
            half = chunks.at(end - 1) >> (23 - q0);
        } else if q0 == 0 {
            half = chunks.at(end - 1) >> 23;
        } else if z >= 0.5 {
            half = 2;
        }
        if half > 0 {
            count += 1;
            let mut has_carry = false;
            for place in 0..end {
                let it = chunks.at(place);
                if has_carry {
                    chunks.set(place, 0xff_ffff - it);
                } else if it != 0 {
                    has_carry = true;
                    chunks.set(place, 0x100_0000 - it);
                }
            }
            match q0 {
                1 => chunks.set(end - 1, chunks.at(end - 1) & 0x7f_ffff),
                2 => chunks.set(end - 1, chunks.at(end - 1) & 0x3f_ffff),
                _ => {}
            }
            if half == 2 {
                z = 1.0 - z;
                if has_carry {
                    z -= power(q0);
                }
            }
        }
        if z == 0.0 && (TERMS..end).all(|it| chunks.at(it) == 0) {
            // Everything cancelled itself out, so more bits are needed
            let more = (1..=TERMS).find(|it| chunks.at(TERMS - it) != 0).unwrap_or(TERMS);
            for place in end + 1..=(end + more).min(19) {
                q.set(place, product(place));
            }
            if end + more < 20 {
                end += more;
                continue;
            }
        }
        break (z, count, half);
    };

    if z == 0.0 {
        loop {
            end = end.saturating_sub(1);
            q0 -= 24;
            if end == 0 || chunks.at(end) != 0 {
                break;
            }
        }
    } else {
        z *= power(-q0);
        if z >= CHUNK {
            let upper = f64::from((PART * z) as i32);
            chunks.set(end, (z - CHUNK * upper) as i32);
            end += 1;
            q0 += 24;
            chunks.set(end, upper as i32);
        } else {
            chunks.set(end, z as i32);
        }
    }

    let mut unit = power(q0);
    for place in (0..=end).rev() {
        q.set(place, unit * f64::from(chunks.at(place)));
        unit *= PART;
    }
    let mut parts = Row::<f64>::new();
    for place in (0..=end).rev() {
        let mut sum = 0.0;
        for (k, it) in HALF_PI_BITS.iter().enumerate().take(TERMS.min(end - place) + 1) {
            sum += it * q.at(place + k);
        }
        parts.set(end - place, sum);
    }
    let sum = (0..=end).rev().fold(0.0, |sum, it| sum + parts.at(it));
    let rest = (1..=end).fold(parts.at(0) - sum, |rest, it| rest + parts.at(it));
    let sign = if half == 0 { 1.0 } else { -1.0 };
    (count & 7, sum * sign, rest * sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers come from `StrictMath` of Java 27
    #[test]
    fn has_the_bits_of_java() {
        let few = [1e300, -1e22, core::f64::consts::PI, -9.909, 1e-300].map(|it| (sin(it).to_bits(), cos(it).to_bits()));
        assert_eq!(few, FEW);

        let mut state = 1_u64;
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for turn in 0..200_000 {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut it = state;
            it = (it ^ (it >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            it = (it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            it ^= it >> 31;
            let signed = it as i64;
            let value = match turn % 4 {
                0 => f64::from_bits(it),
                1 => (signed >> 40) as f64 * 1e-5,
                2 => (signed >> 44) as f64 * core::f64::consts::FRAC_PI_4,
                _ => (signed >> 50) as f64 * 0.017_453_292_519_943_295,
            };
            let value = if value.is_finite() { value } else { 1.0 };
            for it in [sin(value), cos(value)] {
                hash = (hash ^ it.to_bits()).wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(hash, HASH);
        assert!(sin(f64::INFINITY).is_nan() && cos(f64::NAN).is_nan());
    }

    const HASH: u64 = 0x6f9d_63bb_c1b3_c9ef;
    const FEW: [(u64, u64); 5] = [
        (0xbfea_2c16_b010_e385, 0xbfe2_6990_22ad_c4c1),
        (0x3feb_453a_b76b_f397, 0x3fe0_be2c_ef01_c8f4),
        (0x3ca1_a626_3314_5c07, 0xbff0_0000_0000_0000),
        (0x3fdd_cb14_4c2c_dbda, 0xbfec_5239_e5b0_8741),
        (0x01a5_6e1f_c2f8_f359, 0x3ff0_0000_0000_0000),
    ];
}
