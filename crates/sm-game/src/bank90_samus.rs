//! Bank $90 — Samus: movement and physics, animation, drawing, arm cannon and missiles
//! (`sm_90.c`).
//!
//! Speeds and displacements are 16.16 fixed point (`i32`: integer part
//! in the high 16 bits), like the game's `speed`/`subspeed` pairs.

use sm_types::math::add_hi_lo;
use sm_types::vars;

use crate::Game;
use crate::bank91_samus::{PoseField, f16};
use crate::consts::*;

/// `kPlayerPoseToPtr`
const PLAYER_POSE_TO_PTR: u32 = 0x90_C7DF;
const ATMOSPHERIC_GFX_ANIM_TIMERS: u32 = 0x90_8B93;
const ATMOSPHERIC_TYPE_NUM_FRAMES: u32 = 0x90_8BEF;
const DRAW_ARM_CANNON_TAB2: u32 = 0x90_C7A5;
const SAMUS_ANIMATION_DELAY_DATA: u32 = 0x91_B010;
const DEFAULT_ANIM_FRAME_PTR: u32 = 0x91_B5D1;
const SPEED_BOOST_TO_ANIM_FRAME_PTR: u32 = 0x91_B5DE;
const SPEED_BOOST_TO_CTR: u32 = 0x91_B61F;
const SAMUS_POSE_TO_SPRITEMAP_TOP: u32 = 0x92_9263;
const SAMUS_POSE_TO_SPRITEMAP_BOTTOM: u32 = 0x92_945D;
const SAMUS_FRAMES_FOR_UNDERWATER_SFX: u32 = 0x90_A514;
const OFF_90B5BB: u32 = 0x90_B5BB;
const OFF_90B609: u32 = 0x90_B609;

const DRAW_ARM_CANNON_CHAR: [u16; 10] =
    [0x281f, 0x281f, 0x281f, 0x681f, 0xa81f, 0xe81f, 0x281f, 0x681f, 0x681f, 0x681f];
const DIR_TO_VEL_MULT16_X: [i16; 10] = [0, 16, 16, 16, 0, 0, -16, -16, -16, 0];
const DIR_TO_VEL_MULT16_Y: [i16; 10] = [-16, -16, 0, 16, 16, 16, 16, 0, -16, -16];
const NON_BEAM_PROJECTILE_COOLDOWNS: [u8; 9] = [0, 0xa, 0x14, 0x28, 0, 0x10, 0, 0, 0];
const NON_BEAM_PROJECTILE_SFX: [u16; 9] = [0, 3, 4, 0, 0, 0, 0, 0, 0];
const PROJECTILE_ORIGIN_OFFSETS3_X: [i16; 10] = [2, 13, 11, 13, 2, -5, -14, -11, -19, -2];
const PROJECTILE_ORIGIN_OFFSETS3_Y: [i16; 10] = [-8, -13, 1, 4, 13, 13, 4, 1, -19, -8];
const PROJECTILE_ORIGIN_OFFSETS4_X: [i16; 10] = [2, 15, 15, 13, 2, -5, -13, -13, -15, -2];
const PROJECTILE_ORIGIN_OFFSETS4_Y: [i16; 10] = [-8, -16, -2, 1, 13, 13, 1, -2, -16, -8];
const MOVE_DOWN_SET_POSE_CALC_INPUT_TAB0: [u8; 28] =
    [0, 0, 4, 4, 1, 0, 4, 2, 4, 4, 0, 0, 0, 0, 4, 4, 0, 3, 4, 4, 4, 0, 4, 4, 4, 4, 4, 4];
const MOVE_DOWN_SET_POSE_CALC_INPUT_TAB1: [u8; 28] =
    [4, 4, 0, 0, 4, 4, 0, 4, 1, 2, 0, 4, 4, 0, 4, 4, 4, 4, 3, 3, 0, 4, 4, 4, 4, 0, 4, 4];
const SET_SPEED_FOR_KNOCKBACK_Y_SPEED: [u16; 3] = [5, 2, 2];
const SET_SPEED_FOR_KNOCKBACK_Y_SUBSPEED: [u16; 3] = [0, 0, 0];
const EXTRA_RUNSPEED_TAB0: u16 = 0;
const EXTRA_RUNSPEED_TAB1: u16 = 0x1000;
const EXTRA_RUNSPEED_TAB2: u16 = 7;
const EXTRA_RUNSPEED_TAB3: u16 = 0;
const EXTRA_RUNSPEED_TAB4: u16 = 2;
const EXTRA_RUNSPEED_TAB5: u16 = 0;
const FOOTSTEP_ROOM_FLAGS: [u8; 16] = [1, 0, 0, 0, 0, 2, 0, 4, 0, 4, 4, 4, 4, 0, 4, 0];
const SAMUS_FOOTSTEP_FRAME: [u8; 10] = [0, 0, 1, 0, 0, 0, 0, 1, 0, 0];
const FLAG_SHOULD_ARM_CANNON_BE_OPEN: [u16; 6] = [0, 1, 1, 0, 1, 0];

const BUTTON_LEFT: u16 = 0x0200;
const BUTTON_RIGHT: u16 = 0x0100;

/// `__PAIR32__(hi, lo)`
#[inline]
pub(crate) fn pair32(hi: u16, lo: u16) -> i32 {
    ((hi as u32) << 16 | lo as u32) as i32
}

/// `INT16_SHL16(x)`
#[inline]
pub(crate) fn shl16(x: i16) -> i32 {
    (x as i32) << 16
}

impl Game {
    // ---------------------------------------------------- dispatchers

    /// `CallFrameHandlerAlfa`
    pub(crate) fn call_frame_handler_alfa(&mut self, ea: u32) {
        match ea {
            fnEmptyFunction => {}
            fnSamus_FrameHandlerAlfa_Func12 => self.samus_frame_handler_alfa_func12(),
            fnSamus_FrameHandlerAlfa_Func13 => {
                // 0x90E713
                self.handle_projectile();
                self.samus_func10();
            }
            _ => self.hit_unported_at("CallFrameHandlerAlfa", ea),
        }
    }

    /// `CallFrameHandlerBeta`
    pub(crate) fn call_frame_handler_beta(&mut self, ea: u32) {
        match ea {
            fnEmptyFunction | fnj_HandleDemoRecorder_2 | fnj_HandleDemoRecorder_2_0 => {}
            fnSamus_Func15 => self.samus_func15(),
            _ => self.hit_unported_at("CallFrameHandlerBeta", ea),
        }
    }

    /// `CallSamusDrawHandler`
    pub(crate) fn call_samus_draw_handler(&mut self, ea: u32) {
        match ea {
            fnnullsub_152 | fnnullsub_156 => {}
            fnSamusDrawHandler_Default => {
                // 0x90EB52
                self.handle_charging_beam_gfx_audio();
                self.sub_90eb55();
            }
            _ => self.hit_unported_at("CallSamusDrawHandler", ea),
        }
    }

    /// `CallSamusInputHandler`
    pub(crate) fn call_samus_input_handler(&mut self, ea: u32) {
        match ea {
            fnnullsub_152 => {}
            fnSamus_InputHandler_E91D => {
                // 0x90E91D
                self.demo_object_input_handler();
                self.samus_input_handler_dispatch();
            }
            _ => self.hit_unported_at("CallSamusInputHandler", ea),
        }
    }

    /// `CallSamusMovementHandler`
    pub(crate) fn call_samus_movement_handler(&mut self, ea: u32) {
        match ea {
            fnnullsub_152 => {}
            fnSamus_MovementHandler_Normal => {
                if self.m.time_is_frozen_flag() == 0 {
                    self.samus_movement_dispatch();
                    self.samus_update_speed_echo_pos();
                }
            }
            fnSamus_MoveHandler_Knockback => {
                match self.m.knockback_dir() {
                    1 | 2 => {
                        // 0x90DF53 Samus_MoveHandler_Knockback_Up
                        self.samus_bomb_jump_rising_x_movement();
                        self.samus_move_y_with_speed_calc();
                        self.samus_clear_move_vars();
                    }
                    _ => {
                        self.hit_unported("kSamus_MoveHandler_Knockback[0/3/4/5]");
                        return;
                    }
                }
                self.m.set_input_to_pose_calc(0);
            }
            _ => self.hit_unported_at("CallSamusMovementHandler", ea),
        }
    }

    /// `kSamusMovementHandlers[samus_movement_type]`
    pub(crate) fn samus_movement_dispatch(&mut self) {
        match self.m.samus_movement_type() {
            0 => self.samus_movement_00_standing(),
            1 => self.samus_movement_01_running(),
            3 => self.samus_movement_03_spin_jumping(),
            6 => self.samus_movement_06_falling(),
            0x0A => {
                // 0x90A5FC
                self.m.set_input_to_pose_calc(0);
                self.samus_move_no_speed_calc_y();
            }
            _ => self.hit_unported("kSamusMovementHandlers (movement type not ported)"),
        }
    }

    // -------------------------------------------- Samus frame (intro)

    /// 0x90E692
    pub(crate) fn handle_controller_input_for_game_physics(&mut self) {
        let f = self.m.frame_handler_alfa() as u32 | 0x90_0000;
        self.call_frame_handler_alfa(f);
    }

    /// 0x90E722
    pub(crate) fn handle_samus_movement_and_pause(&mut self) {
        let f = self.m.frame_handler_beta() as u32 | 0x90_0000;
        self.call_frame_handler_beta(f);
    }

    /// 0x90E6C9
    pub(crate) fn samus_frame_handler_alfa_func12(&mut self) {
        self.m.set_samus_new_pose(0xFFFF);
        self.m.set_samus_new_pose_interrupted(0xFFFF);
        self.m.set_samus_new_pose_transitional(0xFFFF);
        self.m.set_samus_momentum_routine_index(0);
        self.m.set_samus_special_transgfx_index(0);
        self.m.set_samus_hurt_switch_index(0);
        self.m.set_controller1_input_for_demo(self.m.joypad1_lastkeys());
        self.m.set_controller1_new_input_for_demo(self.m.joypad1_newkeys());
        self.m.set_demo_backup_prev_controller_input(self.m.joypad1_input_samusfilter());
        self.m.set_demo_backup_prev_controller_input_new(self.m.joypad1_newinput_samusfilter());
        self.samus_set_radius();
        self.samus_update_suit_palette_index();
        let f = self.m.samus_input_handler() as u32 | 0x90_0000;
        self.call_samus_input_handler(f);
        if self.unported.is_some() {
            return;
        }
        self.samus_determine_accel_y();
        self.block_inside_detection();
        self.samus_handle_hud_specific_behavior_and_projs();
        self.samus_func10();
    }

    /// 0x90EB02
    pub(crate) fn samus_func10(&mut self) {
        let m = &mut self.m;
        m.set_projectile_init_speed_samus_moved_left(0);
        m.set_projectile_init_speed_samus_moved_left_fract(0);
        m.set_projectile_init_speed_samus_moved_right(0);
        m.set_projectile_init_speed_samus_moved_right_fract(0);
        m.set_projectile_init_speed_samus_moved_up(0);
        m.set_projectile_init_speed_samus_moved_up_fract(0);
        m.set_projectile_init_speed_samus_moved_down(0);
        m.set_projectile_init_speed_samus_moved_down_fract(0);
        m.set_samus_anim_frame_skip(0);
        m.set_new_projectile_direction_changed_pose(0);
        m.set_unused_word_7e0dfa(m.unused_word_7e0dfa() << 8);
        let w = self.ram_u16(vars::SAMUS_POSE_X_DIR.addr);
        self.set_ram_u16(0xA10, w);
    }

    /// 0x90E833
    pub(crate) fn samus_func15(&mut self) {
        self.m.set_samus_contact_damage_index(0);
        let f = self.m.samus_movement_handler() as u32 | 0x90_0000;
        self.call_samus_movement_handler(f);
        if self.unported.is_some() {
            return;
        }
        self.samus_animate();
        self.samus_hit_interruption();
        self.samus_handle_trans_from_block_coll();
        self.samus_handle_transitions();
        if self.unported.is_some() {
            return;
        }
        self.samus_handle_palette();
        self.m.set_joypad1_lastkeys(self.m.controller1_input_for_demo());
        self.m.set_joypad1_newkeys(self.m.controller1_new_input_for_demo());
        self.m.set_joypad1_input_samusfilter(self.m.demo_backup_prev_controller_input());
        self.m.set_joypad1_newinput_samusfilter(self.m.demo_backup_prev_controller_input_new());
    }

    /// 0x90EC22
    pub(crate) fn samus_set_radius(&mut self) {
        self.m.set_samus_y_radius(self.pose_param(self.m.samus_pose(), PoseField::YRadius) as u16);
        self.m.set_samus_x_radius(5);
    }

    /// 0x90ECB6
    pub(crate) fn samus_update_suit_palette_index(&mut self) {
        let eq = self.m.equipped_items();
        self.m.set_samus_suit_palette_index(if eq & 0x20 != 0 {
            4
        } else if eq & 1 != 0 {
            2
        } else {
            0
        });
    }

    /// `Samus_GetBottom_R18`
    pub(crate) fn samus_get_bottom_r18(&self) -> u16 {
        self.m
            .samus_y_pos()
            .wrapping_add(self.pose_param(self.m.samus_pose(), PoseField::YRadius) as u16)
            .wrapping_sub(1)
    }

    /// `Samus_GetTop_R20`
    pub(crate) fn samus_get_top_r20(&self) -> u16 {
        self.m.samus_y_pos().wrapping_sub(self.pose_param(self.m.samus_pose(), PoseField::YRadius) as u16)
    }

    /// Physical medium around a height `r` (pattern repeated in the C code):
    /// 0 = air, 1 = water (FX), 2 = lava/acid.
    pub(crate) fn liquid_at(&self, r: u16) -> u8 {
        let fx = self.m.fx_y_pos();
        if fx & 0x8000 != 0 {
            let lava = self.m.lava_acid_y_pos();
            if lava & 0x8000 == 0 && (lava.wrapping_sub(r) as i16) < 0 {
                return 2;
            }
        } else if (fx.wrapping_sub(r) as i16) < 0 && self.m.fx_liquid_options() & 4 == 0 {
            return 1;
        }
        0
    }

    /// 0x909C5B
    pub(crate) fn samus_determine_accel_y(&mut self) {
        let (sub, acc) = if self.m.equipped_items() & 0x20 != 0 {
            (0x1c00, 0)
        } else {
            match self.liquid_at(self.samus_get_bottom_r18()) {
                1 => (0x800, 0),
                2 => (0x900, 0),
                _ => (0x1c00, 0),
            }
        };
        self.m.set_samus_y_subaccel(sub);
        self.m.set_samus_y_accel(acc);
    }

    /// `Samus_HandleHudSpecificBehaviorAndProjs`
    pub(crate) fn samus_handle_hud_specific_behavior_and_projs(&mut self) {
        let pose = self.m.samus_pose();
        let run_proj = if pose == 0 || pose == 0x9B {
            true
        } else {
            self.samus_handle_cooldown();
            self.handle_switching_hud_selection();
            if self.unported.is_some() {
                return;
            }
            match self.m.samus_movement_type() {
                0 | 1 | 2 | 5 | 6 | 16 | 21 => self.hud_selection_handler_normal(),
                3 | 10 | 13 | 20 | 25 | 27 => {
                    // 0x90DDB6 HudSelectionHandler_JumpEtc
                    if self.m.grapple_beam_function() != f16(fnGrappleBeamFunc_Inactive) {
                        self.m.set_grapple_beam_function(f16(fnGrappleBeamFunc_Cancel));
                        self.hud_selection_handler_normal();
                    }
                }
                _ => {
                    self.hit_unported("kHandleHudSpecificBehaviorAndProjs (morph/grapple/turning)");
                    return;
                }
            }
            self.m.time_is_frozen_flag() == 0
        };
        if run_proj {
            self.handle_projectile();
        }
    }

    /// 0x90AC1C
    pub(crate) fn samus_handle_cooldown(&mut self) {
        if self.m.time_is_frozen_flag() != 0 {
            self.m.set_cooldown_timer(32);
        } else {
            let c = self.m.cooldown_timer();
            if c != 0 && (c & 0x8000 != 0 || c.wrapping_sub(1) & 0x8000 != 0) {
                self.m.set_cooldown_timer(0);
            } else if c != 0 {
                self.m.set_cooldown_timer(c - 1);
            }
        }
    }

    /// `HandleSwitchingHudSelection`
    pub(crate) fn handle_switching_hud_selection(&mut self) {
        let r18 = self.m.hud_item_index();
        let y_new = self.m.button_config_itemcancel_y() & self.m.joypad1_newkeys() != 0;
        let sel_new = self.m.button_config_itemswitch() & self.m.joypad1_newkeys() != 0;
        if y_new || sel_new {
            self.hit_unported("HandleSwitchingHudSelection (switch HUD item)");
            return;
        }
        if self.m.hud_item_index() == r18 {
            let c = self.m.hud_item_changed_this_frame();
            self.m.set_hud_item_changed_this_frame(if (c.wrapping_sub(2) as i16) >= 0 { 2 } else { c + 1 });
        } else {
            self.m.set_hud_item_changed_this_frame(1);
        }
    }

    /// 0x90DD3D
    pub(crate) fn hud_selection_handler_normal(&mut self) {
        let v0 = if self.m.grapple_beam_function() == f16(fnGrappleBeamFunc_Inactive) {
            if self.m.time_is_frozen_flag() != 0 { 10 } else { 2 * self.m.hud_item_index() }
        } else {
            8
        };
        match v0 >> 1 {
            1 | 2 => self.hud_selection_handler_missiles_or_super_missiles(),
            0 | 3 => {
                // 0x90B80D HudSelectionHandler_NothingOrPowerBombs (no shot)
                self.m.set_prev_beam_charge_counter(self.m.flare_counter());
                let shoot = self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0;
                if self.m.hyper_beam_flag() != 0 || self.m.equipped_beams() & 0x1000 == 0 {
                    if shoot {
                        self.hit_unported("FireUnchargedBeam");
                    }
                } else if self.m.new_projectile_direction_changed_pose() != 0 || shoot || self.m.flare_counter() != 0 {
                    self.hit_unported("HudSelectionHandler_NothingOrPowerBombs (charged beam)");
                }
            }
            _ => self.hit_unported("kHudSelectionHandler_Normal (beam/power bomb/grapple/x-ray)"),
        }
    }

    /// 0x90BE62
    pub(crate) fn hud_selection_handler_missiles_or_super_missiles(&mut self) {
        let shoot = self.m.button_config_shoot_x();
        if (shoot & self.m.joypad1_newkeys() == 0 && shoot & self.m.joypad1_newinput_samusfilter() == 0)
            || self.samus_can_fire_super_missile() & 1 == 0
        {
            return;
        }
        let dec_counter = |g: &mut Game| {
            let c = g.m.projectile_counter().wrapping_sub(1);
            g.m.set_projectile_counter(c);
        };
        let has_ammo = if self.m.hud_item_index() != 2 {
            self.m.samus_missiles() != 0
        } else {
            self.m.samus_super_missiles() != 0
        };
        if !has_ammo {
            dec_counter(self);
            return;
        }
        let mut v0: u16 = 0;
        while self.m.projectile_damage((v0 >> 1) as usize) != 0 {
            v0 += 2;
            if (v0.wrapping_sub(10) as i16) >= 0 {
                dec_counter(self);
                return;
            }
        }
        let r20 = v0;
        if self.init_projectile_position_direction(r20) & 1 != 0 {
            return;
        }
        self.m.set_projectile_invincibility_timer(20);
        if self.m.hud_item_index() == 2 {
            self.m.set_samus_super_missiles(self.m.samus_super_missiles().wrapping_sub(1));
        } else {
            self.m.set_samus_missiles(self.m.samus_missiles().wrapping_sub(1));
        }
        let v1 = (r20 >> 1) as usize;
        self.m.set_projectile_timers(v1, 4);
        let hud = self.m.hud_item_index();
        let t = self.m.projectile_type(v1) | hud.swap_bytes() | 0x8000;
        self.m.set_projectile_type(v1, t);
        let v4 = (hud & 0xF) as usize;
        if self.m.cinematic_function() == 0 {
            self.queue_sfx1_max6(NON_BEAM_PROJECTILE_SFX[v4.min(8)]);
        }
        self.initialize_projectile_speed(r20, 0);
        self.initialize_projectile(r20);
        let v7 = self.m.projectile_type(v1);
        self.m.set_projectile_bomb_pre_instructions(
            v1,
            if v7 & 0x200 != 0 { f16(fnProjPreInstr_SuperMissile) } else { f16(fnProjPreInstr_Missile) },
        );
        self.m.set_cooldown_timer(NON_BEAM_PROJECTILE_COOLDOWNS[((v7 >> 8) & 0xF).min(8) as usize] as u16);
        if self.m.samus_auto_cancel_hud_item_index() != 0 {
            self.m.set_hud_item_index(0);
            self.m.set_samus_auto_cancel_hud_item_index(0);
            return;
        }
        let still = if self.m.hud_item_index() == 2 {
            self.m.samus_super_missiles() != 0
        } else {
            self.m.samus_missiles() != 0
        };
        if !still {
            self.m.set_hud_item_index(0);
        }
    }

    /// 0x90AC5A
    pub(crate) fn samus_can_fire_super_missile(&mut self) -> u8 {
        let pc = self.m.projectile_counter();
        let ok = if self.m.hud_item_index() != 2 {
            (pc.wrapping_sub(5) as i16) < 0
        } else {
            (pc.wrapping_sub(4) as i16) < 0
        };
        if ok && self.m.cooldown_timer() as u8 == 0 {
            self.m.set_cooldown_timer(1);
            self.m.set_projectile_counter(pc.wrapping_add(1));
            return 1;
        }
        0
    }

    /// `Samus_HitInterruption`
    pub(crate) fn samus_hit_interruption(&mut self) {
        if self.m.samus_knockback_timer() != 0 {
            if (self.m.debug_invincibility().wrapping_sub(7) as i16) < 0 {
                if self.m.time_is_frozen_flag() == 0 && self.m.knockback_dir() == 0 {
                    let r = match self.m.samus_movement_type() {
                        0..=3 | 5 | 13 | 16 | 20 | 21 => {
                            // 0x90DEFA Samus_HitInterrupt_Stand
                            self.m.set_samus_new_pose_interrupted(if self.m.samus_pose_x_dir() == 4 { 84 } else { 83 });
                            1
                        }
                        _ => {
                            self.hit_unported("kSamusHitInterrupts (morph/fall/grapple/spin)");
                            return;
                        }
                    };
                    if r & 1 != 0 {
                        self.m.set_samus_special_transgfx_index(1);
                    }
                }
            } else {
                self.m.set_samus_invincibility_timer(0);
                self.m.set_samus_knockback_timer(0);
            }
        } else if self.m.knockback_dir() != 0 {
            if self.m.samus_movement_type() == 0x0A {
                if (self.m.flare_counter().wrapping_sub(16) as i16) >= 0 {
                    self.queue_sfx1_max6(0x41);
                }
                self.m.set_samus_new_pose_transitional(if self.m.samus_pose_x_dir() == 4 { 0x2A } else { 0x29 });
            } else {
                if self.m.samus_hurt_switch_index() == 3 {
                    self.m.set_samus_hurt_switch_index(8);
                    return;
                }
                self.m.set_samus_new_pose_transitional(self.m.samus_pose());
            }
            self.m.set_samus_hurt_switch_index(1);
        } else if self.m.bomb_jump_dir() != 0 {
            self.hit_unported("SetupBombJump");
        }
    }

    // ------------------------------------------------- movement

    /// 0x90A383
    pub(crate) fn samus_movement_00_standing(&mut self) {
        let pose = self.m.samus_pose();
        if pose != 0 && pose != 0x9B {
            if (pose == 1 || pose == 2) && self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0 {
                self.m.set_samus_anim_frame_timer(16);
                self.m.set_samus_anim_frame(0);
            }
            self.samus_move_x(0);
            self.samus_move_no_speed_calc_y();
            self.samus_cancel_speed_boost();
            self.m.set_samus_x_extra_run_speed(0);
            self.m.set_samus_x_extra_run_subspeed(0);
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.m.set_samus_x_accel_mode(0);
        } else {
            if self.m.elevator_status() != 0 {
                self.m.set_samus_collision_direction(2);
                self.samus_move_down_no_solid_coll(shl16(1));
            }
            self.m.set_input_to_pose_calc(0);
        }
    }

    /// 0x90A3E5
    pub(crate) fn samus_movement_01_running(&mut self) {
        self.samus_handle_movement_x();
        self.samus_move_no_speed_calc_y();
        if self.m.samus_anim_frame_timer() == 1
            && SAMUS_FOOTSTEP_FRAME.get(self.m.samus_anim_frame() as usize).copied().unwrap_or(0) != 0
        {
            self.samus_footstep_graphics();
            if self.m.cinematic_function() == 0
                && self.m.boss_id() == 0
                && self.m.samus_shine_timer() == 0
                && self.m.speed_boost_counter() & 0x400 == 0
            {
                self.queue_sfx3_max6(6);
            }
        }
    }

    /// `Samus_FootstepGraphics`: `kSamus_FootstepGraphics[area_index]`
    pub(crate) fn samus_footstep_graphics(&mut self) {
        match self.m.area_index() {
            0 => {
                let room = self.m.room_index();
                let maridia = if self.m.cinematic_function() != 0 || (room.wrapping_sub(16) as i16) >= 0 {
                    false
                } else {
                    let f = FOOTSTEP_ROOM_FLAGS[room as usize];
                    if f & 1 == 0 {
                        if f & 2 != 0 { (self.m.samus_y_pos().wrapping_sub(944) as i16) >= 0 } else { f & 4 != 0 }
                    } else {
                        self.m.fx_type() == 10
                    }
                };
                if maridia {
                    self.hit_unported("Samus_FootstepGraphics_Maridia");
                } else {
                    self.samus_footstep_graphics_1();
                }
            }
            4 => self.hit_unported("Samus_FootstepGraphics_Maridia"),
            _ => self.samus_footstep_graphics_1(),
        }
    }

    /// 0x90EE64 — speed booster footstep dust.
    pub(crate) fn samus_footstep_graphics_1(&mut self) {
        if self.m.speed_boost_counter() & 0xFF00 != 1024 {
            return;
        }
        if self.liquid_at(self.samus_get_bottom_r18()) != 0 {
            return;
        }
        let (x, y) = (self.m.samus_x_pos(), self.m.samus_y_pos());
        if self.m.samus_pose_x_dir() == 4 {
            self.m.set_atmospheric_gfx_x_pos(0, x.wrapping_sub(12));
            self.m.set_atmospheric_gfx_x_pos(1, x.wrapping_add(8));
        } else {
            self.m.set_atmospheric_gfx_x_pos(0, x.wrapping_add(12));
            self.m.set_atmospheric_gfx_x_pos(1, x.wrapping_sub(8));
        }
        self.m.set_atmospheric_gfx_y_pos(0, y.wrapping_add(16));
        self.m.set_atmospheric_gfx_y_pos(1, y.wrapping_add(16));
        self.m.set_atmospheric_gfx_frame_and_type(0, 1792);
        self.m.set_atmospheric_gfx_frame_and_type(1, 1792);
        self.m.set_atmospheric_gfx_anim_timer(0, (-32766i16) as u16);
        self.m.set_atmospheric_gfx_anim_timer(1, 3);
    }

    /// 0x90A436
    pub(crate) fn samus_movement_03_spin_jumping(&mut self) {
        let mut r18 = false;
        if self.m.samus_suit_palette_index() & 4 == 0 {
            r18 = self.liquid_at(self.samus_get_top_r20()) != 0;
        }
        if !r18 {
            if self.m.equipped_items() & 0x200 != 0 && self.m.samus_y_dir() == 2 {
                let v = self.ram_u16(vars::SAMUS_Y_SUBSPEED.addr + 1) as i16;
                let (lo, hi) = if self.m.liquid_physics_type() != 0 { (0x80, 0x500) } else { (0x280, 0x500) };
                if v.wrapping_sub(lo) >= 0 && v.wrapping_sub(hi) < 0 {
                    let u = self.m.unused_word_7e0dfa();
                    self.m.set_unused_word_7e0dfa((u & 0xFF00) | 1);
                    if self.m.button_config_jump_a() & self.m.joypad1_newkeys() != 0 {
                        self.samus_init_jump();
                    }
                }
            }
            let pose = self.m.samus_pose();
            if pose == 0x81 || pose == 0x82 {
                self.m.set_samus_contact_damage_index(3);
            } else if (self.m.flare_counter().wrapping_sub(60) as i16) >= 0 {
                self.m.set_samus_contact_damage_index(4);
            }
        } else if self.m.samus_anim_frame_timer() == 1
            && self.rom_u8(SAMUS_FRAMES_FOR_UNDERWATER_SFX + self.m.samus_anim_frame() as u32) != 0
        {
            self.queue_sfx1_max6(0x2F);
        }
        self.samus_spin_jump_movement();
    }

    /// 0x909040
    pub(crate) fn samus_spin_jump_movement(&mut self) {
        self.samus_handle_extra_runspeed_x();
        if self.m.samus_y_dir() == 1
            && (self.m.button_config_jump_a() & self.m.joypad1_lastkeys() == 0 || self.m.samus_y_speed() & 0x8000 != 0)
        {
            self.m.set_samus_y_subspeed(0);
            self.m.set_samus_y_speed(0);
            self.m.set_samus_y_dir(2);
        }
        let ptr = self.samus_determine_speed_table_entry_ptr_x();
        let (flag, mut amt) = self.samus_calc_base_speed_no_decel_x(ptr);
        let keys = self.m.joypad1_lastkeys();
        let keep = flag
            || self.m.samus_x_accel_mode() == 1
            || if self.m.samus_pose_x_dir() == 4 { keys & BUTTON_LEFT != 0 } else { keys & BUTTON_RIGHT != 0 };
        if keep {
            if self.m.samus_x_accel_mode() == 0 {
                self.m.set_samus_x_accel_mode(2);
            }
        } else {
            amt = 0;
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.m.set_samus_collision_flag(0);
            self.m.set_samus_x_accel_mode(0);
        }
        self.samus_move_x(amt);
        if self.samus_wall_jump_check(shl16(8)) == 0 {
            self.samus_move_y_with_speed_calc();
        }
    }

    /// 0x909D35
    pub(crate) fn samus_wall_jump_check(&mut self, mut amt: i32) -> u8 {
        let lmt = self.m.samus_last_different_pose_movement_type();
        if lmt != 3 && lmt != 20 {
            return 0;
        }
        let pose = self.m.samus_pose();
        let frame = self.m.samus_anim_frame();
        let keys = self.m.joypad1_lastkeys();
        let screw = pose == 0x81 || pose == 0x82;
        let late = if screw { (frame.wrapping_sub(27) as i16) >= 0 } else { (frame.wrapping_sub(11) as i16) >= 0 };
        if !late {
            // LABEL_8: near a wall at the start of the jump → wind-up animation.
            if keys & BUTTON_LEFT == 0 {
                if keys & BUTTON_RIGHT == 0 {
                    return 0;
                }
                self.m.set_samus_collision_direction(0);
                let (c, a) = self.samus_check_solid_enemy_coll(amt);
                if !c {
                    self.hit_unported("WallJumpBlockCollDetect");
                    let _ = a;
                    return 0;
                }
            } else {
                self.m.set_samus_collision_direction(1);
                let (c, _a) = self.samus_check_solid_enemy_coll(amt);
                if !c {
                    self.hit_unported("WallJumpBlockCollDetect");
                    return 0;
                }
            }
            self.m.set_samus_anim_frame_timer(1);
            self.m.set_samus_anim_frame(if screw { 26 } else { 10 });
            return 0;
        }
        self.m.set_enemy_index_to_shake(0xFFFF);
        let jump_new = self.m.button_config_jump_a() & self.m.joypad1_newkeys() != 0;
        let dir = if keys & BUTTON_LEFT != 0 {
            1
        } else if keys & BUTTON_RIGHT != 0 {
            0
        } else {
            return 0;
        };
        self.m.set_samus_collision_direction(dir);
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        amt = a;
        if !c {
            self.hit_unported("WallJumpBlockCollDetect");
            return 0;
        }
        if !jump_new {
            return 0;
        }
        if ((amt >> 16) as u16).wrapping_sub(8) as i16 >= 0 {
            return 0;
        }
        self.m.set_input_to_pose_calc(5);
        self.m.set_enemy_index_to_shake(self.m.collision_detection_index());
        1
    }

    /// 0x90A58D
    pub(crate) fn samus_movement_06_falling(&mut self) {
        self.samus_falling_movement();
        let pose = self.m.samus_pose();
        if matches!(pose, 0x29 | 0x2A | 0x67 | 0x68)
            && (self.m.samus_y_speed().wrapping_sub(5) as i16) >= 0
            && (self.m.samus_anim_frame().wrapping_sub(5) as i16) < 0
        {
            self.m.set_samus_anim_frame_timer(8);
            self.m.set_samus_anim_frame(5);
        }
    }

    /// 0x909168
    pub(crate) fn samus_falling_movement(&mut self) {
        self.samus_handle_extra_runspeed_x();
        let ptr = self.samus_determine_speed_table_entry_ptr_x();
        let (_, amt) = self.samus_calc_base_speed_no_decel_x(ptr);
        let keys = self.m.joypad1_lastkeys();
        if self.m.samus_x_accel_mode() != 0 || keys & BUTTON_RIGHT != 0 || keys & BUTTON_LEFT != 0 {
            self.samus_move_x(amt);
        } else {
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.m.set_samus_collision_flag(0);
        }
        // 0x9090C4 Samus_CheckStartFalling
        if self.m.samus_y_dir() == 1 && self.m.samus_y_speed() & 0x8000 != 0 {
            self.m.set_samus_y_subspeed(0);
            self.m.set_samus_y_speed(0);
            self.m.set_samus_y_dir(2);
        }
        self.samus_move_y_with_speed_calc();
    }

    /// 0x908E64
    pub(crate) fn samus_handle_movement_x(&mut self) {
        self.samus_handle_extra_runspeed_x();
        let ptr = self.samus_determine_speed_table_entry_ptr_x();
        let amt = self.samus_calc_base_speed_x(ptr);
        self.samus_move_x(amt);
    }

    /// 0x90973E
    pub(crate) fn samus_handle_extra_runspeed_x(&mut self) {
        let in_liquid = self.m.equipped_items() & 0x20 == 0 && self.liquid_at(self.samus_get_bottom_r18()) != 0;
        let mut add = false;
        if in_liquid
            || self.m.samus_movement_type() != 1
            || self.m.button_config_run_b() & self.m.joypad1_lastkeys() == 0
        {
            if self.m.samus_has_momentum_flag() == 0 {
                self.m.set_samus_x_extra_run_speed(0);
                self.m.set_samus_x_extra_run_subspeed(0);
            }
        } else if self.m.equipped_items() & 0x2000 != 0 {
            if self.m.samus_has_momentum_flag() == 0 {
                self.m.set_samus_has_momentum_flag(1);
                self.m.set_special_samus_palette_timer(1);
                self.m.set_special_samus_palette_frame(0);
                self.m.set_speed_boost_counter(self.rom_u16(SPEED_BOOST_TO_CTR));
            }
            if (self.m.samus_x_extra_run_speed().wrapping_sub(EXTRA_RUNSPEED_TAB2) as i16) >= 0
                && (self.m.samus_x_extra_run_subspeed().wrapping_sub(EXTRA_RUNSPEED_TAB3) as i16) >= 0
            {
                self.m.set_samus_x_extra_run_speed(EXTRA_RUNSPEED_TAB2);
                self.m.set_samus_x_extra_run_subspeed(EXTRA_RUNSPEED_TAB3);
            } else {
                add = true;
            }
        } else {
            if self.m.samus_has_momentum_flag() == 0 {
                self.m.set_samus_has_momentum_flag(1);
                self.m.set_speed_boost_counter(0);
            }
            if (self.m.samus_x_extra_run_speed().wrapping_sub(EXTRA_RUNSPEED_TAB4) as i16) >= 0
                && (self.m.samus_x_extra_run_subspeed().wrapping_sub(EXTRA_RUNSPEED_TAB5) as i16) >= 0
            {
                self.m.set_samus_x_extra_run_speed(EXTRA_RUNSPEED_TAB4);
                self.m.set_samus_x_extra_run_subspeed(EXTRA_RUNSPEED_TAB5);
            } else {
                add = true;
            }
        }
        if add {
            let (hi, lo) = add_hi_lo(
                self.m.samus_x_extra_run_speed(),
                self.m.samus_x_extra_run_subspeed(),
                pair32(EXTRA_RUNSPEED_TAB0, EXTRA_RUNSPEED_TAB1) as u32,
            );
            self.m.set_samus_x_extra_run_speed(hi);
            self.m.set_samus_x_extra_run_subspeed(lo);
        }
        if self.m.speed_boost_counter() & 0xFF00 == 1024 {
            self.m.set_samus_contact_damage_index(1);
        }
    }

    /// 0x909BD1
    pub(crate) fn samus_determine_speed_table_entry_ptr_x(&mut self) -> u16 {
        if self.m.equipped_items() & 0x20 == 0 {
            match self.liquid_at(self.samus_get_bottom_r18()) {
                2 => self.m.set_samus_x_speed_table_pointer(addr_kSamusSpeedTable_LavaAcid_X),
                1 => self.m.set_samus_x_speed_table_pointer(addr_kSamusSpeedTable_Water_X),
                _ => {}
            }
        }
        self.m.samus_x_speed_table_pointer().wrapping_add(12 * self.m.samus_movement_type() as u16)
    }

    /// `SamusSpeedTableEntry` (bank $90): accel, accel_sub, max, max_sub, decel, decel_sub.
    pub(crate) fn speed_entry(&self, k: u16, field: u32) -> u16 {
        self.rom_u16(0x90_0000 | (k as u32 + 2 * field))
    }

    /// Deceleration (with `samus_x_decel_mult`), shared by both CalcBaseSpeed.
    pub(crate) fn samus_decelerate(&mut self, k: u16) {
        let mult = self.m.samus_x_decel_mult();
        let (decel, decel_sub) = (self.speed_entry(k, 4), self.speed_entry(k, 5));
        let delta = if mult != 0 {
            pair32((mult as u16 * (decel as u8 as u16)) >> 8, mult as u16 * ((decel_sub >> 8) as u8 as u16))
        } else {
            pair32(decel, decel_sub)
        };
        let (hi, lo) =
            add_hi_lo(self.m.samus_x_base_speed(), self.m.samus_x_base_subspeed(), delta.wrapping_neg() as u32);
        self.m.set_samus_x_base_speed(hi);
        self.m.set_samus_x_base_subspeed(lo);
        if (hi as i16) < 0 {
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.m.set_samus_x_accel_mode(0);
        }
    }

    /// Acceleration up to the maximum; `true` if it saturated.
    pub(crate) fn samus_accelerate(&mut self, k: u16) -> bool {
        let (hi, lo) = add_hi_lo(
            self.m.samus_x_base_speed(),
            self.m.samus_x_base_subspeed(),
            pair32(self.speed_entry(k, 0), self.speed_entry(k, 1)) as u32,
        );
        self.m.set_samus_x_base_speed(hi);
        self.m.set_samus_x_base_subspeed(lo);
        let (max, max_sub) = (self.speed_entry(k, 2), self.speed_entry(k, 3));
        if is_greater_than_quirked(hi, lo, max, max_sub) {
            self.m.set_samus_x_base_speed(max);
            self.m.set_samus_x_base_subspeed(max_sub);
            return true;
        }
        false
    }

    /// 0x909A7E
    pub(crate) fn samus_calc_base_speed_x(&mut self, k: u16) -> i32 {
        if self.m.samus_x_accel_mode() != 0 {
            self.samus_decelerate(k);
        } else {
            self.samus_accelerate(k);
        }
        pair32(self.m.samus_x_base_speed(), self.m.samus_x_base_subspeed())
    }

    /// 0x909B1F
    pub(crate) fn samus_calc_base_speed_no_decel_x(&mut self, k: u16) -> (bool, i32) {
        let mut rv = false;
        if self.m.samus_x_accel_mode() & 1 != 0 {
            self.samus_decelerate(k);
        } else {
            rv = self.samus_accelerate(k);
        }
        (rv, pair32(self.m.samus_x_base_speed(), self.m.samus_x_base_subspeed()))
    }

    /// 0x908EA9
    pub(crate) fn samus_move_x(&mut self, amt: i32) {
        let mode = self.m.samus_x_accel_mode();
        let dir = self.m.samus_pose_x_dir();
        let right = if mode == 0 || mode == 2 { dir != 4 } else { dir != 8 };
        let amt = if right {
            self.samus_calc_displacement_move_right(amt)
        } else {
            self.samus_calc_displacement_move_left(amt)
        };
        if amt < 0 {
            self.samus_move_left(amt);
        } else {
            self.samus_move_right(amt);
        }
    }

    /// 0x90E4E6
    pub(crate) fn samus_calc_speed_x(&mut self, amt: i32) -> i32 {
        let mut a = (amt as u32)
            .wrapping_add(pair32(self.m.samus_x_extra_run_speed(), self.m.samus_x_extra_run_subspeed()) as u32);
        let div = self.m.samus_x_speed_divisor().min(4);
        a >>= div;
        self.m.set_samus_total_x_speed((a >> 16) as u16);
        self.m.set_samus_total_x_subspeed(a as u16);
        a as i32
    }

    /// 0x90E464
    pub(crate) fn samus_calc_displacement_move_left(&mut self, amt: i32) -> i32 {
        let amt = self.samus_calc_speed_x(amt);
        self.m.set_samus_collision_direction(0);
        let a = pair32(self.m.extra_samus_x_displacement(), self.m.extra_samus_x_subdisplacement()).wrapping_sub(amt);
        samus_clamp_speed(a)
    }

    /// 0x90E4AD
    pub(crate) fn samus_calc_displacement_move_right(&mut self, amt: i32) -> i32 {
        let amt = self.samus_calc_speed_x(amt);
        self.m.set_samus_collision_direction(1);
        let a = amt.wrapping_add(pair32(self.m.extra_samus_x_displacement(), self.m.extra_samus_x_subdisplacement()));
        samus_clamp_speed(a)
    }

    /// 0x909350
    pub(crate) fn samus_move_left(&mut self, amt: i32) {
        let amt = amt.wrapping_neg();
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.hit_unported("Samus_MoveLeft_NoColl (hit a solid enemy)");
            return;
        }
        let r = self.samus_move_right_no_solid_coll(a.wrapping_neg());
        self.m.set_projectile_init_speed_samus_moved_left((r >> 16) as u16);
        self.m.set_projectile_init_speed_samus_moved_left_fract(r as u16);
        if self.m.samus_collision_direction() & 1 != 0 {
            self.m.set_samus_collision_flag(0);
        }
        self.samus_clear_x_speed_if_coll();
        self.samus_align_y_pos_slope();
    }

    /// 0x9093B1
    pub(crate) fn samus_move_right(&mut self, amt: i32) {
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.hit_unported("Samus_MoveRight_NoColl (hit a solid enemy)");
            return;
        }
        let r = self.samus_move_right_no_solid_coll(a);
        self.m.set_projectile_init_speed_samus_moved_right((r >> 16) as u16);
        self.m.set_projectile_init_speed_samus_moved_right_fract(r as u16);
        if self.m.samus_collision_direction() & 1 == 0 {
            self.m.set_samus_collision_flag(0);
        }
        self.samus_clear_x_speed_if_coll();
        self.samus_align_y_pos_slope();
    }

    /// 0x90E5CE
    pub(crate) fn samus_clear_x_speed_if_coll(&mut self) {
        if self.m.samus_collision_flag() != 0 {
            self.m.set_samus_collides_with_solid_enemy(if self.m.samus_collision_direction() != 0 { 8 } else { 4 });
            self.samus_cancel_speed_boost();
            self.m.set_samus_x_extra_run_speed(0);
            self.m.set_samus_x_extra_run_subspeed(0);
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.m.set_samus_x_accel_mode(0);
        } else {
            self.m.set_input_to_pose_calc(0);
            self.m.set_samus_collides_with_solid_enemy(0);
        }
    }

    /// 0x90923F
    pub(crate) fn samus_move_no_speed_calc_y(&mut self) {
        let mut amt = pair32(self.m.extra_samus_y_displacement(), self.m.extra_samus_y_subdisplacement());
        if amt == 0 {
            if self.m.samus_pos_adjusted_by_slope_flag() == 0 {
                amt = pair32(self.m.samus_total_x_speed(), self.m.samus_total_x_subspeed());
            }
            self.samus_move_down(amt.wrapping_add(shl16(1)));
        } else if amt < 0 {
            self.samus_move_up(amt);
        } else {
            self.samus_move_down(amt.wrapping_add(shl16(1)));
        }
    }

    /// 0x9090E2
    pub(crate) fn samus_move_y_with_speed_calc(&mut self) {
        let mut amt = pair32(self.m.samus_y_speed(), self.m.samus_y_subspeed());
        let acc = pair32(self.m.samus_y_accel(), self.m.samus_y_subaccel());
        if self.m.samus_y_dir() == 2 {
            if self.m.samus_y_speed() != 5 {
                let (hi, lo) = add_hi_lo(self.m.samus_y_speed(), self.m.samus_y_subspeed(), acc as u32);
                self.m.set_samus_y_speed(hi);
                self.m.set_samus_y_subspeed(lo);
            }
        } else {
            let (hi, lo) = add_hi_lo(self.m.samus_y_speed(), self.m.samus_y_subspeed(), acc.wrapping_neg() as u32);
            self.m.set_samus_y_speed(hi);
            self.m.set_samus_y_subspeed(lo);
        }
        if self.m.samus_y_dir() != 2 {
            amt = amt.wrapping_neg();
        }
        amt = amt.wrapping_add(pair32(self.m.extra_samus_y_displacement(), self.m.extra_samus_y_subdisplacement()));
        if amt < 0 {
            self.samus_move_up(amt);
        } else {
            self.samus_move_down(amt);
        }
    }

    /// 0x909440
    pub(crate) fn samus_move_down(&mut self, amt: i32) {
        self.m.set_samus_collision_direction(3);
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.hit_unported("Samus_MoveDown_NoColl (standing on a solid enemy)");
            return;
        }
        let r = self.samus_move_down_no_solid_coll(a);
        self.m.set_projectile_init_speed_samus_moved_down_fract(r as u16);
        self.m.set_projectile_init_speed_samus_moved_down((r >> 16) as u16);
        self.samus_move_down_set_pose_calc_input();
    }

    pub(crate) fn samus_move_down_set_pose_calc_input(&mut self) {
        let mt = (self.m.samus_movement_type() as usize).min(27);
        if self.m.samus_collision_flag() != 0 {
            self.m.set_input_to_pose_calc(1 | (MOVE_DOWN_SET_POSE_CALC_INPUT_TAB1[mt] as u16) << 8);
        } else if self.m.input_to_pose_calc() as u8 != 5 {
            self.m.set_input_to_pose_calc(2 | (MOVE_DOWN_SET_POSE_CALC_INPUT_TAB0[mt] as u16) << 8);
        }
    }

    /// 0x9093EC
    pub(crate) fn samus_move_up(&mut self, amt: i32) {
        self.m.set_samus_collision_direction(2);
        let (c, a) = self.samus_check_solid_enemy_coll(amt.wrapping_neg());
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.hit_unported("Samus_MoveUp_NoColl (solid enemy above)");
            return;
        }
        let r = self.samus_move_down_no_solid_coll(a.wrapping_neg());
        self.m.set_projectile_init_speed_samus_moved_up((r >> 16) as u16);
        self.m.set_projectile_init_speed_samus_moved_up_fract(r as u16);
        // 0x90E606 Samus_MoveUp_SetPoseCalcInput
        self.m.set_input_to_pose_calc(if self.m.samus_collision_flag() != 0 { 4 } else { 0 });
    }

    /// 0x9098BC
    pub(crate) fn samus_init_jump(&mut self) {
        const SPEED_Y: [u16; 3] = [4, 1, 2];
        const SUBSPEED_Y: [u16; 3] = [0xe000, 0xc000, 0xc000];
        const HI_JUMP_SPEED: [u16; 3] = [6, 2, 3];
        const HI_JUMP_SUBSPEED: [u16; 3] = [0, 0x8000, 0x8000];
        let v = if self.m.equipped_items() & 0x20 != 0 {
            0
        } else {
            match self.liquid_at(self.samus_get_bottom_r18()) {
                1 => 1,
                2 => 2,
                _ => 0,
            }
        };
        let eq = self.m.equipped_items();
        if eq & 0x100 != 0 {
            self.m.set_samus_y_subspeed(HI_JUMP_SUBSPEED[v]);
            self.m.set_samus_y_speed(HI_JUMP_SPEED[v]);
        } else {
            self.m.set_samus_y_subspeed(SUBSPEED_Y[v]);
            self.m.set_samus_y_speed(SPEED_Y[v]);
        }
        if eq & 0x2000 != 0 {
            self.m.set_samus_y_subspeed(self.m.samus_y_subspeed().wrapping_add(self.m.samus_x_extra_run_subspeed()));
            self.m.set_samus_y_speed(self.m.samus_y_speed().wrapping_add(self.m.samus_x_extra_run_speed() >> 1));
        }
        self.m.set_grapple_walljump_timer(0);
        self.m.set_reached_ceres_elevator_fade_timer(0);
        self.m.set_samus_y_dir(1);
    }

    /// 0x9099D6
    pub(crate) fn samus_set_speed_for_knockback_y(&mut self) {
        let v = if self.m.equipped_items() & 0x20 == 0 {
            match self.liquid_at(self.samus_get_bottom_r18()) {
                2 => 2,
                1 => 1,
                _ => 0,
            }
        } else {
            0
        };
        self.m.set_samus_y_subspeed(SET_SPEED_FOR_KNOCKBACK_Y_SUBSPEED[v]);
        self.m.set_samus_y_speed(SET_SPEED_FOR_KNOCKBACK_Y_SPEED[v]);
        self.m.set_grapple_walljump_timer(0);
        self.m.set_reached_ceres_elevator_fade_timer(0);
        self.m.set_samus_y_dir(1);
    }

    /// `Samus_BombJumpRisingXMovement_`
    pub(crate) fn samus_bomb_jump_rising_x_movement(&mut self) {
        let left = if self.m.knockback_dir() != 0 {
            let p = self.samus_determine_speed_table_entry_ptr_x();
            let amt = self.samus_calc_base_speed_x(p);
            let left = self.m.knockback_x_dir() == 0;
            (left, amt)
        } else {
            let amt = self.samus_calc_base_speed_x(addr_stru_909F25);
            (self.m.bomb_jump_dir() as u8 == 1, amt)
        };
        let (is_left, amt) = left;
        let amt = if is_left {
            self.samus_calc_displacement_move_left(amt)
        } else {
            self.samus_calc_displacement_move_right(amt)
        };
        if amt < 0 {
            self.samus_move_left(amt);
        } else {
            self.samus_move_right(amt);
        }
    }

    /// 0x90DF6E
    pub(crate) fn samus_clear_move_vars(&mut self) {
        if self.m.samus_collision_flag() != 0 {
            let m = &mut self.m;
            m.set_samus_x_accel_mode(0);
            m.set_samus_collides_with_solid_enemy(0);
            m.set_samus_is_falling_flag(0);
            m.set_unused_word_7e0b1a(0);
            m.set_unused_word_7e0b2a(0);
            m.set_samus_y_subspeed(0);
            m.set_samus_y_speed(0);
            m.set_samus_y_dir(0);
            m.set_unused_word_7e0b38(0);
            m.set_samus_x_base_speed(0);
            m.set_samus_x_base_subspeed(0);
            self.samus_align_bottom_with_prev_pose();
        }
    }

    /// 0x90EC7E
    pub(crate) fn samus_align_bottom_with_prev_pose(&mut self) {
        let r = (self.pose_param(self.m.samus_prev_pose(), PoseField::YRadius) as u16)
            .wrapping_sub(self.pose_param(self.m.samus_pose(), PoseField::YRadius) as u16);
        self.m.set_samus_y_pos(self.m.samus_y_pos().wrapping_add(r));
        self.m.set_samus_prev_y_pos(self.m.samus_prev_y_pos().wrapping_add(r));
    }

    /// 0x90EEE7
    pub(crate) fn samus_update_speed_echo_pos(&mut self) {
        if self.m.speed_boost_counter() & 0xFF00 == 1024
            && self.m.speed_echoes_index() & 0x8000 == 0
            && self.m.game_time_frames() & 3 == 0
        {
            let v0 = self.m.speed_echoes_index();
            let i = (v0 >> 1) as usize;
            self.m.set_speed_echo_xpos(i, self.m.samus_x_pos());
            self.m.set_speed_echo_ypos(i, self.m.samus_y_pos());
            let v2 = v0 + 2;
            self.m.set_speed_echoes_index(if (v2.wrapping_sub(4) as i16) >= 0 { 0 } else { v2 });
        }
    }

    // ---------------------------------------------------------- animation

    /// 0x908000
    pub(crate) fn samus_animate(&mut self) {
        match (self.m.fx_type() & 0xF) >> 1 {
            0 => self.samus_animate_no_fx(),
            4..=7 => {}
            _ => {
                self.hit_unported("kSamusFxHandlers (lava/acid/water)");
                return;
            }
        }
        let pose = self.m.samus_pose();
        if (pose == 0x4D || pose == 0x4E)
            && self.m.samus_y_dir() != 2
            && self.m.samus_anim_frame() == 1
            && self.m.samus_anim_frame_timer() == 1
        {
            self.m.set_samus_anim_frame_timer(4);
        }
        let t = self.m.samus_anim_frame_timer().wrapping_sub(1);
        self.m.set_samus_anim_frame_timer(t);
        if t == 0 || t & 0x8000 != 0 {
            self.m.set_samus_anim_frame(self.m.samus_anim_frame().wrapping_add(1));
            self.samus_handle_anim_delay();
        }
    }

    /// 0x908078
    pub(crate) fn samus_animate_no_fx(&mut self) {
        let _r18 = self.samus_get_bottom_r18();
        self.m.set_samus_anim_frame_buffer(self.m.samus_x_speed_divisor());
        let l = self.m.liquid_physics_type();
        if l != 0 {
            if l & 1 != 0 {
                self.hit_unported("Samus_SpawnWaterSplash (leaving the water)");
            } else {
                self.m.set_liquid_physics_type(0);
            }
        }
    }

    /// `Samus_HandleAnimDelay`
    pub(crate) fn samus_handle_anim_delay(&mut self) {
        let base = self.rom_u16(SAMUS_ANIMATION_DELAY_DATA + 2 * self.m.samus_pose() as u32);
        let frame = self.m.samus_anim_frame();
        let jp = 0x91_0000 | base.wrapping_add(frame) as u32;
        let b = self.rom_u8(jp);
        if b & 0x80 != 0 {
            let v1 = self.samus_handle_speed_booster_anim_delay(jp);
            let reset = match v1 & 0xF {
                6 => {
                    // 0x908346 GotoStartIfLittleHealth
                    let f = if (self.m.samus_health().wrapping_sub(30) as i16) < 0 {
                        self.m.samus_anim_frame() + 1
                    } else {
                        0
                    };
                    self.m.set_samus_anim_frame(f);
                    true
                }
                8 => {
                    // 0x908370 AutoJumpHack
                    if self.m.samus_input_handler() == f16(fnSamus_InputHandler_E91D) {
                        self.samus_anim_delay_trans_to_pose(jp)
                    } else {
                        let np = self.m.samus_new_pose();
                        if np != 0x4B && np != 0x4C && np != 0x19 && np != 0x1A {
                            self.m.set_samus_input_handler(f16(fnHandleAutoJumpHack));
                            self.samus_anim_delay_trans_to_pose(jp)
                        } else {
                            false
                        }
                    }
                }
                13 => self.samus_anim_delay_trans_to_pose(jp),
                15 => {
                    // 0x9084DB GotoStart
                    self.m.set_samus_anim_frame(0);
                    true
                }
                14 => {
                    // 0x9084C7 Goto
                    let back = self.rom_u8(jp + 1) as u16;
                    self.m.set_samus_anim_frame(self.m.samus_anim_frame().wrapping_sub(back));
                    true
                }
                _ => {
                    self.hit_unported("kAnimDelayFuncs (animation instruction not ported)");
                    return;
                }
            };
            if reset {
                let base = self.rom_u16(SAMUS_ANIMATION_DELAY_DATA + 2 * self.m.samus_pose() as u32);
                let d = self.rom_u8(0x91_0000 | base.wrapping_add(self.m.samus_anim_frame()) as u32);
                self.m.set_samus_anim_frame_timer(self.m.samus_anim_frame_buffer().wrapping_add(d as u16));
            }
        } else {
            let mut table = jp - frame as u32;
            if self.m.samus_has_momentum_flag() != 0 && self.m.samus_movement_type() == 1 {
                let addr = if self.m.equipped_items() & 0x2000 != 0 {
                    self.rom_u16(SPEED_BOOST_TO_ANIM_FRAME_PTR + 2 * (self.m.speed_boost_counter() >> 8) as u32)
                } else {
                    self.rom_u16(DEFAULT_ANIM_FRAME_PTR)
                };
                table = 0x91_0000 | addr as u32;
            }
            let d = self.rom_u8(table + self.m.samus_anim_frame() as u32);
            self.m.set_samus_anim_frame_timer(self.m.samus_anim_frame_buffer().wrapping_add(d as u16));
        }
    }

    /// 0x9084B6 (`Samus_AnimDelayFunc_13_TransToPose`)
    pub(crate) fn samus_anim_delay_trans_to_pose(&mut self, jp: u32) -> bool {
        self.m.set_samus_new_pose_transitional(self.rom_u8(jp + 1) as u16);
        self.m.set_samus_hurt_switch_index(3);
        false
    }

    /// 0x90852C
    pub(crate) fn samus_handle_speed_booster_anim_delay(&mut self, jp: u32) -> u8 {
        if self.m.samus_has_momentum_flag() == 0
            || self.m.button_config_run_b() & self.m.joypad1_lastkeys() == 0
            || self.m.samus_movement_type() != 1
        {
            return self.rom_u8(jp);
        }
        self.hit_unported("Samus_HandleSpeedBoosterAnimDelay (running with momentum)");
        0
    }

    // ---------------------------------------------------------- drawing

    /// 0x90EB35
    pub(crate) fn draw_samus_and_projectiles(&mut self) {
        // 0x90EB4B SamusDrawSprites
        self.handle_arm_cannon_open_state();
        let f = self.m.samus_draw_handler() as u32 | 0x90_0000;
        self.call_samus_draw_handler(f);
        self.draw_player_explosions2();
        self.samus_jump_check();
        self.samus_shoot_check();
    }

    /// 0x90C5C4
    pub(crate) fn handle_arm_cannon_open_state(&mut self) {
        if self.m.flag_arm_cannon_opening_or_closing() != 0 || self.update_arm_cannon_is_open_flag() & 1 != 0 {
            self.advance_arm_cannon_frame();
        }
        let p = self.rom_u16(PLAYER_POSE_TO_PTR + 2 * self.m.samus_pose() as u32);
        self.m.set_arm_cannon_drawing_mode(self.rom_u8(0x90_0000 | p.wrapping_add(1) as u32) as u16);
    }

    /// 0x90C5EB
    pub(crate) fn update_arm_cannon_is_open_flag(&mut self) -> u8 {
        if (self.m.hud_item_changed_this_frame().wrapping_sub(2) as i16) < 0 {
            return 0;
        }
        let r18 = FLAG_SHOULD_ARM_CANNON_BE_OPEN[(self.m.hud_item_index() as usize).min(5)];
        if self.m.flag_arm_cannon_open_or_opening() as u16 == r18 {
            return 0;
        }
        self.m.set_arm_cannon_frame(if r18 != 0 { 0 } else { 4 });
        self.set_ram_u16(vars::FLAG_ARM_CANNON_OPEN_OR_OPENING.addr, r18 | 0x100);
        1
    }

    /// 0x90C627
    pub(crate) fn advance_arm_cannon_frame(&mut self) {
        let f = self.m.arm_cannon_frame();
        if self.m.flag_arm_cannon_open_or_opening() != 0 {
            if (f.wrapping_sub(2) as i16) < 0 {
                self.m.set_arm_cannon_frame(f + 1);
                return;
            }
            self.m.set_arm_cannon_frame(3);
        } else {
            if f != 1 && (f.wrapping_sub(1) as i16) >= 0 {
                self.m.set_arm_cannon_frame(f - 1);
                return;
            }
            self.m.set_arm_cannon_frame(0);
        }
        // Clear the high byte (the "opening/closing" flag).
        let lo = self.m.flag_arm_cannon_open_or_opening() as u16;
        self.set_ram_u16(vars::FLAG_ARM_CANNON_OPEN_OR_OPENING.addr, lo);
    }

    /// 0x90BAFC
    pub(crate) fn handle_charging_beam_gfx_audio(&mut self) {
        let fc = self.m.flare_counter();
        if self.m.hyper_beam_flag() != 0 {
            if fc != 0 {
                self.hit_unported("HandleChargingBeamGfxAudio (hyper beam)");
            }
        } else if (fc as i16) > 0 {
            if fc == 1 {
                let m = &mut self.m;
                m.set_flare_animation_frame(0);
                m.set_flare_slow_sparks_anim_frame(0);
                m.set_flare_fast_sparks_anim_frame(0);
                m.set_flare_animation_timer(3);
                m.set_flare_slow_sparks_anim_timer(5);
                m.set_flare_fast_sparks_anim_timer(4);
            }
            if (fc.wrapping_sub(15) as i16) >= 0 {
                self.hit_unported("HandleChargingBeamGfxAudio (charged shot glow)");
            }
        }
    }

    /// 0x90EB55
    pub(crate) fn sub_90eb55(&mut self) {
        match self.m.arm_cannon_drawing_mode() & 0xF {
            0 => {
                self.handle_atmospheric_effects();
                self.samus_draw();
            }
            2 => {
                self.handle_atmospheric_effects();
                self.samus_draw();
                self.samus_arm_cannon_draw();
            }
            _ => {
                self.handle_atmospheric_effects();
                self.samus_arm_cannon_draw();
                self.samus_draw();
            }
        }
        self.samus_draw_echoes();
    }

    /// `HandleAtmosphericEffects`
    pub(crate) fn handle_atmospheric_effects(&mut self) {
        let mut i: i32 = 6;
        while i >= 0 {
            let v1 = (i >> 1) as usize;
            let v2 = self.m.atmospheric_gfx_frame_and_type(v1);
            i -= 2;
            if v2 == 0 {
                continue;
            }
            let r18 = 2 * (v2 as u8 as u16);
            let v3 = 2 * (v2 >> 8);
            let v4 = self.m.atmospheric_gfx_anim_timer(v1).wrapping_sub(1);
            self.m.set_atmospheric_gfx_anim_timer(v1, v4);
            let timers = |g: &Game| {
                let t = g.rom_u16(ATMOSPHERIC_GFX_ANIM_TIMERS + v3 as u32);
                g.rom_u16(0x90_0000 | r18.wrapping_add(t) as u32)
            };
            if v4 != 0 {
                if (v4 as i16) < 0 {
                    if v4 != 0x8000 {
                        continue;
                    }
                    let t = timers(self);
                    self.m.set_atmospheric_gfx_anim_timer(v1, t);
                }
            } else {
                let t = timers(self);
                self.m.set_atmospheric_gfx_anim_timer(v1, t);
                let v5 = self.m.atmospheric_gfx_frame_and_type(v1).wrapping_add(1);
                self.m.set_atmospheric_gfx_frame_and_type(v1, v5);
                let nframes = self.rom_u16(ATMOSPHERIC_TYPE_NUM_FRAMES + v3 as u32);
                if ((v5 as u8 as u16).wrapping_sub(nframes) as i16) >= 0 {
                    self.m.set_atmospheric_gfx_frame_and_type(v1, 0);
                    continue;
                }
            }
            self.hit_unported("kAtmosphericTypeFuncs (footstep/splash/dust effects)");
            return;
        }
    }

    /// `Samus_Draw`
    pub(crate) fn samus_draw(&mut self) {
        if self.m.samus_knockback_timer() != 0
            || self.m.samus_invincibility_timer() == 0
            || self.m.samus_shine_timer() != 0
            || self.m.nmi_frame_counter_word() & 1 == 0
        {
            let pose = self.m.samus_pose();
            let top =
                self.m.samus_anim_frame().wrapping_add(self.rom_u16(SAMUS_POSE_TO_SPRITEMAP_TOP + 2 * pose as u32));
            self.m.set_samus_top_half_spritemap_index(top);
            let (x, y) = self.samus_calc_spritemap_pos(2 * pose);
            if self.unported.is_some() {
                return;
            }
            self.draw_samus_spritemap(top, x, y);
            if self.samus_is_bottom_drawn() & 1 != 0 {
                let bottom = self
                    .m
                    .samus_anim_frame()
                    .wrapping_add(self.rom_u16(SAMUS_POSE_TO_SPRITEMAP_BOTTOM + 2 * pose as u32));
                self.m.set_samus_bottom_half_spritemap_index(bottom);
                let (sx, sy) = (self.m.samus_spritemap_x_pos(), self.m.samus_spritemap_y_pos());
                self.draw_samus_spritemap(bottom, sx, sy);
            }
        }
        self.set_samus_tiles_defs_for_cur_anim();
    }

    /// `kSamusIsBottomDrawnFuncs[samus_movement_type]`
    pub(crate) fn samus_is_bottom_drawn(&mut self) -> u8 {
        let pose = self.m.samus_pose();
        let frame = self.m.samus_anim_frame();
        match self.m.samus_movement_type() {
            0 => {
                // 0x90868D: front-facing Samus (suit) draws the extra "waist".
                if pose == 0 {
                    let e = vars::OAM_ENT_ADDR + self.m.oam_next_ptr() as u32;
                    let x = self.m.samus_x_pos().wrapping_sub(7).wrapping_sub(self.m.layer1_x_pos());
                    let y = self.m.samus_y_pos().wrapping_sub(17).wrapping_sub(self.m.layer1_y_pos());
                    self.set_ram_u16(e, x);
                    self.set_ram_u16(e + 1, y);
                    self.set_ram_u16(e + 2, 14369);
                    self.m.set_oam_next_ptr(self.m.oam_next_ptr().wrapping_add(4));
                }
                1
            }
            1 | 2 | 5 | 6 | 11 | 12 | 14 | 16 | 21 | 22 | 23 | 24 | 26 => 1,
            3 => {
                // 0x9086C6
                if pose == 0x81
                    || pose == 0x82
                    || pose == 0x1B
                    || pose == 0x1C
                    || frame == 0
                    || (frame.wrapping_sub(0x0B) as i16) >= 0
                {
                    1
                } else {
                    self.m.set_samus_bottom_half_spritemap_index(0);
                    0
                }
            }
            0x0A => {
                // 0x9086EE
                if (pose != 0xD7 && pose != 0xD8) || (frame.wrapping_sub(3) as i16) >= 0 {
                    1
                } else {
                    self.m.set_samus_bottom_half_spritemap_index(0);
                    0
                }
            }
            _ => {
                self.hit_unported("kSamusIsBottomDrawnFuncs (morph/transitions/walljump)");
                0
            }
        }
    }

    /// `Samus_CalcSpritemapPos`
    pub(crate) fn samus_calc_spritemap_pos(&mut self, k: u16) -> (u16, u16) {
        if self.m.ceres_status() & 0x8000 != 0 {
            self.hit_unported("Samus_CalcPos_Mode7 (Ceres spinning)");
            return (0, 0);
        }
        match self.m.samus_movement_type() {
            0 => self.samus_calc_spritemap_pos_standing(k),
            15 | 27 => {
                self.hit_unported("Samus_CalcSpritemapPos_Crouch/Special");
                (0, 0)
            }
            _ => self.samus_calc_spritemap_pos_default(k),
        }
    }

    /// 0x908C94
    pub(crate) fn samus_calc_spritemap_pos_default(&mut self, j: u16) -> (u16, u16) {
        let off = self.pose_param(j >> 1, PoseField::YOffsetToGfx) as i8 as i16 as u16;
        let y = self.m.samus_y_pos().wrapping_sub(off).wrapping_sub(self.m.layer1_y_pos());
        let x = self.m.samus_x_pos().wrapping_sub(self.m.layer1_x_pos());
        self.m.set_samus_spritemap_y_pos(y);
        self.m.set_samus_spritemap_x_pos(x);
        (x, y)
    }

    /// 0x908CC3
    pub(crate) fn samus_calc_spritemap_pos_standing(&mut self, j: u16) -> (u16, u16) {
        const BYTE_908D28: [u8; 16] = [3, 6, 0, 0, 3, 6, 0, 0, 3, 3, 6, 0, 3, 3, 6, 0];
        let v1 = j >> 1;
        let frame = self.m.samus_anim_frame();
        if v1 == 0 || v1 == 0x9B {
            if (frame.wrapping_sub(2) as i16) >= 0 {
                let y = self.m.samus_y_pos().wrapping_sub(1).wrapping_sub(self.m.layer1_y_pos());
                let x = self.m.samus_x_pos().wrapping_sub(self.m.layer1_x_pos());
                self.m.set_samus_spritemap_y_pos(y);
                self.m.set_samus_spritemap_x_pos(x);
                return (x, y);
            }
        } else if (v1.wrapping_sub(0xA4) as i16) >= 0 && (v1.wrapping_sub(0xA8) as i16) < 0 {
            let idx = frame.wrapping_add(4 * (v1 - 164)) as usize;
            let r18 = BYTE_908D28.get(idx).copied().unwrap_or(0) as u16
                | (BYTE_908D28.get(idx + 1).copied().unwrap_or(0) as u16) << 8;
            let y = self.m.samus_y_pos().wrapping_sub(r18).wrapping_sub(self.m.layer1_y_pos());
            let x = self.m.samus_x_pos().wrapping_sub(self.m.layer1_x_pos());
            self.m.set_samus_spritemap_y_pos(y);
            self.m.set_samus_spritemap_x_pos(x);
            return (x, y);
        }
        self.samus_calc_spritemap_pos_default(j)
    }

    /// 0x90C663
    pub(crate) fn samus_arm_cannon_draw(&mut self) {
        let frame_ac = self.m.arm_cannon_frame();
        if frame_ac == 0 || (self.m.samus_invincibility_timer() != 0 && self.m.nmi_frame_counter_word() & 1 != 0) {
            return;
        }
        let pose = self.m.samus_pose();
        let anim = self.m.samus_anim_frame();
        let v0 = self.rom_u16(PLAYER_POSE_TO_PTR + 2 * pose as u32);
        let p = 0x90_0000 | v0 as u32;
        let b0 = self.rom_u8(p);
        let (v3, mut r22) = if b0 & 0x80 != 0 {
            let b = if anim != 0 { self.rom_u8(p + 2) } else { b0 };
            (2 * (b & 0x7F) as u16, v0.wrapping_add(4))
        } else {
            (2 * b0 as u16, v0.wrapping_add(2))
        };
        let r24 = DRAW_ARM_CANNON_CHAR[((v3 >> 1) as usize).min(9)];
        let q = 0x90_0000 | r22.wrapping_add(2 * anim) as u32;
        let r18 = self.rom_u8(q) as i8 as i16 as u16;
        let r20 = self.rom_u8(q + 1) as i8 as i16 as u16;
        r22 = self.pose_param(pose, PoseField::YOffsetToGfx) as u16;
        let v7 = self.m.oam_next_ptr();
        let v8 = r18.wrapping_add(self.m.samus_x_pos()).wrapping_sub(self.m.layer1_x_pos()) as i16;
        if v8 >= 0 && v8.wrapping_sub(256) < 0 {
            let e = vars::OAM_ENT_ADDR + v7 as u32;
            self.set_ram_u8(e, v8 as u8);
            let v10 =
                r20.wrapping_add(self.m.samus_y_pos()).wrapping_sub(r22).wrapping_sub(self.m.layer1_y_pos()) as i16;
            if v10 >= 0 && v10.wrapping_sub(256) < 0 {
                self.set_ram_u8(e + 1, v10 as u8);
                self.set_ram_u16(e + 2, r24);
                self.m.set_oam_next_ptr(v7.wrapping_add(4));
            }
        }
        let mut v12 = b0;
        if v12 & 0x80 != 0 {
            v12 = if anim != 0 { self.rom_u8(p + 2) } else { self.rom_u8(p) };
        }
        let v13 = self.rom_u16(DRAW_ARM_CANNON_TAB2 + 2 * (v12 & 0x7F) as u32).wrapping_add(2 * frame_ac);
        let src = self.rom_u16(0x90_0000 | v13 as u32);
        self.queue_vram_write(32, 0x9A_0000 | src as u32, addr_unk_6061F0);
    }

    /// 0x9087BD
    pub(crate) fn samus_draw_echoes(&mut self) {
        if self.m.speed_echoes_index() & 0x8000 == 0 {
            if self.m.speed_boost_counter() & 0xFF00 == 1024
                && (self.m.speed_echo_xpos(1) != 0 || self.m.speed_echo_xpos(0) != 0)
            {
                self.hit_unported("Samus_DrawEcho");
            }
            return;
        }
        for v1 in (0..2usize).rev() {
            let xp = self.m.speed_echo_xpos(v1);
            if xp == 0 {
                continue;
            }
            let yp = self.m.speed_echo_ypos(v1);
            let sy = self.m.samus_y_pos();
            if yp != sy {
                self.m.set_speed_echo_ypos(v1, if (yp.wrapping_sub(sy) as i16) < 0 { yp + 2 } else { yp - 2 });
            }
            let xs = self.m.speed_echo_xspeed(v1);
            let nx = xs.wrapping_add(xp);
            self.m.set_speed_echo_xpos(v1, nx);
            let d = nx.wrapping_sub(self.m.samus_x_pos()) as i16;
            if (xs & 0x8000 != 0 && d < 0) || (xs & 0x8000 == 0 && d >= 0) {
                self.m.set_speed_echo_xpos(v1, 0);
                continue;
            }
            self.hit_unported("Samus_DrawEcho");
            return;
        }
        if self.m.speed_echo_xpos(1) == 0 && self.m.speed_echo_xpos(0) == 0 {
            self.m.set_speed_echoes_index(0);
        }
    }

    /// 0x908953
    pub(crate) fn samus_draw_shinespark_crash_echo_projectiles(&mut self) {
        if self.m.nmi_frame_counter_word() & 1 != 0
            && (self.m.speed_echo_xspeed(3) != 0 || self.m.speed_echo_xspeed(2) != 0)
        {
            self.hit_unported("Samus_DrawEcho (shinespark)");
        }
    }

    /// 0x90EAB3
    pub(crate) fn samus_jump_check(&mut self) {
        let jump = self.m.button_config_jump_a();
        if jump & self.m.joypad1_lastkeys() != 0 && jump & self.m.joypad1_input_samusfilter() != 0 {
            self.m.set_autojump_timer(self.m.autojump_timer().wrapping_add(1));
        } else {
            self.m.set_autojump_timer(0);
        }
        self.m.set_joypad1_input_samusfilter(self.m.joypad1_lastkeys());
        self.m.set_joypad1_newinput_samusfilter(self.m.joypad1_newkeys());
        let health = self.m.samus_health();
        if (health.wrapping_sub(self.m.samus_prev_health_for_flash()) as i16) < 0 {
            if self.m.samus_hurt_flash_counter() == 0 {
                self.m.set_samus_hurt_flash_counter(1);
            }
            if (self.m.debug_invincibility().wrapping_sub(7) as i16) >= 0 {
                self.m.set_samus_health(self.m.samus_prev_health_for_flash());
                return;
            }
        }
        self.m.set_samus_prev_health_for_flash(self.m.samus_health());
    }

    /// 0x90F576
    pub(crate) fn samus_shoot_check(&mut self) {
        let mut resume = self.m.play_resume_charging_beam_sfx() & 0x8000 != 0;
        if !resume {
            if self.m.play_resume_charging_beam_sfx() != 0 {
                if self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0 {
                    self.queue_sfx1_max9(0x41);
                }
                self.m.set_play_resume_charging_beam_sfx(0);
            }
            if self.m.samus_echoes_sound_flag() != 0 && self.m.speed_boost_counter() & 0x400 == 0 {
                self.m.set_samus_echoes_sound_flag(0);
                self.queue_sfx3_max15(0x25);
            }
            let pmt = self.m.samus_prev_movement_type();
            let mt = self.m.samus_movement_type();
            if (pmt == 3 || pmt == 20) && mt != 3 && mt != 0x14 {
                self.queue_sfx1_max15(0x32);
                if (self.m.flare_counter().wrapping_sub(16) as i16) >= 0
                    && self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0
                {
                    resume = true;
                }
            }
        }
        if resume {
            self.m.set_play_resume_charging_beam_sfx(1);
        }
        if self.m.enable_debug() != 0 {
            self.hit_unported("Samus_ShootCheck (debug mode)");
            return;
        }
        if self.check_event_happened(0xE) & 1 != 0
            && self.m.frame_handler_gamma() == f16(fnDrawTimer_)
            && self.m.game_state() != 35
        {
            self.m.set_game_state(35);
        }
    }

    // ---------------------------------------------------------- projectiles

    /// 0x90AECE
    pub(crate) fn handle_projectile(&mut self) {
        self.m.set_projectile_index(18);
        let mut i: i32 = 18;
        while i >= 0 {
            let v1 = (i >> 1) as usize;
            if self.m.projectile_bomb_instruction_ptr(v1) != 0 {
                let pre = self.m.projectile_bomb_pre_instructions(v1) as u32 | 0x90_0000;
                self.call_proj_pre_instr(pre, i as u16);
                if self.unported.is_some() {
                    return;
                }
                self.run_projectile_instructions();
                i = self.m.projectile_index() as i32;
            }
            i -= 2;
            self.m.set_projectile_index(i as u16);
        }
    }

    /// `CallProjPreInstr`
    pub(crate) fn call_proj_pre_instr(&mut self, ea: u32, k: u16) {
        match ea {
            fnProjPreInstr_Empty => {}
            fnProjPreInstr_Missile => self.proj_pre_instr_missile(k),
            _ => self.hit_unported_at("CallProjPreInstr", ea),
        }
    }

    /// `ProjPreInstr_Missile`
    pub(crate) fn proj_pre_instr_missile(&mut self, mut k: u16) {
        let v1 = (k >> 1) as usize;
        if self.m.projectile_dir(v1) & 0xF0 != 0 {
            self.clear_projectile(k);
            return;
        }
        let t = self.m.projectile_timers(v1);
        self.m.set_projectile_timers(v1, t.wrapping_sub(1));
        if t == 1 {
            self.m.set_projectile_timers(v1, 4);
            self.spawn_projectile_trail(k);
            k = self.m.projectile_index();
        }
        let v3 = (k >> 1) as usize;
        let d = (self.m.projectile_dir(v3) & 0xF) as usize;
        self.m.set_projectile_bomb_x_speed(
            v3,
            self.m.projectile_bomb_x_speed(v3).wrapping_add(DIR_TO_VEL_MULT16_X[d.min(9)] as u16),
        );
        self.m.set_projectile_bomb_y_speed(
            v3,
            self.m.projectile_bomb_y_speed(v3).wrapping_add(DIR_TO_VEL_MULT16_Y[d.min(9)] as u16),
        );
        self.missile_func1(k);
        match d {
            2 | 7 => {
                // 0x90AFDD ProjPreInstr_Missile_Func27
                let pi = self.m.projectile_index();
                self.block_coll_missile_horiz(pi);
            }
            _ => {
                self.hit_unported("kProjPreInstr_Missile_Funcs (vertical/diagonal missile)");
                return;
            }
        }
        self.delete_projectile_if_far_off_screen();
    }

    /// 0x90B2F6
    pub(crate) fn missile_func1(&mut self, k: u16) {
        let v1 = (k >> 1) as usize;
        let var = self.m.projectile_variables(v1);
        if var & 0xFF00 != 0 {
            let table = if self.m.projectile_type(v1) & 0x200 != 0 {
                addr_kSuperMissileAccelerations2
            } else {
                addr_kSuperMissileAccelerations
            };
            let p = 0x90_0000 | table.wrapping_add(4 * (self.m.projectile_dir(v1) & 0xF)) as u32;
            self.m.set_projectile_bomb_x_speed(v1, self.m.projectile_bomb_x_speed(v1).wrapping_add(self.rom_u16(p)));
            self.m
                .set_projectile_bomb_y_speed(v1, self.m.projectile_bomb_y_speed(v1).wrapping_add(self.rom_u16(p + 2)));
        } else {
            let v2 = var.wrapping_add(0x100);
            self.m.set_projectile_variables(v1, v2);
            if v2 & 0xFF00 != 0 {
                self.initialize_projectile_speed(k, v2);
                if self.m.projectile_type(v1) & 0x200 != 0 {
                    self.hit_unported("Missile_Func2 (super missile)");
                }
            }
        }
    }

    /// 0x90B16A
    pub(crate) fn delete_projectile_if_far_off_screen(&mut self) -> u8 {
        let pi = self.m.projectile_index();
        let i = (pi >> 1) as usize;
        let x = self.m.projectile_x_pos(i).wrapping_sub(self.m.layer1_x_pos());
        let y = self.m.projectile_y_pos(i).wrapping_sub(self.m.layer1_y_pos());
        let inside = |v: u16| (v.wrapping_add(64) as i16) >= 0 && (v.wrapping_sub(320) as i16) < 0;
        if inside(x) && inside(y) {
            return 0;
        }
        self.clear_projectile(pi);
        1
    }

    /// 0x90BA56
    pub(crate) fn init_projectile_position_direction(&mut self, r20: u16) -> u8 {
        let mut v0 = self.m.samus_pose();
        let dir: u16;
        let changed = self.m.new_projectile_direction_changed_pose();
        if changed != 0 {
            dir = changed as u8 as u16;
            self.m.set_new_projectile_direction_changed_pose(0);
        } else {
            let mut d = self.pose_param(v0, PoseField::DirectionShotsFired) as u16;
            if d & 0xF0 != 0 {
                if d != 16 {
                    self.m.set_projectile_counter(self.m.projectile_counter().wrapping_sub(1));
                    return 1;
                }
                d = (d & 0xFF00)
                    | self.pose_param(self.m.samus_last_different_pose(), PoseField::DirectionShotsFired) as u16;
                if d & 0xF0 != 0 {
                    self.m.set_projectile_counter(self.m.projectile_counter().wrapping_sub(1));
                    return 1;
                }
                d &= 0xFF;
                v0 = self.m.samus_pose();
            }
            dir = d;
        }
        let v2 = (r20 >> 1) as usize;
        self.m.set_projectile_dir(v2, dir);
        let r22 = self.pose_param(v0, PoseField::YOffsetToGfx) as u16;
        let d = ((dir & 0xF) as usize).min(9);
        let pose = self.m.samus_pose();
        let (ox, oy) = if pose == 0x75 || pose == 0x76 || self.m.samus_movement_type() == 1 {
            (PROJECTILE_ORIGIN_OFFSETS4_X[d], PROJECTILE_ORIGIN_OFFSETS4_Y[d])
        } else {
            (PROJECTILE_ORIGIN_OFFSETS3_X[d], PROJECTILE_ORIGIN_OFFSETS3_Y[d])
        };
        self.m.set_projectile_x_pos(v2, self.m.samus_x_pos().wrapping_add(ox as u16));
        self.m.set_projectile_y_pos(v2, self.m.samus_y_pos().wrapping_add(oy as u16).wrapping_sub(r22));
        0
    }

    /// 0x90B1F3
    pub(crate) fn initialize_projectile_speed(&mut self, k: u16, r22: u16) {
        let kh = (k >> 1) as usize;
        self.m.set_projectile_bomb_x_subpos(kh, 0);
        self.m.set_projectile_bomb_y_subpos(kh, 0);
        // `*(uint16 *)((uint8 *)&var + 1)`: the middle/high bytes of a pair of variables.
        let mid = |g: &Game, v: u32| g.ram_u16(v + 1);
        let up_r18 = |g: &Game| -> u16 {
            if g.m.projectile_init_speed_samus_moved_up() as u8 != 0 {
                (mid(g, vars::PROJECTILE_INIT_SPEED_SAMUS_MOVED_RIGHT_FRACT.addr) >> 2) | 0xC000
            } else {
                0
            }
        };
        let left = mid(self, vars::PROJECTILE_INIT_SPEED_SAMUS_MOVED_LEFT_FRACT.addr);
        let upf = mid(self, vars::PROJECTILE_INIT_SPEED_SAMUS_MOVED_UP_FRACT.addr);
        let absy = mid(self, vars::ABSOLUTE_MOVED_LAST_FRAME_Y_FRACT.addr);
        let (ys, xs) = match 2 * (self.m.projectile_dir(kh) & 0xF) {
            0 | 18 => (up_r18(self).wrapping_sub(r22), 0),
            2 => (up_r18(self).wrapping_sub(r22), left.wrapping_add(r22)),
            4 => (0, left.wrapping_add(r22)),
            6 => (upf.wrapping_add(r22), left.wrapping_add(r22)),
            8 | 10 => (upf.wrapping_add(r22), 0),
            12 => (upf.wrapping_add(r22), absy.wrapping_sub(r22)),
            14 => (0, absy.wrapping_sub(r22)),
            16 => (up_r18(self).wrapping_sub(r22), absy.wrapping_sub(r22)),
            _ => {
                self.hit_unported("InitializeProjectileSpeed: invalid direction");
                return;
            }
        };
        self.m.set_projectile_bomb_y_speed(kh, ys);
        self.m.set_projectile_bomb_x_speed(kh, xs);
    }

    /// 0x90B657
    pub(crate) fn spawn_projectile_trail(&mut self, k: u16) {
        let t = self.m.projectile_type((k >> 1) as usize);
        let v2 = if t & 0xF00 != 0 {
            let v3 = (t >> 8) & 0xF;
            if v3 >= 3 {
                return;
            }
            v3 + 31
        } else {
            t & 0x3F
        };
        let mut v4: u16 = 34;
        while self.m.projectiletrail_left_instr_timer((v4 >> 1) as usize) != 0 {
            v4 = v4.wrapping_sub(2);
            if v4 & 0x8000 != 0 {
                return;
            }
        }
        let v5 = (v4 >> 1) as usize;
        self.m.set_projectiletrail_left_instr_timer(v5, 1);
        self.m.set_projectiletrail_right_instr_timer(v5, 1);
        self.m.set_projectiletrail_left_instr_list_ptr(v5, self.rom_u16(OFF_90B5BB + 2 * v2 as u32));
        self.m.set_projectiletrail_right_instr_list_ptr(v5, self.rom_u16(OFF_90B609 + 2 * v2 as u32));
        let pi = self.m.projectile_index();
        self.projectile_trail_func5(pi, v4);
    }

    /// `KillProjectile`
    pub(crate) fn kill_projectile(&mut self, k: u16) {
        let v1 = (k >> 1) as usize;
        let t = self.m.projectile_type(v1);
        if t & 0xF00 != 0 {
            if (((t >> 8) & 0xF).wrapping_sub(3) as i16) >= 0 {
                self.clear_projectile(k);
                return;
            }
        } else {
            self.hit_unported("kKillProjectileFuncs (beam hitting something)");
            return;
        }
        self.kill_projectile_inner(k);
        self.m.set_projectile_bomb_pre_instructions(v1, f16(fnProjPreInstr_Empty));
    }

    /// 0x90ADB7
    pub(crate) fn clear_projectile(&mut self, k: u16) {
        let v1 = (k >> 1) as usize;
        let m = &mut self.m;
        m.set_projectile_x_pos(v1, 0);
        m.set_projectile_y_pos(v1, 0);
        m.set_projectile_bomb_x_subpos(v1, 0);
        m.set_projectile_bomb_y_subpos(v1, 0);
        m.set_projectile_dir(v1, 0);
        m.set_projectile_bomb_x_speed(v1, 0);
        m.set_projectile_bomb_y_speed(v1, 0);
        m.set_projectile_x_radius(v1, 0);
        m.set_projectile_y_radius(v1, 0);
        m.set_projectile_type(v1, 0);
        m.set_projectile_damage(v1, 0);
        m.set_projectile_bomb_instruction_ptr(v1, 0);
        m.set_projectile_bomb_instruction_timers(v1, 0);
        m.set_projectile_variables(v1, 0);
        m.set_projectile_spritemap_pointers(v1, 0);
        m.set_projectile_bomb_pre_instructions(v1, f16(fnProjPreInstr_Empty));
        if (k.wrapping_sub(10) as i16) >= 0 {
            let b = m.bomb_counter().wrapping_sub(1);
            m.set_bomb_counter(if b & 0x8000 != 0 { 0 } else { b });
        } else {
            let p = m.projectile_counter().wrapping_sub(1);
            m.set_projectile_counter(if p & 0x8000 != 0 { 0 } else { p });
        }
    }

    /// `HandleProjectileTrails` (0x90B6A9)
    pub(crate) fn handle_projectile_trails(&mut self) {
        if self.m.time_is_frozen_flag() != 0 {
            self.hit_unported("HandleProjectileTrails (time frozen)");
            return;
        }
        let mut v0: i32 = 34;
        while v0 >= 0 {
            let i = (v0 >> 1) as usize;
            for right in [false, true] {
                let timer = if right {
                    self.m.projectiletrail_right_instr_timer(i)
                } else {
                    self.m.projectiletrail_left_instr_timer(i)
                };
                if timer == 0 {
                    continue;
                }
                let t = timer - 1;
                if right {
                    self.m.set_projectiletrail_right_instr_timer(i, t);
                } else {
                    self.m.set_projectiletrail_left_instr_timer(i, t);
                }
                if t == 0 {
                    let ptr = if right {
                        self.m.projectiletrail_right_instr_list_ptr(i)
                    } else {
                        self.m.projectiletrail_left_instr_list_ptr(i)
                    };
                    let w = self.rom_u16(0x90_0000 | ptr as u32);
                    if w & 0x8000 != 0 {
                        self.hit_unported("HandleProjectileTrails: CallProjInstr");
                        return;
                    }
                    let tile = self.rom_u16(0x90_0000 | ptr.wrapping_add(2) as u32);
                    if right {
                        self.m.set_projectiletrail_right_instr_timer(i, w);
                    } else {
                        self.m.set_projectiletrail_left_instr_timer(i, w);
                    }
                    if w == 0 {
                        // Trail ended: don't draw this side.
                        continue;
                    }
                    if right {
                        self.m.set_projectiletrail_right_tile_and_attribs(i, tile);
                        self.m.set_projectiletrail_right_instr_list_ptr(i, ptr.wrapping_add(4));
                    } else {
                        self.m.set_projectiletrail_left_tile_and_attribs(i, tile);
                        self.m.set_projectiletrail_left_instr_list_ptr(i, ptr.wrapping_add(4));
                    }
                }
                self.draw_projectile_trail_oam(i, right);
            }
            v0 -= 2;
        }
    }

    pub(crate) fn draw_projectile_trail_oam(&mut self, i: usize, right: bool) {
        let p = self.m.oam_next_ptr();
        if (p.wrapping_sub(512) as i16) >= 0 {
            return;
        }
        let (x, y, tile) = if right {
            (
                self.m.projectiletrail_right_x_pos(i),
                self.m.projectiletrail_right_y_pos(i),
                self.m.projectiletrail_right_tile_and_attribs(i),
            )
        } else {
            (
                self.m.projectiletrail_left_x_pos(i),
                self.m.projectiletrail_left_y_pos(i),
                self.m.projectiletrail_left_tile_and_attribs(i),
            )
        };
        let x = x.wrapping_sub(self.m.layer1_x_pos());
        if x & 0xFF00 != 0 {
            return;
        }
        let e = vars::OAM_ENT_ADDR + p as u32;
        self.set_ram_u16(e, x);
        let y = y.wrapping_sub(self.m.layer1_y_pos());
        if y & 0xFF00 != 0 {
            return;
        }
        self.set_ram_u16(e + 1, y);
        self.set_ram_u16(e + 2, tile);
        self.m.set_oam_next_ptr(p + 4);
    }
}

/// `Samus_ClampSpeed`: clamps the integer part to ±15.
fn samus_clamp_speed(amt: i32) -> i32 {
    let mut r18 = (amt >> 16) as u16;
    let r20 = amt as u16;
    let v0 = r18 as i16;
    if v0 < 0 {
        if v0.wrapping_add(15) < 0 {
            r18 = (-15i16) as u16;
        }
    } else if v0.wrapping_sub(16) >= 0 {
        r18 = 15;
    }
    ((r18 as u32) << 16 | r20 as u32) as i32
}

/// `IsGreaterThanQuirked`: 16.16 comparison with the original's quirk.
fn is_greater_than_quirked(vhi: u16, vlo: u16, cmphi: u16, cmplo: u16) -> bool {
    if (vhi.wrapping_sub(cmphi) as i16) >= 0 {
        return vhi != cmphi || ((vlo.wrapping_sub(cmplo) as i16) >= 0 && vlo != cmplo);
    }
    false
}
