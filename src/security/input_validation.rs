//! Input validation and sanitization
//! 
//! Provides validation for common input types to prevent injection attacks

use std::fmt;

#[derive(Debug, Clone)]
pub enum InputValidationError {
    /// Cookie value contains invalid characters
    InvalidCookieValue(String),
    /// Header value contains invalid characters
    InvalidHeaderValue(String),
    /// Input exceeds maximum size
    SizeExceeded { max: usize, actual: usize },
    /// Input contains null bytes
    NullByteFound,
    /// Input contains control characters
    ControlCharFound,
}

impl fmt::Display for InputValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputValidationError::InvalidCookieValue(msg) => {
                write!(f, "Invalid cookie value: {}", msg)
            }
            InputValidationError::InvalidHeaderValue(msg) => {
                write!(f, "Invalid header value: {}", msg)
            }
            InputValidationError::SizeExceeded { max, actual } => {
                write!(f, "Size exceeded: {} > {} (max)", actual, max)
            }
            InputValidationError::NullByteFound => {
                write!(f, "Null byte found in input")
            }
            InputValidationError::ControlCharFound => {
                write!(f, "Control character found in input")
            }
        }
    }
}

impl std::error::Error for InputValidationError {}

/// Validate cookie value
/// 
/// Checks for:
/// - Null bytes (injection attack)
/// - Control characters (except tab)
/// - Maximum size (4KB per cookie)
/// - Valid cookie characters
pub fn validate_cookie_value(value: &str) -> Result<(), InputValidationError> {
    const MAX_COOKIE_SIZE: usize = 4096;
    
    // Check size
    if value.len() > MAX_COOKIE_SIZE {
        return Err(InputValidationError::SizeExceeded {
            max: MAX_COOKIE_SIZE,
            actual: value.len(),
        });
    }
    
    // Check for null bytes
    if value.contains('\0') {
        return Err(InputValidationError::NullByteFound);
    }
    
    // Check for control characters (except tab)
    for c in value.chars() {
        if c.is_control() && c != '\t' {
            return Err(InputValidationError::ControlCharFound);
        }
    }
    
    // Cookie values should be ASCII graphic or space
    if !value.chars().all(|c| c.is_ascii_graphic() || c == ' ' || c == '\t') {
        return Err(InputValidationError::InvalidCookieValue(
            "Cookie must contain only ASCII graphic characters".to_string()
        ));
    }
    
    Ok(())
}

/// Validate HTTP header value
/// 
/// Checks for:
/// - Null bytes
/// - Control characters (except tab, CR, LF for folding)
/// - Maximum size (8KB per header)
pub fn validate_header_value(value: &str) -> Result<(), InputValidationError> {
    const MAX_HEADER_SIZE: usize = 8192;
    
    // Check size
    if value.len() > MAX_HEADER_SIZE {
        return Err(InputValidationError::SizeExceeded {
            max: MAX_HEADER_SIZE,
            actual: value.len(),
        });
    }
    
    // Check for null bytes
    if value.contains('\0') {
        return Err(InputValidationError::NullByteFound);
    }
    
    // Check for dangerous control characters
    // Allow tab, CR, LF for header folding
    for c in value.chars() {
        if c.is_control() && c != '\t' && c != '\r' && c != '\n' {
            return Err(InputValidationError::ControlCharFound);
        }
    }
    
    Ok(())
}

/// Validate that a string is safe for SQL LIKE patterns
/// 
/// Escapes % and _ characters that have special meaning in SQL LIKE
pub fn escape_sql_like_pattern(pattern: &str) -> String {
    pattern
        .replace('\\', "\\\\")  // Escape backslash first
        .replace('%', "\\%")    // Escape percent
        .replace('_', "\\_")    // Escape underscore
}

/// Validate that a string is a safe identifier (alphanumeric + underscore)
/// 
/// Used for table names, column names, etc. in dynamic SQL
pub fn is_safe_identifier(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    
    // Must start with letter or underscore
    let first = s.chars().next().unwrap();
    if !first.is_ascii_alphabetic() && first != '_' {
        return false;
    }
    
    // Rest must be alphanumeric or underscore
    s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_cookie_value_valid() {
        assert!(validate_cookie_value("session_abc123").is_ok());
        assert!(validate_cookie_value("base64_token==").is_ok());
        assert!(validate_cookie_value("value with spaces").is_ok());
    }

    #[test]
    fn test_validate_cookie_value_null_byte() {
        assert!(validate_cookie_value("hello\0world").is_err());
    }

    #[test]
    fn test_validate_cookie_value_control_char() {
        assert!(validate_cookie_value("hello\x01world").is_err());
        assert!(validate_cookie_value("test\nline").is_err());
    }

    #[test]
    fn test_validate_cookie_value_size() {
        let large = "x".repeat(5000);
        assert!(validate_cookie_value(&large).is_err());
    }

    #[test]
    fn test_validate_header_value_valid() {
        assert!(validate_header_value("Bearer token123").is_ok());
        assert!(validate_header_value("application/json").is_ok());
    }

    #[test]
    fn test_validate_header_value_null_byte() {
        assert!(validate_header_value("header\0injection").is_err());
    }

    #[test]
    fn test_escape_sql_like_pattern() {
        assert_eq!(escape_sql_like_pattern("test%"), "test\\%");
        assert_eq!(escape_sql_like_pattern("test_"), "test\\_");
        assert_eq!(escape_sql_like_pattern("test\\%"), "test\\\\\\%");
    }

    #[test]
    fn test_is_safe_identifier() {
        assert!(is_safe_identifier("users"));
        assert!(is_safe_identifier("user_id"));
        assert!(is_safe_identifier("_internal"));
        assert!(is_safe_identifier("table123"));
        
        assert!(!is_safe_identifier("")); // Empty
        assert!(!is_safe_identifier("123table")); // Starts with digit
        assert!(!is_safe_identifier("table-name")); // Contains dash
        assert!(!is_safe_identifier("table name")); // Contains space
        assert!(!is_safe_identifier("table;DROP")); // SQL injection attempt
    }
}
