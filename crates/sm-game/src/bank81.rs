//! Bank $81 — SRAM, spritemaps and menus (`sm_81.c`).

use sm_types::vars;

use crate::Game;

const OFFSET_TO_SAVE_SLOT: u32 = 0x81_812B;
const PACKED_BYTES_PER_AREA_COUNT: u32 = 0x81_8131;
const PACKED_BYTES_PER_AREA_PACKED_OFFS: u32 = 0x81_8138;
const PACKED_BYTES_PER_AREA_UNPACKED_OFFS: u32 = 0x81_82D6;

/// SRAM: `kSramChecksum` (+0), `…Inverted` (+8), `…Upper` (+0x1FF0), `…InvertedUpper` (+0x1FF8).
const SRAM_CHECKSUM: usize = 0x0;
const SRAM_CHECKSUM_INV: usize = 0x8;
const SRAM_CHECKSUM_UPPER: usize = 0x1FF0;
const SRAM_CHECKSUM_INV_UPPER: usize = 0x1FF8;

impl Game {
    /// 0x818085 — loads save `a` from SRAM. 0 = ok, 1 = invalid slot.
    pub(crate) fn load_from_sram(&mut self, a: u16) -> u8 {
        let saved = vars::PLAYER_DATA_SAVED.addr;
        let end = vars::PLM_INSTRUCTION_TIMER.addr;
        let slot = (a & 3) as usize;
        let mut r20: u16 = 0;
        let mut v1 = self.rom_u16(OFFSET_TO_SAVE_SLOT + 2 * slot as u32) as usize;
        let mut v2 = saved;
        while v2 != end {
            let v3 = self.sram_u16(v1 & !1);
            self.set_ram_u16(v2, v3);
            r20 = r20.wrapping_add(v3);
            v1 += 2;
            v2 += 2;
        }
        let ok = (r20 == self.sram_u16(SRAM_CHECKSUM + 2 * slot)
            && r20 ^ 0xFFFF == self.sram_u16(SRAM_CHECKSUM_INV + 2 * slot))
            || (r20 == self.sram_u16(SRAM_CHECKSUM_UPPER + 2 * slot)
                && r20 ^ 0xFFFF == self.sram_u16(SRAM_CHECKSUM_INV_UPPER + 2 * slot));
        if ok {
            let equipped = vars::EQUIPPED_ITEMS.addr;
            let mut i: i32 = 94;
            while i >= 0 {
                let v = self.ram_u16(saved + i as u32);
                self.set_ram_u16(equipped + i as u32, v);
                i -= 2;
            }
            self.unpack_map_from_save();
            self.m.set_load_station_index(self.m.sram_save_station_index());
            self.m.set_area_index(self.m.sram_area_index());
            0
        } else {
            // The original "clears" the slot with a sum that always yields 0.
            let mut r20: u16 = 0;
            let mut v7 = self.rom_u16(OFFSET_TO_SAVE_SLOT + 2 * slot as u32) as usize;
            let mut v8 = saved;
            let mut v9: u16 = 0;
            while v8 != end {
                self.set_sram_u16(SRAM_CHECKSUM + (v7 & !1), v9);
                v9 = v9.wrapping_add(r20);
                r20 = v9;
                v7 += 2;
                v8 += 2;
            }
            self.m.set_load_station_index(0);
            self.m.set_area_index(0);
            1
        }
    }

    /// 0x818000
    pub(crate) fn save_to_sram(&mut self, a: u16) {
        let saved = vars::PLAYER_DATA_SAVED.addr;
        let end = vars::PLM_INSTRUCTION_TIMER.addr;
        let slot = (a & 3) as usize;
        let equipped = vars::EQUIPPED_ITEMS.addr;
        let mut i: i32 = 94;
        while i >= 0 {
            let v = self.ram_u16(equipped + i as u32);
            self.set_ram_u16(saved + i as u32, v);
            i -= 2;
        }
        let mut v3 = self.m.area_index().wrapping_mul(256) as u32;
        for v4 in (0..256u32).step_by(2) {
            let w = self.ram_u16(vars::MAP_TILES_EXPLORED.addr + v4);
            self.set_ram_u16(vars::EXPLORED_MAP_TILES_SAVED.addr + (v3 & !1), w);
            v3 += 2;
        }
        self.pack_map_to_save();
        self.m.set_sram_save_station_index(self.m.load_station_index());
        self.m.set_sram_area_index(self.m.area_index());
        let mut v5 = self.rom_u16(OFFSET_TO_SAVE_SLOT + 2 * slot as u32) as usize;
        let mut r20: u16 = 0;
        let mut v6 = saved;
        while v6 != end {
            let v7 = self.ram_u16(v6);
            self.set_sram_u16(v5 & !1, v7);
            r20 = r20.wrapping_add(v7);
            v5 += 2;
            v6 += 2;
        }
        self.set_sram_u16(SRAM_CHECKSUM + 2 * slot, r20);
        self.set_sram_u16(SRAM_CHECKSUM_UPPER + 2 * slot, r20);
        self.set_sram_u16(SRAM_CHECKSUM_INV + 2 * slot, !r20);
        self.set_sram_u16(SRAM_CHECKSUM_INV_UPPER + 2 * slot, !r20);
    }

    /// 0x81834B
    fn pack_map_to_save(&mut self) {
        let unpacked = vars::EXPLORED_MAP_TILES_SAVED.addr;
        let compressed = vars::COMPRESSED_MAP_DATA.addr;
        for area in 0..6u32 {
            let mut n = self.rom_u8(PACKED_BYTES_PER_AREA_COUNT + area) as i32;
            let mut r0 = 0x81_0000 | self.rom_u16(PACKED_BYTES_PER_AREA_UNPACKED_OFFS + 2 * area) as u32;
            let mut v1 = self.rom_u16(PACKED_BYTES_PER_AREA_PACKED_OFFS + 2 * area) as u32;
            loop {
                let v3 = (area * 256 + self.rom_u8(r0) as u32) as u16 as u32;
                r0 += 1;
                let b = self.ram_u8(unpacked + v3);
                self.set_ram_u8(compressed + v1, b);
                v1 += 1;
                n -= 1;
                if n == 0 {
                    break;
                }
            }
        }
    }

    /// 0x8182E4
    pub(crate) fn unpack_map_from_save(&mut self) {
        let unpacked = vars::EXPLORED_MAP_TILES_SAVED.addr;
        let compressed = vars::COMPRESSED_MAP_DATA.addr;
        let mut i: i32 = 1792;
        while i >= 0 {
            self.set_ram_u16(unpacked + i as u32, 0);
            i -= 2;
        }
        for area in 0..6u32 {
            let mut n = self.rom_u8(PACKED_BYTES_PER_AREA_COUNT + area) as i32;
            let mut r0 = 0x81_0000 | self.rom_u16(PACKED_BYTES_PER_AREA_UNPACKED_OFFS + 2 * area) as u32;
            let mut v3 = self.rom_u16(PACKED_BYTES_PER_AREA_PACKED_OFFS + 2 * area) as u32;
            loop {
                let v4 = (area * 256 + self.rom_u8(r0) as u32) as u16 as u32;
                r0 += 1;
                let b = self.ram_u8(compressed + v3);
                self.set_ram_u8(unpacked + v4, b);
                v3 += 1;
                n -= 1;
                if n == 0 {
                    break;
                }
            }
        }
    }

    /// 0x81879F — adds the sprites of a ROM spritemap to the OAM in RAM.
    pub(crate) fn draw_spritemap(&mut self, db: u8, j: u16, x_r20: u16, y_r18: u16, chr_r22: u16) {
        self.draw_spritemap_impl(db, j, x_r20, y_r18, chr_r22, false);
    }

    /// 0x818853 — same thing for objects whose Y is outside the visible range
    /// (the "off screen" test is inverted).
    pub(crate) fn draw_spritemap_off_screen(&mut self, j: u16, x_r20: u16, y_r18: u16, chr_r22: u16) {
        self.draw_spritemap_impl(0x8C, j, x_r20, y_r18, chr_r22, true);
    }

    pub(crate) fn draw_spritemap_impl(
        &mut self,
        db: u8,
        j: u16,
        x_r20: u16,
        y_r18: u16,
        chr_r22: u16,
        off_screen: bool,
    ) {
        let oam = vars::OAM_ENT_ADDR;
        let mut pp = (db as u32) << 16 | j as u32;
        let mut n = self.rom_u16(pp);
        pp += 2;
        let mut idx = self.m.oam_next_ptr() as u32;
        while n != 0 && idx < 0x200 {
            let w0 = self.rom_u16(pp);
            let b2 = self.rom_u8(pp + 2);
            let mut x = x_r20 as i32 + w0 as i32;
            let mut y = (y_r18 as u8) as i32 + b2 as i32;
            let visible_test = if (b2 as i8) >= 0 {
                y >= 0xE0
            } else if y & 0x100 != 0 {
                (y as u8) >= 0xE0
            } else {
                (y as u8) < 0xE0
            };
            let off = visible_test != off_screen;
            if off {
                x = 0x180;
                y = 0xE0;
            }
            let e = oam + idx;
            self.set_ram_u8(e, x as u8);
            self.set_ram_u8(e + 1, y as u8);
            self.set_ram_u16(e + 2, chr_r22 | (self.rom_u16(pp + 3) & 0xF1FF));
            let bits = (((x & 0x100) >> 8) as u16 | (((w0 as i16) < 0) as u16 * 2)) << (2 * ((idx >> 2) & 7));
            let ei = (idx >> 5) as usize;
            self.m.set_oam_ext(ei, self.m.oam_ext(ei) | bits);
            idx += 4;
            pp += 5;
            n -= 1;
        }
        self.m.set_oam_next_ptr(idx as u16);
    }
}
