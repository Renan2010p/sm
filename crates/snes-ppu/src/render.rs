//! Rendering of one scanline — port of `PpuDrawWholeLine` (snes/ppu.c).
//!
//! Pure function: reads `&VideoMem` + `&Regs` and writes only to its own output
//! line. That is what allows rendering lines in parallel without `unsafe`.
//!
//! Each pixel of the intermediate buffers is a `u16`: high byte = priority
//! (high nibble) + layer type (low nibble); low byte = CGRAM index.
//! The larger the value, the more "in front".

use crate::regs::Regs;
use crate::window::Windows;
use crate::{MAX_EXTRA, VideoMem, WIDTH};

/// Width of the intermediate buffers; screen pixel `x` lives at `x + OFF`.
const BUF: usize = WIDTH + 2 * MAX_EXTRA;
const OFF: i32 = MAX_EXTRA as i32;
/// Backdrop: layer 5, priority 0, color 0.
const BACKDROP: u16 = 0x0500;

const SPRITE_SIZES: [[u8; 2]; 8] = [[8, 16], [8, 32], [8, 64], [16, 32], [16, 64], [32, 64], [16, 32], [16, 32]];

type ZBuf = [u16; BUF];

/// Result of one line (flags the game can read from $213E).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct LineFlags {
    pub range_over: bool,
    pub time_over: bool,
}

impl core::ops::BitOr for LineFlags {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self { range_over: self.range_over | o.range_over, time_over: self.time_over | o.time_over }
    }
}

/// Brightness tables: `mult[c]` for c in 0..63 (already clamped at 31) and
/// `half[c]` = `mult[c / 2]` (color math half color).
struct Brightness {
    mult: [u8; 64],
    half: [u8; 64],
}

impl Brightness {
    fn new(brightness: u8) -> Self {
        let mut mult = [0u8; 64];
        let mut half = [0u8; 64];
        for i in 0..32 {
            let v = (((i << 3) | (i >> 2)) as u32 * brightness as u32 / 15) as u8;
            mult[i] = v;
            half[i * 2] = v;
            half[i * 2 + 1] = v;
        }
        let top = mult[31];
        mult[32..].fill(top);
        Self { mult, half }
    }
}

/// Renders line `line` (1..=239) into `out`, which has `WIDTH + 2*extra` pixels.
pub(crate) fn render_line(mem: &VideoMem, r: &Regs, line: u32, extra: usize, out: &mut [u32]) -> LineFlags {
    if r.forced_blank {
        out.fill(0);
        return LineFlags::default();
    }
    // Extra columns disabled this frame (pillarbox) stay black.
    if (r.extra_left_cur as usize) < extra || (r.extra_right_cur as usize) < extra {
        out.fill(0);
    }

    let mut obj = [BACKDROP; BUF];
    let (has_sprites, flags) = evaluate_sprites(mem, r, line.wrapping_sub(1), &mut obj);

    let mut main = [BACKDROP; BUF];
    draw_backgrounds(mem, r, line, 0, has_sprites, &obj, &mut main);

    // Bit 6 is always zero: sprites with palettes 0-3 never get color math.
    let math_enabled = r.math_enabled as u32 & 0x3F;
    let mut sub = [BACKDROP; BUF];
    let mut rendered_subscreen = false;
    if r.prevent_math_mode != 3 && r.add_subscreen && math_enabled != 0 && r.screen_enabled[1] != 0 {
        draw_backgrounds(mem, r, line, 1, has_sprites, &obj, &mut sub);
        rendered_subscreen = true;
    }

    // The color window (layer 5) decides clipping and color math per region.
    const CW_BITS_MOD: [u8; 8] = [0x00, 0xFF, 0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00];
    let cwin = Windows::calc(r, 5);
    let clip = r.clip_mode as usize;
    let prevent = r.prevent_math_mode as usize;
    let mut cw_clip_math = ((cwin.bits & CW_BITS_MOD[clip]) ^ CW_BITS_MOD[clip + 4]) as u32
        | (((cwin.bits & CW_BITS_MOD[prevent]) ^ CW_BITS_MOD[prevent + 4]) as u32) << 8;

    let bright = Brightness::new(r.brightness);
    let fixed_color = r.fixed_color_r as u32 | (r.fixed_color_g as u32) << 5 | (r.fixed_color_b as u32) << 10;
    let cg = |i: u16| mem.cgram[(i & 0xFF) as usize] as u32;

    for windex in 0..cwin.nr {
        let left = cwin.edges[windex] as i32;
        let right = cwin.edges[windex + 1] as i32;
        let clip_mask = if cw_clip_math & 1 != 0 { 0x1F } else { 0 };
        let mut math_cur = if cw_clip_math & 0x100 != 0 { math_enabled } else { 0 };
        let screen = (left + extra as i32) as usize..(right + extra as i32) as usize;
        let bufr = (left + OFF) as usize..(right + OFF) as usize;
        let Some(dst) = out.get_mut(screen) else { break };

        if math_cur == 0 || (fixed_color == 0 && !r.half_color && !rendered_subscreen) {
            // No color math (or no effect): fast path.
            for (d, &p) in dst.iter_mut().zip(&main[bufr]) {
                let c = cg(p);
                *d = (bright.mult[(c & clip_mask) as usize & 63] as u32) << 16
                    | (bright.mult[((c >> 5) & clip_mask) as usize & 63] as u32) << 8
                    | bright.mult[((c >> 10) & clip_mask) as usize & 63] as u32;
            }
        } else {
            let half_map = if r.half_color { &bright.half } else { &bright.mult };
            math_cur |= (r.add_subscreen as u32) << 8 | (r.subtract_color as u32) << 9;
            for ((d, &p), &s) in dst.iter_mut().zip(&main[bufr.clone()]).zip(&sub[bufr]) {
                let c = cg(p);
                let main_layer = (p >> 8) & 0xF;
                let (mut rr, mut gg, mut bb) = (c & clip_mask, (c >> 5) & clip_mask, (c >> 10) & clip_mask);
                let mut map = &bright.mult;
                if math_cur & (1 << main_layer) != 0 {
                    let c2 = if math_cur & 0x100 != 0 {
                        if s & 0xFF != 0 {
                            map = half_map;
                            cg(s)
                        } else {
                            fixed_color // no halving with the subscreen backdrop
                        }
                    } else {
                        map = half_map;
                        fixed_color
                    };
                    let (r2, g2, b2) = (c2 & 0x1F, (c2 >> 5) & 0x1F, (c2 >> 10) & 0x1F);
                    if math_cur & 0x200 != 0 {
                        rr = rr.saturating_sub(r2);
                        gg = gg.saturating_sub(g2);
                        bb = bb.saturating_sub(b2);
                    } else {
                        rr += r2;
                        gg += g2;
                        bb += b2;
                    }
                }
                *d = (map[bb as usize & 63] as u32)
                    | (map[gg as usize & 63] as u32) << 8
                    | (map[rr as usize & 63] as u32) << 16;
            }
        }
        cw_clip_math >>= 1;
    }
    flags
}

fn draw_backgrounds(mem: &VideoMem, r: &Regs, y: u32, sub: usize, has_sprites: bool, obj: &ZBuf, dst: &mut ZBuf) {
    // Priorities (high nibble): 15 BG3 prio 1 · 14 OBJ 3 · 12 BG1 1 · 11 BG2 1 ·
    // 10 OBJ 2 · 8 BG1 0 · 7 BG2 0 · 6 OBJ 1 · 2 OBJ 0 · 1 BG3 0 · 0 backdrop.
    if r.mode == 1 {
        if has_sprites {
            draw_sprites(r, sub, obj, dst, true);
        }
        draw_bg::<4>(mem, r, y, sub, 0, 0xC000, 0x8000, dst);
        draw_bg::<4>(mem, r, y, sub, 1, 0xB100, 0x7100, dst);
        draw_bg::<2>(mem, r, y, sub, 2, 0xF200, 0x1200, dst);
    } else {
        // The game only uses modes 1 and 7; anything else ends up here, like in C.
        draw_mode7(mem, r, y, sub, 0x5000, dst);
        if has_sprites {
            draw_sprites(r, sub, obj, dst, false);
        }
    }
}

/// `EXPAND[b]`: spreads the 8 bits of a plane into 8 nibbles; nibble `c`
/// gets the bit of pixel `c` (column 0 = bit 7, no flip).
const EXPAND: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut b = 0;
    while b < 256 {
        let mut c = 0;
        while c < 8 {
            if b & (0x80 >> c) != 0 {
                t[b] |= 1 << (4 * c);
            }
            c += 1;
        }
        b += 1;
    }
    t
};
/// Same as [`EXPAND`], but with the tile flipped horizontally.
const EXPAND_FLIP: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut b = 0;
    while b < 256 {
        let mut c = 0;
        while c < 8 {
            if b & (1 << c) != 0 {
                t[b] |= 1 << (4 * c);
            }
            c += 1;
        }
        b += 1;
    }
    t
};

/// Reads one tile row (`BPP` = 2 or 4) and returns the 8 pixels as nibbles:
/// pixel of column `c` = `(r >> 4c) & 0xF`.
#[inline(always)]
fn tile_row<const BPP: u32>(mem: &VideoMem, ta: i32, tile: u32, hflip: bool) -> u32 {
    let vram = &mem.vram;
    let lut = if hflip { &EXPAND_FLIP } else { &EXPAND };
    if BPP == 4 {
        let idx = (ta + (tile * 16) as i32) as usize & 0x7FFF;
        let (a, b) = (vram[idx], vram[(idx + 8) & 0x7FFF]);
        lut[(a & 0xFF) as usize]
            | lut[(a >> 8) as usize] << 1
            | lut[(b & 0xFF) as usize] << 2
            | lut[(b >> 8) as usize] << 3
    } else {
        let a = vram[(ta + (tile * 8) as i32) as usize & 0x7FFF];
        lut[(a & 0xFF) as usize] | lut[(a >> 8) as usize] << 1
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bg<const BPP: u32>(
    mem: &VideoMem,
    r: &Regs,
    y: u32,
    sub: usize,
    layer: usize,
    zhi: u16,
    zlo: u16,
    dst: &mut ZBuf,
) {
    if r.screen_enabled[sub] & (1 << layer) == 0 {
        return;
    }
    let palette_shift = if BPP == 4 { 6 } else { 8 };
    let win = Windows::for_layer(r, layer, sub);
    let bg = &r.bg[layer];
    let y = y.wrapping_add(bg.v_scroll as u32);
    let mut sc_offs = bg.tilemap_adr as u32 + (((y >> 3) & 0x1F) << 5);
    if y & 0x100 != 0 && bg.tilemap_higher {
        sc_offs += if bg.tilemap_wider { 0x800 } else { 0x400 };
    }
    let screens = [sc_offs & 0x7FFF, (sc_offs + if bg.tilemap_wider { 0x400 } else { 0 }) & 0x7FFF];
    let tile_adr = bg.tile_adr as i32;
    let (ta_flip, ta_norm) = (tile_adr + 7 - (y & 7) as i32, tile_adr + (y & 7) as i32);

    for windex in 0..win.nr {
        if win.bits & (1 << windex) != 0 {
            continue;
        }
        let edge = win.edges[windex] as i32;
        let mut w = (win.edges[windex + 1] as i32 - edge) as u32;
        let mut x = (edge as u32).wrapping_add(bg.h_scroll as u32);
        let mut d = (edge + OFF) as usize;
        let mut screen = ((x >> 8) & 1) as usize;
        let mut col = (x >> 3) & 0x1F;
        while w > 0 {
            let tile = mem.vram[((screens[screen] + col) & 0x7FFF) as usize] as u32;
            col += 1;
            if col == 32 {
                col = 0;
                screen ^= 1;
            }
            let start = x & 7;
            let n = (8 - start).min(w);
            let ta = if tile & 0x8000 != 0 { ta_flip } else { ta_norm };
            let row = tile_row::<BPP>(mem, ta, tile & 0x3FF, tile & 0x4000 != 0);
            if row != 0 {
                let z = if tile & 0x2000 != 0 { zhi } else { zlo } + ((tile & 0x1C00) >> palette_shift) as u16;
                let mut px = row >> (4 * start);
                for slot in &mut dst[d..d + n as usize] {
                    let p = (px & 0xF) as u16;
                    if p != 0 && z > *slot {
                        *slot = z + p;
                    }
                    px >>= 4;
                }
            }
            x = x.wrapping_add(n);
            d += n as usize;
            w -= n;
        }
    }
}

/// Sign-extends a 13-bit value.
#[inline(always)]
fn sext13(v: i16) -> i32 {
    ((v << 3) >> 3) as i32
}

fn draw_mode7(mem: &VideoMem, r: &Regs, y: u32, sub: usize, z: u16, dst: &mut ZBuf) {
    if r.screen_enabled[sub] & 1 == 0 {
        return;
    }
    let win = Windows::for_layer(r, 0, sub);
    let m = &r.m7_matrix;
    let (h_scroll, v_scroll) = (sext13(m[6]), sext13(m[7]));
    let (x_center, y_center) = (sext13(m[4]), sext13(m[5]));
    let clip = |v: i32| if v & 0x2000 != 0 { v | !1023 } else { v & 1023 };
    let clipped_h = clip(h_scroll - x_center);
    let clipped_v = clip(v_scroll - y_center);
    // Mosaic is never enabled in this renderer (same as C).
    let ry = if r.m7_y_flip { 255u32.wrapping_sub(y) } else { y } as i32;
    let (a, b, c, d) = (m[0] as i32, m[1] as i32, m[2] as i32, m[3] as i32);
    let start_x = ((a.wrapping_mul(clipped_h) & !63)
        .wrapping_add(b.wrapping_mul(ry) & !63)
        .wrapping_add(b.wrapping_mul(clipped_v) & !63)
        .wrapping_add(x_center << 8)) as u32;
    let start_y = ((c.wrapping_mul(clipped_h) & !63)
        .wrapping_add(d.wrapping_mul(ry) & !63)
        .wrapping_add(d.wrapping_mul(clipped_v) & !63)
        .wrapping_add(y_center << 8)) as u32;
    let outside = if r.m7_large_field { 0x3FFFF } else { u32::MAX };

    for windex in 0..win.nr {
        if win.bits & (1 << windex) != 0 {
            continue;
        }
        let (x0, x1) = (win.edges[windex] as i32, win.edges[windex + 1] as i32);
        let rx = if r.m7_x_flip { 255 - x0 } else { x0 };
        let mut xpos = start_x.wrapping_add(a.wrapping_mul(rx) as u32);
        let mut ypos = start_y.wrapping_add(c.wrapping_mul(rx) as u32);
        let (dx, dy) =
            if r.m7_x_flip { (a.wrapping_neg() as u32, c.wrapping_neg() as u32) } else { (a as u32, c as u32) };
        for slot in &mut dst[(x0 + OFF) as usize..(x1 + OFF) as usize] {
            let tile = if (xpos | ypos) > outside {
                if r.m7_char_fill { Some(0) } else { None }
            } else {
                Some(mem.vram[(((ypos >> 11) & 0x7F) * 128 + ((xpos >> 11) & 0x7F)) as usize] & 0xFF)
            };
            if let Some(tile) = tile {
                let idx = tile as u32 * 64 + ((ypos >> 8) & 7) * 8 + ((xpos >> 8) & 7);
                let px = mem.vram[idx as usize & 0x7FFF] >> 8;
                if px != 0 {
                    *slot = px + z;
                }
            }
            xpos = xpos.wrapping_add(dx);
            ypos = ypos.wrapping_add(dy);
        }
    }
}

fn draw_sprites(r: &Regs, sub: usize, obj: &ZBuf, dst: &mut ZBuf, clear_backdrop: bool) {
    if r.screen_enabled[sub] & (1 << 4) == 0 {
        return;
    }
    let win = Windows::for_layer(r, 4, sub);
    for windex in 0..win.nr {
        if win.bits & (1 << windex) != 0 {
            continue;
        }
        let range = (win.edges[windex] as i32 + OFF) as usize..(win.edges[windex + 1] as i32 + OFF) as usize;
        if clear_backdrop {
            dst[range.clone()].copy_from_slice(&obj[range]);
        } else {
            for (d, &s) in dst[range.clone()].iter_mut().zip(&obj[range]) {
                if s > *d {
                    *d = s;
                }
            }
        }
    }
}

/// Evaluates OAM for line `line` and draws the sprites into `obj`.
/// Hardware limits: 32 sprites and 34 8-pixel slivers per line.
fn evaluate_sprites(mem: &VideoMem, r: &Regs, line: u32, obj: &mut ZBuf) -> (bool, LineFlags) {
    let mut flags = LineFlags::default();
    if r.forced_blank {
        return (false, flags);
    }
    let left_limit = -(r.extra_left_cur as i32);
    let right_limit = WIDTH as i32 + r.extra_right_cur as i32;
    let mut index: u8 = if r.obj_priority { r.oam_adr & 0xFE } else { 0 };
    let (mut sprites_found, mut tiles_found) = (0, 0);
    for _ in 0..128 {
        let i = index as usize;
        let oam0 = mem.oam[i];
        let oam1 = mem.oam[i + 1] as u32;
        let high = mem.high_oam[i >> 3];
        let y = (oam0 >> 8) as u8;
        let mut row = (line as u8).wrapping_sub(y);
        let size = SPRITE_SIZES[r.obj_size as usize & 7][((high >> ((i & 7) + 1)) & 1) as usize] as i32;
        let height = if r.obj_interlace { size / 2 } else { size };
        if (row as i32) < height {
            let mut x = (oam0 & 0xFF) as i32 | (((high >> (i & 7)) & 1) as i32) << 8;
            // 9-bit X: values past the right edge (with widescreen) are negative.
            if x >= right_limit.max(256) {
                x -= 512;
            }
            if x > -size + left_limit.min(0) {
                sprites_found += 1;
                if sprites_found > 32 {
                    flags.range_over = true;
                    break;
                }
                if r.obj_interlace {
                    row = row.wrapping_mul(2).wrapping_add(if r.even_frame { 0 } else { 1 });
                }
                let obj_adr = if oam1 & 0x100 != 0 { r.obj_tile_adr2 } else { r.obj_tile_adr1 } as u32;
                if oam1 & 0x8000 != 0 {
                    row = (size as u8).wrapping_sub(1).wrapping_sub(row);
                }
                let palette_base = 0x80 + 16 * ((oam1 & 0xE00) >> 9);
                let prio = (oam1 & 0x3000) >> 12;
                let level6 = oam1 & 0x800 == 0;
                let prio_byte = (prio * 4 + 2) * 16 + 4 + if level6 { 2 } else { 0 };
                let z = (palette_base + (prio_byte << 8)) as u16;
                let hflip = oam1 & 0x4000 != 0;

                let mut col = 0;
                while col < size {
                    let sx = col + x;
                    if sx > left_limit - 8 && sx < right_limit {
                        tiles_found += 1;
                        if tiles_found > 34 {
                            flags.time_over = true;
                            break;
                        }
                        let used_col = if hflip { size - 1 - col } else { col } as u32;
                        let used_tile = ((((oam1 & 0xFF) >> 4) + (row as u32 >> 3)) << 4)
                            | (((oam1 & 0xF) + (used_col >> 3)) & 0xF);
                        let a = (obj_adr + used_tile * 16 + (row as u32 & 7)) as usize & 0x7FFF;
                        let plane = mem.vram[a] as u32 | (mem.vram[(a + 8) & 0x7FFF] as u32) << 16;
                        let px_left = (left_limit - sx).max(0);
                        let px_right = (right_limit - sx).min(8);
                        for px in px_left..px_right {
                            let shift = if hflip { px } else { 7 - px } as u32;
                            let bits = plane >> shift;
                            let pixel = (bits & 1) | (bits >> 7) & 2 | (bits >> 14) & 4 | (bits >> 21) & 8;
                            let slot = &mut obj[(sx + px + OFF) as usize];
                            if pixel != 0 && *slot & 0xFF == 0 {
                                *slot = z + pixel as u16;
                            }
                        }
                    }
                    col += 8;
                }
                if tiles_found > 34 {
                    break;
                }
            }
        }
        index = index.wrapping_add(2);
    }
    (tiles_found != 0, flags)
}
