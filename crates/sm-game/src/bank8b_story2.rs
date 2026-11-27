//! Bank $8B — intro pages 2 to 5: the baby Metroid, the scientists, Ceres
//! in Mode 7 and saving the new game (`sm_8b.c`).

use sm_types::math::add_hi_lo;
use sm_types::vars;
use snes_hw::regs::*;

use crate::Game;
use crate::bank8b_story::PALETTES_INTRO;
use crate::consts::*;
use crate::tables::*;

const fn f16(f: u32) -> u16 {
    f as u16
}

/// `kPalettes_Intro2`
const PALETTES_INTRO2: u32 = 0x8C_E5E9;
/// `kLevelData_RoomWithBabyMetroidHatching`
const LEVEL_DATA_BABY_METROID_ROOM: u32 = 0x8C_C083;

impl Game {
    // -------------------------------------------------- script functions

    /// Dispatch of this part's cinematic functions; `false` if not one of them.
    pub(crate) fn intro2_cinematic_function(&mut self, ea: u32) -> bool {
        match ea {
            fnCinematicFunction_Intro_Page2 => {
                self.intro_page(addr_kCinematicBgObjectDef_8BCF45, fnCinematicFunction_Intro_Fadestuff)
            }
            fnCinematicFunction_Intro_Page3 => {
                self.intro_page(addr_kCinematicBgObjectDef_8BCF4B, fnCinematicFunction_Intro_Fadestuff)
            }
            fnCinematicFunction_Intro_Page4 => {
                self.intro_page(addr_kCinematicBgObjectDef_8BCF51, fnCinematicFunction_Intro_Fadestuff2)
            }
            fnCinematicFunction_Intro_Page5 => {
                self.intro_page(addr_kCinematicBgObjectDef_8BCF57, fnCinematicFunction_Intro_Fadestuff2)
            }
            fnCinematicFunction_Intro_Fadestuff => self.intro_fadestuff(false),
            fnCinematicFunction_Intro_Fadestuff2 => self.intro_fadestuff(true),
            fnCinematicFunction_Intro_WaitInputSetupBabyMetroid => self.intro_wait_input_setup_baby_metroid(),
            fnCinematicFunction_Intro_Func11 => {
                self.intro_wait_input_scientists(88, 32, 8, addr_kCinematicSpriteObjectDef_8BCE61)
            }
            fnCinematicFunction_Intro_Func12 => {
                self.intro_wait_input_scientists(92, 0, (-24i16) as u16, addr_kCinematicSpriteObjectDef_8BCE67)
            }
            fnCinematicFunction_Intro_XfadeScientistFade => self.intro_xfade_scientist_fade(),
            fnCinematicFunction_Intro_Func15 => self.intro_func15(),
            fnCinematicFunction_Intro_Func15b => self.intro_func15b(),
            fnnullsub_120 | fnnullsub_121 => {}
            fnCinematicFunction_Intro_Func34 => self.intro_func34(),
            fnCinematicFunction_Intro_Func54 => self.intro_func54(),
            fnCinematicFunction_Intro_Func55 => {
                // 0x8BBDE4
                if self.has_queued_music() & 1 == 0 {
                    self.m.set_reg_inidisp(15);
                    self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func56));
                }
            }
            fnCinematicFunction_Intro_Func56 => self.intro_func56(),
            fnCinematicFunction_Intro_Func67 => self.intro_func67(),
            fnCinematicFunction_Intro_Func72 => self.intro_func72(),
            fnCinematicFunction_Intro_Func73 => {
                // 0x8BC100 — end of the intro: start the new game on Ceres.
                self.m.set_loading_game_state(31);
                self.m.set_game_state(31);
                self.m.set_area_index(6);
                self.m.set_load_station_index(0);
                self.save_to_sram(self.m.selected_save_slot());
            }
            _ => return false,
        }
        true
    }

    /// `CinematicFunction_Intro_Page2..5`
    fn intro_page(&mut self, bg_obj: u16, next: u32) {
        self.spawn_cinematic_bg_object(bg_obj, 0x4C00);
        self.m.set_cinematic_function(f16(next));
        self.intro_setup_stuff();
    }

    /// 0x8BB3A1
    fn intro_setup_stuff(&mut self) {
        self.m.set_reg_tm(6);
        self.m.set_reg_ts(17);
        self.m.set_reg_cgwsel(2);
        self.m.set_reg_cgadsub(0);
        for i in 0..256u32 {
            let c = self.rom_u16(PALETTES_INTRO + 2 * i);
            self.m.set_tilemap_stuff(256 + i as usize, c);
        }
        self.decompose_palette_data_for_fading();
        self.clear_y_colors_from_index_x(0, 0x10);
        self.clear_y_colors_from_index_x(0x60, 0x10);
        self.clear_y_colors_from_index_x(0x1D2, 6);
        self.compose_fading_palettes();
        self.m.set_cinematic_var4(127);
        self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() | 0x8000);
        self.set_some_stuff_for_sprite_object_16();
    }

    /// 0x8BADEE
    fn set_some_stuff_for_sprite_object_16(&mut self) {
        self.m.set_cinematicbg_arr7(15, 8);
        self.m.set_cinematicbg_arr8(15, 24);
        self.m.set_cinematicspr_instr_ptr(15, addr_word_8BCBFB);
        self.m.set_cinematicspr_instr_timer(15, 1);
    }

    /// 0x8BB3F4 / 0x8BB458 — fade back from gameplay to the text.
    fn intro_fadestuff(&mut self, scientists: bool) {
        if self.m.cinematic_var13() & 3 == 0 {
            self.fade_in_y_colors_from_index_x(0, 0x10);
            self.fade_in_y_colors_from_index_x(0x60, 0x10);
            self.fade_in_y_colors_from_index_x(0x1D2, 6);
            if scientists {
                self.fade_out_y_colors_from_index_x(0x40, 0x10);
                self.fade_out_y_colors_from_index_x(0x1C0, 9);
            } else {
                self.fade_out_y_colors_from_index_x(0x28, 3);
                self.fade_out_y_colors_from_index_x(0xE0, 0x10);
                self.fade_out_y_colors_from_index_x(0x180, 0x20);
                self.fade_out_y_colors_from_index_x(0x1E0, 0x10);
            }
            self.compose_fading_palettes();
        }
        let v = self.m.cinematic_var13().wrapping_sub(1);
        self.m.set_cinematic_var13(v);
        if v & 0x8000 != 0 {
            self.m.set_reg_tm(22);
            self.m.set_reg_ts(0);
            self.m.set_reg_cgwsel(0);
            self.m.set_reg_cgadsub(0);
            if scientists {
                for i in 224..231usize {
                    self.m.set_palette_buffer(i, self.rom_u16(PALETTES_INTRO + 2 * i as u32));
                }
            }
            self.m.set_cinematic_function(f16(fnCinematicFunc_Nothing));
        }
    }

    /// 0x8BAF6C
    fn intro_wait_input_setup_baby_metroid(&mut self) {
        let v16 = self.m.cinematic_var16();
        if v16 != 0 {
            self.m.set_cinematic_var16(v16 - 1);
            return;
        }
        if self.m.joypad1_newkeys() == 0 {
            return;
        }
        self.m.set_reg_bg1sc(84);
        self.m.set_room_width_in_blocks(32);
        self.m.set_room_height_in_blocks(16);
        self.m.set_samus_pose(2);
        self.samus_func_f433();
        self.samus_set_animation_frame_if_pose_changed();
        self.samus_commit_pose();
        self.m.set_samus_x_pos(376);
        self.m.set_samus_prev_x_pos(376);
        self.m.set_samus_y_pos(147);
        self.m.set_samus_prev_y_pos(147);
        self.m.set_cinematic_var8(0);
        self.m.set_cinematic_var13(127);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE5B, 0x7F);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE79, 0);
        self.m.set_cinematic_var11(0);
        for i in 0..384u32 {
            let v = self.rom_u16(LEVEL_DATA_BABY_METROID_ROOM + 2 * i);
            self.set_ram_u16(vars::LEVEL_DATA.addr + 2 * i, v);
        }
        self.m.set_hud_item_index(0);
        self.m.set_frame_handler_alfa(f16(fnSamus_FrameHandlerAlfa_Func12));
        self.m.set_frame_handler_beta(f16(fnSamus_Func15));
        self.reset_demo_data();
        self.enable_demo_input();
        self.load_demo_input_object(0, addr_stru_91877E);
        self.m.set_cinematic_var15(1);
        self.cinematic_function_intro_setup_transition_to_gameplay();
    }

    /// `CinematicFunction_Intro_Func11/Func12` (0x8BB0F2 / 0x8BB123): waits
    /// for a button and enters the scientists scene.
    fn intro_wait_input_scientists(&mut self, bg1sc: u8, var8: u16, var10: u16, spr: u16) {
        let v16 = self.m.cinematic_var16();
        if v16 != 0 {
            self.m.set_cinematic_var16(v16 - 1);
        } else if self.m.joypad1_newkeys() != 0 {
            self.m.set_reg_bg1sc(bg1sc);
            self.m.set_cinematic_var8(var8);
            self.m.set_cinematic_var10(var10);
            self.m.set_cinematic_var13(127);
            self.spawn_cinematic_sprite_object(spr, 0x7F);
            self.intro_func13();
        }
    }

    /// 0x8BB151
    fn intro_func13(&mut self) {
        self.m.set_reg_tm(6);
        self.m.set_reg_ts(17);
        self.m.set_reg_cgwsel(2);
        self.m.set_reg_cgadsub(0);
        self.spawn_hdma_object(0x88, 0x3100, 0xEC03);
        self.m.set_cinematicbg_arr7(15, 8);
        self.m.set_cinematicbg_arr8(15, 248);
        self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_XfadeScientistFade));
        for i in 0..256u32 {
            let c = self.rom_u16(PALETTES_INTRO + 2 * i);
            self.m.set_tilemap_stuff(256 + i as usize, c);
        }
        self.decompose_palette_data_for_fading();
        self.clear_y_colors_from_index_x(0x40, 0x10);
        self.clear_y_colors_from_index_x(0x1C0, 9);
        self.compose_fading_palettes();
    }

    /// 0x8BB2D2
    fn intro_xfade_scientist_fade(&mut self) {
        if self.m.cinematic_var4() & 3 == 0 {
            self.fade_out_y_colors_from_index_x(0, 0x14);
            self.fade_out_y_colors_from_index_x(0x60, 0x10);
            self.fade_out_y_colors_from_index_x(0x1D2, 6);
            self.fade_in_y_colors_from_index_x(0x40, 0x10);
            self.fade_in_y_colors_from_index_x(0x1C0, 9);
            self.compose_fading_palettes();
        }
        let v = self.m.cinematic_var4().wrapping_sub(1);
        self.m.set_cinematic_var4(v);
        if v & 0x8000 != 0 {
            self.m.set_reg_tm(21);
            self.m.set_reg_ts(0);
            self.m.set_reg_cgwsel(0);
            self.clear_english_text_tilemap();
            self.clear_japanese_text_tiles();
            self.m.set_cinematic_function(f16(fnCinematicFunc_Nothing));
        }
    }

    /// 0x8BB1DA
    fn intro_func15(&mut self) {
        let v16 = self.m.cinematic_var16();
        if v16 != 0 {
            self.m.set_cinematic_var16(v16 - 1);
        } else if self.m.joypad1_newkeys() != 0 {
            self.m.set_cinematic_var13(127);
            if self.m.japanese_text_flag() != 0 {
                self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func15b));
                self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() & !0x8000);
                self.clear_japanese_text_tiles();
                self.queue_vram_write(1536, 0x7E_4000, 16768);
            } else {
                self.intro_func15b();
            }
        }
    }

    /// 0x8BB207
    fn intro_func15b(&mut self) {
        self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() | 0x8000);
        self.clear_english_text_tilemap();
        self.spawn_cinematic_bg_object(addr_kCinematicBgObjectDef_8BCF5D, 0x4C00);
        self.m.set_cinematic_function(f16(fnnullsub_121));
        self.set_some_stuff_for_sprite_object_16();
        self.queue_music_delayed8(0);
    }

    /// Clears `cinematic_var5` and the 328 words after it.
    fn clear_cinematic_vars(&mut self) {
        let base = vars::CINEMATIC_VAR5.addr;
        for i in (0..=656).step_by(2) {
            self.set_ram_u16(base + i, 0);
        }
    }

    /// Fades out and resets the scrolls (shared by Func34/Func72).
    fn intro_fade_out_reset(&mut self) -> bool {
        self.handle_fade_out();
        if self.m.reg_inidisp() != 0x80 {
            return false;
        }
        self.enable_nmi();
        self.m.set_screen_fade_delay(0);
        self.m.set_screen_fade_counter(0);
        self.m.set_reg_bg2hofs(0);
        self.m.set_reg_bg3hofs(0);
        self.m.set_reg_bg2vofs(0);
        self.m.set_reg_bg3vofs(0);
        self.m.set_cinematic_var5(0);
        self.clear_cinematic_vars();
        true
    }

    /// 0x8BB72F
    fn intro_func34(&mut self) {
        if self.intro_fade_out_reset() {
            self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func54));
            // 0x8BBC75 RevertButtonConfig
            let m = &mut self.m;
            m.set_button_config_shoot_x(m.button_config_shoot_x_saved());
            m.set_button_config_jump_a(m.button_config_jump_a_saved());
            m.set_button_config_run_b(m.button_config_run_b_saved());
            m.set_button_config_itemcancel_y(m.button_config_itemcancel_y_saved());
            m.set_button_config_itemswitch(m.button_config_itemswitch_saved());
            m.set_button_config_aim_down_l(m.button_config_aim_down_l_saved());
            m.set_button_config_aim_up_r(m.button_config_aim_up_r_saved());
            m.set_samus_max_missiles(0);
            m.set_samus_missiles(0);
        }
    }

    /// 0x8BC0C5
    fn intro_func72(&mut self) {
        if self.intro_fade_out_reset() {
            self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func73));
        }
    }

    /// 0x8B819B
    fn setup_ppu_3_mode7(&mut self) {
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
        self.write_reg(TM, 0x11);
        self.m.set_reg_tm(17);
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
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(0);
        self.m.set_reg_coldata(0, 32);
        self.m.set_reg_coldata(1, 64);
        self.m.set_reg_coldata(2, 0x80);
        self.m.set_reg_mosaic(0);
        self.m.set_cinematic_var7(0);
        self.m.set_cinematic_var8(0);
        self.m.set_cinematic_var9(0);
        self.m.set_cinematic_var10(0);
        self.m.set_g_word_7e1999(0);
        self.m.set_g_word_7e199b(0);
        self.m.set_g_word_7e199d(0);
        self.m.set_g_word_7e199f(0);
        self.m.set_fx_layer_blending_config_a(0);
    }

    /// 0x8BBCA0 — builds the Ceres scene in Mode 7.
    fn intro_func54(&mut self) {
        self.setup_ppu_3_mode7();
        self.clear_cinematic_sprites();
        self.m.set_cur_irq_handler(0);
        self.m.set_irqhandler_next_handler(0);
        for i in 0..256usize {
            self.m.set_palette_buffer(i, self.rom_u16(PALETTES_INTRO2 + 2 * i as u32));
        }
        self.decompress_to_mem(0x95_A82F, 0x10000);
        self.decompress_to_mem(0x96_FE69, 0x14000);
        self.decompress_to_mem(0x96_D10A, 0x15000);
        self.write_reg_word(VMADDL, 0);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 0, 0x19, 0x7F_0000, 0x4000);
        self.write_reg(MDMAEN, 2);
        self.write_reg(VMAIN, 0);
        self.write_reg_word(VMADDL, 0);
        for _ in 0..0x4000 {
            self.write_reg(VMDATAL, 0x8C);
        }
        self.write_reg_word(VMADDL, 0);
        self.write_reg(VMAIN, 0);
        self.setup_dma_transfer(1, 0, 0x18, 0x7F_4000, 0x0300);
        self.write_reg(MDMAEN, 2);
        self.write_reg_word(VMADDL, 0x6000);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 1, 0x18, 0x7F_5000, 0x4000);
        self.write_reg(MDMAEN, 2);
        for (r, v) in [(M7A, 0x100u16), (M7B, 0), (M7C, 0), (M7D, 0x100), (M7X, 0x38), (M7Y, 0x18)] {
            self.write_reg_word(r, v);
        }
        self.m.set_reg_m7a(256);
        self.m.set_reg_m7b(0);
        self.m.set_reg_m7c(0);
        self.m.set_reg_m7d(256);
        self.m.set_reg_m7x(56);
        self.m.set_reg_m7y(24);
        self.m.set_cinematic_var8((-72i16) as u16);
        self.m.set_cinematic_var10((-104i16) as u16);
        self.m.set_cinematic_var5(224);
        self.m.set_cinematic_var6(512);
        self.clear_palette_fx_objects();
        self.enable_palette_fx();
        self.clear_cinematic_bg_objects(0);
        self.m.set_cinematicbg_var3(23552);
        self.enable_nmi();
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF0F, 0);
        self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func55));
        self.queue_music_delayed8(0xFF2D);
        self.queue_music_delayed_y(5, 0xE);
    }

    /// 0x8BBDF9 — Ceres zoom-out.
    fn intro_func56(&mut self) {
        let v6 = self.m.cinematic_var6();
        if (v6.wrapping_sub(32) as i16) >= 0 {
            self.m.set_cinematic_var6(v6.wrapping_sub(16));
            return;
        }
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(49);
        self.m.set_reg_coldata(0, 63);
        self.m.set_reg_coldata(1, 95);
        self.m.set_reg_coldata(2, 0x9F);
        self.clear_cinematic_sprites();
        self.queue_mode7_transfers(0x8B, addr_kCinematicFunction_Intro_Func56_M7);
        self.m.set_cinematic_var8((-32i16) as u16);
        self.m.set_cinematic_var10((-128i16) as u16);
        self.m.set_cinematic_var5(32);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF39, 0);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE85, 0);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE8B, 0);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE91, 1);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF0F, 1);
        self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func67));
        self.spawn_palfx_object(addr_kPalfx_E1A8);
        self.spawn_palfx_object(addr_kPalfx_E1AC);
    }

    /// 0x8BBFDA — explosion flash and zoom.
    fn intro_func67(&mut self) {
        let c0 = self.m.reg_coldata(0).wrapping_sub(1);
        self.m.set_reg_coldata(0, if (c0.wrapping_sub(32) as i8) < 0 { 32 } else { c0 });
        let c1 = self.m.reg_coldata(1).wrapping_sub(1);
        self.m.set_reg_coldata(1, if (c1.wrapping_sub(64) as i8) < 0 { 64 } else { c1 });
        let c2 = self.m.reg_coldata(2).wrapping_sub(1);
        self.m.set_reg_coldata(2, if (c2.wrapping_add(0x80) as i8) < 0 { 0x80 } else { c2 });
        let (hi, lo) = add_hi_lo(self.m.cinematic_var8(), self.m.cinematic_var7(), (-0x2000i32) as u32);
        self.m.set_cinematic_var8(hi);
        self.m.set_cinematic_var7(lo);
        let v6 = self.m.cinematic_var6();
        if (v6.wrapping_sub(3072) as i16) < 0 {
            self.m.set_cinematic_var6(v6.wrapping_add(16));
        } else if (v6.wrapping_sub(0x2000) as i16) < 0 {
            self.m.set_cinematic_var6(v6.wrapping_add(32));
        } else {
            self.m.set_reg_tm(17);
            self.m.set_reg_bgmode(1);
            self.m.set_reg_m7sel(0);
            self.m.set_reg_bg1sc(92);
            self.m.set_reg_bg12nba(6);
            self.m.set_cinematic_var6(256);
            self.m.set_cinematic_var5(0);
            self.m.set_cinematic_var7(0);
            self.m.set_cinematic_var8(0);
            self.m.set_cinematic_var9(0);
            self.m.set_cinematic_var10(0);
            self.m.set_cinematic_enable_objs(self.m.cinematic_enable_objs() | 0x8000);
            self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() | 0x8000);
            self.spawn_cinematic_bg_object(addr_kCinematicBgObjectDef_8BCF69, 0x5C00);
            self.m.set_cinematic_function(f16(fnnullsub_120));
        }
    }

    // ----------------------------------------- BG objects (pages 2-5)

    /// BG object instructions of this part; `None` if not one of them.
    pub(crate) fn intro2_bg_instr(&mut self, ea: u32, _k: u16, j: u16) -> Option<u16> {
        let jp = self.m.japanese_text_flag();
        let jpn_text = |g: &mut Game, obj: u16| {
            g.m.set_cinematicbg_var1(0);
            if jp != 0 {
                g.spawn_mode7_object(obj, jp);
            }
        };
        Some(match ea {
            fnCinematicBgInstr_HandleCreateJpnText_Page2 => {
                jpn_text(self, addr_kMode7ObjectDef_8BD407);
                j
            }
            fnCinematicBgInstr_HandleCreateJpnText_Page3 => {
                jpn_text(self, addr_kMode7ObjectDef_8BD413);
                j
            }
            fnCinematicBgInstr_HandleCreateJpnText_Page4 => {
                jpn_text(self, addr_kMode7ObjectDef_8BD41F);
                j
            }
            fnCinematicBgInstr_HandleCreateJpnText_Page5 => {
                jpn_text(self, addr_kMode7ObjectDef_8BD42B);
                j
            }
            fnCinematicBgInstr_Func16 => {
                jpn_text(self, addr_kMode7ObjectDef_8BD437);
                j
            }
            fnCinematicBgInstr_SpawnMarkerWaitInput_Page2 => {
                self.marker_wait_input(
                    addr_kMode7ObjectDef_8BD40D,
                    fnCinematicFunction_Intro_WaitInputSetupBabyMetroid,
                );
                j
            }
            fnCinematicBgInstr_SpawnMarkerWaitInput_Page3 => {
                self.marker_wait_input(addr_kMode7ObjectDef_8BD419, fnCinematicFunction_Intro_Func11);
                j
            }
            fnCinematicBgInstr_SpawnMarkerWaitInput_Page4 => {
                self.marker_wait_input(addr_kMode7ObjectDef_8BD425, fnCinematicFunction_Intro_Func12);
                j
            }
            fnCinematicBgInstr_SpawnMarkerWaitInput_Page5 => {
                self.marker_wait_input(addr_kMode7ObjectDef_8BD431, fnCinematicFunction_Intro_Func15);
                j
            }
            fnCinematicBgInstr_Func17 => {
                // 0x8BB240
                self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func34));
                self.m.set_screen_fade_delay(1);
                self.m.set_screen_fade_counter(1);
                j
            }
            fnCinematicCommonInstr_Func69 | fnCinematicCommonInstr_Func70 => self.cinematic_common_instr(ea, j),
            _ => return None,
        })
    }

    /// `CinematicCommonInstr_Func69/70` (sprite e BG).
    fn cinematic_common_instr(&mut self, ea: u32, j: u16) -> u16 {
        if ea == fnCinematicCommonInstr_Func69 {
            // 0x8BC096
            if self.m.japanese_text_flag() == 0 { j.wrapping_add(6) } else { j }
        } else {
            // 0x8BC0A2
            self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Func72));
            self.m.set_screen_fade_delay(1);
            self.m.set_screen_fade_counter(1);
            j
        }
    }

    /// `CinematicBgInstr_SpawnMarkerWaitInput_Page2..5`.
    fn marker_wait_input(&mut self, jp_obj: u16, next: u32) {
        self.m.set_cinematicspr_instr_ptr(15, addr_unk_8BCC03);
        self.m.set_cinematicspr_instr_timer(15, 1);
        let jp = self.m.japanese_text_flag();
        if jp != 0 {
            self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE73, jp);
            self.spawn_mode7_object(jp_obj, 0);
        } else {
            self.m.set_cinematic_function(f16(next));
        }
    }

    // ------------------------------------------- sprite objects (pages 2-5)

    fn spr_end(&mut self, i: usize) {
        self.m.set_cinematicspr_instr_timer(i, 1);
        self.m.set_cinematicspr_instr_ptr(i, addr_off_8BCE53);
    }

    fn add_hi_lo_xy(&mut self, i: usize, x: bool, v: u32) {
        if x {
            let (hi, lo) = add_hi_lo(self.m.cinematicbg_arr7(i), self.m.cinematicspr_arr6(i), v);
            self.m.set_cinematicbg_arr7(i, hi);
            self.m.set_cinematicspr_arr6(i, lo);
        } else {
            let (hi, lo) = add_hi_lo(self.m.cinematicbg_arr8(i), self.m.cinematicspr_arr7(i), v);
            self.m.set_cinematicbg_arr8(i, hi);
            self.m.set_cinematicspr_arr7(i, lo);
        }
    }

    /// Pre-instructions of this part; `false` if not one of them.
    pub(crate) fn intro2_spr_pre_instr(&mut self, ea: u32, k: u16) -> bool {
        let i = (k >> 1) as usize;
        match ea {
            fnCinematicSprPreInstr_B82E => {
                self.cinematic_function_intro_func40();
                if self.m.cinematic_var13() == 0 {
                    self.spr_end(i);
                    self.m.set_cinematic_var15(0);
                }
            }
            fnCinematicSprPreInstr_A903 => {
                if self.m.cinematic_var13() == 0 {
                    self.spr_end(i);
                    self.m.set_cinematic_var15(0);
                }
            }
            fnCinematicFunction_Intro_Func50 => {
                // 0x8BBA5E
                if (self.m.cinematicspr_instr_ptr(i + 1).wrapping_add(0x3487) as i16) >= 0 {
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_Intro_Func51));
                    self.m.set_cinematic_var14(0);
                    self.m.set_cinematic_var17(0);
                }
            }
            fnSetSomeStuffForSpriteObject_4_MetroidEgg => {
                if (self.m.samus_x_pos().wrapping_sub(169) as i16) < 0 {
                    self.m.set_cinematicspr_instr_timer(i, 1);
                    self.m.set_cinematicspr_instr_ptr(i, addr_word_8BCB3B);
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_nullsub_116));
                }
            }
            fnSetSomeStuffForSpriteObject_7 => {
                let gt = self.m.cinematicspr_goto_timer(i);
                let v3 = 2 * (gt as u8 as usize);
                let v = (SPR7_TAB0[v3.min(10)] as u32) << 16 | SPR7_TAB0[(v3 + 1).min(11)] as u32;
                self.add_hi_lo_xy(i, true, v);
                let v6 = 2 * ((gt >> 8) as usize);
                let v = (SPR7_TAB1[v6.min(80)] as u32) << 16 | SPR7_TAB1[(v6 + 1).min(81)] as u32;
                self.add_hi_lo_xy(i, false, v);
                if (self.m.cinematicbg_arr8(i).wrapping_sub(168) as i16) < 0 {
                    self.m.set_cinematicspr_goto_timer(i, gt.wrapping_add(256));
                } else {
                    self.spr_end(i);
                }
            }
            fnSetSomeStuffForSpriteObject_9 => {
                let gt = self.m.cinematicspr_goto_timer(i);
                let v3 = 2 * (gt as u8 as usize);
                let v = (SPR9_TAB0[v3.min(8)] as u32) << 16 | SPR9_TAB0[(v3 + 1).min(9)] as u32;
                self.add_hi_lo_xy(i, true, v);
                let v6 = 2 * ((gt >> 8) as usize);
                let v = if gt & 1 != 0 {
                    (SPR9_TAB2[v6.min(122)] as u32) << 16 | SPR9_TAB2[(v6 + 1).min(123)] as u32
                } else {
                    (SPR9_TAB1[v6.min(136)] as u32) << 16 | SPR9_TAB1[(v6 + 1).min(137)] as u32
                };
                self.add_hi_lo_xy(i, false, v);
                if (self.m.cinematicbg_arr8(i).wrapping_sub(168) as i16) >= 0 {
                    self.m.set_cinematicspr_instr_timer(i, 1);
                    self.m.set_cinematicspr_instr_ptr(i, addr_word_8BCD71);
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_nullsub_116));
                } else {
                    self.m.set_cinematicspr_goto_timer(i, gt.wrapping_add(256));
                }
            }
            fnCinematicFunction_Intro_Func51 => {
                // 0x8BBA73: baby Metroid descending
                if self.m.cinematicbg_arr8(i) == 145 {
                    for p in 0..4 {
                        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCEF1, p);
                    }
                    self.queue_sfx3_max6(0x23);
                }
                let v17 = self.m.cinematic_var17();
                if (self.m.samus_y_pos().wrapping_sub(32).wrapping_sub(self.m.cinematicbg_arr8(i)) as i16) < 0 {
                    if (v17.wrapping_add(543) as i16) >= 0 {
                        self.m.set_cinematic_var17(v17.wrapping_sub(32));
                    }
                } else if (v17.wrapping_sub(544) as i16) < 0 {
                    self.m.set_cinematic_var17(v17.wrapping_add(32));
                }
                let d = ((self.m.cinematic_var17() as i16 as i32) << 8) as u32;
                self.add_hi_lo_xy(i, false, d);
                if self.m.cinematic_var17() & 0x8000 == 0 {
                    self.m.set_cinematic_var14(128);
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_Intro_Func52));
                }
            }
            fnCinematicFunction_Intro_Func52 => {
                let v = self.m.cinematic_var14().wrapping_sub(1);
                self.m.set_cinematic_var14(v);
                if v == 0 || v & 0x8000 != 0 {
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_Intro_Func53));
                    self.m.set_cinematic_var14(0);
                    self.m.set_cinematic_var17(0);
                    self.m.set_cinematicspr_goto_timer(i, 0);
                }
            }
            fnCinematicFunction_Intro_Func53 => {
                // 0x8BBB24: baby Metroid following Samus
                if self.m.cinematic_var13() != 0 {
                    let gt = self.m.cinematicspr_goto_timer(i);
                    if (gt.wrapping_sub(128) as i16) < 0 {
                        let v3 = gt + 1;
                        self.m.set_cinematicspr_goto_timer(i, v3);
                        if v3 & 0x3F == 0 {
                            self.queue_sfx3_max6(0x23);
                        }
                    }
                    let v14 = self.m.cinematic_var14();
                    if (self.m.samus_x_pos().wrapping_sub(self.m.cinematicbg_arr7(i)) as i16) < 0 {
                        if (v14.wrapping_add(639) as i16) >= 0 {
                            self.m.set_cinematic_var14(v14.wrapping_sub(32));
                        }
                    } else if (v14.wrapping_sub(640) as i16) < 0 {
                        self.m.set_cinematic_var14(v14.wrapping_add(32));
                    }
                    let v14 = self.m.cinematic_var14();
                    self.m.set_cinematic_var15(if (v14 as i16) < 0 { 1 } else { 0xFFFF });
                    self.add_hi_lo_xy(i, true, ((v14 as i16 as i32) << 8) as u32);
                    let v17 = self.m.cinematic_var17();
                    if (self.m.samus_y_pos().wrapping_sub(8).wrapping_sub(self.m.cinematicbg_arr8(i)) as i16) < 0 {
                        if (v17.wrapping_add(543) as i16) >= 0 {
                            self.m.set_cinematic_var17(v17.wrapping_sub(32));
                        }
                    } else if (v17.wrapping_sub(544) as i16) < 0 {
                        self.m.set_cinematic_var17(v17.wrapping_add(32));
                    }
                    let v17 = self.m.cinematic_var17();
                    self.add_hi_lo_xy(i, false, ((v17 as i16 as i32) << 8) as u32);
                } else {
                    self.spr_end(i);
                    self.m.set_cinematic_var15(0);
                }
            }
            fnSetSomeStuffForSpriteObject_11 => {
                if self.m.cinematic_var13() != 0 {
                    if self.m.cinematic_var4() & 3 == 0 && self.m.cinematic_var8() != 0 {
                        self.m.set_cinematic_var8(self.m.cinematic_var8() - 1);
                        self.m.set_cinematicbg_arr7(i, self.m.cinematicbg_arr7(i).wrapping_add(1));
                    }
                } else {
                    self.spr_end(i);
                }
            }
            fnSetSomeStuffForSpriteObject_13 => {
                if self.m.cinematic_var13() != 0 {
                    if self.m.cinematic_var4() & 3 == 0 && (self.m.cinematic_var10().wrapping_sub(8) as i16) < 0 {
                        self.m.set_cinematic_var10(self.m.cinematic_var10().wrapping_add(1));
                        self.m.set_cinematicbg_arr8(i, self.m.cinematicbg_arr8(i).wrapping_sub(1));
                    }
                } else {
                    self.spr_end(i);
                }
            }
            fnCinematicFunction_Intro_Func58 => {
                // 0x8BBEB5: Ceres falling/spinning
                if self.m.cinematic_function() == f16(fnCinematicFunction_Intro_Func56) {
                    let gt = self.m.cinematicspr_goto_timer(i).wrapping_add(128);
                    self.m.set_cinematicspr_goto_timer(i, gt);
                    let d = ((gt as i16 as i32) << 8) as u32;
                    self.add_hi_lo_xy(i, false, d);
                    self.add_hi_lo_xy(i, true, d);
                    let (hi, lo) = add_hi_lo(self.m.cinematic_var8(), self.m.cinematic_var7(), d);
                    self.m.set_cinematic_var8(hi);
                    self.m.set_cinematic_var7(lo);
                    let (hi, lo) = add_hi_lo(self.m.cinematic_var10(), self.m.cinematic_var9(), d);
                    self.m.set_cinematic_var10(hi);
                    self.m.set_cinematic_var9(lo);
                }
            }
            fnCinematicFunction_Intro_Func60 | fnCinematicFunction_Intro_Func62 | fnCinematicFunction_Intro_Func64 => {
                let v = match ea {
                    fnCinematicFunction_Intro_Func60 => 0x4000,
                    fnCinematicFunction_Intro_Func62 => 4096,
                    _ => 2048,
                };
                self.add_hi_lo_xy(i, true, v);
                self.m.set_cinematicbg_arr7(i, self.m.cinematicbg_arr7(i) & 0x1FF);
            }
            fnCinematicFunction_Intro_Func66 => self.add_hi_lo_xy(i, true, (-0x2000i32) as u32),
            _ => return false,
        }
        true
    }

    /// Setups of this part; `false` if not one of them.
    pub(crate) fn intro2_spr_setup(&mut self, ea: u32, j: u16) -> bool {
        let i = (j >> 1) as usize;
        let p = self.m.cinematic_spawn_param();
        match ea {
            fnCinematicFunction_Intro_Func49 | fnSetSomeStuffForSpriteObject_3 => {
                self.cinematic_sprite_set_pos(j, 112, 155, 3584)
            }
            fnSetSomeStuffForSpriteObject_6 => {
                self.m.set_cinematicspr_goto_timer(i, p);
                let v3 = (2 * p as usize).min(10);
                self.m.set_cinematicbg_arr7(i, (SPR6_TAB[v3] as u16).wrapping_add(16));
                self.m.set_cinematicbg_arr8(i, (SPR6_TAB[v3 + 1] as u16).wrapping_add(59));
                self.m.set_cinematicbg_arr9(i, 3584);
            }
            fnSetSomeStuffForSpriteObject_8 => {
                self.m.set_cinematicspr_goto_timer(i, p);
                self.m.set_cinematicbg_arr7(i, self.m.cinematicbg_arr7(13));
                self.m.set_cinematicbg_arr8(i, self.m.cinematicbg_arr8(13));
                self.m.set_cinematicbg_arr9(i, 3584);
            }
            fnSetSomeStuffForSpriteObject_10 => self.cinematic_sprite_set_pos(j, 84, 139, 3072),
            fnSetSomeStuffForSpriteObject_12 => self.cinematic_sprite_set_pos(j, 112, 111, 3072),
            fnCinematicFunction_Intro_Func57 => {
                if p != 0 {
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_Intro_Func66));
                    self.m.set_cinematicbg_arr7(i, (-32i16) as u16);
                } else {
                    self.m.set_cinematicspr_goto_timer(i, (-1024i16) as u16);
                    self.m.set_cinematicbg_arr7(i, 112);
                }
                self.m.set_cinematicbg_arr8(i, 87);
                self.m.set_cinematicbg_arr9(i, 2048);
            }
            fnCinematicFunction_Intro_Func59 => self.cinematic_sprite_set_pos(j, 80, 159, 2048),
            fnCinematicFunction_Intro_Func61 => self.cinematic_sprite_set_pos(j, 116, 160, 3072),
            fnCinematicFunction_Intro_Func63 => self.cinematic_sprite_set_pos(j, 128, 96, 2048),
            fnCinematicFunction_Intro_Func65 => {
                if p != 0 {
                    self.m.set_cinematicbg_arr7(i, 224);
                } else {
                    self.m.set_cinematicbg_arr7(i, 112);
                    self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicSprPreInstr_nullsub_300));
                }
                self.m.set_cinematicbg_arr8(i, 87);
                self.m.set_cinematicbg_arr9(i, 2048);
            }
            _ => return false,
        }
        true
    }

    /// Sprite object instructions of this part; `None` if not one of them.
    pub(crate) fn intro2_spr_instr(&mut self, ea: u32, k: u16, j: u16) -> Option<u16> {
        let i = (k >> 1) as usize;
        Some(match ea {
            fnCinematicSprInstr_SetTimer => {
                self.m.set_cinematicspr_goto_timer(i, self.rom_u16(0x8B_0000 | j as u32));
                j.wrapping_add(2)
            }
            fnCinematicSprInstr_DecTimerGoto => {
                let t = self.m.cinematicspr_goto_timer(i);
                self.m.set_cinematicspr_goto_timer(i, t.wrapping_sub(1));
                if t == 1 { j.wrapping_add(2) } else { self.rom_u16(0x8B_0000 | j as u32) }
            }
            fnCinematicSprInstr_SpawnMetroidEggParticles => {
                for (n, d) in [
                    addr_kCinematicSpriteObjectDef_8BCECD,
                    addr_kCinematicSpriteObjectDef_8BCED3,
                    addr_kCinematicSpriteObjectDef_8BCED9,
                    addr_kCinematicSpriteObjectDef_8BCEDF,
                    addr_kCinematicSpriteObjectDef_8BCEE5,
                    addr_kCinematicSpriteObjectDef_8BCEEB,
                ]
                .into_iter()
                .enumerate()
                {
                    self.spawn_cinematic_sprite_object(d, n as u16);
                }
                self.queue_sfx2_max6(0xB);
                j
            }
            fnCinematicSprInstr_StartIntroPage3
            | fnCinematicSprInstr_StartIntroPage4
            | fnCinematicSprInstr_StartIntroPage5 => {
                let f = match ea {
                    fnCinematicSprInstr_StartIntroPage3 => fnCinematicFunction_Intro_Page3,
                    fnCinematicSprInstr_StartIntroPage4 => fnCinematicFunction_Intro_Page4,
                    _ => fnCinematicFunction_Intro_Page5,
                };
                self.m.set_cinematic_function(f16(f));
                self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() & !0x8000);
                self.clear_japanese_text_tiles();
                self.queue_vram_write(1536, 0x7E_4000, 16768);
                j
            }
            fnCinematicCommonInstr_Func69 | fnCinematicCommonInstr_Func70 => self.cinematic_common_instr(ea, j),
            _ => return None,
        })
    }
}
