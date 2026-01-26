//! Numeric overflow protection
//!
//! Provides checked arithmetic operations to prevent overflow vulnerabilities

use std::fmt;

#[derive(Debug, Clone)]
pub enum OverflowError {
    /// Addition overflow
    AdditionOverflow,
    /// Multiplication overflow
    MultiplicationOverflow,
    /// Subtraction underflow
    SubtractionUnderflow,
    /// Time calculation overflow
    TimeOverflow,
}

impl fmt::Display for OverflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OverflowError::AdditionOverflow => write!(f, "Addition overflow"),
            OverflowError::MultiplicationOverflow => write!(f, "Multiplication overflow"),
            OverflowError::SubtractionUnderflow => write!(f, "Subtraction underflow"),
            OverflowError::TimeOverflow => write!(f, "Time calculation overflow"),
        }
    }
}

impl std::error::Error for OverflowError {}

/// Safe addition for i64 values
///
/// Returns None on overflow instead of wrapping or panicking
#[inline]
pub fn safe_add_i64(a: i64, b: i64) -> Option<i64> {
    a.checked_add(b)
}

/// Safe addition for i64 with error result
#[inline]
pub fn safe_add_i64_result(a: i64, b: i64) -> Result<i64, OverflowError> {
    a.checked_add(b).ok_or(OverflowError::AdditionOverflow)
}

/// Safe multiplication for u64 values
///
/// Returns None on overflow instead of wrapping or panicking
#[inline]
pub fn safe_mul_u64(a: u64, b: u64) -> Option<u64> {
    a.checked_mul(b)
}

/// Safe multiplication for u64 with error result
#[inline]
pub fn safe_mul_u64_result(a: u64, b: u64) -> Result<u64, OverflowError> {
    a.checked_mul(b)
        .ok_or(OverflowError::MultiplicationOverflow)
}

/// Safe subtraction for i64 values
#[inline]
pub fn safe_sub_i64(a: i64, b: i64) -> Option<i64> {
    a.checked_sub(b)
}

/// Safe subtraction for i64 with error result
#[inline]
pub fn safe_sub_i64_result(a: i64, b: i64) -> Result<i64, OverflowError> {
    a.checked_sub(b).ok_or(OverflowError::SubtractionUnderflow)
}

/// Safe time addition (for millisecond timestamps)
///
/// Used for calculating timeouts, expirations, etc.
pub fn safe_time_add(base_ms: i64, offset_ms: i64) -> Result<i64, OverflowError> {
    base_ms
        .checked_add(offset_ms)
        .ok_or(OverflowError::TimeOverflow)
}

/// Safe time addition with saturation (clamps at i64::MAX instead of failing)
///
/// Useful for cases where we want a "far future" time on overflow
pub fn safe_time_add_saturating(base_ms: i64, offset_ms: i64) -> i64 {
    base_ms.saturating_add(offset_ms)
}

/// Safe duration calculation (for exam timing, etc.)
pub fn safe_duration_ms(start_ms: i64, end_ms: i64) -> Result<i64, OverflowError> {
    if end_ms < start_ms {
        return Err(OverflowError::SubtractionUnderflow);
    }
    safe_sub_i64_result(end_ms, start_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_add_i64_normal() {
        assert_eq!(safe_add_i64(100, 200), Some(300));
        assert_eq!(safe_add_i64(-100, 50), Some(-50));
    }

    #[test]
    fn test_safe_add_i64_overflow() {
        assert_eq!(safe_add_i64(i64::MAX, 1), None);
        assert_eq!(safe_add_i64(i64::MIN, -1), None);
    }

    #[test]
    fn test_safe_mul_u64_normal() {
        assert_eq!(safe_mul_u64(10, 20), Some(200));
        assert_eq!(safe_mul_u64(1000, 1000), Some(1_000_000));
    }

    #[test]
    fn test_safe_mul_u64_overflow() {
        assert_eq!(safe_mul_u64(u64::MAX, 2), None);
        assert_eq!(safe_mul_u64(u64::MAX / 2 + 1, 2), None);
    }

    #[test]
    fn test_safe_time_add_normal() {
        let now = 1640000000000i64; // Some timestamp in ms
        let offset = 3600000i64; // 1 hour in ms
        assert!(safe_time_add(now, offset).is_ok());
        assert_eq!(safe_time_add(now, offset).unwrap(), now + offset);
    }

    #[test]
    fn test_safe_time_add_overflow() {
        assert!(safe_time_add(i64::MAX, 1).is_err());
    }

    #[test]
    fn test_safe_time_add_saturating() {
        let now = 1640000000000i64;
        let offset = 3600000i64;
        assert_eq!(safe_time_add_saturating(now, offset), now + offset);

        // Should saturate at MAX instead of overflowing
        assert_eq!(safe_time_add_saturating(i64::MAX, 1), i64::MAX);
    }

    #[test]
    fn test_safe_duration_normal() {
        let start = 1640000000000i64;
        let end = 1640003600000i64;
        assert!(safe_duration_ms(start, end).is_ok());
        assert_eq!(safe_duration_ms(start, end).unwrap(), 3600000);
    }

    #[test]
    fn test_safe_duration_invalid() {
        let start = 1640003600000i64;
        let end = 1640000000000i64;
        assert!(safe_duration_ms(start, end).is_err());
    }
}
