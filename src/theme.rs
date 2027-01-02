//! Avatar art for the settings window. Colours come from bread-ui's theme.

#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A 40x40 circular avatar tile matching Users.svelte:164 `.av`:
/// 135deg linear gradient from the live accent to #6f5fd0, with a 20px
/// radius alpha mask. Generated as an Image because the software renderer
/// draws gradient Rectangle fills without border-radius.
pub fn avatar_image(accent: Rgba) -> slint::Image {
    const SIZE: u32 = 40;
    let pixels = avatar_pixels(accent, SIZE);
    let buffer =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, SIZE, SIZE);
    slint::Image::from_rgba8_premultiplied(buffer)
}

fn avatar_pixels(accent: Rgba, size: u32) -> Vec<u8> {
    let end = Rgba {
        r: 0x6f,
        g: 0x5f,
        b: 0xd0,
    };
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let radius = size as f32 / 2.0;
    const SAMPLES: u32 = 4;
    for y in 0..size {
        for x in 0..size {
            let mut red = 0.0f32;
            let mut green = 0.0f32;
            let mut blue = 0.0f32;
            let mut inside = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    let dx = px - radius;
                    let dy = py - radius;
                    if dx * dx + dy * dy <= radius * radius {
                        // CSS 135deg on a square: top-left 0 -> bottom-right 1.
                        let t = ((px + py) / (2.0 * size as f32)).clamp(0.0, 1.0);
                        red += accent.r as f32 + (end.r as f32 - accent.r as f32) * t;
                        green += accent.g as f32 + (end.g as f32 - accent.g as f32) * t;
                        blue += accent.b as f32 + (end.b as f32 - accent.b as f32) * t;
                        inside += 1;
                    }
                }
            }
            if inside == 0 {
                continue;
            }
            let cover = inside as f32 / (SAMPLES * SAMPLES) as f32;
            let count = inside as f32;
            let index = ((y * size + x) * 4) as usize;
            // Slint expects premultiplied RGBA for from_rgba8_premultiplied.
            pixels[index] = ((red / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 1] = ((green / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 2] = ((blue / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 3] = (cover * 255.0).round() as u8;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_image_is_a_circular_accent_gradient() {
        let accent = Rgba {
            r: 0xea,
            g: 0xb6,
            b: 0x72,
        };
        let pixels = avatar_pixels(accent, 40);
        let px = |x: usize, y: usize| {
            let i = (y * 40 + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        // Circle mask: transparent corners, opaque interior.
        assert_eq!(px(0, 0)[3], 0);
        assert_eq!(px(39, 0)[3], 0);
        assert_eq!(px(0, 39)[3], 0);
        assert_eq!(px(39, 39)[3], 0);
        assert_eq!(px(8, 8)[3], 255);
        // 135deg runs from the accent (warm) top-left to #6f5fd0 bottom-right.
        let near_start = px(8, 8);
        let near_end = px(31, 31);
        assert!(near_start[0] > near_end[0]);
        assert!(near_start[2] < near_end[2]);
        assert_eq!(px(20, 20)[3], 255);
        // Pixel 20's centre is at 20.5, so t = 41/80: a slightly past the
        // sRGB midpoint of accent #eab672 and #6f5fd0.
        let mid = px(20, 20);
        assert!((i32::from(mid[0]) - 171).abs() <= 1, "{mid:?}");
        assert!((i32::from(mid[1]) - 137).abs() <= 1, "{mid:?}");
        assert!((i32::from(mid[2]) - 162).abs() <= 1, "{mid:?}");
    }
}
