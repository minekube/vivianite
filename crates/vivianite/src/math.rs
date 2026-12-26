//! Numbers as Java rounds them

/// `Math.round`: to the nearest, up from the middle. What is too large is cut, not wrapped.
pub(crate) fn round(value: f64) -> i64 {
    let below = value.floor();
    (if value - below >= 0.5 { below + 1.0 } else { below }) as i64
}

/// Blocks per tick as clients before 1.21.9 get it
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/utils/VelocityUtil.java
pub(crate) fn to_legacy_velocity(value: f64) -> i16 {
    round(value * 8000.0).clamp(i16::MIN.into(), i16::MAX.into()) as i16
}

/// An angle in degrees as the byte that older clients get
pub(crate) fn pack_angle(degrees: f32) -> i8 {
    f64::from(degrees * 256.0 / 360.0).floor() as i32 as i8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_as_java_does() {
        assert_eq!([0.5, -0.5, -1.5, 2.5, 0.499_999_999_999_999_94, 1e300, f64::NAN].map(round), [1, 0, -1, 3, 0, i64::MAX, 0]);
        assert_eq!([0.399_987_79, 100.0, -100.0].map(to_legacy_velocity), [3200, i16::MAX, i16::MIN]);
        assert_eq!([-0.1, 180.0, 359.9].map(pack_angle), [-1, -128, -1]);
    }
}
