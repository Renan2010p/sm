//! Bank $91 — Samus: poses and transitions, palettes, automatic input
//! (demo/cinematics) (`sm_91.c`).
//!
//! The C function pointer tables (`kSamus_HandleTransitionsA[...]`
//! etc.) become a `match` on the index; entries the game has not exercised
//! yet call [`Game::hit_unported`] with the original function name.

use sm_types::vars;

use crate::Game;
use crate::consts::*;

/// `kPoseParams`: 8 bytes per pose.
const POSE_PARAMS: u32 = 0x91_B629;
/// `kPoseTransitionTable`: pointer (bank $91) to each pose's `PoseEntry` list.
const POSE_TRANSITION_TABLE: u32 = 0x91_9EE2;
/// `kSamusAnimationDelayData`
const SAMUS_ANIMATION_DELAY_DATA: u32 = 0x91_B010;
const WORD_91EB74: u32 = 0x91_EB74;
const WORD_91E921: u32 = 0x91_E921;
const WORD_91E9F3: u32 = 0x91_E9F3;
/// `off_91D727`: suit palette per `samus_suit_palette_index`.
const SUIT_PALETTES: u32 = 0x91_D727;
const SAMUS_PAL_SCREW_ATTACK: u32 = 0x91_DA4A;
const SAMUS_PAL_SPEED_BOOST: u32 = 0x91_DAA9;
const SAMUS_PALETTE_HYPER_BEAM: u32 = 0x91_D829;
const SAMUS_PALETTE_PSEUDO_SCREW: u32 = 0x91_D7FF;
const SAMUS_PALETTE_NON_PSEUDO_SCREW: u32 = 0x91_D7D5;
const WORD_9BA3C0: u32 = 0x9B_A3C0;
const SAMUS_HYPER_BEAM_PALETTES: u32 = 0x91_D99E;
const SAMUS_SPEED_BOOSTING_PALETTES: u32 = 0x91_D998;

const SAMUS_POSE_FUNC2_TAB: [u8; 28] =
    [2, 1, 1, 0, 6, 2, 8, 2, 1, 6, 2, 2, 2, 6, 2, 2, 2, 6, 6, 6, 6, 2, 6, 2, 2, 2, 2, 2];
const LANDING_ROOM_FLAGS: [u8; 17] = [1, 0, 0, 0, 0, 2, 0, 4, 0, 4, 4, 4, 4, 0, 4, 0, 0];
const ANIM_DELAY_IN_WATER: u16 = 3;
const ANIM_DELAY_IN_ACID: u16 = 2;

const BUTTON_UP: u16 = 0x0800;
const BUTTON_DOWN: u16 = 0x0400;
const BUTTON_LEFT: u16 = 0x0200;
const BUTTON_RIGHT: u16 = 0x0100;
const BUTTON_X: u16 = 0x0040;
const BUTTON_A: u16 = 0x0080;
const BUTTON_B: u16 = 0x8000;
const BUTTON_Y: u16 = 0x4000;
const BUTTON_L: u16 = 0x0020;
const BUTTON_R: u16 = 0x0010;

pub(crate) const fn f16(f: u32) -> u16 {
    f as u16
}

/// `SamusPoseParams` fields.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) enum PoseField {
    XDir = 0,
    MovementType = 1,
    NewPoseUnlessButtons = 2,
    DirectionShotsFired = 3,
    YOffsetToGfx = 4,
    YRadius = 6,
}

impl Game {
    pub(crate) fn pose_param(&self, pose: u16, f: PoseField) -> u8 {
        self.rom_u8(POSE_PARAMS + 8 * pose as u32 + f as u32)
    }

    /// `*(uint16 *)&samus_pose_x_dir = kPoseParams[pose].pose_x_dir|movement_type<<8`
    pub(crate) fn set_pose_x_dir_and_movement_type_from(&mut self, pose: u16) {
        let w = self.rom_u16(POSE_PARAMS + 8 * pose as u32);
        self.set_ram_u16(vars::SAMUS_POSE_X_DIR.addr, w);
    }

    /// Stores the current pose as the previous one (block repeated in C).
    pub(crate) fn samus_commit_pose(&mut self) {
        self.m.set_samus_last_different_pose(self.m.samus_prev_pose());
        let w = self.ram_u16(vars::SAMUS_PREV_POSE_X_DIR.addr);
        self.set_ram_u16(vars::SAMUS_LAST_DIFFERENT_POSE_X_DIR.addr, w);
        self.m.set_samus_prev_pose(self.m.samus_pose());
        let w = self.ram_u16(vars::SAMUS_POSE_X_DIR.addr);
        self.set_ram_u16(vars::SAMUS_PREV_POSE_X_DIR.addr, w);
    }

    // ------------------------------------------------------- demo input

    /// 0x9183C0
    pub(crate) fn demo_object_input_handler(&mut self) {
        if self.m.demo_enable() & 0x8000 != 0 && self.m.demo_input_instr_ptr() != 0 {
            self.process_demo_input_object();
            self.m.set_joypad1_input_samusfilter(self.m.demo_input_prev());
            self.m.set_joypad1_newinput_samusfilter(self.m.demo_input_prev_new());
            self.m.set_joypad1_lastkeys(self.m.demo_input());
            self.m.set_demo_input_prev(self.m.demo_input());
            self.m.set_joypad1_newkeys(self.m.demo_input_new());
            self.m.set_demo_input_prev_new(self.m.demo_input_new());
        }
    }

    /// 0x91834E
    pub(crate) fn enable_demo_input(&mut self) {
        self.m.set_samus_input_handler(f16(fnSamus_InputHandler_E91D));
        self.m.set_demo_enable(self.m.demo_enable() | 0x8000);
    }

    /// 0x91835F
    pub(crate) fn disable_demo_input(&mut self) {
        self.m.set_samus_input_handler(f16(fnSamus_InputHandler_E913));
        self.m.set_demo_enable(self.m.demo_enable() & !0x8000);
    }

    /// 0x918370
    pub(crate) fn reset_demo_data(&mut self) {
        let m = &mut self.m;
        m.set_demo_input_pre_instr(0);
        m.set_demo_input_instr_timer(0);
        m.set_demo_input_instr_ptr(0);
        m.set_demo_timer_counter(0);
        m.set_xray_angle(0);
        m.set_demo_input(0);
        m.set_demo_input_new(0);
        m.set_demo_input_prev(0);
        m.set_demo_input_prev_new(0);
        m.set_demo_enable(0);
    }

    /// 0x918395 — `DemoInputObject` { ptr, pre_instr, instr_ptr } in bank $91.
    pub(crate) fn load_demo_input_object(&mut self, a: u16, j: u16) {
        self.m.set_xray_angle(a);
        let d = 0x91_0000 | j as u32;
        self.m.set_demo_input_pre_instr(self.rom_u16(d + 2));
        self.m.set_demo_input_instr_ptr(self.rom_u16(d + 4));
        self.m.set_demo_input_instr_timer(1);
        self.m.set_demo_timer_counter(0);
    }

    /// 0x9183F2
    pub(crate) fn process_demo_input_object(&mut self) {
        let pre = self.m.demo_input_pre_instr() as u32 | 0x91_0000;
        match pre {
            fnDemoPreInstr_nullsub_162 => {}
            fnDemoPreInstr_864F => {
                if (self.m.samus_x_pos().wrapping_sub(178) as i16) < 0 {
                    self.m.set_demo_input_pre_instr(f16(fnDemoPreInstr_866A));
                    self.m.set_demo_input_instr_ptr(0x8623);
                    self.m.set_demo_input_instr_timer(1);
                }
            }
            fnDemoPreInstr_866A => {
                if self.m.eproj_x_pos(0) == 0 {
                    self.m.set_demo_input_pre_instr(f16(fnDemoPreInstr_nullsub_162));
                    self.m.set_demo_input_instr_ptr(addr_off_91864B);
                    self.m.set_demo_input_instr_timer(1);
                }
            }
            _ => {
                self.hit_unported_at("CallDemoPreInstr", pre);
                return;
            }
        }
        let t = self.m.demo_input_instr_timer().wrapping_sub(1);
        self.m.set_demo_input_instr_timer(t);
        if t != 0 {
            return;
        }
        let mut v0 = self.m.demo_input_instr_ptr();
        let w = loop {
            let w = self.rom_u16(0x91_0000 | v0 as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            v0 = self.call_demo_instr(w as u32 | 0x91_0000, 0, v0.wrapping_add(2));
            if v0 == 0 || self.unported.is_some() {
                return;
            }
        };
        self.m.set_demo_input_instr_timer(w);
        self.m.set_demo_input(self.rom_u16(0x91_0000 | v0.wrapping_add(2) as u32));
        self.m.set_demo_input_new(self.rom_u16(0x91_0000 | v0.wrapping_add(4) as u32));
        self.m.set_demo_input_instr_ptr(v0.wrapping_add(6));
    }

    /// `CallDemoInstr`
    pub(crate) fn call_demo_instr(&mut self, ea: u32, _k: u16, j: u16) -> u16 {
        match ea {
            fnDemoInstr_Finish => {
                self.m.set_demo_input_instr_ptr(0);
                self.m.set_demo_input(0);
                self.m.set_demo_input_new(0);
                0
            }
            fnDemoInstr_Goto => self.rom_u16(0x91_0000 | j as u32),
            fnDemoInstr_Disable => {
                // 0x918682
                self.m.set_frame_handler_alfa(f16(fnEmptyFunction));
                self.m.set_frame_handler_beta(f16(fnEmptyFunction));
                self.disable_demo_input();
                j
            }
            fnDemoInstr_Func3 => {
                self.m.set_frame_handler_alfa(f16(fnSamus_FrameHandlerAlfa_Func13));
                self.m.set_samus_pose(2);
                self.samus_func_f433();
                self.samus_set_animation_frame_if_pose_changed();
                self.samus_commit_pose();
                self.disable_demo_input();
                self.m.set_samus_input_handler(f16(fnnullsub_152));
                j
            }
            _ => {
                self.hit_unported_at("CallDemoInstr", ea);
                0
            }
        }
    }

    // ------------------------------------------------------------ palettes

    /// 0x91DD5B
    pub(crate) fn copy_to_samus_suit_palette(&mut self, k: u16) {
        for i in 0..16 {
            let c = self.rom_u16(0x9B_0000 | k.wrapping_add(2 * i as u16) as u32);
            self.m.set_palette_buffer(192 + i, c);
        }
    }

    /// `Samus_HandlePalette` (0x91D6F7 onwards)
    pub(crate) fn samus_handle_palette(&mut self) {
        if self.m.samus_special_super_palette_flags() & 0x8000 == 0 {
            let charge = self.handle_beam_charge_palettes() & 1 != 0;
            let reload = charge || {
                let r = match self.m.timer_for_shine_timer() {
                    0 => self.samus_handle_screw_attack_speed_boosting_pals(),
                    9 => self.handle_visor_palette(),
                    _ => {
                        self.hit_unported("Samus_HandlePalette: off_91D72D (speed booster/shinespark/x-ray glow)");
                        return;
                    }
                };
                r & 1 == 0
            };
            if reload {
                let idx = (self.m.samus_suit_palette_index() >> 1) as u32;
                let p = self.rom_u16(SUIT_PALETTES + 2 * idx);
                self.copy_to_samus_suit_palette(p);
            }
        }
        self.handle_misc_samus_palette();
    }

    /// 0x91D743
    pub(crate) fn handle_beam_charge_palettes(&mut self) -> u8 {
        let glow = self.m.charged_shot_glow_timer();
        if glow != 0 {
            if self.m.hyper_beam_flag() != 0 {
                if glow & 1 == 0 {
                    if glow & 0x1E == 0 {
                        self.m.set_charged_shot_glow_timer(0);
                        return 1;
                    }
                    let p = self.rom_u16(SAMUS_PALETTE_HYPER_BEAM + (glow & 0x1E) as u32);
                    self.copy_to_samus_suit_palette(p);
                }
                self.m.set_charged_shot_glow_timer(glow - 1);
                return 0;
            }
            let g = glow - 1;
            self.m.set_charged_shot_glow_timer(g);
            if g != 0 {
                for i in 0..15 {
                    self.m.set_palette_buffer(193 + i, 1023);
                }
                return 0;
            }
            return 1;
        }
        let flare = self.m.flare_counter();
        if self.m.grapple_beam_function() == f16(fnGrappleBeamFunc_Inactive)
            && flare != 0
            && (flare.wrapping_sub(60) as i16) >= 0
        {
            let table = if self.m.samus_contact_damage_index() == 4 {
                SAMUS_PALETTE_PSEUDO_SCREW
            } else {
                SAMUS_PALETTE_NON_PSEUDO_SCREW
            };
            let r36 = self.rom_u16(table + (self.m.samus_suit_palette_index() & !1) as u32);
            let ci = self.m.samus_charge_palette_index();
            let p = self.rom_u16(0x91_0000 | r36.wrapping_add(ci) as u32);
            self.copy_to_samus_suit_palette(p);
            let mut v1 = ci.wrapping_add(2);
            if (ci.wrapping_sub(10) as i16) >= 0 {
                v1 = 0;
            }
            self.m.set_samus_charge_palette_index(v1);
            0
        } else {
            self.m.set_samus_charge_palette_index(0);
            self.handle_visor_palette()
        }
    }

    /// 0x91D83F
    pub(crate) fn handle_visor_palette(&mut self) -> u8 {
        if self.m.timer_for_shine_timer() == 8 {
            return 0;
        }
        let fx = self.m.fx_layer_blending_config_a();
        if fx == 40 || fx == 42 {
            let v1 = self.m.samus_visor_palette_timer_index().wrapping_sub(1);
            self.m.set_samus_visor_palette_timer_index(v1);
            if v1 as u8 != 0 {
                return 0;
            }
            self.m.set_samus_visor_palette_timer_index(v1 | 5);
            let hi = v1 >> 8;
            self.m.set_palette_buffer(196, self.rom_u16(WORD_9BA3C0 + (hi & !1) as u32));
            let v2 = hi + 2;
            let lo = self.m.samus_visor_palette_timer_index() as u8 as u16;
            if (v2.wrapping_sub(12) as i16) < 0 {
                self.m.set_samus_visor_palette_timer_index(v2.swap_bytes() | lo);
            } else {
                self.m.set_samus_visor_palette_timer_index(lo | 0x600);
            }
        } else {
            self.m.set_samus_visor_palette_timer_index(1537);
        }
        0
    }

    /// 0x91D8A5
    pub(crate) fn handle_misc_samus_palette(&mut self) {
        let flags = self.m.samus_special_super_palette_flags();
        if flags == 0 {
            let mut v0 = self.m.samus_hurt_flash_counter();
            if v0 == 0 {
                return;
            }
            // 0 = falls into LABEL_17, 1 = LABEL_14
            let mut to14 = false;
            let mut skip_to17 = false;
            if v0 == 2 {
                if self.m.cinematic_function() == 0
                    && (self.m.frame_handler_beta() != f16(fnj_HandleDemoRecorder_2_0) || self.m.samus_pose() != 0x54)
                {
                    self.queue_sfx1_max6(0x35);
                    to14 = true;
                } else {
                    v0 = self.m.samus_hurt_flash_counter();
                }
            }
            if !to14 {
                if (v0.wrapping_sub(7) as i16) >= 0 {
                    skip_to17 = true;
                } else if v0 & 1 != 0 {
                    self.copy_to_samus_suit_palette(addr_word_9BA380);
                    skip_to17 = true;
                }
            }
            if !skip_to17 {
                if self.m.cinematic_function() != 0 {
                    self.copy_to_samus_suit_palette(addr_word_9BA3A0);
                } else {
                    self.hit_unported("Samus_LoadSuitPalette");
                    return;
                }
            }
            let v1 = self.m.samus_hurt_flash_counter().wrapping_add(1);
            self.m.set_samus_hurt_flash_counter(v1);
            if v1 == 40 {
                if self.m.grapple_beam_function() == f16(fnGrappleBeamFunc_Inactive) {
                    let mt = self.m.samus_movement_type();
                    if mt == 3 || mt == 0x14 {
                        self.hit_unported("CallSomeSamusCode(0x1C)");
                    } else if (self.m.flare_counter().wrapping_sub(16) as i16) >= 0
                        && self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0
                    {
                        self.m.set_play_resume_charging_beam_sfx(1);
                    }
                } else if (self.m.grapple_beam_function().wrapping_add(0x37AA) as i16) < 0 {
                    self.hit_unported("QueueSfx1_Max9");
                }
            } else if (v1.wrapping_sub(60) as i16) >= 0 {
                self.m.set_samus_hurt_flash_counter(0);
            }
            return;
        }
        if flags & 0x8000 != 0 {
            let ci = self.m.samus_charge_palette_index();
            let p = self.rom_u16(SAMUS_HYPER_BEAM_PALETTES + 2 * ci as u32);
            self.copy_to_samus_suit_palette(p);
            let t = self.m.special_samus_palette_timer().wrapping_sub(1);
            self.m.set_special_samus_palette_timer(t);
            if t == 0 || t & 0x8000 != 0 {
                self.m.set_special_samus_palette_timer(self.m.special_samus_palette_frame());
                let c = ci.wrapping_add(1);
                self.m.set_samus_charge_palette_index(if (c.wrapping_sub(10) as i16) >= 0 { 0 } else { c });
            }
        } else {
            if flags & 1 != 0 {
                let idx = (self.m.samus_suit_palette_index() & !1) as u32;
                let p = self.rom_u16(SAMUS_SPEED_BOOSTING_PALETTES + idx);
                self.copy_to_samus_suit_palette(p);
            } else {
                self.hit_unported("Samus_LoadSuitPalette");
                return;
            }
            self.m.set_samus_special_super_palette_flags(flags.wrapping_add(1));
        }
    }

    /// 0x91D9B2
    pub(crate) fn samus_handle_screw_attack_speed_boosting_pals(&mut self) -> u8 {
        if self.m.samus_suit_palette_index() & 4 == 0 {
            let r20 = self.samus_get_top_r20();
            let fx = self.m.fx_y_pos();
            if fx & 0x8000 != 0 {
                let lava = self.m.lava_acid_y_pos();
                if lava & 0x8000 == 0 && (lava.wrapping_sub(r20) as i16) < 0 {
                    return 1;
                }
            } else if (fx.wrapping_sub(r20) as i16) < 0 && self.m.fx_liquid_options() & 4 == 0 {
                return 1;
            }
        }
        let mt = self.m.samus_movement_type();
        let eq = self.m.equipped_items();
        let frame = self.m.samus_anim_frame();
        enum L {
            L10,
            L18,
            L21,
        }
        let l = if mt == 3 {
            if eq & 8 == 0 {
                L::L10
            } else if frame != 0 {
                if (frame.wrapping_sub(27) as i16) >= 0 {
                    return 0;
                }
                L::L18
            } else {
                L::L21
            }
        } else if mt == 0x14 {
            if eq & 8 == 0 {
                return 1;
            }
            if (frame.wrapping_sub(3) as i16) >= 0 { L::L18 } else { L::L21 }
        } else {
            L::L10
        };
        match l {
            L::L18 => {
                let r36 = self.rom_u16(SAMUS_PAL_SCREW_ATTACK + (self.m.samus_suit_palette_index() & !1) as u32);
                let f = self.m.special_samus_palette_frame();
                let p = self.rom_u16(0x91_0000 | r36.wrapping_add(f) as u32);
                self.copy_to_samus_suit_palette(p);
                self.m.set_special_samus_palette_frame(if f >= 10 { 0 } else { f + 2 });
                1
            }
            L::L21 => {
                self.m.set_special_samus_palette_frame(0);
                1
            }
            L::L10 => {
                if self.m.speed_boost_counter() & 0xFF00 != 1024 {
                    return 1;
                }
                let t = self.m.special_samus_palette_timer().wrapping_sub(1);
                self.m.set_special_samus_palette_timer(t);
                if t == 0 || t & 0x8000 != 0 {
                    self.m.set_special_samus_palette_timer(4);
                    let r36 = self.rom_u16(SAMUS_PAL_SPEED_BOOST + (self.m.samus_suit_palette_index() & !1) as u32);
                    let f = self.m.special_samus_palette_frame().min(6);
                    self.m.set_special_samus_palette_frame(f);
                    let p = self.rom_u16(0x91_0000 | r36.wrapping_add(f) as u32);
                    self.copy_to_samus_suit_palette(p);
                    self.m.set_special_samus_palette_frame(if f >= 6 { 6 } else { f + 2 });
                }
                1
            }
        }
    }

    // ------------------------------------------------- poses and transitions

    /// 0x91F404
    pub(crate) fn samus_func_f404(&mut self) -> u8 {
        let v1 = self.m.samus_pose();
        if v1 != self.m.samus_prev_pose() {
            self.handle_coll_due_to_changed_pose();
            self.samus_func_f433();
            self.handle_jump_transition();
            self.samus_set_animation_frame_if_pose_changed();
            self.m.set_samus_anim_frame_skip(0);
        }
        (v1 != self.m.samus_pose()) as u8
    }

    /// 0x91F433
    pub(crate) fn samus_func_f433(&mut self) {
        self.set_pose_x_dir_and_movement_type_from(self.m.samus_pose());
        self.samus_func_f468();
        let pmt = self.m.samus_prev_movement_type2();
        if (pmt == 3 || pmt == 0x14) && self.m.equipped_items() & 8 != 0 {
            self.hit_unported("Samus_LoadSuitPalette");
        }
    }

    /// `SamusFunc_F468`: `off_91F4A2[samus_movement_type]`.
    pub(crate) fn samus_func_f468(&mut self) {
        if self.samus_func_f468_dispatch(self.m.samus_movement_type()) & 1 != 0 {
            self.set_pose_x_dir_and_movement_type_from(self.m.samus_pose());
            if self.ram_u16(vars::SAMUS_POSE_X_DIR.addr) & 0xFF00 == 3584 {
                self.samus_func_f468_dispatch(14);
                self.set_pose_x_dir_and_movement_type_from(self.m.samus_pose());
            }
        }
    }

    pub(crate) fn samus_func_f468_dispatch(&mut self, mt: u8) -> u8 {
        match mt {
            0 => {
                // 0x91F4DC SamusFunc_F468_Standing
                let cur = self.pose_param(self.m.samus_pose(), PoseField::DirectionShotsFired);
                let prev = self.pose_param(self.m.samus_prev_pose(), PoseField::DirectionShotsFired);
                if (cur == 0 || cur == 9) && (prev == 0 || prev == 9) {
                    self.m.set_samus_anim_frame_skip(1);
                }
                0
            }
            1 => self.samus_func_f468_running(),
            3 => self.samus_func_f468_spin_jump(),
            6 => {
                // 0x91F60D SamusFunc_F468_Falling
                let x = if self.m.samus_x_extra_run_speed() != 0 || self.m.samus_x_extra_run_subspeed() != 0 {
                    2
                } else {
                    0
                };
                self.m.set_samus_x_accel_mode(x);
                0
            }
            7 | 9 | 10 | 11 | 12 | 13 | 21 | 22 | 26 => 0, // SamusFunc_F468_Unused
            _ => {
                self.hit_unported("SamusFunc_F468 (movement type not ported)");
                0
            }
        }
    }

    /// 0x91F50C
    pub(crate) fn samus_func_f468_running(&mut self) -> u8 {
        if self.m.samus_prev_movement_type2() == 1 {
            self.m.set_samus_anim_frame_skip(f16(fnSamus_InputHandler));
        }
        if self.m.unused_word_7e0df8() == 0 {
            return 0;
        }
        // (kPose_44 | kPose_01) = 0x45, (kPose_44 | kPose_02) = 0x46
        match self.m.samus_pose() {
            0x45 => {
                self.m.set_samus_pose(0x25);
                1
            }
            0x46 => {
                self.m.set_samus_pose(0x26);
                1
            }
            _ => 0,
        }
    }

    /// 0x91F624
    pub(crate) fn samus_func_f468_spin_jump(&mut self) -> u8 {
        let pmt = self.m.samus_prev_movement_type2();
        if pmt == 3 || pmt == 0x14 {
            self.m.set_samus_anim_frame_skip(1);
            let prev_dir = self.m.samus_prev_pose_x_dir() & 0xF;
            let w = self.ram_u16(vars::SAMUS_POSE_X_DIR.addr);
            if (prev_dir == 8 && w == 772) || (prev_dir == 4 && w == 776) {
                let v = (self.m.samus_x_extra_run_speed() as u32) << 16 | self.m.samus_x_extra_run_subspeed() as u32;
                let (hi, lo) =
                    sm_types::math::add_hi_lo(self.m.samus_x_base_speed(), self.m.samus_x_base_subspeed(), v);
                self.m.set_samus_x_base_speed(hi);
                self.m.set_samus_x_base_subspeed(lo);
                self.samus_cancel_speed_boost();
                self.m.set_samus_x_extra_run_speed(0);
                self.m.set_samus_x_extra_run_subspeed(0);
                self.m.set_samus_x_accel_mode(1);
            }
        }
        let left = self.m.samus_pose_x_dir() == 4;
        if self.m.equipped_items() & 0x20 == 0 {
            let r20 = self.samus_get_top_r20();
            let fx = self.m.fx_y_pos();
            if fx & 0x8000 != 0 {
                let lava = self.m.lava_acid_y_pos();
                if lava & 0x8000 == 0 && (lava.wrapping_sub(r20) as i16) < 0 {
                    return 0;
                }
            } else if (fx.wrapping_sub(r20) as i16) < 0 && self.m.fx_liquid_options() & 4 == 0 {
                return 0;
            }
        }
        let eq = self.m.equipped_items();
        if eq & 8 != 0 {
            self.m.set_samus_pose(if left { 0x82 } else { 0x81 });
            if self.m.samus_anim_frame_skip() == 0 {
                self.queue_sfx1_max6(0x33);
            }
            return 0;
        }
        if eq & 0x200 != 0 {
            self.queue_sfx1_max6(0x3E);
            self.m.set_samus_pose(if left { 0x1C } else { 0x1B });
            return 0;
        }
        if self.m.samus_anim_frame_skip() == 0 && self.m.cinematic_function() == 0 {
            self.queue_sfx1_max6(0x31);
        }
        0
    }

    /// 0x91DE53
    pub(crate) fn samus_cancel_speed_boost(&mut self) {
        if self.m.samus_has_momentum_flag() != 0 {
            self.m.set_samus_has_momentum_flag(0);
            self.m.set_speed_boost_counter(0);
            self.m.set_special_samus_palette_frame(0);
            self.m.set_special_samus_palette_timer(0);
            let eq = self.m.equipped_items();
            let p = if eq & 0x20 != 0 {
                addr_kSamusPalette_GravitySuit
            } else if eq & 1 != 0 {
                addr_kSamusPalette_VariaSuit
            } else {
                addr_kSamusPalette_PowerSuit
            };
            self.copy_to_samus_suit_palette(p);
        }
        if self.m.speed_echoes_index() & 0x8000 == 0 {
            self.m.set_speed_echoes_index(0xFFFF);
            let v = if self.m.samus_pose_x_dir() == 4 { (-8i16) as u16 } else { 8 };
            self.m.set_speed_echo_xspeed(0, v);
            self.m.set_speed_echo_xspeed(1, v);
        }
    }

    /// 0x91EADE
    pub(crate) fn samus_check_walked_into_something(&mut self) {
        let word_91eb74 = |g: &Game, pose: u16| -> u16 {
            let d = g.pose_param(pose, PoseField::DirectionShotsFired) as u32;
            g.rom_u16(WORD_91EB74 + 2 * d)
        };
        if self.m.samus_collides_with_solid_enemy() != 0 && self.m.samus_movement_type() == 1 {
            let p = word_91eb74(self, self.m.samus_pose());
            self.m.set_samus_new_pose(p);
            self.m.set_samus_collides_with_solid_enemy(0);
            return;
        }
        let np = self.m.samus_new_pose();
        if np == 0xFFFF || self.pose_param(np, PoseField::MovementType) != 1 {
            self.m.set_samus_collides_with_solid_enemy(0);
            return;
        }
        let blocked = if self.m.samus_pose_x_dir() != 4 {
            self.m.set_samus_collision_direction(1);
            if self.samus_check_solid_enemy_coll(1 << 16).0 {
                true
            } else {
                self.m.set_samus_collision_direction(1);
                self.samus_move_right_no_solid_coll(1 << 16);
                self.m.samus_collision_flag() != 0
            }
        } else {
            self.m.set_samus_collision_direction(0);
            if self.samus_check_solid_enemy_coll(1 << 16).0 {
                true
            } else {
                self.m.set_samus_collision_direction(0);
                self.samus_move_right_no_solid_coll(-(1i32 << 16));
                self.m.samus_collision_flag() != 0
            }
        };
        if blocked {
            let p = word_91eb74(self, self.m.samus_new_pose());
            self.m.set_samus_new_pose(p);
        }
        self.m.set_samus_collides_with_solid_enemy(0);
    }

    /// `Samus_HandleTransFromBlockColl`: `kSamus_HandleTransFromBlockColl[(uint8)input_to_pose_calc]`.
    pub(crate) fn samus_handle_trans_from_block_coll(&mut self) {
        let ipc = self.m.input_to_pose_calc();
        if ipc == 0 {
            return;
        }
        match ipc as u8 {
            0 => {}
            1 => {
                // 0x91E931
                let hi = ipc >> 8;
                if hi != 4 {
                    let r = match hi {
                        0 => self.samus_handle_trans_from_block_coll_1_0(),
                        4 => 0,
                        _ => {
                            self.hit_unported("off_91E951 (morph/springball landing)");
                            return;
                        }
                    };
                    self.m.set_samus_momentum_routine_index(if r & 1 != 0 { 0 } else { 5 });
                }
            }
            2 => {
                // Samus_HandleTransFromBlockColl_2
                let hi = ipc >> 8;
                if hi != 4 {
                    let v0 = 4 * hi as u32;
                    let off = if self.m.samus_pose_x_dir() == 4 { v0 + 2 } else { v0 };
                    self.m.set_samus_new_pose(self.rom_u16(WORD_91E921 + off));
                    self.m.set_samus_momentum_routine_index(5);
                }
            }
            _ => self.hit_unported("kSamus_HandleTransFromBlockColl[3..5]"),
        }
    }

    /// 0x91E95D
    pub(crate) fn samus_handle_trans_from_block_coll_1_0(&mut self) -> u8 {
        let pmt = self.m.samus_prev_movement_type2();
        let left = self.m.samus_pose_x_dir() == 4;
        if pmt == 3 || pmt == 0x14 {
            self.m.set_samus_new_pose(if left { 0xA7 } else { 0xA6 });
            return 0;
        }
        let v0 = self.pose_param(self.m.samus_pose(), PoseField::DirectionShotsFired);
        if v0 == 255 {
            self.m.set_samus_new_pose(if left { 0xA5 } else { 0xA4 });
            return 0;
        }
        if (v0 == 2 || v0 == 7) && self.m.button_config_shoot_x() & self.m.joypad1_lastkeys() != 0 {
            self.m.set_samus_new_pose(if left { 0xE7 } else { 0xE6 });
            return 0;
        }
        self.m.set_samus_new_pose(self.rom_u16(WORD_91E9F3 + 2 * v0 as u32));
        0
    }

    /// `Samus_HandleTransitions`
    pub(crate) fn samus_handle_transitions(&mut self) {
        let mut go15 = false;
        let trans = self.m.samus_new_pose_transitional();
        if trans & 0x8000 == 0 {
            let hs = self.m.samus_hurt_switch_index();
            if hs != 3 || self.m.samus_special_transgfx_index() != 9 {
                if hs != 1 {
                    self.m.set_samus_pose(trans);
                    self.samus_func_f433();
                    self.samus_set_animation_frame_if_pose_changed();
                }
                self.samus_handle_transitions_c(self.m.samus_hurt_switch_index());
                go15 = true;
            }
        }
        if !go15 {
            let inter = self.m.samus_new_pose_interrupted();
            if inter & 0x8000 == 0 {
                self.m.set_samus_pose(inter);
                if self.samus_func_f404() & 1 == 0 {
                    self.samus_handle_transitions_b(self.m.samus_special_transgfx_index());
                }
                go15 = true;
            } else {
                self.samus_check_walked_into_something();
                let np = self.m.samus_new_pose();
                if np & 0x8000 == 0 {
                    self.m.set_samus_pose(np);
                    if self.samus_func_f404() & 1 == 0 {
                        self.samus_handle_transitions_a(self.m.samus_momentum_routine_index());
                    }
                    go15 = true;
                }
            }
        }
        if go15 {
            self.samus_commit_pose();
        }
        self.m.set_input_to_pose_calc(0);
    }

    /// `kSamus_HandleTransitionsA`
    pub(crate) fn samus_handle_transitions_a(&mut self, i: u16) {
        match i {
            0 | 3 | 4 => {}
            1 => {
                // 0x91EC50
                if self.m.samus_x_base_speed() != 0 || self.m.samus_x_base_subspeed() != 0 {
                    let v =
                        (self.m.samus_x_extra_run_speed() as u32) << 16 | self.m.samus_x_extra_run_subspeed() as u32;
                    let (hi, lo) =
                        sm_types::math::add_hi_lo(self.m.samus_x_base_speed(), self.m.samus_x_base_subspeed(), v);
                    self.m.set_samus_x_base_speed(hi);
                    self.m.set_samus_x_base_subspeed(lo);
                    self.m.set_samus_x_accel_mode(2);
                    self.samus_cancel_speed_boost();
                    self.m.set_samus_x_extra_run_speed(0);
                    self.m.set_samus_x_extra_run_subspeed(0);
                    self.samus_func_ec80();
                } else {
                    self.m.set_samus_x_accel_mode(0);
                    self.samus_cancel_speed_boost();
                }
            }
            2 => {
                // 0x91ECD0
                self.m.set_samus_x_accel_mode(0);
                self.samus_cancel_speed_boost();
            }
            5 => self.samus_handle_transitions_a_5(),
            8 => {
                // 0x91EC8E
                self.samus_cancel_speed_boost();
                self.m.set_samus_x_extra_run_speed(0);
                self.m.set_samus_x_extra_run_subspeed(0);
                self.samus_func_ec80();
            }
            _ => self.hit_unported("kSamus_HandleTransitionsA[6/7]"),
        }
    }

    /// 0x91FB8E
    pub(crate) fn samus_func_ec80(&mut self) {
        if self.m.samus_prev_movement_type2() != 6 && self.m.samus_movement_type() == 6 {
            self.m.set_samus_y_subspeed(0);
            self.m.set_samus_y_speed(0);
            self.m.set_samus_y_dir(2);
        }
    }

    /// `kSamus_HandleTransitionsA_5[(uint8)input_to_pose_calc]`
    pub(crate) fn samus_handle_transitions_a_5(&mut self) {
        match self.m.input_to_pose_calc() as u8 {
            1 => self.samus_handle_transitions_a_5_1(),
            2 => {
                // 0x91EFEF
                if self.m.samus_y_dir() != 1 {
                    self.m.set_used_for_ball_bounce_on_landing(0);
                    self.m.set_samus_y_subspeed(0);
                    self.m.set_samus_y_speed(0);
                    self.m.set_samus_is_falling_flag(1);
                    self.m.set_samus_y_dir(2);
                }
                self.m.set_unused_word_7e0a18(0);
            }
            3 => {}
            _ => self.hit_unported("kSamus_HandleTransitionsA_5[0/4/5/6]"),
        }
    }

    /// `Samus_HandleTransitionsA_5_1` — landing.
    pub(crate) fn samus_handle_transitions_a_5_1(&mut self) {
        self.handle_landing_sound_effects_and_gfx();
        let hi = self.m.input_to_pose_calc() >> 8;
        if hi == 4 {
            self.samus_func_f1d3();
            return;
        }
        let r = match hi {
            0 => {
                // 0x91F1EC
                if self.m.samus_input_handler() != f16(fnSamus_InputHandler_E91D) {
                    self.m.set_samus_input_handler(f16(fnHandleAutoJumpHack));
                }
                0
            }
            _ => {
                self.hit_unported("kSamus_HandleTransitionsA_5_1[1..5]");
                return;
            }
        };
        if r & 1 == 0 {
            self.m.set_unused_word_7e0a18(0);
            self.m.set_samus_x_accel_mode(0);
            self.m.set_samus_x_base_speed(0);
            self.m.set_samus_x_base_subspeed(0);
            self.samus_func_f1d3();
        }
    }

    /// 0x91F1D3
    pub(crate) fn samus_func_f1d3(&mut self) {
        let m = &mut self.m;
        m.set_samus_is_falling_flag(0);
        m.set_unused_word_7e0b1a(0);
        m.set_unused_word_7e0b2a(0);
        m.set_samus_y_subspeed(0);
        m.set_samus_y_speed(0);
        m.set_samus_y_dir(0);
        m.set_unused_word_7e0b38(0);
        m.set_used_for_ball_bounce_on_landing(0);
    }

    /// 0x91F046
    pub(crate) fn handle_landing_sound_effects_and_gfx(&mut self) {
        let pmt = self.m.samus_prev_movement_type2();
        let cine = self.m.cinematic_function() != 0;
        if (pmt == 3 || pmt == 0x14) && !cine {
            let pp = self.m.samus_prev_pose();
            self.queue_sfx1_max6(if pp == 0x81 || pp == 0x82 { 0x34 } else { 0x32 });
        }
        let ys = self.m.samus_y_speed();
        if ys != 0 && (ys.wrapping_sub(5) as i16) >= 0 {
            if !cine {
                self.queue_sfx3_max6(4);
            }
        } else {
            if self.m.samus_y_subspeed() == 0 {
                return;
            }
            if !cine {
                self.queue_sfx3_max6(5);
            }
        }
        self.handle_landing_graphics();
    }

    /// `HandleLandingGraphics`: `off_91F0AE[area_index]`.
    pub(crate) fn handle_landing_graphics(&mut self) {
        match self.m.area_index() {
            0 => self.handle_landing_graphics_crateria(),
            6 | 7 => self.handle_landing_graphics_ceres(),
            _ => self.hit_unported("HandleLandingGraphics (Brinstar/Norfair/Maridia/Tourian)"),
        }
    }

    /// 0x91F0BE
    pub(crate) fn handle_landing_graphics_ceres(&mut self) {
        self.m.set_atmospheric_gfx_frame_and_type(2, 0);
        self.m.set_atmospheric_gfx_frame_and_type(3, 0);
    }

    pub(crate) fn handle_landing_graphics_crateria(&mut self) {
        if self.m.cinematic_function() != 0 {
            self.handle_landing_graphics_ceres();
            return;
        }
        let room = self.m.room_index();
        if room == 28 {
            self.hit_unported("HandleLandingGraphics_Norfair");
            return;
        }
        if (room.wrapping_sub(16) as i16) >= 0 {
            self.handle_landing_graphics_ceres();
            return;
        }
        let f = LANDING_ROOM_FLAGS[room as usize];
        let maridia = if f & 1 == 0 {
            if f & 2 != 0 { (self.m.samus_y_pos().wrapping_sub(944) as i16) >= 0 } else { f & 4 != 0 }
        } else {
            self.m.fx_type() == 10
        };
        if maridia {
            self.hit_unported("HandleLandingGraphics_Maridia");
        } else {
            self.handle_landing_graphics_ceres();
        }
    }

    /// `kSamus_HandleTransitionsB`
    pub(crate) fn samus_handle_transitions_b(&mut self, i: u16) {
        match i {
            0 | 6 | 7 => {}
            1 => {
                // Samus_HandleTransitionsB_1 — start of knockback.
                let r = match self.m.samus_prev_movement_type2() {
                    0..=3 | 5 | 13 | 16 | 20 | 21 => self.samus_handle_transitions_b_1_0(),
                    _ => {
                        self.hit_unported("kSamus_HandleTransitionsB_1 (morph/fall/grapple)");
                        return;
                    }
                };
                let _ = r;
                self.samus_set_speed_for_knockback_y();
                self.m.set_bomb_jump_dir(0);
                self.m.set_samus_contact_damage_index(0);
                self.m.set_samus_hurt_flash_counter(1);
            }
            _ => self.hit_unported("kSamus_HandleTransitionsB[2..10]"),
        }
    }

    /// 0x91EDB0
    pub(crate) fn samus_handle_transitions_b_1_0(&mut self) -> u8 {
        let keys = self.m.joypad1_lastkeys();
        let toward = if self.m.samus_pose_x_dir() == 4 { 0x200 } else { 0x100 };
        let dir = match (self.m.knockback_x_dir() != 0, keys & toward != 0) {
            (true, true) => 5,
            (true, false) => 2,
            (false, true) => 4,
            (false, false) => 1,
        };
        self.m.set_knockback_dir(dir);
        self.m.set_samus_movement_handler(f16(fnSamus_MoveHandler_Knockback));
        1
    }

    /// `kSamus_HandleTransitionsC`
    pub(crate) fn samus_handle_transitions_c(&mut self, i: u16) {
        match i {
            0 => {}
            1 => {
                // 0x91F31D — end of knockback.
                self.m.set_knockback_dir(0);
                self.m.set_samus_movement_handler(f16(fnSamus_MovementHandler_Normal));
                self.m.set_used_for_ball_bounce_on_landing(0);
                self.m.set_samus_y_subspeed(0);
                self.m.set_samus_y_speed(0);
                self.m.set_samus_is_falling_flag(1);
                self.m.set_samus_y_dir(2);
                self.samus_align_bottom_with_prev_pose();
                if self.m.samus_input_handler() != f16(fnSamus_InputHandler_E91D) {
                    self.m.set_samus_input_handler(f16(fnSamus_InputHandler_E913));
                }
            }
            3 => {
                // 0x91F36E
                self.m.set_used_for_ball_bounce_on_landing(0);
                self.m.set_samus_anim_frame_timer(
                    self.m.samus_anim_frame_timer().wrapping_add(self.m.samus_anim_frame_buffer()),
                );
            }
            _ => self.hit_unported("kSamus_HandleTransitionsC[2/4..8]"),
        }
    }

    /// `HandleJumpTransition`: `kHandleJumpTrans[samus_movement_type]`.
    pub(crate) fn handle_jump_transition(&mut self) {
        match self.m.samus_movement_type() {
            3 => {
                // 0x91FC99
                let pmt = self.m.samus_prev_movement_type2();
                if pmt != 3 && pmt != 0x14 {
                    self.samus_init_jump();
                }
            }
            2 | 13 | 18 | 20 => self.hit_unported("kHandleJumpTrans (normal jump/springball/walljump)"),
            _ => {}
        }
    }

    /// `HandleCollDueToChangedPose`
    pub(crate) fn handle_coll_due_to_changed_pose(&mut self) {
        let pose = self.m.samus_pose();
        if pose == 0 || pose == 0x9B {
            return;
        }
        self.m.set_solid_enemy_collision_flags(0);
        self.m.set_block_collision_flags(0);
        let v0 = self.pose_param(self.m.samus_prev_pose(), PoseField::YRadius) as u16;
        let new_r = self.pose_param(pose, PoseField::YRadius) as u16;
        if (v0.wrapping_sub(new_r) as i16) >= 0 {
            return;
        }
        self.m.set_samus_y_radius(v0);
        let diff = new_r.wrapping_sub(v0);
        self.m.set_samus_y_radius_diff(diff);
        let amt = (diff as i16 as i32) << 16;
        self.m.set_samus_collision_direction(2);
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.m.set_solid_enemy_collision_flags(1);
        }
        self.m.set_samus_space_to_move_up_enemy((a >> 16) as u16);
        self.m.set_samus_collision_direction(3);
        let (c, a) = self.samus_check_solid_enemy_coll(amt);
        self.m.set_samus_collision_flag(c as u16);
        if c {
            self.m.set_solid_enemy_collision_flags(self.m.solid_enemy_collision_flags() | 2);
        }
        self.m.set_samus_space_to_move_down_enemy((a >> 16) as u16);
        let r = match self.m.solid_enemy_collision_flags() {
            0 => 0,
            _ => {
                self.hit_unported("off_91FE8A (solid enemy collision while changing pose)");
                return;
            }
        };
        if r != 0 {
            self.m.set_samus_pose(self.m.samus_prev_pose());
            return;
        }
        let a = self.samus_coll_detect_changed_pose(-amt);
        if self.m.samus_collision_flag() != 0 {
            self.m.set_block_collision_flags(1);
        }
        self.m.set_samus_space_to_move_up_blocks((a >> 16) as u16);
        let a = self.samus_coll_detect_changed_pose(amt);
        if self.m.samus_collision_flag() != 0 {
            self.m.set_block_collision_flags(self.m.block_collision_flags() | 2);
        }
        self.m.set_samus_space_to_move_down_blocks((a >> 16) as u16);
        let r = match self.m.block_collision_flags() {
            0 => 0, // HandleCollDueToChangedPose_Block_NoColl
            2 => {
                // 0x91FF49 HandleCollDueToChangedPose_Block_CollBelow
                let d = self.m.samus_space_to_move_down_blocks().wrapping_sub(self.m.samus_y_radius_diff());
                let amt = self.samus_coll_detect_changed_pose((d as i16 as i32) << 16);
                if self.m.samus_collision_flag() != 0 {
                    1
                } else if self.m.solid_enemy_collision_flags() & 1 != 0 {
                    self.hit_unported("HandleCollDueToChangedPose_Block_CollBoth");
                    return;
                } else {
                    let y = self.m.samus_y_pos().wrapping_sub((amt >> 16) as u16);
                    self.m.set_samus_y_pos(y);
                    self.m.set_samus_prev_y_pos(y);
                    0
                }
            }
            _ => {
                self.hit_unported("off_91FE92 (block collision above while changing pose)");
                return;
            }
        };
        if r != 0 {
            self.m.set_samus_pose(self.m.samus_prev_pose());
        }
    }

    // ------------------------------------------------------------- input

    /// `Samus_InputHandler` (0x918000): `kSamusInputHandlers[samus_movement_type]`.
    pub(crate) fn samus_input_handler_dispatch(&mut self) {
        match self.m.samus_movement_type() {
            0 => {
                // 0x91804D
                let pose = self.m.samus_pose();
                if (pose != 0 && pose != 0x9B) || self.m.elevator_status() == 0 {
                    self.samus_lookup_transition_table();
                }
            }
            1 | 3 | 6 => self.samus_lookup_transition_table(),
            0x0A => {
                // 0x918113
                self.samus_lookup_transition_table();
                if self.m.samus_movement_type() != 0x0A {
                    self.samus_init_jump();
                    self.m.set_samus_knockback_timer(0);
                }
            }
            _ => self.hit_unported("kSamusInputHandlers (movement type not ported)"),
        }
    }

    /// 0x9181A9
    pub(crate) fn samus_lookup_transition_table(&mut self) {
        if self.m.joypad1_lastkeys() != 0 {
            let (r18, r20) = self.translate_custom_controller_bindings_to_default();
            let mut pe = 0x91_0000 | self.rom_u16(POSE_TRANSITION_TABLE + 2 * self.m.samus_pose() as u32) as u32;
            if self.rom_u16(pe) == 0xFFFF {
                return;
            }
            loop {
                let (new_in, cur_in, new_pose) = (self.rom_u16(pe), self.rom_u16(pe + 2), self.rom_u16(pe + 4));
                if r18 & new_in == 0 && r20 & cur_in == 0 {
                    if new_pose != self.m.samus_pose() {
                        self.m.set_samus_new_pose(new_pose);
                        self.m.set_bomb_jump_dir(0);
                    }
                    return;
                }
                pe += 6;
                if self.rom_u16(pe) == 0xFFFF {
                    break;
                }
            }
        }
        self.m.set_unused_word_7e0a18(0);
        self.samus_pose_cancel_grapple();
    }

    /// 0x9182D9
    pub(crate) fn samus_pose_cancel_grapple(&mut self) {
        let pose = self.m.samus_pose();
        let np = self.pose_param(pose, PoseField::NewPoseUnlessButtons);
        if self.samus_pose_func2() & 1 != 0 || np == 255 {
            self.m.set_samus_new_pose(pose);
        } else {
            self.m.set_samus_new_pose(np as u16);
        }
    }

    pub(crate) fn samus_pose_func2(&mut self) -> u8 {
        let mut v0 = SAMUS_POSE_FUNC2_TAB[(self.m.samus_movement_type() as usize).min(27)] as u16;
        if v0 == 1 {
            if self.m.samus_x_base_speed() != 0 || self.m.samus_x_base_subspeed() != 0 {
                self.m.set_samus_momentum_routine_index(1);
                return 1;
            }
            v0 = 2;
        }
        self.m.set_samus_momentum_routine_index(v0);
        0
    }

    /// 0x91FB08
    pub(crate) fn samus_set_animation_frame_if_pose_changed(&mut self) {
        let pose = self.m.samus_pose();
        let t = if self.m.equipped_items() & 0x20 != 0 {
            self.m.samus_x_speed_divisor()
        } else {
            let r = self.m.samus_y_pos().wrapping_add(self.pose_param(pose, PoseField::YRadius) as u16).wrapping_sub(1);
            let fx = self.m.fx_y_pos();
            if fx & 0x8000 == 0 {
                if (fx.wrapping_sub(r) as i16) < 0 && self.m.fx_liquid_options() & 4 == 0 {
                    ANIM_DELAY_IN_WATER
                } else {
                    self.m.samus_x_speed_divisor()
                }
            } else {
                let lava = self.m.lava_acid_y_pos();
                if lava & 0x8000 != 0 || (lava.wrapping_sub(r) as i16) >= 0 {
                    self.m.samus_x_speed_divisor()
                } else {
                    ANIM_DELAY_IN_ACID
                }
            }
        };
        let skip = self.m.samus_anim_frame_skip();
        if skip & 0x8000 == 0 && pose != self.m.samus_prev_pose() {
            self.m.set_samus_anim_frame(skip);
            let tab = self.rom_u16(SAMUS_ANIMATION_DELAY_DATA + 2 * pose as u32);
            let d = self.rom_u8(0x91_0000 | tab.wrapping_add(skip) as u32);
            self.m.set_samus_anim_frame_timer(t.wrapping_add(d as u16));
        }
    }

    /// 0x9181F4 — returns (~new, ~current) in the default button layout.
    pub(crate) fn translate_custom_controller_bindings_to_default(&self) -> (u16, u16) {
        let m = &self.m;
        let dirs = BUTTON_UP | BUTTON_DOWN | BUTTON_LEFT | BUTTON_RIGHT;
        let map = |keys: u16| -> u16 {
            let mut r = keys & dirs;
            if m.button_config_shoot_x() & keys != 0 {
                r |= BUTTON_X;
            }
            if m.button_config_jump_a() & keys != 0 {
                r |= BUTTON_A;
            }
            if m.button_config_run_b() & keys != 0 {
                r |= BUTTON_B;
            }
            if m.button_config_itemcancel_y() & keys != 0 {
                r |= BUTTON_Y;
            }
            if m.button_config_aim_up_r() & keys != 0 && m.button_config_aim_up_r() & (BUTTON_L | BUTTON_R) != 0 {
                r |= BUTTON_R;
            }
            if m.button_config_aim_down_l() & keys != 0 && m.button_config_aim_down_l() & (BUTTON_L | BUTTON_R) != 0 {
                r |= BUTTON_L;
            }
            r
        };
        (!map(m.joypad1_newkeys()), !map(m.joypad1_lastkeys()))
    }
}
