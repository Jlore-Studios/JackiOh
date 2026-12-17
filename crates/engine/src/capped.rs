//! Capped whole-number conversions (#7911): one helper per target type, so every count, index or length
//! that goes to the wire or into a rule converts the same way, and none spells its own fallback.

/// `n` as an `i32`, or `i32::MAX` whenever it does not fit, below the range included (an `i64` under
/// `i32::MIN` reads as `i32::MAX`, not `i32::MIN`).
pub fn capped_i32<T: TryInto<i32>>(n: T) -> i32 {
    n.try_into().unwrap_or(i32::MAX)
}

/// `n` as a `u32`, or `u32::MAX` whenever it does not fit, below the range included (a negative reads as
/// `u32::MAX`, not 0).
pub fn capped_u32<T: TryInto<u32>>(n: T) -> u32 {
    n.try_into().unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capped_i32_keeps_what_fits() {
        assert_eq!(capped_i32(0usize), 0);
        assert_eq!(capped_i32(7usize), 7);
        assert_eq!(capped_i32(i64::from(i32::MAX)), i32::MAX);
        assert_eq!(capped_i32(-3i64), -3);
        assert_eq!(capped_i32(i64::from(i32::MIN)), i32::MIN);
    }

    #[test]
    fn capped_i32_caps_what_does_not_fit() {
        assert_eq!(capped_i32(usize::MAX), i32::MAX);
        assert_eq!(capped_i32(i64::MAX), i32::MAX);
        assert_eq!(capped_i32(i64::MIN), i32::MAX);
        assert_eq!(capped_i32(i128::MIN), i32::MAX);
    }

    #[test]
    fn capped_u32_keeps_and_caps() {
        assert_eq!(capped_u32(0usize), 0);
        assert_eq!(capped_u32(5usize), 5);
        assert_eq!(capped_u32(usize::MAX), u32::MAX);
        assert_eq!(capped_u32(-1i64), u32::MAX);
    }
}
