//! Unicode validation and attack prevention
//!
//! Defends against:
//! - Zero-width character attacks (invisible text)
//! - Bidirectional override attacks (text direction manipulation)
//! - Homograph attacks (confusable characters)
//! - Private use area characters

use std::fmt;

#[derive(Debug, Clone)]
pub enum ValidationError {
    /// Zero-width character found at position
    ZeroWidthChar(usize),
    /// Bidirectional override character found at position
    BidiOverride(usize, char),
    /// Confusable character found at position
    Confusable(usize, char),
    /// Private use area character found at position
    PrivateUse(usize),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::ZeroWidthChar(pos) => {
                write!(f, "Zero-width character at position {}", pos)
            }
            ValidationError::BidiOverride(pos, c) => {
                write!(
                    f,
                    "Bidirectional override character '{}' (U+{:04X}) at position {}",
                    c, *c as u32, pos
                )
            }
            ValidationError::Confusable(pos, c) => {
                write!(
                    f,
                    "Confusable character '{}' (U+{:04X}) at position {}",
                    c, *c as u32, pos
                )
            }
            ValidationError::PrivateUse(pos) => {
                write!(f, "Private use area character at position {}", pos)
            }
        }
    }
}

impl std::error::Error for ValidationError {}

/// Comprehensive Unicode validation
///
/// Checks for dangerous Unicode characters that could be used in attacks:
/// - Zero-width spaces (invisible text)
/// - Bidirectional overrides (text direction manipulation)
/// - Confusable characters (homograph attacks)
/// - Private use area characters
pub fn validate_unicode_safe(s: &str) -> Result<(), ValidationError> {
    for (i, c) in s.char_indices() {
        // Block zero-width characters (invisible text)
        if matches!(
            c,
            '\u{200B}' | // ZERO WIDTH SPACE
            '\u{200C}' | // ZERO WIDTH NON-JOINER
            '\u{200D}' | // ZERO WIDTH JOINER
            '\u{FEFF}' // ZERO WIDTH NO-BREAK SPACE (BOM)
        ) {
            return Err(ValidationError::ZeroWidthChar(i));
        }

        // Block bidirectional override (text direction attacks)
        if matches!(
            c,
            '\u{202A}' | // LEFT-TO-RIGHT EMBEDDING
            '\u{202B}' | // RIGHT-TO-LEFT EMBEDDING
            '\u{202C}' | // POP DIRECTIONAL FORMATTING
            '\u{202D}' | // LEFT-TO-RIGHT OVERRIDE
            '\u{202E}' | // RIGHT-TO-LEFT OVERRIDE
            '\u{2066}' | // LEFT-TO-RIGHT ISOLATE
            '\u{2067}' | // RIGHT-TO-LEFT ISOLATE
            '\u{2068}' | // FIRST STRONG ISOLATE
            '\u{2069}' // POP DIRECTIONAL ISOLATE
        ) {
            return Err(ValidationError::BidiOverride(i, c));
        }

        // Block common confusables (homograph attacks)
        if is_confusable(c) {
            return Err(ValidationError::Confusable(i, c));
        }

        // Block private use area
        if ('\u{E000}'..='\u{F8FF}').contains(&c)
            || ('\u{F0000}'..='\u{FFFFD}').contains(&c)
            || ('\u{100000}'..='\u{10FFFD}').contains(&c)
        {
            return Err(ValidationError::PrivateUse(i));
        }
    }
    Ok(())
}

/// Check if a character is commonly used in homograph attacks
///
/// Returns true for characters that look similar to ASCII but are from different scripts
fn is_confusable(c: char) -> bool {
    // Cyrillic confusables that look like Latin letters
    matches!(
        c,
        // Cyrillic that look like Latin lowercase
        '\u{0430}' | // Cyrillic а looks like Latin a
        '\u{0435}' | // Cyrillic е looks like Latin e
        '\u{043E}' | // Cyrillic о looks like Latin o
        '\u{0440}' | // Cyrillic р looks like Latin p
        '\u{0441}' | // Cyrillic с looks like Latin c
        '\u{0445}' | // Cyrillic х looks like Latin x
        '\u{0455}' | // Cyrillic ѕ looks like Latin s
        '\u{0456}' | // Cyrillic і looks like Latin i
        '\u{0458}' | // Cyrillic ј looks like Latin j
        // Cyrillic that look like Latin uppercase
        '\u{0410}' | // Cyrillic А looks like Latin A
        '\u{0412}' | // Cyrillic В looks like Latin B
        '\u{0415}' | // Cyrillic Е looks like Latin E
        '\u{041A}' | // Cyrillic К looks like Latin K
        '\u{041C}' | // Cyrillic М looks like Latin M
        '\u{041D}' | // Cyrillic Н looks like Latin H
        '\u{041E}' | // Cyrillic О looks like Latin O
        '\u{0420}' | // Cyrillic Р looks like Latin P
        '\u{0421}' | // Cyrillic С looks like Latin C
        '\u{0422}' | // Cyrillic Т looks like Latin T
        '\u{0425}' | // Cyrillic Х looks like Latin X
        '\u{0405}' // Cyrillic Ѕ looks like Latin S
    )
}

/// Quick check if text is safe (ASCII + common safe Unicode)
///
/// Returns true if the text contains only:
/// - ASCII printable characters
/// - Common safe Unicode (basic Latin supplement, spaces)
pub fn is_safe_text(s: &str) -> bool {
    s.chars().all(|c| {
        // Allow ASCII printable + tab/newline
        if c.is_ascii() {
            return c.is_ascii_graphic() || c == ' ' || c == '\t' || c == '\n' || c == '\r';
        }

        // Allow common safe Unicode ranges
        // Latin-1 Supplement (but not control chars)
        if ('\u{00A0}'..='\u{00FF}').contains(&c) {
            return true;
        }

        // Block everything else for maximum safety
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_ascii() {
        assert!(validate_unicode_safe("Hello, World!").is_ok());
        assert!(validate_unicode_safe("test@example.com").is_ok());
        assert!(validate_unicode_safe("Password123!").is_ok());
    }

    #[test]
    fn test_zero_width_rejection() {
        // ZERO WIDTH SPACE
        assert!(validate_unicode_safe("hello\u{200B}world").is_err());
        // ZERO WIDTH NON-JOINER
        assert!(validate_unicode_safe("test\u{200C}ing").is_err());
    }

    #[test]
    fn test_bidi_override_rejection() {
        // LEFT-TO-RIGHT OVERRIDE
        assert!(validate_unicode_safe("hello\u{202D}world").is_err());
        // RIGHT-TO-LEFT OVERRIDE
        assert!(validate_unicode_safe("test\u{202E}ing").is_err());
    }

    #[test]
    fn test_confusable_rejection() {
        // Cyrillic 'а' (U+0430) looks like Latin 'a'
        assert!(validate_unicode_safe("hеllo").is_err()); // е is Cyrillic
                                                          // Cyrillic 'о' looks like Latin 'o'
        assert!(validate_unicode_safe("gооgle").is_err()); // о is Cyrillic
    }

    #[test]
    fn test_private_use_rejection() {
        // Private use area
        assert!(validate_unicode_safe("test\u{E000}data").is_err());
        assert!(validate_unicode_safe("hello\u{F8FF}").is_err());
    }

    #[test]
    fn test_is_safe_text() {
        assert!(is_safe_text("Hello, World!"));
        assert!(is_safe_text("user@example.com"));
        assert!(is_safe_text("Test 123"));

        // Reject zero-width
        assert!(!is_safe_text("hello\u{200B}world"));

        // Reject Cyrillic
        assert!(!is_safe_text("привет"));
    }
}
