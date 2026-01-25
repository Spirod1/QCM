//! Input validation utilities
//! 
//! Provides defense-in-depth validation for user inputs.
//! While the database layer uses parameterized queries to prevent SQL injection,
//! these validators add an extra layer of protection.

/// Validation error
#[derive(Debug)]
pub struct ValidationError {
    pub message: String,
}

impl ValidationError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Validate an identifier string
/// 
/// Ensures:
/// - Length is reasonable (max 255 chars)
/// - No null bytes
/// - Logs suspicious characters for security monitoring
pub fn validate_identifier(s: &str) -> Result<&str, ValidationError> {
    // Max 255 chars
    if s.len() > 255 {
        return Err(ValidationError::new("Input too long"));
    }
    
    // No null bytes
    if s.contains('\0') {
        return Err(ValidationError::new("Invalid characters"));
    }
    
    // Log suspicious characters for security monitoring
    // Note: params![] already escapes, this is extra paranoia for monitoring
    for c in s.chars() {
        if matches!(c, '\'' | '"' | ';' | '-' | '/' | '*' | '\\') {
            tracing::warn!(
                input = s,
                suspicious_char = ?c,
                "Suspicious character in input"
            );
        }
    }
    
    Ok(s)
}

/// Validate a username string
/// 
/// Enforces:
/// - Length between 1 and 255 chars
/// - No control characters
pub fn validate_username(s: &str) -> Result<&str, ValidationError> {
    if s.is_empty() || s.len() > 255 {
        return Err(ValidationError::new(
            "Username must be between 1 and 255 characters",
        ));
    }
    
    if s.chars().any(|c| c.is_control()) {
        return Err(ValidationError::new(
            "Username contains invalid characters",
        ));
    }
    
    Ok(s)
}

/// Validate an email address (basic check)
pub fn validate_email(s: &str) -> Result<&str, ValidationError> {
    if s.len() > 255 || !s.contains('@') || s.chars().any(|c| c.is_control()) {
        return Err(ValidationError::new("Invalid email address"));
    }
    
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_identifier_valid() {
        assert!(validate_identifier("user123").is_ok());
        assert!(validate_identifier("test_user").is_ok());
    }

    #[test]
    fn test_validate_identifier_too_long() {
        let long_str = "a".repeat(256);
        assert!(validate_identifier(&long_str).is_err());
    }

    #[test]
    fn test_validate_identifier_null_byte() {
        assert!(validate_identifier("test\0user").is_err());
    }

    #[test]
    fn test_validate_username_valid() {
        assert!(validate_username("john_doe").is_ok());
    }

    #[test]
    fn test_validate_username_empty() {
        assert!(validate_username("").is_err());
    }

    #[test]
    fn test_validate_username_control_chars() {
        assert!(validate_username("test\nuser").is_err());
    }

    #[test]
    fn test_validate_email_valid() {
        assert!(validate_email("test@example.com").is_ok());
    }

    #[test]
    fn test_validate_email_invalid() {
        assert!(validate_email("not_an_email").is_err());
        assert!(validate_email("test\n@example.com").is_err());
    }
}
