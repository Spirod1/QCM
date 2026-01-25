use qrcode::{QrCode, render::svg};
use qrcode::types::QrError;

/// Generate QR code as SVG string
pub fn generate_qr_svg(data: &str, size: u32) -> Result<String, QrError> {
    let code = QrCode::new(data.as_bytes())?;
    let svg = code.render()
        .min_dimensions(size, size)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Ok(svg)
}

/// Generate QR code as SVG with custom colors
pub fn generate_qr_svg_custom(
    data: &str, 
    size: u32,
    dark_color: &str,
    light_color: &str
) -> Result<String, QrError> {
    let code = QrCode::new(data.as_bytes())?;
    let svg = code.render()
        .min_dimensions(size, size)
        .dark_color(svg::Color(dark_color))
        .light_color(svg::Color(light_color))
        .build();
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_qr_svg() {
        let result = generate_qr_svg("https://example.com/join/test123", 200);
        assert!(result.is_ok());
        let svg = result.unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn test_generate_qr_svg_custom_colors() {
        let result = generate_qr_svg_custom(
            "https://example.com",
            200,
            "#0000FF",
            "#FFFF00"
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_empty_data() {
        let result = generate_qr_svg("", 200);
        assert!(result.is_ok());
    }
}
