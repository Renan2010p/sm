//! Bank $9B — Samus graphics/palettes and projectile trails (`sm_9b.c`).

use crate::Game;

const TRAIL_OFFS_SPAZER: u32 = 0x9B_A4E3; // g_off_9BA4E3 (bit 0x20)
const TRAIL_OFFS_CHARGED: u32 = 0x9B_A4CB; // g_off_9BA4CB (bit 0x10)
const TRAIL_OFFS_NORMAL: u32 = 0x9B_A4B3; // g_off_9BA4B3

impl Game {
    /// 0x9BA3CC — position of the two halves of projectile `k`'s trail in slot `j`.
    pub(crate) fn projectile_trail_func5(&mut self, k: u16, j: u16) {
        let r22 = self.projectile_insts_get_value(k);
        if self.m.ceres_status() & 0x8000 != 0 {
            self.hit_unported("CalcExplosion_Mode7 (trail on rotating Ceres)");
            return;
        }
        let v2 = (k >> 1) as usize;
        let (r18, r20) = (self.m.projectile_x_pos(v2), self.m.projectile_y_pos(v2));
        let t = self.m.projectile_type(v2);
        let table = if t & 0x20 != 0 {
            TRAIL_OFFS_SPAZER
        } else if t & 0x10 != 0 {
            TRAIL_OFFS_CHARGED
        } else {
            TRAIL_OFFS_NORMAL
        };
        let v5 = self.rom_u16(table + 2 * (t & 0xF) as u32).wrapping_add(2 * (self.m.projectile_dir(v2) & 0xF));
        let v6 = self.rom_u16(0x9B_0000 | v5 as u32).wrapping_add(4 * r22);
        let p = 0x9B_0000 | v6 as u32;
        let s = |g: &Game, o: u32| g.rom_u8(p + o) as i8 as i16 as u16;
        let v7 = (j >> 1) as usize;
        self.m.set_projectiletrail_left_y_pos(v7, r20.wrapping_add(s(self, 1)).wrapping_sub(4));
        self.m.set_projectiletrail_left_x_pos(v7, r18.wrapping_add(s(self, 0)).wrapping_sub(4));
        self.m.set_projectiletrail_right_y_pos(v7, r20.wrapping_add(s(self, 3)).wrapping_sub(4));
        self.m.set_projectiletrail_right_x_pos(v7, r18.wrapping_add(s(self, 2)).wrapping_sub(4));
    }
}
