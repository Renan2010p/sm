use super::*;
use alloc::vec::Vec;

const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;
const RED_RGB: u32 = 0xFF0000;
const GREEN_RGB: u32 = 0x00FF00;
const BLUE_RGB: u32 = 0x0000FF;

fn vram_word(p: &mut Ppu, adr: u16, v: u16) {
    p.write(0x15, 0x80); // increment after the high byte
    p.write(0x16, adr as u8);
    p.write(0x17, (adr >> 8) as u8);
    p.write(0x18, v as u8);
    p.write(0x19, (v >> 8) as u8);
}

fn color(p: &mut Ppu, idx: u8, c: u16) {
    p.write(0x21, idx);
    p.write(0x22, c as u8);
    p.write(0x22, (c >> 8) as u8);
}

/// 4bpp tile `n` at `base` (words), every row with `plane0` (color 1).
fn tile4(p: &mut Ppu, base: u16, n: u16, plane0: u8) {
    for row in 0..8 {
        vram_word(p, base + n * 16 + row, plane0 as u16);
    }
}

/// Mode 1, BG1 with tilemap at $1000 and tiles at $0000, full brightness.
fn scene() -> Ppu {
    let mut p = Ppu::new();
    p.write(0x00, 0x0F);
    p.write(0x05, 0x01);
    p.write(0x07, 0x10); // BG1 tilemap at 0x1000
    p.write(0x0B, 0x00);
    p.write(0x2C, 0x01); // BG1 on the main screen
    tile4(&mut p, 0, 1, 0xFF);
    color(&mut p, 1, RED);
    vram_word(&mut p, 0x1000, 1); // tile (0,0) = tile 1, palette 0
    p
}

fn render(p: &mut Ppu) -> Frame {
    p.begin_frame();
    for line in 1..=VISIBLE_LINES {
        p.run_line(line);
    }
    p.end_frame().clone()
}

#[test]
fn forced_blank_is_black() {
    let mut p = Ppu::new();
    let f = render(&mut p);
    assert!(f.pixels().iter().all(|&c| c == 0));
    assert_eq!((f.width(), f.height()), (256, 224));
}

#[test]
fn bg1_tile_and_backdrop() {
    let mut p = scene();
    color(&mut p, 0, BLUE); // backdrop
    let f = render(&mut p);
    for x in 0..8 {
        assert_eq!(f.pixel(x, 0), RED_RGB, "x={x}");
    }
    assert_eq!(f.pixel(8, 0), BLUE_RGB);
    assert_eq!(f.pixel(0, 8), BLUE_RGB, "line 9 falls in tile (0,1), empty");
}

#[test]
fn hscroll_and_hflip() {
    let mut p = scene();
    tile4(&mut p, 0, 2, 0xF0); // left half lit
    color(&mut p, 1, RED);
    vram_word(&mut p, 0x1000, 2 | 0x4000); // hflip: right half lit
    let f = render(&mut p);
    assert_eq!(f.pixel(3, 0), 0);
    assert_eq!(f.pixel(4, 0), RED_RGB);

    p.write(0x0D, 4); // BG1HOFS = 4
    p.write(0x0D, 0);
    let f = render(&mut p);
    assert_eq!(f.pixel(0, 0), RED_RGB);
    assert_eq!(f.pixel(3, 0), RED_RGB);
    assert_eq!(f.pixel(4, 0), 0);
}

#[test]
fn brightness_scales_output() {
    let mut p = scene();
    p.write(0x00, 0x07);
    let f = render(&mut p);
    assert_eq!(f.pixel(0, 0), (255 * 7 / 15) << 16);
}

#[test]
fn sprite_over_bg_and_priority() {
    let mut p = scene();
    // 8x8 sprites, tiles at 0x4000.
    p.write(0x01, 0x02);
    tile4(&mut p, 0x4000, 0, 0xFF);
    color(&mut p, 0x80 + 1, GREEN);
    // Sprite 0 at (2, y=0) priority 3 → shows from line 1 on.
    p.write(0x02, 0);
    p.write(0x03, 0);
    for b in [2u8, 0, 0, 0x30] {
        p.write(0x04, b);
    }
    // Hide the other 127 sprites (y = 0xF0).
    for _ in 1..128 {
        for b in [0u8, 0xF0, 0, 0] {
            p.write(0x04, b);
        }
    }
    p.write(0x2C, 0x11); // BG1 + OBJ
    let f = render(&mut p);
    assert_eq!(f.pixel(1, 0), RED_RGB);
    assert_eq!(f.pixel(2, 0), GREEN_RGB);
    assert_eq!(f.pixel(9, 0), GREEN_RGB);
    assert_eq!(f.pixel(10, 0), 0);
}

#[test]
fn color_math_add_fixed_half() {
    let mut p = scene();
    p.write(0x32, 0x80 | 0x1F); // fixed color: full blue
    p.write(0x31, 0x40 | 0x01); // half color, math on BG1
    p.write(0x30, 0x00);
    let f = render(&mut p);
    // (31 + 0)/2 = 15 red, (0 + 31)/2 = 15 blue
    let v = ((15 << 3) | (15 >> 2)) as u32;
    assert_eq!(f.pixel(0, 0), v << 16 | v);
    // Backdrop without math stays black.
    assert_eq!(f.pixel(8, 0), 0);
}

#[test]
fn subtract_color_saturates() {
    let mut p = scene();
    p.write(0x32, 0x20 | 0x1F); // fixed R = 31
    p.write(0x31, 0x80 | 0x01); // subtract on BG1
    let f = render(&mut p);
    assert_eq!(f.pixel(0, 0), 0);
}

#[test]
fn window_masks_bg1() {
    let mut p = scene();
    vram_word(&mut p, 0x1001, 1); // tile (1,0) also lit: x 0..16
    p.write(0x26, 4); // window 1 = 4..=11
    p.write(0x27, 11);
    p.write(0x23, 0x02); // BG1: window 1 enabled
    p.write(0x2E, 0x01); // window applies to main
    let f = render(&mut p);
    assert_eq!(f.pixel(3, 0), RED_RGB);
    assert_eq!(f.pixel(4, 0), 0);
    assert_eq!(f.pixel(11, 0), 0);
    assert_eq!(f.pixel(12, 0), RED_RGB);

    p.write(0x23, 0x03); // inverted
    let f = render(&mut p);
    assert_eq!(f.pixel(3, 0), 0);
    assert_eq!(f.pixel(4, 0), RED_RGB);
}

#[test]
fn per_line_registers_are_respected() {
    // Change the scroll mid-frame, like HDMA does.
    let mut p = scene();
    p.begin_frame();
    for line in 1..=VISIBLE_LINES {
        if line == 2 {
            p.write(0x0D, 0xF8); // BG1HOFS = -8 → tile 1 moves to x = 8
            p.write(0x0D, 0x03);
        }
        p.run_line(line);
    }
    let f = p.end_frame();
    assert_eq!(f.pixel(0, 0), RED_RGB);
    assert_eq!(f.pixel(0, 1), 0);
    assert_eq!(f.pixel(8, 1), RED_RGB);
}

#[test]
fn mid_frame_vram_write_only_affects_later_lines() {
    let mut p = scene();
    p.begin_frame();
    p.run_line(1);
    vram_word(&mut p, 0x1000, 0); // erase the tile after line 1 has been executed
    for line in 2..=VISIBLE_LINES {
        p.run_line(line);
    }
    let f = p.end_frame();
    assert_eq!(f.pixel(0, 0), RED_RGB);
    assert_eq!(f.pixel(0, 1), 0);
}

#[test]
fn widescreen_extends_bg1_but_not_bg3() {
    let mut p = scene();
    p.set_extra_columns(16);
    // BG1 scrolled 16 px to the right: tile (0,0) shows at x = 16..24.
    // The screen starts at x = -16, so the extra columns show tile 62/63
    // of the tilemap (which I light up).
    vram_word(&mut p, 0x1000 + 31, 1);
    // BG3 (2bpp, tilemap 0x2000, tiles 0x3000) with tile 1 across the whole row.
    p.write(0x09, 0x20);
    p.write(0x0C, 0x03);
    for row in 0..8 {
        vram_word(&mut p, 0x3000 + 8 + row, 0x00FF);
    }
    color(&mut p, 1, RED);
    for col in 0..32 {
        vram_word(&mut p, 0x2000 + col, 1);
    }
    p.write(0x2C, 0x01);
    let f = render(&mut p);
    assert_eq!(f.width(), 256 + 32);
    // screen x -8..0 = tilemap tile 31 (lit); lands in extra columns 8..16.
    assert_eq!(f.pixel(8, 0), RED_RGB);
    assert_eq!(f.pixel(0, 0), 0);

    // Now BG3 only: it must not show in the extra columns.
    p.write(0x2C, 0x04);
    let f = render(&mut p);
    assert_eq!(f.pixel(15, 0), 0, "BG3 outside the central area");
    assert_eq!(f.pixel(16, 0), RED_RGB);
    assert_eq!(f.pixel(16 + 255, 0), RED_RGB);
    assert_eq!(f.pixel(16 + 256, 0), 0);
}

#[test]
fn pillarbox_blacks_out_disabled_extra_columns() {
    let mut p = scene();
    color(&mut p, 0, BLUE);
    p.set_extra_columns(16);
    p.set_extra_current(0, 0);
    let f = render(&mut p);
    assert_eq!(f.pixel(0, 0), 0);
    assert_eq!(f.pixel(16, 0), RED_RGB);
    assert_eq!(f.pixel(16 + 8, 0), BLUE_RGB);
    assert_eq!(f.pixel(16 + 256, 0), 0);
}

#[test]
fn mode7_identity_draws_map() {
    let mut p = Ppu::new();
    p.write(0x00, 0x0F);
    p.write(0x05, 0x07);
    p.write(0x2C, 0x01);
    // Identity matrix (A = D = 1.0 = 0x0100).
    for (reg, v) in [(0x1B, 0x0100u16), (0x1C, 0), (0x1D, 0), (0x1E, 0x0100)] {
        p.write(reg, v as u8);
        p.write(reg, (v >> 8) as u8);
    }
    // Mode 7: low byte = tilemap, high byte = tile pixels.
    // Tilemap (0,0) = tile 1; tile 1 entirely color 5.
    p.write(0x15, 0x00);
    p.write(0x16, 0);
    p.write(0x17, 0);
    p.write(0x18, 1);
    p.write(0x15, 0x80);
    for i in 0..64u16 {
        let a = 64 + i;
        p.write(0x16, a as u8);
        p.write(0x17, (a >> 8) as u8);
        p.write(0x19, 5);
    }
    color(&mut p, 5, GREEN);
    let f = render(&mut p);
    assert_eq!(f.pixel(0, 0), GREEN_RGB);
    assert_eq!(f.pixel(7, 6), GREEN_RGB);
    assert_eq!(f.pixel(8, 0), 0);
}

#[test]
fn vram_read_prefetch() {
    let mut p = Ppu::new();
    vram_word(&mut p, 0x1234, 0xBEEF);
    p.write(0x15, 0x80);
    p.write(0x16, 0x34);
    p.write(0x17, 0x12);
    let lo = p.read(0x39, 0, (0, 0));
    let hi = p.read(0x3A, 0, (0, 0));
    assert_eq!((lo, hi), (0xEF, 0xBE));
}

#[test]
fn color_conversion() {
    assert_eq!(bgr555_to_xrgb(0x7FFF, 15), 0x00FF_FFFF);
    assert_eq!(bgr555_to_xrgb(0x001F, 15), 0x00FF_0000);
    assert_eq!(bgr555_to_xrgb(0x7FFF, 0), 0);
}

#[test]
fn frame_clone_is_independent() {
    let a = render(&mut scene());
    let mut p = scene();
    p.write(0x00, 0x80);
    let b = render(&mut p);
    assert_ne!(a.pixels(), b.pixels());
    let _: Vec<u32> = a.pixels().to_vec();
}
