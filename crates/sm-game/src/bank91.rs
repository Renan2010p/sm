//! Bank $91 — Samus: poses, initialization, demo/automatic input (`sm_91.c`).

use crate::Game;
use crate::consts::*;

const fn f16(f: u32) -> u16 {
    f as u16
}

impl Game {
    /// 0x91E00D
    pub(crate) fn samus_initialize(&mut self) {
        let r18 = self.m.debug_invincibility();
        for a in 0xA02..=0xE0Bu32 {
            self.set_ram_u8(a, 0);
        }
        if self.m.game_state() != 40 {
            self.m.set_frame_handler_alfa(f16(fnEmptyFunction));
            if self.m.loading_game_state() == 34 {
                self.hit_unported("Samus_Initialize (Ceres exploding)");
                return;
            }
            self.m.set_frame_handler_beta(f16(fnSamus_Func16));
            self.m.set_samus_draw_handler(f16(fnSamusDrawHandler_Default));
            self.m.set_samus_momentum_routine_index(0);
            self.m.set_samus_special_transgfx_index(0);
            self.m.set_samus_hurt_switch_index(0);
            self.m.set_samus_input_handler(f16(fnSamus_InputHandler_E913));
            self.m.set_debug_invincibility(r18);
        }
        self.m.set_samus_new_pose(0xFFFF);
        self.m.set_samus_new_pose_interrupted(0xFFFF);
        self.m.set_samus_new_pose_transitional(0xFFFF);
        let gamma = if self.m.area_index() == 6 { fnSamus_Func3 } else { fnnullsub_152 };
        self.m.set_frame_handler_gamma(f16(gamma));
        self.m.set_samus_movement_handler(f16(fnSamus_MovementHandler_Normal));
        self.m.set_unused_word_7e0a5e((-2764i16) as u16);
        self.m.set_samus_prev_health_for_flash(50);
        self.m.set_samus_visor_palette_timer_index(1537);
        for i in 0..10 {
            self.m.set_projectile_bomb_pre_instructions(i, f16(fnProjPreInstr_Empty));
        }
        self.m.set_grapple_beam_function(f16(fnGrappleBeamFunc_Inactive));
        self.m.set_enable_horiz_slope_coll(3);
        self.m.set_samus_hurt_flash_counter(0);
        self.m.set_samus_special_super_palette_flags(0);
        self.m.set_absolute_moved_last_frame_x_fract(0);
        self.m.set_absolute_moved_last_frame_x(1);
        self.m.set_absolute_moved_last_frame_y_fract(0);
        self.m.set_absolute_moved_last_frame_y(1);
        for i in 0..256 {
            self.m.set_hdma_table_1(i, 255);
        }
        self.m.set_samus_y_subaccel(0x1C00);
        self.m.set_samus_y_accel(0);
        self.m.set_fx_y_pos(0xFFFF);
        self.m.set_lava_acid_y_pos(0xFFFF);
        self.update_beam_tiles_and_palette();
        self.m.set_cinematic_function(0);
        self.m.set_samus_pose(0);
        self.set_ram_u16(sm_types::vars::SAMUS_POSE_X_DIR.addr, 0);
        self.m.set_samus_prev_pose(0);
        self.set_ram_u16(sm_types::vars::SAMUS_PREV_POSE_X_DIR.addr, 0);
        self.m.set_samus_last_different_pose(0);
        self.set_ram_u16(sm_types::vars::SAMUS_LAST_DIFFERENT_POSE_X_DIR.addr, 0);
        self.m.set_enemy_index_to_shake(0xFFFF);
        self.m.set_hud_item_index(0);
        self.m.set_samus_auto_cancel_hud_item_index(0);
        self.m.set_samus_invincibility_timer(0);
        self.m.set_samus_knockback_timer(0);
        self.m.set_samus_hurt_flash_counter(0);
        self.m.set_debug_invincibility(0);
        if self.m.game_state() == 40 {
            self.hit_unported("Samus_Initialize: LoadDemoData");
            return;
        }
        self.m.set_samus_prev_health_for_flash(self.m.samus_health());
    }
}
