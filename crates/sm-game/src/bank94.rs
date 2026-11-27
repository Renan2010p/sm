//! Bank $94 — Samus collision with the room's blocks (`sm_94.c`).
//!
//! `level_data` ($7F:0002) has one u16 per block: high nibble = block type;
//! `BTS` ($7F:6402) has one byte per block with the subtype (slope, etc).

use sm_types::math::add_hi_lo;
use sm_types::vars;

use crate::Game;
use crate::bank90_samus::pair32;
use crate::consts::*;

/// `kAlignYPos_Tab0`: height of each slope column.
const ALIGN_Y_POS_TAB0: u32 = 0x94_8B2B;
const TAB_948E54: [u8; 20] =
    [0, 0, 0x80, 0x80, 0, 0x80, 0, 0x80, 0, 0, 0, 0x80, 0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80];

/// `CollInfo`: state of the collision sweep.
#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
pub(crate) struct CollInfo {
    pub r18_r20: i32,
    pub r24: u16,
    pub r26: u16,
    pub r28: u16,
    pub r32: u16,
}

impl Game {
    pub(crate) fn level_data(&self, block: u16) -> u16 {
        self.ram_u16(vars::LEVEL_DATA.addr + 2 * block as u32)
    }
    pub(crate) fn bts(&self, block: u16) -> u8 {
        self.ram_u8(vars::BTS.addr + block as u32)
    }

    /// 0x949C1D
    pub(crate) fn calculate_block_at(&mut self, r26: u16, r28: u16, r30: u16, r32: u16) {
        let v0 = r30.wrapping_add(r26) as i16;
        let v1 = r32.wrapping_add(r28) as i16;
        if v0 >= 0 && v0.wrapping_sub(4096) < 0 && v1 >= 0 && v1.wrapping_sub(4096) < 0 {
            let col = (v0 as u16 & 0xFFF0) >> 4;
            let row = (v1 as u16 & 0xFFF0) >> 4;
            let prod = (row as u8 as u16) * (self.m.room_width_in_blocks() as u8 as u16);
            self.m.set_cur_block_index(col.wrapping_add(prod));
        } else {
            self.m.set_cur_block_index(0xFFFF);
        }
    }

    /// 0x949B60
    pub(crate) fn block_inside_detection(&mut self) {
        self.set_ram_u16(vars::SAMUS_X_DECEL_MULT.addr, 0);
        self.m.set_extra_samus_x_subdisplacement(0);
        self.m.set_extra_samus_x_displacement(0);
        self.m.set_extra_samus_y_subdisplacement(0);
        self.m.set_extra_samus_y_displacement(0);
        self.m.set_inside_block_reaction_samus_point(0);
        let (x, y, r) = (self.m.samus_x_pos(), self.m.samus_y_pos(), self.m.samus_y_radius());
        let bottom = r.wrapping_add(y).wrapping_sub(1);
        self.block_inside_react_at(x, bottom);
        self.m.set_inside_block_reaction_samus_point(1);
        if (bottom ^ y) & 0xFFF0 != 0 {
            self.block_inside_react_at(x, y);
        }
        self.m.set_inside_block_reaction_samus_point(2);
        let top = y.wrapping_sub(r);
        if (bottom ^ top) & 0xFFF0 != 0 && (y ^ (bottom ^ top) & 0xFFF0) & 0xFFF0 != 0 {
            self.block_inside_react_at(x, top);
        }
    }

    pub(crate) fn block_inside_react_at(&mut self, x: u16, y: u16) {
        self.calculate_block_at(x, y, 0, 0);
        let ty = (self.level_data(self.m.cur_block_index()) >> 8 & 0xF0) >> 4;
        match ty {
            // BlockInsideReact_ShootableAir (0, 4, 6, 7)
            0 | 4 | 6 | 7 => self.m.set_samus_x_speed_table_pointer(addr_kSamusSpeedTable_Normal_X + 12),
            1 => {} // BlockInsideReact_Slope
            _ => self.hit_unported("kSamus_BlockInsideDetection (special/spike/extension block)"),
        }
    }

    /// 0x9487F4
    pub(crate) fn samus_align_y_pos_slope(&mut self) {
        if self.m.enable_horiz_slope_coll() & 2 == 0 {
            return;
        }
        let (x, r) = (self.m.samus_x_pos(), self.m.samus_y_radius());
        let bottom = r.wrapping_add(self.m.samus_y_pos()).wrapping_sub(1);
        self.calculate_block_at(x, bottom, 0, 0);
        let b = self.m.cur_block_index();
        if self.level_data(b) & 0xF000 == 4096 && self.bts(b) & 0x1F >= 5 {
            let dd4 = bottom & 0xF;
            let bts = self.bts(b);
            let dd6 = 16 * (bts & 0x1F) as u32;
            if bts & 0x80 == 0 {
                let v1 = if bts & 0x40 != 0 { x ^ 0xF } else { x };
                let v2 = ((self.rom_u8(ALIGN_Y_POS_TAB0 + dd6 + (v1 & 0xF) as u32) & 0x1F) as u16)
                    .wrapping_sub(dd4)
                    .wrapping_sub(1);
                if (v2 as i16) < 0 {
                    self.m.set_samus_y_pos(self.m.samus_y_pos().wrapping_add(v2));
                    self.m.set_samus_pos_adjusted_by_slope_flag(1);
                }
            }
        }
        let x = self.m.samus_x_pos();
        let top = self.m.samus_y_pos().wrapping_sub(self.m.samus_y_radius());
        self.calculate_block_at(x, top, 0, 0);
        let b = self.m.cur_block_index();
        if self.level_data(b) & 0xF000 == 4096 && self.bts(b) & 0x1F >= 5 {
            let dd4 = (top & 0xF) ^ 0xF;
            let bts = self.bts(b);
            let dd6 = 16 * (bts & 0x1F) as u32;
            if bts & 0x80 != 0 {
                let v4 = if bts & 0x40 != 0 { x ^ 0xF } else { x };
                let v6 = ((self.rom_u8(ALIGN_Y_POS_TAB0 + dd6 + (v4 & 0xF) as u32) & 0x1F) as u16)
                    .wrapping_sub(dd4)
                    .wrapping_sub(1);
                if (v6 as i16) <= 0 {
                    self.m.set_samus_y_pos(self.m.samus_y_pos().wrapping_sub(v6));
                    self.m.set_samus_pos_adjusted_by_slope_flag(1);
                }
            }
        }
    }

    pub(crate) fn samus_get_xpos_span(&self) -> u16 {
        let (x, r) = (self.m.samus_x_pos(), self.m.samus_x_radius());
        let l = x.wrapping_sub(r) & 0xFFF0;
        r.wrapping_add(x).wrapping_sub(1).wrapping_sub(l) >> 4
    }

    pub(crate) fn samus_get_ypos_span(&self) -> u16 {
        let (y, r) = (self.m.samus_y_pos(), self.m.samus_y_radius());
        let t = y.wrapping_sub(r) & 0xFFF0;
        r.wrapping_add(y).wrapping_sub(1).wrapping_sub(t) >> 4
    }

    /// 0x949763
    pub(crate) fn samus_move_down_no_solid_coll(&mut self, mut amt: i32) -> i32 {
        if amt != 0 {
            self.m.set_samus_pos_adjusted_by_slope_flag(0);
            self.m.set_flag_samus_in_quicksand(0);
            let (flag, a) = if self.m.nmi_frame_counter_word() & 1 == 0 {
                self.block_coll_handle_vert_left_to_right(amt)
            } else {
                self.block_coll_handle_vert_right_to_left(amt)
            };
            amt = a;
            if flag {
                self.m.set_samus_collision_flag(1);
                self.add_samus_y(amt);
                return amt;
            }
        }
        self.m.set_samus_collision_flag((self.m.flag_samus_in_quicksand() != 0) as u16);
        self.add_samus_y(amt);
        amt
    }

    pub(crate) fn add_samus_y(&mut self, amt: i32) {
        let (hi, lo) = add_hi_lo(self.m.samus_y_pos(), self.m.samus_y_subpos(), amt as u32);
        self.m.set_samus_y_pos(hi);
        self.m.set_samus_y_subpos(lo);
    }

    /// 0x94971E
    pub(crate) fn samus_move_right_no_solid_coll(&mut self, mut amt: i32) -> i32 {
        let mut flag = false;
        if amt != 0 {
            self.m.set_flag_samus_in_quicksand(0);
            let (f, a) = self.block_coll_handle_horiz(amt);
            amt = a;
            flag = f;
        }
        self.m.set_samus_collision_flag(flag as u16);
        let (hi, lo) = add_hi_lo(self.m.samus_x_pos(), self.m.samus_x_subpos(), amt as u32);
        self.m.set_samus_x_pos(hi);
        self.m.set_samus_x_subpos(lo);
        amt
    }

    /// Row of blocks (vertical) to test, shared by both directions.
    pub(crate) fn vert_row(&mut self, amt: i32, start_x: u16) -> (u16, u16) {
        let y = (amt.wrapping_add(pair32(self.m.samus_y_pos(), self.m.samus_y_subpos())) >> 16) as u16;
        let r = self.m.samus_y_radius();
        let v1 = if amt >= 0 { r.wrapping_add(y).wrapping_sub(1) } else { y.wrapping_sub(r) };
        let prod = ((v1 >> 4) as u8 as u16) * (self.m.room_width_in_blocks() as u8 as u16);
        self.m.set_cur_block_index(prod.wrapping_add(start_x >> 4));
        (y, v1)
    }

    /// 0x94959E
    pub(crate) fn block_coll_handle_vert_left_to_right(&mut self, amt: i32) -> (bool, i32) {
        let r28 = self.samus_get_xpos_span();
        let sx = self.m.samus_x_pos().wrapping_sub(self.m.samus_x_radius());
        let (r24, v1) = self.vert_row(amt, sx);
        let mut ci = CollInfo { r18_r20: amt, r24, r26: r28, r28, r32: v1 };
        let mut i = 2 * self.m.cur_block_index();
        loop {
            if self.block_coll_vert_check_coll(&mut ci, i) & 1 != 0 {
                return (true, ci.r18_r20);
            }
            ci.r26 = ci.r26.wrapping_sub(1);
            if ci.r26 & 0x8000 != 0 {
                return (false, ci.r18_r20);
            }
            i = i.wrapping_add(2);
        }
    }

    /// 0x9495F5
    pub(crate) fn block_coll_handle_vert_right_to_left(&mut self, amt: i32) -> (bool, i32) {
        let r28 = self.samus_get_xpos_span();
        let sx = self.m.samus_x_radius().wrapping_add(self.m.samus_x_pos()).wrapping_sub(1);
        let (r24, v1) = self.vert_row(amt, sx);
        let mut ci = CollInfo { r18_r20: amt, r24, r26: 0, r28, r32: v1 };
        let mut i = 2 * self.m.cur_block_index();
        loop {
            if self.block_coll_vert_check_coll(&mut ci, i) & 1 != 0 {
                return (true, ci.r18_r20);
            }
            ci.r26 = ci.r26.wrapping_add(1);
            if ci.r28 < ci.r26 {
                return (false, ci.r18_r20);
            }
            i = i.wrapping_sub(2);
        }
    }

    /// 0x94952C — `kBlockColl_Vert_CheckColl[type]`.
    pub(crate) fn block_coll_vert_check_coll(&mut self, ci: &mut CollInfo, k: u16) -> u8 {
        self.m.set_cur_block_index(k >> 1);
        let b = self.m.cur_block_index();
        match (self.level_data(b) & 0xF000) >> 12 {
            0 | 4 | 6 => 0, // ClearCarry_4
            1 => {
                // 0x948FDA BlockColl_Vert_Slope
                let v0 = (self.bts(b) & 0x1F) as u16;
                if v0 < 5 {
                    self.block_coll_slope_square(ci, v0, b, true)
                } else {
                    self.hit_unported("BlockColl_Vert_Slope_NonSquare (slope)");
                    0
                }
            }
            _ => {
                self.hit_unported("kBlockColl_Vert_CheckColl (block type not ported)");
                0
            }
        }
    }

    /// 0x949543
    pub(crate) fn block_coll_handle_horiz(&mut self, amt: i32) -> (bool, i32) {
        let r28 = self.samus_get_ypos_span();
        let top = self.m.samus_y_pos().wrapping_sub(self.m.samus_y_radius());
        let prod = ((top >> 4) as u8 as u16) * (self.m.room_width_in_blocks() as u8 as u16);
        let x = (amt.wrapping_add(pair32(self.m.samus_x_pos(), self.m.samus_x_subpos())) >> 16) as u16;
        let r = self.m.samus_x_radius();
        let v1 = if amt >= 0 { r.wrapping_add(x).wrapping_sub(1) } else { x.wrapping_sub(r) };
        let mut v2 = 2 * prod.wrapping_add(v1 >> 4);
        let mut ci = CollInfo { r18_r20: amt, r24: x, r26: r28, r28, r32: v1 };
        loop {
            if self.block_coll_horiz_check_coll(&mut ci, v2) & 1 != 0 {
                return (true, ci.r18_r20);
            }
            v2 = v2.wrapping_add(self.m.room_width_in_blocks().wrapping_mul(2));
            ci.r26 = ci.r26.wrapping_sub(1);
            if ci.r26 & 0x8000 != 0 {
                return (false, ci.r18_r20);
            }
        }
    }

    /// `kBlockColl_Horiz_CheckColl[type]`
    pub(crate) fn block_coll_horiz_check_coll(&mut self, ci: &mut CollInfo, k: u16) -> u8 {
        self.m.set_cur_block_index(k >> 1);
        let b = self.m.cur_block_index();
        match (self.level_data(b) & 0xF000) >> 12 {
            0 | 4 | 6 => 0,
            1 => {
                // 0x948FBB BlockColl_Horiz_Slope
                let v0 = (self.bts(b) & 0x1F) as u16;
                if v0 < 5 {
                    self.block_coll_slope_square(ci, v0, b, false)
                } else {
                    self.hit_unported("BlockColl_Horiz_Slope_NonSquare (slope)");
                    0
                }
            }
            _ => {
                self.hit_unported("kBlockColl_Horiz_CheckColl (block type not ported)");
                0
            }
        }
    }

    /// 0x948DBD (vertical) / 0x948D2B (horizontal): "square" slope
    /// blocks (solid quarter and half blocks).
    pub(crate) fn block_coll_slope_square(&mut self, ci: &mut CollInfo, a: u16, k: u16, vert: bool) -> u8 {
        let dd6 = (self.bts(k) >> 6) as u16;
        let (shift, flipbit) = if vert { (2, 1) } else { (3, 2) };
        let v2 = (4 * a + (dd6 ^ ((ci.r32 & 8) >> shift))) as usize;
        let (pos, rad) = if vert {
            (self.m.samus_x_pos(), self.m.samus_x_radius())
        } else {
            (self.m.samus_y_pos(), self.m.samus_y_radius())
        };
        let solid = |i: usize| TAB_948E54.get(i).copied().unwrap_or(0) != 0;
        let hit = if ci.r26 == 0 {
            if rad.wrapping_add(pos).wrapping_sub(1) & 8 == 0 { solid(v2) } else { solid(v2) || solid(v2 ^ flipbit) }
        } else if ci.r26 != ci.r28 || pos.wrapping_sub(rad) & 8 == 0 {
            solid(v2) || solid(v2 ^ flipbit)
        } else {
            solid(v2 ^ flipbit)
        };
        if !hit {
            return 0;
        }
        let (spos, srad) = if vert {
            (self.m.samus_y_pos(), self.m.samus_y_radius())
        } else {
            (self.m.samus_x_pos(), self.m.samus_x_radius())
        };
        if ci.r18_r20 < 0 {
            let mut v5 = srad.wrapping_add(ci.r32 | 7).wrapping_add(1).wrapping_sub(spos) as i16;
            if v5 >= 0 {
                v5 = 0;
            }
            ci.r18_r20 = (v5 as i32) << 16;
            if vert {
                self.m.set_samus_y_subpos(0);
            } else {
                self.m.set_samus_x_subpos(0);
            }
        } else {
            let mut v4 = (ci.r32 & 0xFFF8).wrapping_sub(srad).wrapping_sub(spos) as i16;
            if v4 < 0 {
                v4 = 0;
            }
            ci.r18_r20 = (v4 as i32) << 16;
            if vert {
                self.m.set_samus_y_subpos(0xFFFF);
                self.m.set_samus_pos_adjusted_by_slope_flag(1);
            } else {
                self.m.set_samus_x_subpos(0xFFFF);
            }
        }
        1
    }

    /// 0x9496AB
    pub(crate) fn samus_coll_detect_changed_pose(&mut self, amt: i32) -> i32 {
        let hi = (amt >> 16) as u16;
        let abs = if (hi as i16) < 0 { hi.wrapping_neg() } else { hi };
        if abs & 0xFFF8 == 0 {
            return self.coll_detect_due_to_pose_change_single_block(amt);
        }
        let a = self.coll_detect_due_to_pose_change_single_block((((hi & 0xFFF0) | 8) as i16 as i32) << 16);
        if self.m.samus_collision_flag() != 0 {
            return a;
        }
        self.coll_detect_due_to_pose_change_single_block(amt)
    }

    /// 0x9496E3
    pub(crate) fn coll_detect_due_to_pose_change_single_block(&mut self, amt: i32) -> i32 {
        self.m.set_samus_collision_direction(self.m.samus_collision_direction() | 0xF);
        self.m.set_flag_samus_in_quicksand(0);
        let (flag, a) = if self.m.nmi_frame_counter_word() & 1 == 0 {
            self.block_coll_handle_vert_left_to_right(amt)
        } else {
            self.block_coll_handle_vert_right_to_left(amt)
        };
        self.m.set_samus_collision_flag(flag as u16);
        a.wrapping_abs()
    }

    /// 0x94A46F — missile moving horizontally against blocks.
    pub(crate) fn block_coll_missile_horiz(&mut self, k: u16) -> u8 {
        let v1 = (k >> 1) as usize;
        let amt = (self.m.projectile_bomb_x_speed(v1) as i16 as i32) << 8;
        let prod = ((self.m.projectile_y_pos(v1) >> 4) as u8 as u16) * (self.m.room_width_in_blocks() as u8 as u16);
        let (hi, lo) = add_hi_lo(self.m.projectile_x_pos(v1), self.m.projectile_bomb_x_subpos(v1), amt as u32);
        self.m.set_projectile_x_pos(v1, hi);
        self.m.set_projectile_bomb_x_subpos(v1, lo);
        let _ = prod;
        if (((hi >> 8) as u8 as u16).wrapping_sub(self.m.room_width_in_scrolls()) as i16) >= 0 {
            return 0;
        }
        self.hit_unported("BlockShotReactHoriz (shot against a block)");
        0
    }
}
