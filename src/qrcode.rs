#![allow(dead_code)]

use qrcode::{QrCode, render::svg};
use qrcode::types::QrError;
use image::{ImageBuffer, Luma};
use std::io::Cursor;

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

/// Generate QR code as PNG bytes
pub fn generate_qr_png(data: &str, size: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let code = QrCode::new(data.as_bytes())?;
    
    // Calculate the module size (each QR module's pixel size)
    let qr_size = code.width();
    let module_size = (size / qr_size as u32).max(1);
    let actual_size = qr_size as u32 * module_size;
    
    // Create image buffer
    let mut img = ImageBuffer::new(actual_size, actual_size);
    
    // Render QR code to image
    for y in 0..qr_size {
        for x in 0..qr_size {
            let color = if code[(x, y)] == qrcode::Color::Dark {
                Luma([0u8]) // Black
            } else {
                Luma([255u8]) // White
            };
            
            // Fill the module with the appropriate color
            for dy in 0..module_size {
                for dx in 0..module_size {
                    let px = x as u32 * module_size + dx;
                    let py = y as u32 * module_size + dy;
                    if px < actual_size && py < actual_size {
                        img.put_pixel(px, py, color);
                    }
                }
            }
        }
    }
    
    // Encode to PNG
    let mut buffer = Cursor::new(Vec::new());
    img.write_to(&mut buffer, image::ImageFormat::Png)?;
    Ok(buffer.into_inner())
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
    
    #[test]
    fn test_generate_qr_png() {
        let result = generate_qr_png("https://example.com/join/test123", 300);
        assert!(result.is_ok());
        let png = result.unwrap();
        // PNG files start with the PNG magic number
        assert!(png.len() > 8);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]); // PNG header
    }
}
