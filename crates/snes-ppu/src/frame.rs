//! Variable-width XRGB8888 framebuffer (256 + widescreen extra columns).

use alloc::vec::Vec;

use crate::{MAX_EXTRA, MAX_HEIGHT, WIDTH};

#[derive(Clone)]
pub struct Frame {
    pixels: Vec<u32>,
    width: usize,
    height: usize,
}

impl Default for Frame {
    fn default() -> Self {
        Self::new(WIDTH, 224)
    }
}

impl Frame {
    pub fn new(width: usize, height: usize) -> Self {
        let mut f = Self { pixels: Vec::new(), width: 0, height: 0 };
        f.resize(width, height);
        f
    }

    /// Resizes reusing the allocation (never grows beyond the maximum).
    pub fn resize(&mut self, width: usize, height: usize) {
        let width = width.clamp(1, WIDTH + 2 * MAX_EXTRA);
        let height = height.clamp(1, MAX_HEIGHT);
        if (width, height) != (self.width, self.height) || self.pixels.len() != width * height {
            self.pixels.clear();
            self.pixels.resize(width * height, 0);
            self.width = width;
            self.height = height;
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
    pub fn pixel(&self, x: usize, y: usize) -> u32 {
        self.pixels[y * self.width + x]
    }
    pub fn row(&self, y: usize) -> &[u32] {
        &self.pixels[y * self.width..(y + 1) * self.width]
    }

    /// Lines `[from, to)` as independent mutable slices.
    pub(crate) fn rows_range_mut(&mut self, from: usize, to: usize) -> &mut [u32] {
        let w = self.width;
        &mut self.pixels[from * w..to * w]
    }

    /// Little-endian BGRA8 bytes, ready for upload to the GPU.
    pub fn as_bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.pixels.iter().flat_map(|p| p.to_le_bytes())
    }

    /// Fills each line with `f(line, line_pixels)`, in parallel if the
    /// `parallel` feature is enabled.
    pub fn render_rows<F>(&mut self, f: F)
    where
        F: Fn(usize, &mut [u32]) + Sync + Send,
    {
        let w = self.width;
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            self.pixels.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| f(y, row));
        }
        #[cfg(not(feature = "parallel"))]
        for (y, row) in self.pixels.chunks_exact_mut(w).enumerate() {
            f(y, row);
        }
    }
}

impl core::fmt::Debug for Frame {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Frame({}x{})", self.width, self.height)
    }
}
