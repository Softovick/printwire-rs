use crate::{Error, Result};

/// Printable head width in dots.
pub const WIDTH: usize = 384;
/// Head resolution.
pub const DOTS_PER_MM: f32 = 8.0;

/// A packed page ready for the printer. Width is always 384 dots; narrower
/// paper is represented by white margins.
///
/// In 1bpp mode each row is 48 bytes and the leftmost pixel is bit 0. A set bit
/// is ink. In 4bpp mode each row is 192 bytes, two pixels per byte with the
/// left pixel in the high nibble; 0 is white and 15 is black.
#[derive(Clone, Debug)]
pub struct Bitmap {
    pub height: usize,
    pub gray: bool,
    pub data: Vec<u8>,
}

impl Bitmap {
    pub fn new(height: usize, gray: bool) -> Self {
        let row = if gray { WIDTH / 2 } else { WIDTH / 8 };
        Self {
            height,
            gray,
            data: vec![0; height * row],
        }
    }

    pub fn row_bytes(&self) -> usize {
        if self.gray {
            WIDTH / 2
        } else {
            WIDTH / 8
        }
    }

    /// Marks a black pixel in a 1bpp bitmap.
    pub fn set(&mut self, x: usize, y: usize) {
        if x >= WIDTH || y >= self.height || self.gray {
            return;
        }
        let row = self.row_bytes();
        self.data[y * row + x / 8] |= 1 << (x % 8);
    }

    /// Sets a 4bpp pixel; ink is 0 (white) to 15 (black).
    pub fn set_gray(&mut self, x: usize, y: usize, ink: u8) {
        if x >= WIDTH || y >= self.height || !self.gray {
            return;
        }
        let ink = ink.min(15);
        let row = self.row_bytes();
        let i = y * row + x / 2;
        if x % 2 == 0 {
            self.data[i] |= ink << 4;
        } else {
            self.data[i] |= ink;
        }
    }

    /// Adds n white rows.
    pub fn append_blank(&mut self, n: usize) {
        self.data.resize(self.data.len() + n * self.row_bytes(), 0);
        self.height += n;
    }

    /// Centers the bitmap vertically on a label. Errors if it is taller.
    pub fn center_label(&self, label_height: usize) -> Result<Self> {
        if self.height > label_height {
            return Err(Error::TooTall);
        }
        let mut out = Bitmap::new(label_height, self.gray);
        let y0 = (label_height - self.height) / 2;
        let row = out.row_bytes();
        out.data[y0 * row..y0 * row + self.data.len()].copy_from_slice(&self.data);
        Ok(out)
    }
}
