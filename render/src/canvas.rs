use crate::error::RenderError;
use std::path::Path;
use trellis_core::math::Color;

const BYTES_PER_PIXEL: usize = 4;
const OPAQUE_THRESHOLD: u8 = 0;

#[derive(Clone, Debug)]
pub struct PixelCanvas {
    m_width: u32,
    m_height: u32,
    m_pixels: Vec<[u8; 4]>,
}

impl PixelCanvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { m_width: width, m_height: height, m_pixels: vec![[0, 0, 0, 0]; (width * height) as usize] }
    }

    pub(crate) fn fromRgba(width: u32, height: u32, bytes: &[u8]) -> Result<Self, RenderError> {
        let expected: usize = (width * height) as usize * BYTES_PER_PIXEL;
        if bytes.len() != expected {
            return Err(RenderError::Image(format!("expected {expected} bytes, got {}", bytes.len())));
        }

        let pixels: Vec<[u8; 4]> = bytes.as_chunks::<BYTES_PER_PIXEL>().0.to_vec();
        Ok(Self { m_width: width, m_height: height, m_pixels: pixels })
    }

    pub fn loadPng(path: &Path) -> Result<Self, RenderError> {
        let image: image::RgbaImage =
            image::open(path).map_err(|error| RenderError::Image(format!("{}: {error}", path.display())))?.to_rgba8();
        Self::fromRgba(image.width(), image.height(), image.as_raw())
    }

    pub fn decodePng(bytes: &[u8], label: &str) -> Result<Self, RenderError> {
        let image: image::RgbaImage = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|error| RenderError::Image(format!("{label}: {error}")))?
            .to_rgba8();
        Self::fromRgba(image.width(), image.height(), image.as_raw())
    }

    pub fn savePng(&self, path: &Path) -> Result<(), RenderError> {
        image::save_buffer(path, self.asBytes(), self.m_width, self.m_height, image::ExtendedColorType::Rgba8)
            .map_err(|error| RenderError::Image(format!("{}: {error}", path.display())))
    }

    pub fn width(&self) -> u32 { self.m_width }

    pub fn height(&self) -> u32 { self.m_height }

    pub(crate) fn asBytes(&self) -> &[u8] { self.m_pixels.as_flattened() }

    pub(crate) fn fits(&self, x: u32, y: u32, width: u32, height: u32) -> bool {
        x + width <= self.m_width && y + height <= self.m_height
    }

    // one row of pixels from x and the caller keeps it inside the canvas through fits
    pub(crate) fn span(&self, x: u32, y: u32, width: u32) -> &[[u8; 4]] {
        let start: usize = (y * self.m_width + x) as usize;
        &self.m_pixels[start..start + width as usize]
    }

    fn spanMut(&mut self, x: u32, y: u32, width: u32) -> &mut [[u8; 4]] {
        let start: usize = (y * self.m_width + x) as usize;
        &mut self.m_pixels[start..start + width as usize]
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.m_width as i32 || y >= self.m_height as i32 {
            return None;
        }

        Some(y as usize * self.m_width as usize + x as usize)
    }

    pub fn get(&self, x: i32, y: i32) -> [u8; 4] { self.index(x, y).map_or([0, 0, 0, 0], |index| self.m_pixels[index]) }

    pub fn setRaw(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if let Some(index) = self.index(x, y) {
            self.m_pixels[index] = rgba;
        }
    }

    pub fn set(&mut self, x: i32, y: i32, color: Color) { self.setRaw(x, y, color.toRgba8()); }

    fn blend(&mut self, x: i32, y: i32, color: Color) {
        let Some(index) = self.index(x, y) else {
            return;
        };

        let source: [u8; 4] = color.toRgba8();
        let destination: [u8; 4] = self.m_pixels[index];
        let sourceAlpha: f32 = f32::from(source[3]) / 255.0;
        let destinationAlpha: f32 = f32::from(destination[3]) / 255.0;
        let outAlpha: f32 = sourceAlpha + destinationAlpha * (1.0 - sourceAlpha);
        if outAlpha <= 0.0 {
            self.m_pixels[index] = [0, 0, 0, 0];
            return;
        }

        let mut out: [u8; 4] = [0, 0, 0, (outAlpha * 255.0).round() as u8];
        for channel in 0..3 {
            let mixed: f32 = (f32::from(source[channel]) * sourceAlpha
                + f32::from(destination[channel]) * destinationAlpha * (1.0 - sourceAlpha))
                / outAlpha;
            out[channel] = mixed.round().clamp(0.0, 255.0) as u8;
        }
        self.m_pixels[index] = out;
    }

    pub fn fill(&mut self, color: Color) {
        let rgba: [u8; 4] = color.toRgba8();
        self.m_pixels.fill(rgba);
    }

    pub fn fillRect(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        for row in y..y + height {
            for column in x..x + width {
                self.blend(column, row, color);
            }
        }
    }

    pub fn strokeRect(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        self.fillRect(x, y, width, 1, color);
        self.fillRect(x, y + height - 1, width, 1, color);
        self.fillRect(x, y + 1, 1, height - 2, color);
        self.fillRect(x + width - 1, y + 1, 1, height - 2, color);
    }

    pub fn fillEllipse(&mut self, centerX: f32, centerY: f32, radiusX: f32, radiusY: f32, color: Color) {
        if radiusX <= 0.0 || radiusY <= 0.0 {
            return;
        }

        let minX: i32 = (centerX - radiusX).floor() as i32;
        let maxX: i32 = (centerX + radiusX).ceil() as i32;
        let minY: i32 = (centerY - radiusY).floor() as i32;
        let maxY: i32 = (centerY + radiusY).ceil() as i32;
        for y in minY..=maxY {
            for x in minX..=maxX {
                let dx: f32 = (x as f32 + 0.5 - centerX) / radiusX;
                let dy: f32 = (y as f32 + 0.5 - centerY) / radiusY;
                if dx * dx + dy * dy <= 1.0 {
                    self.blend(x, y, color);
                }
            }
        }
    }

    pub fn fillCircle(&mut self, centerX: f32, centerY: f32, radius: f32, color: Color) {
        self.fillEllipse(centerX, centerY, radius, radius, color);
    }

    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), color: Color) {
        let (mut x, mut y): (i32, i32) = from;
        let dx: i32 = (to.0 - x).abs();
        let dy: i32 = -(to.1 - y).abs();
        let stepX: i32 = if x < to.0 { 1 } else { -1 };
        let stepY: i32 = if y < to.1 { 1 } else { -1 };
        let mut error: i32 = dx + dy;
        loop {
            self.blend(x, y, color);
            if x == to.0 && y == to.1 {
                break;
            }

            let doubled: i32 = error * 2;
            if doubled >= dy {
                error += dy;
                x += stepX;
            }
            if doubled <= dx {
                error += dx;
                y += stepY;
            }
        }
    }

    pub fn blit(&mut self, source: &Self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && self.fits(x as u32, y as u32, source.m_width, source.m_height) {
            for row in 0..source.m_height {
                let from: &[[u8; 4]] = source.span(0, row, source.m_width);
                let to: &mut [[u8; 4]] = self.spanMut(x as u32, y as u32 + row, source.m_width);
                for (target, rgba) in to.iter_mut().zip(from) {
                    if rgba[3] > OPAQUE_THRESHOLD {
                        *target = *rgba;
                    }
                }
            }
            return;
        }

        for row in 0..source.m_height as i32 {
            for column in 0..source.m_width as i32 {
                let rgba: [u8; 4] = source.get(column, row);
                if rgba[3] > OPAQUE_THRESHOLD {
                    self.setRaw(x + column, y + row, rgba);
                }
            }
        }
    }

    pub fn outline(&mut self, color: Color) {
        let snapshot: Self = self.clone();
        const NEIGHBORS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for y in 0..self.m_height as i32 {
            for x in 0..self.m_width as i32 {
                if snapshot.get(x, y)[3] > OPAQUE_THRESHOLD {
                    continue;
                }

                let touchesOpaque: bool =
                    NEIGHBORS.iter().any(|(dx, dy)| snapshot.get(x + dx, y + dy)[3] > OPAQUE_THRESHOLD);
                if touchesOpaque {
                    self.set(x, y, color);
                }
            }
        }
    }

    pub fn region(&self, x: i32, y: i32, width: u32, height: u32) -> Self {
        let mut part: Self = Self::new(width, height);
        for row in 0..height as i32 {
            for column in 0..width as i32 {
                part.setRaw(column, row, self.get(x + column, y + row));
            }
        }
        part
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blendOverTransparentKeepsSource() {
        let mut canvas: PixelCanvas = PixelCanvas::new(2, 2);
        canvas.blend(0, 0, Color::hex(0x804020));

        assert_eq!(canvas.get(0, 0), [0x80, 0x40, 0x20, 0xFF]);
    }

    #[test]
    fn outlineSurroundsPixel() {
        let mut canvas: PixelCanvas = PixelCanvas::new(3, 3);
        canvas.set(1, 1, Color::WHITE);
        canvas.outline(Color::BLACK);

        assert_eq!(canvas.get(0, 1), [0, 0, 0, 255]);
        assert_eq!(canvas.get(0, 0), [0, 0, 0, 0]);
    }
}
