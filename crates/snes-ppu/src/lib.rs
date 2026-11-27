//! SNES PPU — safe port of `snes/ppu.c` from snesrev/sm (the "new"
//! renderer, the C port's default: modes 1 and 7, the only ones the game uses).
//!
//! # Parallelism without `unsafe` or locks
//! On hardware each scanline is drawn mid-line, with the values the
//! registers hold at that instant (HDMA changes scroll, windows and colors
//! line by line). Here:
//!
//! 1. [`Ppu::run_line`] only **copies** the registers ([`Regs`], `Copy`) for
//!    the line — negligible cost.
//! 2. Pending lines are rendered in batches by [`render::render_line`],
//!    a pure function over `&VideoMem` + `&Regs` that writes only to its own slice
//!    of the output. With the `parallel` feature, the batch is split across cores.
//! 3. If the game is about to write VRAM/CGRAM/OAM mid-frame, the pending
//!    batch is rendered before the write. The result is identical to
//!    rendering line by line.
//!
//! # Widescreen
//! [`Ppu::set_extra_columns`] adds up to [`MAX_EXTRA`] columns on each side.
//! BG3 (the HUD) stays limited to the central 256 pixels. With 0 (the default) the
//! output is identical to the original.
#![cfg_attr(not(feature = "parallel"), no_std)]
extern crate alloc;

mod frame;
mod regs;
mod render;
mod window;

use alloc::boxed::Box;
use alloc::vec::Vec;

pub use frame::Frame;
pub use regs::{BgLayer, Io, Regs};

pub const WIDTH: usize = 256;
pub const MAX_HEIGHT: usize = 240;
/// Maximum extra columns per side. Above 96 the 9-bit sprite X
/// becomes ambiguous between the left and right edges.
pub const MAX_EXTRA: usize = 96;
/// Visible lines without overscan.
pub const VISIBLE_LINES: usize = 224;

/// Video memory: VRAM (64 KiB), CGRAM (palette) and OAM (sprites).
#[derive(Clone)]
pub struct VideoMem {
    pub vram: [u16; 0x8000],
    pub cgram: [u16; 0x100],
    pub oam: [u16; 0x100],
    pub high_oam: [u8; 0x20],
}

impl Default for VideoMem {
    fn default() -> Self {
        Self { vram: [0; 0x8000], cgram: [0; 0x100], oam: [0; 0x100], high_oam: [0; 0x20] }
    }
}

#[derive(Clone)]
pub struct Ppu {
    mem: Box<VideoMem>,
    pub regs: Regs,
    pub io: Io,
    extra: u8,
    /// Registers copied per line; `lines[i]` = line `i + 1`.
    lines: Vec<Regs>,
    /// Lines already executed (`run_line`) but not drawn yet: `rendered..latched`.
    rendered: usize,
    latched: usize,
    frame: Frame,
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    pub fn new() -> Self {
        let io = Io { vram_increment: 1, ..Io::default() };
        Self {
            mem: Box::default(),
            regs: Regs::default(),
            io,
            extra: 0,
            lines: alloc::vec![Regs::default(); MAX_HEIGHT],
            rendered: 0,
            latched: 0,
            frame: Frame::new(WIDTH, VISIBLE_LINES),
        }
    }

    /// Equivalent to `ppu_reset`: clears everything except the widescreen setting.
    pub fn reset(&mut self) {
        let extra = self.extra;
        let frame = core::mem::take(&mut self.frame);
        *self = Self::new();
        self.frame = frame;
        self.set_extra_columns(extra);
    }

    pub fn mem(&self) -> &VideoMem {
        &self.mem
    }

    /// Direct access to video memory (DMA, save states). Draws the pending
    /// lines first, so the past is not changed.
    pub fn mem_mut(&mut self) -> &mut VideoMem {
        self.flush();
        &mut self.mem
    }

    /// Extra columns on each side (widescreen). Limited to [`MAX_EXTRA`].
    pub fn set_extra_columns(&mut self, n: u8) {
        self.extra = n.min(MAX_EXTRA as u8);
        self.regs.extra_left_cur = self.extra;
        self.regs.extra_right_cur = self.extra;
    }
    pub fn extra_columns(&self) -> u8 {
        self.extra
    }
    /// How many extra columns the game wants this frame (≤ configured). The rest
    /// stays black — useful in narrow rooms and scenes that don't support widescreen.
    pub fn set_extra_current(&mut self, left: u8, right: u8) {
        self.regs.extra_left_cur = left.min(self.extra);
        self.regs.extra_right_cur = right.min(self.extra);
    }

    pub fn output_width(&self) -> usize {
        WIDTH + 2 * self.extra as usize
    }

    // ---------------------------------------------------------------- frame

    /// Line 0 (pre-render): starts a new frame.
    pub fn begin_frame(&mut self) {
        self.io.range_over = false;
        self.io.time_over = false;
        self.regs.even_frame = !self.regs.even_frame;
        let height = if self.regs.overscan { MAX_HEIGHT - 1 } else { VISIBLE_LINES };
        self.frame.resize(self.output_width(), height);
        self.rendered = 0;
        self.latched = 0;
    }

    /// "Executes" visible line `line` (1..=239) with the current registers.
    pub fn run_line(&mut self, line: usize) {
        if line == 0 || line > self.frame.height() {
            return;
        }
        // Skipped lines (should not happen) are drawn with the current state.
        let mut regs = self.regs;
        regs.oam_adr = self.io.oam_adr;
        while self.latched < line {
            self.lines[self.latched] = regs;
            self.latched += 1;
        }
    }

    /// Ends the frame and returns the finished image.
    pub fn end_frame(&mut self) -> &Frame {
        self.flush();
        &self.frame
    }

    /// Current image (complete after [`Ppu::end_frame`]/[`Ppu::flush`]).
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Swaps the internal framebuffer for another one (to hand to another thread without copying).
    pub fn swap_frame(&mut self, other: Frame) -> Frame {
        self.flush();
        core::mem::replace(&mut self.frame, other)
    }

    /// Draws the pending lines.
    pub fn flush(&mut self) {
        let (from, to) = (self.rendered, self.latched);
        if from >= to {
            return;
        }
        let extra = self.extra as usize;
        let width = self.frame.width();
        let mem: &VideoMem = &self.mem;
        let lines = &self.lines[from..to];
        let out = self.frame.rows_range_mut(from, to);

        #[cfg(feature = "parallel")]
        let flags = {
            use rayon::prelude::*;
            out.par_chunks_exact_mut(width)
                .zip(lines.par_iter())
                .enumerate()
                .map(|(i, (row, regs))| render::render_line(mem, regs, (from + i + 1) as u32, extra, row))
                .reduce(Default::default, |a, b| a | b)
        };
        #[cfg(not(feature = "parallel"))]
        let flags = out
            .chunks_exact_mut(width)
            .zip(lines)
            .enumerate()
            .map(|(i, (row, regs))| render::render_line(mem, regs, (from + i + 1) as u32, extra, row))
            .fold(render::LineFlags::default(), |a, b| a | b);

        self.io.range_over |= flags.range_over;
        self.io.time_over |= flags.time_over;
        self.rendered = to;
    }

    /// Start of vblank (`ppu_handleVblank`).
    pub fn handle_vblank(&mut self) {
        if !self.regs.forced_blank {
            self.io.oam_adr = self.io.oam_adr_written;
            self.io.oam_in_high = self.io.oam_in_high_written;
            self.io.oam_second_write = false;
        }
        self.io.frame_interlace = self.regs.interlace;
    }

    /// Called on line 225 (`ppu_checkOverscan`).
    pub fn check_overscan(&mut self) -> bool {
        self.io.frame_overscan = self.regs.overscan;
        self.io.frame_overscan
    }

    // ------------------------------------------------------------ registers

    fn vram_remap(&self) -> u16 {
        let adr = self.io.vram_pointer;
        match self.io.vram_remap_mode {
            1 => (adr & 0xFF00) | ((adr & 0xE0) >> 5) | ((adr & 0x1F) << 3),
            2 => (adr & 0xFE00) | ((adr & 0x1C0) >> 6) | ((adr & 0x3F) << 3),
            3 => (adr & 0xFC00) | ((adr & 0x380) >> 7) | ((adr & 0x7F) << 3),
            _ => adr,
        }
    }

    /// Read from $21xx. `open_bus` = last value on the CPU bus;
    /// `hv` = beam position (for the $2137 latch).
    pub fn read(&mut self, adr: u8, open_bus: u8, hv: (u16, u16)) -> u8 {
        let io = &mut self.io;
        match adr {
            0x04..=0x06 | 0x08..=0x0A | 0x14..=0x16 | 0x18..=0x1A | 0x24..=0x26 | 0x28..=0x2A => io.ppu1_open_bus,
            0x34..=0x36 => {
                let m = &self.regs.m7_matrix;
                let result = m[0] as i32 * (m[1] >> 8) as i32;
                io.ppu1_open_bus = (result >> (8 * (adr - 0x34))) as u8;
                io.ppu1_open_bus
            }
            0x37 => {
                io.h_count = hv.0 / 4;
                io.v_count = hv.1;
                io.counters_latched = true;
                open_bus
            }
            0x38 => {
                let ret;
                if io.oam_in_high {
                    ret = self.mem.high_oam[(((io.oam_adr & 0xF) << 1) | io.oam_second_write as u8) as usize];
                    if io.oam_second_write {
                        io.oam_adr = io.oam_adr.wrapping_add(1);
                        if io.oam_adr == 0 {
                            io.oam_in_high = false;
                        }
                    }
                } else if !io.oam_second_write {
                    ret = self.mem.oam[io.oam_adr as usize] as u8;
                } else {
                    ret = (self.mem.oam[io.oam_adr as usize] >> 8) as u8;
                    io.oam_adr = io.oam_adr.wrapping_add(1);
                    if io.oam_adr == 0 {
                        io.oam_in_high = true;
                    }
                }
                io.oam_second_write = !io.oam_second_write;
                io.ppu1_open_bus = ret;
                ret
            }
            0x39 | 0x3A => {
                let high = adr == 0x3A;
                let val = io.vram_read_buffer;
                if io.vram_increment_on_high == high {
                    let a = self.vram_remap() as usize & 0x7FFF;
                    self.io.vram_read_buffer = self.mem.vram[a];
                    self.io.vram_pointer = self.io.vram_pointer.wrapping_add(self.io.vram_increment);
                }
                let b = if high { (val >> 8) as u8 } else { val as u8 };
                self.io.ppu1_open_bus = b;
                b
            }
            0x3B => {
                let ret = if !io.cgram_second_write {
                    self.mem.cgram[io.cgram_pointer as usize] as u8
                } else {
                    let v = ((self.mem.cgram[io.cgram_pointer as usize] >> 8) & 0x7F) as u8 | (io.ppu2_open_bus & 0x80);
                    io.cgram_pointer = io.cgram_pointer.wrapping_add(1);
                    v
                };
                io.cgram_second_write = !io.cgram_second_write;
                io.ppu2_open_bus = ret;
                ret
            }
            0x3C | 0x3D => {
                let (count, second) = if adr == 0x3C {
                    (io.h_count, &mut io.h_count_second)
                } else {
                    (io.v_count, &mut io.v_count_second)
                };
                let val = if *second { ((count >> 8) & 1) as u8 | (io.ppu2_open_bus & 0xFE) } else { count as u8 };
                *second = !*second;
                io.ppu2_open_bus = val;
                val
            }
            0x3E => {
                let val = 0x1 | (io.ppu1_open_bus & 0x10) | (io.range_over as u8) << 6 | (io.time_over as u8) << 7;
                io.ppu1_open_bus = val;
                val
            }
            0x3F => {
                let val = 0x3
                    | (io.ppu2_open_bus & 0x20)
                    | (io.counters_latched as u8) << 6
                    | (self.regs.even_frame as u8) << 7;
                io.counters_latched = false;
                io.h_count_second = false;
                io.v_count_second = false;
                io.ppu2_open_bus = val;
                val
            }
            _ => open_bus,
        }
    }

    /// Write to $21xx (`adr` = low byte, 0x00..=0x3F).
    pub fn write(&mut self, adr: u8, val: u8) {
        // Video memory writes mid-frame: draw what is pending first.
        if matches!(adr, 0x04 | 0x18 | 0x19 | 0x22) {
            self.flush();
        }
        let (r, io) = (&mut self.regs, &mut self.io);
        let bit = |n: u8| val & (1 << n) != 0;
        match adr {
            0x00 => {
                r.brightness = val & 0xF;
                r.forced_blank = bit(7);
            }
            0x01 => {
                r.obj_size = val >> 5;
                r.obj_tile_adr1 = ((val & 7) as u16) << 13;
                r.obj_tile_adr2 = r.obj_tile_adr1.wrapping_add((((val & 0x18) as u16) + 8) << 9);
            }
            0x02 => {
                io.oam_adr = val;
                io.oam_adr_written = val;
                io.oam_in_high = io.oam_in_high_written;
                io.oam_second_write = false;
            }
            0x03 => {
                r.obj_priority = bit(7);
                io.oam_in_high = bit(0);
                io.oam_in_high_written = io.oam_in_high;
                io.oam_adr = io.oam_adr_written;
                io.oam_second_write = false;
            }
            0x04 => {
                if io.oam_in_high {
                    self.mem.high_oam[(((io.oam_adr & 0xF) << 1) | io.oam_second_write as u8) as usize] = val;
                    if io.oam_second_write {
                        io.oam_adr = io.oam_adr.wrapping_add(1);
                        if io.oam_adr == 0 {
                            io.oam_in_high = false;
                        }
                    }
                } else if !io.oam_second_write {
                    io.oam_buffer = val;
                } else {
                    self.mem.oam[io.oam_adr as usize] = (val as u16) << 8 | io.oam_buffer as u16;
                    io.oam_adr = io.oam_adr.wrapping_add(1);
                    if io.oam_adr == 0 {
                        io.oam_in_high = true;
                    }
                }
                io.oam_second_write = !io.oam_second_write;
            }
            0x05 => {
                r.mode = val & 7;
                r.bg3_priority = bit(3);
                for (i, bg) in r.bg.iter_mut().enumerate() {
                    bg.big_tiles = bit(4 + i as u8);
                }
            }
            0x06 => {
                for (i, bg) in r.bg.iter_mut().enumerate() {
                    bg.mosaic_enabled = bit(i as u8);
                }
                r.mosaic_size = (val >> 4) + 1;
            }
            0x07..=0x0A => {
                let bg = &mut r.bg[(adr - 7) as usize];
                bg.tilemap_wider = bit(0);
                bg.tilemap_higher = bit(1);
                bg.tilemap_adr = ((val & 0xFC) as u16) << 8;
            }
            0x0B => {
                r.bg[0].tile_adr = ((val & 0xF) as u16) << 12;
                r.bg[1].tile_adr = ((val & 0xF0) as u16) << 8;
            }
            0x0C => {
                r.bg[2].tile_adr = ((val & 0xF) as u16) << 12;
                r.bg[3].tile_adr = ((val & 0xF0) as u16) << 8;
            }
            0x0D | 0x0F | 0x11 | 0x13 => {
                if adr == 0x0D {
                    r.m7_matrix[6] = (((val as u16) << 8 | io.m7_prev as u16) & 0x1FFF) as i16;
                    io.m7_prev = val;
                }
                r.bg[((adr - 0xD) / 2) as usize].h_scroll =
                    ((val as u16) << 8 | (io.scroll_prev & 0xF8) as u16 | (io.scroll_prev2 & 7) as u16) & 0x3FF;
                io.scroll_prev = val;
                io.scroll_prev2 = val;
            }
            0x0E | 0x10 | 0x12 | 0x14 => {
                if adr == 0x0E {
                    r.m7_matrix[7] = (((val as u16) << 8 | io.m7_prev as u16) & 0x1FFF) as i16;
                    io.m7_prev = val;
                }
                r.bg[((adr - 0xE) / 2) as usize].v_scroll = ((val as u16) << 8 | io.scroll_prev as u16) & 0x3FF;
                io.scroll_prev = val;
            }
            0x15 => {
                io.vram_increment = match val & 3 {
                    0 => 1,
                    1 => 32,
                    _ => 128,
                };
                io.vram_remap_mode = (val & 0xC) >> 2;
                io.vram_increment_on_high = bit(7);
            }
            0x16 | 0x17 => {
                io.vram_pointer = if adr == 0x16 {
                    (io.vram_pointer & 0xFF00) | val as u16
                } else {
                    (io.vram_pointer & 0x00FF) | (val as u16) << 8
                };
                let a = self.vram_remap() as usize & 0x7FFF;
                self.io.vram_read_buffer = self.mem.vram[a];
            }
            0x18 | 0x19 => {
                let high = adr == 0x19;
                let a = self.vram_remap() as usize & 0x7FFF;
                let w = &mut self.mem.vram[a];
                *w = if high { (*w & 0x00FF) | (val as u16) << 8 } else { (*w & 0xFF00) | val as u16 };
                if self.io.vram_increment_on_high == high {
                    self.io.vram_pointer = self.io.vram_pointer.wrapping_add(self.io.vram_increment);
                }
            }
            0x1A => {
                r.m7_large_field = bit(7);
                r.m7_char_fill = bit(6);
                r.m7_y_flip = bit(1);
                r.m7_x_flip = bit(0);
            }
            0x1B..=0x1E => {
                r.m7_matrix[(adr - 0x1B) as usize] = ((val as u16) << 8 | io.m7_prev as u16) as i16;
                io.m7_prev = val;
            }
            0x1F | 0x20 => {
                r.m7_matrix[(adr - 0x1B) as usize] = (((val as u16) << 8 | io.m7_prev as u16) & 0x1FFF) as i16;
                io.m7_prev = val;
            }
            0x21 => {
                io.cgram_pointer = val;
                io.cgram_second_write = false;
            }
            0x22 => {
                if !io.cgram_second_write {
                    io.cgram_buffer = val;
                } else {
                    self.mem.cgram[io.cgram_pointer as usize] = (val as u16) << 8 | io.cgram_buffer as u16;
                    io.cgram_pointer = io.cgram_pointer.wrapping_add(1);
                }
                io.cgram_second_write = !io.cgram_second_write;
            }
            0x23..=0x25 => {
                let shift = (adr - 0x23) as u32 * 8;
                r.windowsel = (r.windowsel & !(0xFF << shift)) | (val as u32) << shift;
            }
            0x26 => r.window1_left = val,
            0x27 => r.window1_right = val,
            0x28 => r.window2_left = val,
            0x29 => r.window2_right = val,
            0x2A => {
                for (i, m) in r.window_mask_logic[..4].iter_mut().enumerate() {
                    *m = (val >> (i * 2)) & 3;
                }
            }
            0x2B => {
                r.window_mask_logic[4] = val & 3;
                r.window_mask_logic[5] = (val >> 2) & 3;
            }
            0x2C => r.screen_enabled[0] = val,
            0x2D => r.screen_enabled[1] = val,
            0x2E => r.screen_windowed[0] = val,
            0x2F => r.screen_windowed[1] = val,
            0x30 => {
                r.direct_color = bit(0);
                r.add_subscreen = bit(1);
                r.prevent_math_mode = (val & 0x30) >> 4;
                r.clip_mode = (val & 0xC0) >> 6;
            }
            0x31 => {
                r.subtract_color = bit(7);
                r.half_color = bit(6);
                r.math_enabled = val & 0x3F;
            }
            0x32 => {
                if bit(7) {
                    r.fixed_color_b = val & 0x1F;
                }
                if bit(6) {
                    r.fixed_color_g = val & 0x1F;
                }
                if bit(5) {
                    r.fixed_color_r = val & 0x1F;
                }
            }
            0x33 => {
                r.interlace = bit(0);
                r.obj_interlace = bit(1);
                r.overscan = bit(2);
                r.pseudo_hires = bit(3);
                r.m7_ext_bg = bit(6);
            }
            _ => {}
        }
    }
}

/// Converts a SNES BGR555 color to XRGB8888, applying brightness (0..=15).
#[inline(always)]
pub const fn bgr555_to_xrgb(c: u16, brightness: u8) -> u32 {
    const fn b5(v: u16, br: u8) -> u32 {
        let v = (v & 0x1F) as u32;
        (((v << 3) | (v >> 2)) * br as u32) / 15
    }
    (b5(c, brightness) << 16) | (b5(c >> 5, brightness) << 8) | b5(c >> 10, brightness)
}

#[cfg(test)]
mod tests;
