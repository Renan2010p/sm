//! Bank $8B — cinematics engine and the opening sequence up to the title
//! screen (`sm_8b.c`).
//!
//! Cinematics are data "programs" in ROM: instruction lists for sprite
//! objects and Mode 7 objects, with 16-bit function pointers.
//! The dispatchers (`call_*`) match those addresses against the ported functions;
//! an address that is not ported yet becomes [`Game::hit_unported`].

use snes_hw::regs::*;

use crate::Game;
use crate::consts::*;

const CINEMATIC_PAL1: [u16; 16] = [
    0x1000, 0x6bf5, 0x2e41, 0x2da1, 0x2d01, 0x5e5f, 0x183f, 0x1014, 0x80a, 0x404, 0x4f9f, 0x3ed8, 0x2e12, 0x6f70,
    0x7fff, 0x5ee0,
];
const CINEMATIC_PAL2: [u16; 16] = [
    0x3800, 0x6bf5, 0x6e1, 0x641, 0x5a1, 0x5e5f, 0x183f, 0x1014, 0x80a, 0x404, 0x4f9f, 0x3ed8, 0x2e12, 0x6f70, 0x7fff,
    0x5ee0,
];
const CINEMATIC_PAL3: [u16; 16] = [
    0x3800, 0x77f8, 0x1344, 0x12a4, 0x1204, 0x6abf, 0x249f, 0x1c77, 0x146d, 0x1067, 0x5bff, 0x4b38, 0x3a72, 0x7bd3,
    0x7fff, 0x6b43,
];
const CINEMATIC_PAL4: [u16; 16] = [
    0x3800, 0x7ffb, 0x1fa7, 0x1f07, 0x1e67, 0x771f, 0x30ff, 0x28da, 0x20d0, 0x1cca, 0x67ff, 0x579b, 0x46d5, 0x7bd6,
    0x7fff, 0x77a6,
];
/// `g_word_8CE1E9`: initial palette of the opening sequence.
const TITLE_PALETTE: u32 = 0x8C_E1E9;
/// `g_off_8CBC5D`: title screen gradient tables, per intensity.
const TITLE_GRADIENT_TABLES: u32 = 0x8C_BC5D;

const BUTTON_A: u16 = 0x0080;
const BUTTON_START: u16 = 0x1000;
const BUTTON_B: u16 = 0x8000;

/// 16-bit address of a bank $8B function (`FUNC16`).
const fn f16(f: u32) -> u16 {
    f as u16
}

impl Game {
    // ------------------------------------------------------------ dispatch

    /// `CallCinematicFunction`
    pub(crate) fn call_cinematic_function(&mut self, ea: u32) {
        match ea {
            fnCinematicFunctionNone | fnnullsub_117 => {}
            fnCinematicFunctionOpening => self.cinematic_function_opening(),
            fnCinematicFunction_Intro_XfadeGameplayFade => self.cinematic_function_intro_xfade_gameplay_fade(),
            fnCinematicFunc_Func2 => self.cinematic_func_func2(),
            fnCinematicFunc_Func4 => self.cinematic_func_func4(),
            fnCinematicFunc_Func5 => self.cinematic_func_func5(),
            fnCinematicFunc_Func7 => self.cinematic_func_func7(),
            fnCinematicFunc_Func1 => self.cinematic_func_func1(),
            fnCinematicFunc_Func9 => self.cinematic_func_func9(),
            fnCinematicFunc_Func10 => self.cinematic_func_func10(),
            fnCinematicFunc_Nothing => {}
            fnCinematicFunction_Intro_Initial => self.cinematic_function_intro_initial(),
            fnCinematicFunction_Intro_FadeIn => self.cinematic_function_intro_fade_in(),
            fnCinematicFunction_Intro_DrawInitJpn => self.cinematic_function_intro_draw_init_jpn(),
            fnCinematicFunction_Intro_LastMetroidCaptivity => self.cinematic_function_intro_last_metroid_captivity(),
            fnCinematicFunc_Intro_QueueGalaxyIsAtPeace => self.cinematic_func_intro_queue_galaxy_is_at_peace(),
            fnCinematicFunc_Intro_WaitForQueueWait4secs => self.cinematic_func_intro_wait_for_queue_wait4secs(),
            fnCinematicFunc_Intro_FadeOut => self.cinematic_func_intro_fade_out(),
            fnCinematicFunc_Intro_WaitForFadeOut => self.cinematic_func_intro_wait_for_fade_out(),
            fnCinematicFunc_Intro_SetupTextPage2 => self.cinematic_func_intro_setup_text_page2(),
            fnCinematicFunc_Intro_WaitFadeinShowText => self.cinematic_func_intro_wait_fadein_show_text(),
            fnCinematicFunc_Intro_WaitForFadeinSleep => self.cinematic_func_intro_wait_for_fadein_sleep(),
            fnCinematicFunction_Intro_WaitInputSetupMotherBrainFight => {
                self.cinematic_function_intro_wait_input_setup_mother_brain_fight()
            }
            _ => {
                if !self.intro2_cinematic_function(ea) {
                    self.hit_unported_at("CallCinematicFunction", ea);
                }
            }
        }
    }

    /// `CallCinematicSprPreInstr`
    pub(crate) fn call_cinematic_spr_pre_instr(&mut self, ea: u32, j: u16) {
        match ea {
            fnCinematicSprPreInstr_nullsub_300
            | fnCinematicFunction_nullsub_116
            | fnCinematicFunction_nullsub_298
            | fnnullsub_122
            | fnnullsub_128 => {}
            fnsub_8B9CCF => self.sub_8b9ccf(j),
            _ => {
                if !self.intro_spr_pre_instr(ea, j) && !self.intro2_spr_pre_instr(ea, j) {
                    self.hit_unported_at("CallCinematicSprPreInstr", ea);
                }
            }
        }
    }

    /// `CallCinematicSpriteInit` / `CallCinematicSpriteObjectSetup` (the
    /// variants used by the opening are the same in both tables).
    pub(crate) fn call_cinematic_sprite_init(&mut self, ea: u32, j: u16) {
        match ea {
            fnCinematicFunction_nullsub_116 => {}
            fnCinematicSpriteInit_0 | fnCinematicSpriteInit_1 | fnCinematicSpriteInit_2 | fnCinematicSpriteInit_3 => {
                self.cinematic_sprite_set_pos(j, 129, 112, 512)
            }
            fnCinematicSpriteInit_4 => {
                self.cinematic_sprite_set_pos(j, 128, 48, 1024);
                self.spawn_palfx_object(addr_kPalfx_E194);
            }
            fnSetSomeStuffForSpriteObject_2 => self.cinematic_sprite_set_pos(j, 8, 24, 3072),
            fnCinematicSpriteInit_7 => self.cinematic_sprite_set_pos(j, 128, 48, 1024),
            fnCinematicSpriteInit_9 => self.cinematic_sprite_set_pos(j, 128, 196, 2048),
            fnCinematicSpriteInit_6 => {
                self.cinematic_sprite_set_pos(j, 128, 196, 2048);
                self.spawn_palfx_object(addr_kPalfx_E19C);
            }
            _ => {
                if !self.intro_spr_setup(ea, j) && !self.intro2_spr_setup(ea, j) {
                    self.hit_unported_at("CallCinematicSpriteInit/ObjectSetup", ea);
                }
            }
        }
    }

    /// `CallCinematicSprInstr`: returns the next pointer (0 = stop).
    pub(crate) fn call_cinematic_spr_instr(&mut self, ea: u32, k: u16, j: u16) -> u16 {
        match ea {
            fnCinematicSprInstr_Delete => {
                let i = (k >> 1) as usize;
                self.m.set_cinematicspr_whattodraw(i, 0);
                self.m.set_cinematicspr_instr_ptr(i, 0);
                0
            }
            fnCinematicSprInstr_Goto => self.rom_u16(0x8B_0000 | j as u32),
            fnCinematicSprInstr_9CE1 => {
                self.cinematic_pan_setup(fnCinematicFunc_Func2, 72, 315, 225, (0xFFFE, 0x8000), (0, 0), false);
                self.set_ppu_backdrop_some_color();
                j
            }
            fnCinematicSprInstr_9D5D => {
                self.cinematic_pan_setup(
                    fnCinematicFunc_Func4,
                    96,
                    44,
                    (-155i16) as u16,
                    (0xFFFE, 0x8000),
                    (0, 0),
                    false,
                );
                j
            }
            fnCinematicSprInstr_9DD6 => {
                self.cinematic_pan_setup(
                    fnCinematicFunc_Func5,
                    96,
                    (-177i16) as u16,
                    (-160i16) as u16,
                    (0, 0),
                    (1, 0x8000),
                    true,
                );
                self.set_ppu_backdrop_some_color();
                j
            }
            fnCinematicSprInstr_Func8 => {
                self.cinematic_pan_setup(fnCinematicFunc_Func7, 67, 0, 0, (0, 0), (0, 0), true);
                self.spawn_title_screen_gradient_objs();
                j
            }
            fnCinematicSprInstr_Func9 => {
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BA113, 0x9ECD);
                j
            }
            fnCinematicSprInstr_9F19 => {
                self.m.set_demo_timer(900);
                self.m.set_cinematic_function(f16(fnCinematicFunc_Func1));
                j
            }
            _ => match self.intro_spr_instr(ea, k, j).or_else(|| self.intro2_spr_instr(ea, k, j)) {
                Some(r) => r,
                None => {
                    self.hit_unported_at("CallCinematicSprInstr", ea);
                    0
                }
            },
        }
    }

    /// `CallMode7Instr`: returns the next pointer (0 = stop).
    pub(crate) fn call_mode7_instr(&mut self, ea: u32, k: u16, j: u16) -> u16 {
        let i = (k >> 1) as usize;
        match ea {
            fnMode7Instr_Goto => self.rom_u16(0x8B_0000 | j as u32),
            fnMode7Instr_DecTimerAndGoto => {
                let t = self.m.mode7_obj_goto_timer(i);
                self.m.set_mode7_obj_goto_timer(i, t.wrapping_sub(1));
                if t == 1 { j.wrapping_add(2) } else { self.rom_u16(0x8B_0000 | j as u32) }
            }
            fnMode7Instr_SetTimer => {
                self.m.set_mode7_obj_goto_timer(i, self.rom_u16(0x8B_0000 | j as u32));
                j.wrapping_add(2)
            }
            fnPlayBabyMetroidCry1 => {
                self.queue_sfx3_max6(0x23);
                j
            }
            fnPlayBabyMetroidCry2 => {
                self.queue_sfx3_max6(0x26);
                j
            }
            fnPlayBabyMetroidCry3 => {
                self.queue_sfx3_max6(0x27);
                j
            }
            fnCinematicSetPal1 => self.cinematic_set_pal(&CINEMATIC_PAL1, j),
            fnCinematicSetPal2 => self.cinematic_set_pal(&CINEMATIC_PAL2, j),
            fnCinematicSetPal3 => self.cinematic_set_pal(&CINEMATIC_PAL3, j),
            fnCinematicSetPal4 => self.cinematic_set_pal(&CINEMATIC_PAL4, j),
            _ => {
                self.hit_unported("CallMode7Instr");
                0
            }
        }
    }

    /// `CallMode7PreInstr`
    pub(crate) fn call_mode7_pre_instr(&mut self, ea: u32, _k: u16) {
        match ea {
            fnCinematicFunction_nullsub_116 => {}
            _ => self.hit_unported("CallMode7PreInstr"),
        }
    }

    // --------------------------------------------------------- state loop

    /// 0x8B9A22 — `GameState_1_OpeningCinematic`.
    pub(crate) fn game_state_1_opening_cinematic(&mut self) {
        let f = self.m.cinematic_function() as u32 | 0x8B_0000;
        self.call_cinematic_function(f);
        self.handle_cinematic_sprites();
        self.handle_mode7_objects();
        self.palette_fx_handler();
        self.draw_cinematic_sprite_objects_intro();
        self.maybe_skip_cinematics();
        self.handle_cinematics_transitions();
        self.handle_mode7_transformation_no_rotation();
    }

    /// 0x8B93EF
    pub(crate) fn handle_cinematic_sprites(&mut self) {
        let mut i: i32 = 30;
        while i >= 0 && self.unported.is_none() {
            self.m.set_cinematic_obj_index(i as u16);
            if self.m.cinematicspr_instr_ptr((i >> 1) as usize) != 0 {
                self.process_cinematic_sprite_instruction_list(i as u16);
                i = self.m.cinematic_obj_index() as i32;
            }
            i -= 2;
        }
    }

    /// 0x8B9409
    pub(crate) fn process_cinematic_sprite_instruction_list(&mut self, k: u16) {
        let pre = self.m.cinematicspr_preinstr_func((k >> 1) as usize) as u32 | 0x8B_0000;
        self.call_cinematic_spr_pre_instr(pre, k);
        let v1 = self.m.cinematic_obj_index();
        let v2 = (v1 >> 1) as usize;
        let t = self.m.cinematicspr_instr_timer(v2);
        self.m.set_cinematicspr_instr_timer(v2, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut v4 = self.m.cinematicspr_instr_ptr(v2);
        let v6 = loop {
            let w = self.rom_u16(0x8B_0000 | v4 as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            v4 = self.call_cinematic_spr_instr(w as u32 | 0x8B_0000, v1, v4.wrapping_add(2));
            if v4 == 0 || self.unported.is_some() {
                return;
            }
        };
        let v7 = (v1 >> 1) as usize;
        self.m.set_cinematicspr_instr_timer(v7, v6);
        self.m.set_cinematicspr_whattodraw(v7, self.rom_u16(0x8B_0000 | v4.wrapping_add(2) as u32));
        self.m.set_cinematicspr_instr_ptr(v7, v4.wrapping_add(4));
    }

    /// 0x8B951D
    pub(crate) fn handle_mode7_objects(&mut self) {
        let mut i: i32 = 2;
        while i >= 0 && self.unported.is_none() {
            self.m.set_mode7_cur_index(i as u16);
            if self.m.mode7_obj_instr_ptr((i >> 1) as usize) != 0 {
                self.process_mode7_object_instructions(i as u16);
                i = self.m.mode7_cur_index() as i32;
            }
            i -= 2;
        }
    }

    /// 0x8B9537
    pub(crate) fn process_mode7_object_instructions(&mut self, k: u16) {
        let pre = self.m.mode7_obj_preinstr_func((k >> 1) as usize) as u32 | 0x8B_0000;
        self.call_mode7_pre_instr(pre, k);
        let v1 = self.m.mode7_cur_index();
        let v2 = (v1 >> 1) as usize;
        let t = self.m.mode7_obj_instr_timer(v2);
        self.m.set_mode7_obj_instr_timer(v2, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut v4 = self.m.mode7_obj_instr_ptr(v2);
        let v6 = loop {
            let w = self.rom_u16(0x8B_0000 | v4 as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            v4 = self.call_mode7_instr(w as u32 | 0x8B_0000, v1, v4.wrapping_add(2));
            if v4 == 0 || self.unported.is_some() {
                return;
            }
        };
        let i = (v1 >> 1) as usize;
        self.m.set_mode7_obj_instr_timer(i, v6);
        let q = self.rom_u16(0x8B_0000 | v4.wrapping_add(2) as u32);
        self.queue_mode7_transfers(0x8B, q);
        self.m.set_mode7_obj_instr_ptr(i, v4.wrapping_add(4));
    }

    /// 0x8B9746
    pub(crate) fn draw_cinematic_sprite_objects_intro(&mut self) {
        let mut i: i32 = 30;
        while i >= 0 {
            let v1 = (i >> 1) as usize;
            let what = self.m.cinematicspr_whattodraw(v1);
            if what != 0 {
                let chr = self.m.cinematicbg_arr9(v1);
                let x = self.m.cinematicbg_arr7(v1).wrapping_sub(self.m.layer1_x_pos());
                let y = self.m.cinematicbg_arr8(v1).wrapping_sub(self.m.layer1_y_pos());
                if y.wrapping_add(128) < 0x1FF {
                    if y & 0xFF00 != 0 {
                        self.draw_spritemap_off_screen(what, x, y, chr);
                    } else {
                        self.draw_spritemap(0x8C, what, x, y, chr);
                    }
                }
            }
            i -= 2;
        }
    }

    /// 0x8B9A48
    pub(crate) fn maybe_skip_cinematics(&mut self) {
        if (self.m.cinematic_function().wrapping_add(0x60D8) as i16) < 0
            && self.m.joypad1_newkeys() & (BUTTON_B | BUTTON_START | BUTTON_A) != 0
            && self.m.cinematic_var18() == 0
        {
            self.m.set_cinematic_var18(1);
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(2);
        }
    }

    /// `HandleCinematicsTransitions`: `off_8B9A7B[cinematic_var18]` — a
    /// "skip the opening" sequence (button pressed during the cinematic).
    pub(crate) fn handle_cinematics_transitions(&mut self) {
        match self.m.cinematic_var18() {
            0 => {}
            1 => self.handle_cinematics_transitions_1(),
            2 => self.handle_cinematics_transitions_2(),
            3 => self.handle_cinematics_transitions_3(),
            _ => self.hit_unported("HandleCinematicsTransitions (invalid index)"),
        }
    }

    /// 0x8B9A83 — darkens the screen.
    pub(crate) fn handle_cinematics_transitions_1(&mut self) {
        if self.advance_fast_screen_fade_out() & 1 != 0 {
            self.m.set_cinematic_var18(2);
            self.m.set_cinematic_function(f16(fnnullsub_117));
            self.queue_music_delayed8(6);
        }
    }

    /// 0x8B9A9C — builds the final title screen in one go.
    pub(crate) fn handle_cinematics_transitions_2(&mut self) {
        self.clear_cinematic_sprites();
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BA119, 0);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BA125, 0);
        self.m.set_screen_fade_delay(0);
        self.m.set_screen_fade_counter(2);
        self.m.set_cinematic_var6(256);
        self.m.set_cinematic_var8(0);
        self.m.set_cinematic_var7(0);
        self.m.set_cinematic_var10(0);
        self.m.set_cinematic_var9(0);
        self.m.set_g_word_7e199b(0);
        self.m.set_g_word_7e1999(0);
        self.m.set_g_word_7e199f(0);
        self.m.set_g_word_7e199d(0);
        self.m.set_cinematic_var18(3);
        for i in 128..256 {
            self.m.set_palette_buffer(i, self.rom_u16(TITLE_PALETTE + 2 * i as u32));
        }
        self.m.set_palette_buffer(201, 0x7FFF);
        self.m.set_palette_buffer(202, 32128);
        self.clear_palette_fx_objects();
        self.spawn_palfx_object(addr_kPalfx_E1A0);
        self.spawn_palfx_object(addr_kPalfx_E1A4);
        self.set_ppu_backdrop_black();
        self.m.set_reg_tm(17);
        self.spawn_title_screen_gradient_objs();
    }

    /// 0x8B9B53 — brightens and starts waiting on the title screen.
    pub(crate) fn handle_cinematics_transitions_3(&mut self) {
        if self.advance_fast_screen_fade_in() & 1 != 0 {
            self.m.set_cinematic_var18(0);
            self.m.set_demo_timer(900);
            self.m.set_cinematic_function(f16(fnCinematicFunc_Func1));
        }
    }

    /// 0x8B93DA
    pub(crate) fn clear_cinematic_sprites(&mut self) {
        for i in 0..16 {
            self.m.set_cinematicspr_instr_ptr(i, 0);
            self.m.set_cinematicspr_whattodraw(i, 0);
        }
    }

    /// 0x8B8518
    pub(crate) fn handle_mode7_transformation_no_rotation(&mut self) {
        let v6 = self.m.cinematic_var6();
        self.m.set_reg_m7a(v6);
        self.m.set_reg_m7d(v6);
        self.m.set_reg_m7b(0);
        self.m.set_reg_m7c(0);
        self.m.set_reg_bg1hofs(self.m.cinematic_var8());
        self.m.set_reg_bg1vofs(self.m.cinematic_var10());
    }

    // ---------------------------------------------------------- spawn/setup

    /// 0x8B938A
    pub(crate) fn spawn_cinematic_sprite_object(&mut self, j: u16, a: u16) -> u8 {
        self.m.set_cinematic_spawn_param(a);
        let mut i: i32 = 30;
        while i >= 0 {
            if self.m.cinematicspr_instr_ptr((i >> 1) as usize) == 0 {
                return self.spawn_cinematic_sprite_object_inner(j, i as u16);
            }
            i -= 2;
        }
        1
    }

    /// 0x8B93AC
    pub(crate) fn spawn_cinematic_sprite_object_inner(&mut self, k: u16, j: u16) -> u8 {
        let d = 0x8B_0000 | k as u32;
        let v3 = (j >> 1) as usize;
        self.m.set_cinematicspr_preinstr_func(v3, self.rom_u16(d + 2));
        self.m.set_cinematicspr_instr_ptr(v3, self.rom_u16(d + 4));
        self.m.set_cinematicspr_instr_timer(v3, 1);
        self.m.set_cinematicspr_whattodraw(v3, 0);
        self.m.set_cinematicspr_goto_timer(v3, 0);
        self.m.set_cinematicspr_arr6(v3, 0);
        self.m.set_cinematicspr_arr7(v3, 0);
        let setup = self.rom_u16(d) as u32 | 0x8B_0000;
        self.call_cinematic_sprite_init(setup, j);
        0
    }

    /// 0x8B94E4
    pub(crate) fn spawn_mode7_object(&mut self, j: u16, a: u16) -> u8 {
        self.m.set_mode7_spawn_param(a);
        let mut v3: u16 = 2;
        while self.m.mode7_obj_instr_ptr((v3 >> 1) as usize) != 0 {
            v3 = v3.wrapping_sub(2);
            if v3 & 0x8000 != 0 {
                return 1;
            }
        }
        let d = 0x8B_0000 | j as u32;
        let v6 = (v3 >> 1) as usize;
        self.m.set_mode7_obj_preinstr_func(v6, self.rom_u16(d + 2));
        self.m.set_mode7_obj_instr_ptr(v6, self.rom_u16(d + 4));
        self.m.set_mode7_obj_instr_timer(v6, 1);
        self.m.set_mode7_obj_goto_timer(v6, 0);
        let init = self.rom_u16(d) as u32 | 0x8B_0000;
        // The C code passes the element index (v6), not the byte offset.
        self.call_cinematic_sprite_init(init, v6 as u16);
        0
    }

    /// `CinematicSpriteInit_0..6`: position and attributes of object `j`.
    pub(crate) fn cinematic_sprite_set_pos(&mut self, j: u16, x: u16, y: u16, chr: u16) {
        let i = (j >> 1) as usize;
        self.m.set_cinematicbg_arr7(i, x);
        self.m.set_cinematicbg_arr8(i, y);
        self.m.set_cinematicbg_arr9(i, chr);
    }

    /// 0x8B9CCF
    pub(crate) fn sub_8b9ccf(&mut self, k: u16) {
        self.m.set_reg_inidisp(15);
        self.m.set_cinematicspr_preinstr_func((k >> 1) as usize, f16(fnCinematicFunction_nullsub_116));
    }

    /// Shared setup of `CinematicSprInstr_9CE1/9D5D/9DD6/Func8`: enables
    /// BG1, picks the pan function and resets/adjusts the speeds.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cinematic_pan_setup(
        &mut self,
        func: u32,
        var6: u16,
        var8: u16,
        var10: u16,
        vel_x: (u16, u16),
        vel_y: (u16, u16),
        set_vel_y: bool,
    ) {
        self.m.set_reg_tm(17);
        self.m.set_cinematic_function(f16(func));
        self.m.set_cinematic_var6(var6);
        self.m.set_cinematic_var8(var8);
        self.m.set_cinematic_var7(0);
        self.m.set_cinematic_var10(var10);
        self.m.set_cinematic_var9(0);
        self.m.set_g_word_7e199b(vel_x.0);
        self.m.set_g_word_7e1999(vel_x.1);
        if set_vel_y {
            self.m.set_g_word_7e199f(vel_y.0);
            self.m.set_g_word_7e199d(vel_y.1);
        }
    }

    pub(crate) fn cinematic_set_pal(&mut self, pal: &[u16; 16], j: u16) -> u16 {
        for (i, &c) in pal.iter().enumerate() {
            self.m.set_palette_buffer(i + 48, c);
        }
        j
    }

    /// 0x8B866B
    pub(crate) fn set_ppu_backdrop_some_color(&mut self) {
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(0x81);
        self.m.set_reg_coldata(0, 56);
        self.m.set_reg_coldata(1, 88);
        self.m.set_reg_coldata(2, 0x80);
    }

    /// 0x8B8682
    pub(crate) fn set_ppu_backdrop_black(&mut self) {
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(0);
        self.m.set_reg_coldata(0, 32);
        self.m.set_reg_coldata(1, 64);
        self.m.set_reg_coldata(2, 0x80);
    }

    /// 0x8BA00A
    pub(crate) fn configure_title_sequence_gradient_hdma(&mut self) {
        let idx = ((self.m.cinematic_var6() & 0xF0) >> 4) as u32;
        let mut v0 = self.rom_u16(TITLE_GRADIENT_TABLES + 2 * idx);
        let mut i = 0;
        loop {
            let v2 = self.rom_u16(0x8C_0000 | v0 as u32);
            self.m.set_hdma_table_1(i, v2);
            if v2 == 0 {
                break;
            }
            v0 = v0.wrapping_add(2);
            i += 1;
        }
    }

    // ---------------------------------------------------- script functions

    /// 0x8B9B68
    pub(crate) fn cinematic_function_opening(&mut self) {
        self.load_title_sequence_graphics();
        self.queue_music_delayed8(0xFF03);
        self.m.set_cinematic_function(f16(fnCinematicFunctionNone));
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BA0EF, f16(fnCinematicFunctionNone));
        self.queue_music_delayed8(5);
    }

    /// Pan with a 32-bit speed (`AddToHiLo`) up to a limit position.
    pub(crate) fn cinematic_pan_step(&mut self, horizontal: bool, done: impl Fn(u16) -> bool, next_obj: u16) {
        if horizontal {
            let v = (self.m.g_word_7e199b() as u32) << 16 | self.m.g_word_7e1999() as u32;
            let (hi, lo) = sm_types::math::add_hi_lo(self.m.cinematic_var8(), self.m.cinematic_var7(), v);
            self.m.set_cinematic_var8(hi);
            self.m.set_cinematic_var7(lo);
        } else {
            let v = (self.m.g_word_7e199f() as u32) << 16 | self.m.g_word_7e199d() as u32;
            let (hi, lo) = sm_types::math::add_hi_lo(self.m.cinematic_var10(), self.m.cinematic_var9(), v);
            self.m.set_cinematic_var10(hi);
            self.m.set_cinematic_var9(lo);
        }
        let pos = if horizontal { self.m.cinematic_var8() } else { self.m.cinematic_var10() };
        if done(pos) {
            self.m.set_reg_tm(16);
            self.m.set_cinematic_function(f16(fnCinematicFunctionNone));
            self.spawn_cinematic_sprite_object(next_obj, f16(fnCinematicFunctionNone));
            self.set_ppu_backdrop_black();
        }
        self.maybe_skip_cinematics();
    }

    /// 0x8B9D17
    pub(crate) fn cinematic_func_func2(&mut self) {
        self.cinematic_pan_step(true, |p| (p.wrapping_add(7) as i16) < 0, addr_kCinematicSpriteObjectDef_8BA0F5);
    }

    /// 0x8B9D90
    pub(crate) fn cinematic_func_func4(&mut self) {
        self.cinematic_pan_step(true, |p| (p.wrapping_add(176) as i16) < 0, addr_kCinematicSpriteObjectDef_8BA0FB);
    }

    /// 0x8B9E12
    pub(crate) fn cinematic_func_func5(&mut self) {
        self.cinematic_pan_step(false, |p| (p.wrapping_sub(163) as i16) >= 0, addr_kCinematicSpriteObjectDef_8BA101);
    }

    /// 0x8B9E8B — title screen zoom-in.
    pub(crate) fn cinematic_func_func7(&mut self) {
        if self.m.nmi_frame_counter_word() & 1 == 0 {
            let v6 = self.m.cinematic_var6();
            if (v6.wrapping_sub(256) as i16) < 0 {
                self.m.set_cinematic_var6(v6.wrapping_add(1));
            } else {
                self.m.set_cinematic_var6(256);
                self.m.set_cinematic_function(f16(fnnullsub_117));
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BA107, f16(fnnullsub_117));
            }
        }
    }

    /// 0x8B9F29 — title screen waiting: timeout to the demo, or a button.
    pub(crate) fn cinematic_func_func1(&mut self) {
        let t = self.m.demo_timer().wrapping_sub(1);
        self.m.set_demo_timer(t);
        if t == 0 || t & 0x8000 != 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Func9));
            self.m.set_screen_fade_delay(2);
            self.m.set_screen_fade_counter(2);
        } else if self.m.joypad1_newkeys() & (BUTTON_B | BUTTON_START | BUTTON_A) != 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Func10));
            self.m.set_screen_fade_delay(2);
            self.m.set_screen_fade_counter(2);
        }
    }

    /// 0x8B90D5
    pub(crate) fn advance_slow_screen_fade_out(&mut self) -> u8 {
        let d = self.m.screen_fade_delay();
        let neg = ((d as u8).wrapping_sub(1) as i8) < 0;
        let nd = (d as u8).wrapping_sub(1);
        self.m.set_screen_fade_delay((d & 0xFF00) | nd as u16);
        if nd != 0 && !neg {
            return 0;
        }
        let ini = self.m.reg_inidisp();
        if ini & 0xF != 0 {
            if ini & 0xF != 1 {
                self.m.set_reg_inidisp((ini & 0xF) - 1);
                let c = self.m.screen_fade_counter() as u8;
                let d = self.m.screen_fade_delay();
                self.m.set_screen_fade_delay((d & 0xFF00) | c as u16);
                return 0;
            }
            self.m.set_reg_inidisp(0x80);
            let d = self.m.screen_fade_delay();
            self.m.set_screen_fade_delay(d & 0xFF00);
            let c = self.m.screen_fade_counter();
            self.m.set_screen_fade_counter(c & 0xFF00);
        }
        1
    }

    /// 0x8B9FAE — opening ended with no button: go to the demo.
    pub(crate) fn cinematic_func_func9(&mut self) {
        if self.end_title_sequence() {
            self.m.set_game_state(40);
            self.m.set_demo_scene(0);
        }
    }

    /// 0x8B9F52 — Start on the title screen: go to file select.
    pub(crate) fn cinematic_func_func10(&mut self) {
        if self.end_title_sequence() {
            self.m.set_game_state(4);
            self.m.set_game_options_screen_index(0);
        }
    }

    /// Shared part of `CinematicFunc_Func9`/`Func10`: fade-out and cleanup.
    pub(crate) fn end_title_sequence(&mut self) -> bool {
        if self.advance_slow_screen_fade_out() & 1 != 0 {
            self.enable_nmi();
            self.m.set_reg_bgmode(1);
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
            self.m.set_reg_bg2hofs(0);
            self.m.set_reg_bg3hofs(0);
            self.m.set_reg_bg2vofs(0);
            self.m.set_reg_bg3vofs(0);
            self.m.set_cinematic_var5(0);
            self.m.set_cinematic_function(f16(fnCinematicFunctionOpening));
            self.disable_palette_fx();
            self.clear_palette_fx_objects();
            let base = sm_types::vars::CINEMATIC_VAR5.addr;
            let mut i: i32 = 656;
            while i >= 0 {
                self.set_ram_u16(base + i as u32, 0);
                i -= 2;
            }
            for j in 0..256 {
                self.m.set_hdma_table_1(j, 0);
            }
            return true;
        }
        false
    }

    // ----------------------------------------------------- graphics loading

    /// 0x8B8000
    pub(crate) fn setup_ppu_for_title_sequence(&mut self) {
        self.write_reg(INIDISP, 0x80);
        self.m.set_reg_inidisp(0x80);
        self.write_reg(OBSEL, 3);
        self.m.set_reg_obsel(3);
        self.write_reg(BGMODE, 7);
        self.m.set_reg_bgmode(7);
        self.write_reg(M7SEL, 0x80);
        self.m.set_reg_m7sel(0x80);
        for r in [BG1SC, BG2SC, BG3SC, BG4SC, BG12NBA, BG34NBA] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_bg1sc(0);
        self.m.set_reg_bg2sc(0);
        self.m.set_reg_bg3sc(0);
        self.m.set_reg_bg4sc(0);
        self.m.set_reg_bg12nba(0);
        self.m.set_reg_bg34nba(0);
        self.write_reg(TM, 0x10);
        self.m.set_reg_tm(16);
        self.write_reg(TS, 0);
        self.m.set_reg_ts(0);
        self.write_reg(TMW, 0);
        self.m.set_reg_tmw(0);
        self.write_reg(VMAIN, 0);
        self.write_reg(CGWSEL, 0);
        self.m.set_next_gameplay_cgwsel(0);
        self.write_reg(CGADSUB, 0);
        self.m.set_next_gameplay_cgadsub(0);
        self.write_reg(COLDATA, 0xE0);
        self.write_reg(SETINI, 0);
        self.m.set_reg_setini(0);
        self.m.wram[0x3000..0x3000 + 0x7FE].fill(0);
        self.m.set_oam_next_ptr(0);
        self.m.set_menu_option_index(0);
        self.m.set_screen_fade_delay(0);
        self.m.set_screen_fade_counter(0);
        self.m.set_pausemenu_start_lr_pressed_highlight_timer(0);
        self.m.set_pausemenu_lr_animation_timer(0);
        self.m.set_pausemenu_item_selector_animation_timer(0);
        self.m.set_pausemenu_reserve_tank_animation_timer(0);
        self.m.set_unused_word_7e0731(0);
        self.m.set_unused_word_7e073d(0);
        self.m.set_pausemenu_lr_animation_frame(0);
        self.m.set_pausemenu_item_selector_animation_frame(0);
        self.m.set_pausemenu_reserve_tank_animation_frame(0);
        self.m.set_unused_word_7e0745(0);
        self.m.set_pausemenu_shoulder_button_highlight(0);
        self.m.set_pausemenu_button_label_mode(0);
        self.m.set_pausemenu_equipment_category_item(0);
        self.m.set_pausemenu_reserve_tank_delay_ctr(0);
        self.m.set_unused_word_7e0759(0);
        self.m.set_samus_reserve_health(0);
        self.m.set_samus_reserve_missiles(0);
        self.m.set_cinematic_var5(0);
        self.m.set_cinematic_var6(256);
        self.m.set_cinematic_var7(0);
        self.m.set_cinematic_var8(0);
        self.m.set_cinematic_var9(0);
        self.m.set_cinematic_var10(0);
        self.m.set_g_word_7e1999(0);
        self.m.set_g_word_7e199b(0);
        self.m.set_g_word_7e199d(0);
        self.m.set_g_word_7e199f(0);
    }

    /// 0x8B9B87
    pub(crate) fn load_title_sequence_graphics(&mut self) {
        self.setup_ppu_for_title_sequence();
        self.m.set_cur_irq_handler(0);
        self.m.set_irqhandler_next_handler(0);
        for i in 0..256 {
            self.m.set_palette_buffer(i, self.rom_u16(TITLE_PALETTE + 2 * i as u32));
        }
        self.decompress_to_mem(0x94_E000, 0x10000);
        self.decompress_to_mem(0x96_FC04, 0x14000);
        self.decompress_to_mem(0x95_80D8, 0x15000);
        self.decompress_to_mem(0x95_A5E1, 0x19000);
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 0, 0x19, 0x7F_0000, 0x4000);
        self.write_reg(MDMAEN, 2);
        self.write_reg(VMAIN, 0);
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0);
        for _ in 0..0x4000 {
            self.write_reg(VMDATAL, 0xFF);
        }
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0);
        self.write_reg(VMAIN, 0);
        self.setup_dma_transfer(1, 0, 0x18, 0x7F_4000, 0x1000);
        self.write_reg(MDMAEN, 2);
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0x60);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 1, 0x18, 0x7F_5000, 0x4000);
        self.write_reg(MDMAEN, 2);
        for (r, v) in [(M7A, 0x100u16), (M7B, 0), (M7C, 0), (M7D, 0x100), (M7X, 0x80), (M7Y, 0x80)] {
            self.write_reg_word(r, v);
        }
        self.m.set_reg_m7a(256);
        self.m.set_reg_m7b(0);
        self.m.set_reg_m7c(0);
        self.m.set_reg_m7d(256);
        self.m.set_reg_m7x(128);
        self.m.set_reg_m7y(128);
        self.enable_nmi();
        self.m.set_screen_fade_delay(1);
        self.m.set_screen_fade_counter(1);
        self.enable_hdma_objects();
        self.enable_palette_fx();
        self.m.set_fx_layer_blending_config_a(0);
        self.spawn_palfx_object(addr_kPalfx_E1A0);
        self.spawn_palfx_object(addr_kPalfx_E1A4);
        // The C code passes an undefined value (`uint16 v2 = 0; // undefined`).
        self.spawn_mode7_object(addr_kMode7ObjBabyMetroidInTitle, 0);
    }
}
