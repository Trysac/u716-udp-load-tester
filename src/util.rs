//! Small numeric conversion helpers that avoid lossy `as` casts.

/// Convert a `u64` to `f64`.
pub(crate) fn u64_to_f64(value: u64) -> f64 {
    let hi = u32::try_from(value >> 32).unwrap_or(u32::MAX);
    let lo = u32::try_from(value & 0xFFFF_FFFF).unwrap_or(0);
    f64::from(hi) * 4_294_967_296.0 + f64::from(lo)
}

/// Convert a `u128` to `f64`.
pub(crate) fn u128_to_f64(value: u128) -> f64 {
    let hi = u64::try_from(value >> 64).unwrap_or(u64::MAX);
    let lo = u64::try_from(value & 0xFFFF_FFFF_FFFF_FFFF).unwrap_or(0);
    u64_to_f64(hi) * 18_446_744_073_709_551_616.0 + u64_to_f64(lo)
}

/// Floor a non-negative finite float to `u64`, saturating on overflow.
pub(crate) fn floor_to_u64(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let floored = value.floor();
    format!("{floored:.0}").parse().unwrap_or(u64::MAX)
}

/// Ceil a non-negative finite float to `u64`, saturating on overflow.
pub(crate) fn ceil_to_u64(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let ceiled = value.ceil();
    format!("{ceiled:.0}").parse().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{ceil_to_u64, floor_to_u64, u64_to_f64, u128_to_f64};

    #[test]
    fn conversions_handle_edge_cases() {
        assert!(u64_to_f64(u64::MAX).is_finite());
        assert!(u64_to_f64(0) < f64::EPSILON);
        assert!(u64_to_f64(4_294_967_296) > 0.0);
        assert!(u128_to_f64(u128::MAX).is_finite());
        assert!(u128_to_f64(0) < f64::EPSILON);
        assert_eq!(floor_to_u64(-1.0), 0);
        assert_eq!(floor_to_u64(f64::NAN), 0);
        assert_eq!(floor_to_u64(f64::INFINITY), 0);
        assert_eq!(floor_to_u64(2.9), 2);
        assert_eq!(floor_to_u64(1e30), u64::MAX);
        assert_eq!(ceil_to_u64(-1.0), 0);
        assert_eq!(ceil_to_u64(f64::NAN), 0);
        assert_eq!(ceil_to_u64(2.1), 3);
        assert_eq!(ceil_to_u64(1e30), u64::MAX);
    }
}
