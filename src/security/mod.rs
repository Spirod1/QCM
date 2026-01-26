//! Centralized security module
//!
//! Provides defense-in-depth security utilities:
//! - Unicode validation and attack prevention
//! - Numeric overflow protection
//! - Input validation and sanitization
//! - Security policy enforcement

pub mod input_validation;
pub mod overflow;
pub mod unicode;

// Re-export commonly used functions
pub use input_validation::{validate_cookie_value, validate_header_value};
pub use overflow::{safe_add_i64, safe_mul_u64, safe_time_add};
pub use unicode::{is_safe_text, validate_unicode_safe};
