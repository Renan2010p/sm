//! Bank $A0 — enemies: Samus collision with solid enemies (`sm_a0.c`).

use sm_types::vars;

use crate::Game;

/// `enemy_data` ($7E:0F78), 64 bytes per enemy.
const ENEMY_DATA: u32 = 0x0F78;

impl Game {
    /// 0xA0A8F0 — returns (collided, 16.16 distance to the enemy).
    pub(crate) fn samus_check_solid_enemy_coll(&mut self, amt: i32) -> (bool, i32) {
        if self.m.interactive_enemy_indexes_write_ptr() == 0 {
            return (false, amt);
        }
        let r18 = (amt >> 16) as u16;
        let r20 = amt as u16;
        let (sx, sy) = (self.m.samus_x_pos(), self.m.samus_y_pos());
        let (sxs, sys) = (self.m.samus_x_subpos(), self.m.samus_y_subpos());
        let dir = self.m.samus_collision_direction() & 3;
        // Tested position (x, y); the subpositions only matter for rounding.
        let (px, py) = match dir {
            0 => {
                let mut x = sx.wrapping_sub(r18);
                if sxs < r20 {
                    x = x.wrapping_sub(1);
                }
                if !(sxs == r20 || (sxs < r20 && x.wrapping_add(1) == 1)) {
                    x = x.wrapping_sub(1);
                }
                (x, sy)
            }
            1 => {
                let mut x = sx.wrapping_add(r18);
                let carry = sxs.checked_add(r20).is_none();
                let mut z = sxs.wrapping_add(r20) == 0;
                if carry {
                    z = x == 0xFFFF;
                    x = x.wrapping_add(1);
                }
                if !z {
                    x = x.wrapping_add(1);
                }
                (x, sy)
            }
            2 => {
                let mut y = sy.wrapping_sub(r18);
                if sys < r20 {
                    y = y.wrapping_sub(1);
                }
                if !(sys == r20 || (sys < r20 && y.wrapping_add(1) == 1)) {
                    y = y.wrapping_sub(1);
                }
                (sx, y)
            }
            _ => {
                let mut y = sy.wrapping_add(r18);
                let carry = sys.checked_add(r20).is_none();
                let mut z = sys.wrapping_add(r20) == 0;
                if carry {
                    z = y == 0xFFFF;
                    y = y.wrapping_add(1);
                }
                if !z {
                    y = y.wrapping_add(1);
                }
                (sx, y)
            }
        };
        let (w, h) = (self.m.samus_x_radius(), self.m.samus_y_radius());
        self.m.set_collision_detection_index(0);
        let mut i = 0;
        loop {
            let v7 = self.m.interactive_enemy_indexes(i);
            if v7 == 0xFFFF {
                break;
            }
            i += 1;
            self.m.set_collision_detection_index(v7);
            let ed = ENEMY_DATA + v7 as u32;
            let ex = self.ram_u16(ed + 2);
            let ey = self.ram_u16(ed + 6);
            let ew = self.ram_u16(ed + 10);
            let eh = self.ram_u16(ed + 12);
            let props = self.ram_u16(ed + 14);
            let frozen = self.ram_u16(ed + 0x26); // frozen_timer
            if frozen == 0 && props & 0x8000 == 0 {
                continue;
            }
            let abs16 = |v: u16| if (v as i16) < 0 { v.wrapping_neg() } else { v };
            let dx = abs16(ex.wrapping_sub(px));
            if !(dx < ew || dx.wrapping_sub(ew) < w) {
                continue;
            }
            let dy = abs16(ey.wrapping_sub(py));
            if !(dy < eh || dy.wrapping_sub(eh) < h) {
                continue;
            }
            let v18: i16 = match dir {
                0 => sx.wrapping_sub(w).wrapping_sub(ew.wrapping_add(ex)) as i16,
                1 => ex.wrapping_sub(ew).wrapping_sub(w.wrapping_add(sx)) as i16,
                2 => sy.wrapping_sub(h).wrapping_sub(eh.wrapping_add(ey)) as i16,
                _ => ey.wrapping_sub(eh).wrapping_sub(h.wrapping_add(sy)) as i16,
            };
            if v18 == 0 {
                self.m.set_samus_y_subpos(0);
                self.m.set_enemy_index_colliding_dirs(dir as usize, v7);
                return (true, 0);
            }
            if v18 >= 0 {
                self.m.set_enemy_index_colliding_dirs(dir as usize, v7);
                return (true, (v18 as i32) << 16);
            }
        }
        let _ = vars::ENEMY_DATA_ADDR;
        (false, amt)
    }
}
