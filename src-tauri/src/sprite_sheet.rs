use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::png::PngEncoder, ColorType, GrayAlphaImage, ImageEncoder, LumaA};

use crate::error::{AppError, AppResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteLayout {
    pub frames: u32,
    pub rows: u32,
    pub cols: u32,
}

impl SpriteLayout {
    pub fn for_frames(frames: u32) -> AppResult<Self> {
        if frames == 0 {
            return Err(AppError::msg("Frames must be a positive whole number."));
        }
        // Start with the most compact rectangle. Among equally compact layouts,
        // prefer fewer unused cells, keeping the sheet at most twice as wide as tall.
        let cols = (f64::from(frames).sqrt().ceil()) as u32;
        let rows = frames.div_ceil(cols);
        let mut layout = Self { frames, rows, cols };
        for r in (1..rows).rev() {
            let c = frames.div_ceil(r);
            if c > 2 * r || c + r > cols + rows {
                break;
            }
            if u64::from(c) * u64::from(r) < layout.capacity() {
                layout.rows = r;
                layout.cols = c;
            }
        }
        Ok(layout)
    }

    pub fn from_saved_grid(rows: u32, cols: u32, frames: Option<u32>) -> AppResult<Self> {
        let capacity = u64::from(rows) * u64::from(cols);
        let count = frames.map(u64::from).unwrap_or(capacity);
        if count == 0 || count > capacity || count > u64::from(u32::MAX) {
            return Err(AppError::msg("Frame count must fit the sprite grid."));
        }
        Ok(Self {
            rows,
            cols,
            frames: count as u32,
        })
    }

    fn capacity(self) -> u64 {
        u64::from(self.cols) * u64::from(self.rows)
    }

    pub fn instructions(self) -> String {
        let Self { frames, rows, cols } = self;
        let mut text = format!("Frames: {frames} frames total\nLayout: {cols} columns x {rows} rows\nOrder: left-to-right, top-to-bottom. Put one frame in each of the first {frames} cells.");
        if u64::from(frames) < self.capacity() {
            let last_row = (frames - 1) / cols + 1;
            let last_col = (frames - 1) % cols + 1;
            text.push_str(&format!(" The final frame is in row {last_row}, column {last_col}. Leave every cell after it entirely transparent."));
        }
        text
    }

    pub fn guide_data_url(self, long_edge: u32) -> AppResult<String> {
        let ratio = f64::from(self.cols) / f64::from(self.rows);
        let (width, height) = if ratio >= 1.0 {
            (long_edge, (f64::from(long_edge) / ratio).round() as u32)
        } else {
            ((f64::from(long_edge) * ratio).round() as u32, long_edge)
        };
        let (width, height) = (width.max(256), height.max(256));
        let mut grid = GrayAlphaImage::new(width, height);
        let line = LumaA([0, 230]);
        let thickness = ((width.min(height) + 256) / 512).max(1);
        for col in 0..=self.cols.min(width) {
            let x = (u64::from(col) * u64::from(width) / u64::from(self.cols.min(width))) as u32;
            for x in x.min(width - thickness)..(x + thickness).min(width) {
                for y in 0..height {
                    grid.put_pixel(x, y, line);
                }
            }
        }
        for row in 0..=self.rows.min(height) {
            let y = (u64::from(row) * u64::from(height) / u64::from(self.rows.min(height))) as u32;
            for y in y.min(height - thickness)..(y + thickness).min(height) {
                for x in 0..width {
                    grid.put_pixel(x, y, line);
                }
            }
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(grid.as_raw(), width, height, ColorType::La8)?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_requested_frames_into_a_grid() {
        for (n, rows, cols) in [(1, 1, 1), (7, 2, 4), (12, 3, 4), (16, 4, 4)] {
            assert_eq!(
                SpriteLayout::for_frames(n).unwrap(),
                SpriteLayout {
                    frames: n,
                    rows,
                    cols
                }
            );
        }
        assert!(SpriteLayout::for_frames(0).is_err());
    }

    #[test]
    fn keeps_existing_grids_and_infers_legacy_counts() {
        let strip = SpriteLayout::from_saved_grid(1, 12, None).unwrap();
        assert_eq!((strip.frames, strip.rows, strip.cols), (12, 1, 12));
        assert_eq!(
            SpriteLayout::from_saved_grid(2, 4, Some(7)).unwrap().frames,
            7
        );
        assert!(SpriteLayout::from_saved_grid(2, 4, Some(9)).is_err());
    }
}
