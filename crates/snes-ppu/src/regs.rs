//! PPU registers ($2100-$213F).
//!
//! Split into two groups:
//! * [`Regs`]: everything that affects the image. It is `Copy` (~100 bytes) and is copied into
//!   each scanline when the line is "executed", which allows rendering the
//!   lines later, in parallel, with the exact values each one had.
//! * [`Io`]: access latches (VRAM/CGRAM/OAM pointers, write buffers).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BgLayer {
    pub h_scroll: u16,
    pub v_scroll: u16,
    pub tilemap_wider: bool,
    pub tilemap_higher: bool,
    pub tilemap_adr: u16,
    pub tile_adr: u16,
    pub big_tiles: bool,
    pub mosaic_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regs {
    pub bg: [BgLayer; 4],
    pub mode: u8,
    pub bg3_priority: bool,
    pub mosaic_size: u8,
    /// a, b, c, d, x, y, h, v
    pub m7_matrix: [i16; 8],
    pub m7_large_field: bool,
    pub m7_char_fill: bool,
    pub m7_x_flip: bool,
    pub m7_y_flip: bool,
    pub m7_ext_bg: bool,
    pub window1_left: u8,
    pub window1_right: u8,
    pub window2_left: u8,
    pub window2_right: u8,
    /// $2123-$2125 packed: 4 flag bits per layer (BG1..4, OBJ, color).
    pub windowsel: u32,
    pub window_mask_logic: [u8; 6],
    pub clip_mode: u8,
    pub prevent_math_mode: u8,
    pub add_subscreen: bool,
    pub subtract_color: bool,
    pub half_color: bool,
    /// bit n = color math on layer n (0-3 BG, 4 OBJ, 5 backdrop).
    pub math_enabled: u8,
    pub fixed_color_r: u8,
    pub fixed_color_g: u8,
    pub fixed_color_b: u8,
    pub direct_color: bool,
    pub forced_blank: bool,
    pub brightness: u8,
    /// [main, sub]: bit n = layer n enabled.
    pub screen_enabled: [u8; 2],
    pub screen_windowed: [u8; 2],
    pub obj_priority: bool,
    pub obj_tile_adr1: u16,
    pub obj_tile_adr2: u16,
    pub obj_size: u8,
    pub obj_interlace: bool,
    pub interlace: bool,
    pub overscan: bool,
    pub pseudo_hires: bool,
    // Copied from Io/frame state at the moment the line is executed:
    pub oam_adr: u8,
    pub even_frame: bool,
    /// Extra (widescreen) columns active this frame, on the left and right.
    pub extra_left_cur: u8,
    pub extra_right_cur: u8,
}

impl Default for Regs {
    fn default() -> Self {
        Self {
            bg: [BgLayer::default(); 4],
            mode: 0,
            bg3_priority: false,
            mosaic_size: 1,
            m7_matrix: [0; 8],
            m7_large_field: false,
            m7_char_fill: false,
            m7_x_flip: false,
            m7_y_flip: false,
            m7_ext_bg: false,
            window1_left: 0,
            window1_right: 0,
            window2_left: 0,
            window2_right: 0,
            windowsel: 0,
            window_mask_logic: [0; 6],
            clip_mode: 0,
            prevent_math_mode: 0,
            add_subscreen: false,
            subtract_color: false,
            half_color: false,
            math_enabled: 0,
            fixed_color_r: 0,
            fixed_color_g: 0,
            fixed_color_b: 0,
            direct_color: false,
            forced_blank: true,
            brightness: 0,
            screen_enabled: [0; 2],
            screen_windowed: [0; 2],
            obj_priority: false,
            obj_tile_adr1: 0,
            obj_tile_adr2: 0,
            obj_size: 0,
            obj_interlace: false,
            interlace: false,
            overscan: false,
            pseudo_hires: false,
            oam_adr: 0,
            even_frame: false,
            extra_left_cur: 0,
            extra_right_cur: 0,
        }
    }
}

/// Video memory access latches and read state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Io {
    pub vram_pointer: u16,
    pub vram_increment_on_high: bool,
    pub vram_increment: u16,
    pub vram_remap_mode: u8,
    pub vram_read_buffer: u16,
    pub cgram_pointer: u8,
    pub cgram_second_write: bool,
    pub cgram_buffer: u8,
    pub oam_adr: u8,
    pub oam_adr_written: u8,
    pub oam_in_high: bool,
    pub oam_in_high_written: bool,
    pub oam_second_write: bool,
    pub oam_buffer: u8,
    pub scroll_prev: u8,
    pub scroll_prev2: u8,
    pub m7_prev: u8,
    pub h_count: u16,
    pub v_count: u16,
    pub h_count_second: bool,
    pub v_count_second: bool,
    pub counters_latched: bool,
    pub ppu1_open_bus: u8,
    pub ppu2_open_bus: u8,
    pub range_over: bool,
    pub time_over: bool,
    pub frame_overscan: bool,
    pub frame_interlace: bool,
}
