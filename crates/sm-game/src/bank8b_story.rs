//! Bank $8B — new game intro (`game_state` 30): text with per-letter
//! glow, the cinematics' "BG objects" and the Mode 7 transformation
//! (`sm_8b.c`). The part with playable Samus (flashbacks) uses the engine in
//! banks $90/$91.

use sm_types::vars;
use snes_hw::regs::*;

use crate::Game;
use crate::consts::*;
use crate::tables::SIN_COS_TABLE_8BIT_SEXT;

/// `kPalettes_Intro`
pub(crate) const PALETTES_INTRO: u32 = 0x8C_E3E9;
/// `g_word_8CD81B`
const INTRO_TILEMAP_TOP: u32 = 0x8C_D81B;
/// `g_word_8BA72B`
const INTRO_TEXT_FRAME: u32 = 0x8B_A72B;
/// `ram3800.cinematic_bg_tilemap`
const CINEMATIC_BG_TILEMAP: u32 = 0x3800;
/// `ram3000.pause_menu_map_tilemap` (used as the text tilemap)
const TEXT_TILEMAP: u32 = 0x3000;
/// `ram4000.xray_tilemaps`
const XRAY_TILEMAPS: u32 = 0x4000;

const fn f16(f: u32) -> u16 {
    f as u16
}

impl Game {
    /// State 30 (and 37): `GameState_37_CeresGoesBoomWithSamus_` (0x8BA35B).
    pub(crate) fn game_state_37_ceres_goes_boom_with_samus(&mut self) {
        let f = self.m.cinematic_function() as u32 | 0x8B_0000;
        self.call_cinematic_function(f);
        if self.unported.is_some() {
            return;
        }
        let v11 = self.m.cinematic_var11();
        if v11 & 0x8000 == 0 {
            self.m.set_cinematic_var11(v11.wrapping_add(1));
        }
        self.m.set_cinematic_var12(self.m.cinematic_var12().wrapping_add(1));
        self.handle_samus_during_intro();
        self.handle_cinematic_sprites();
        self.handle_mode7_objects();
        self.handle_cinematic_bg_objects();
        self.handle_text_glow_objects();
        self.palette_fx_handler();
        self.draw_intro_sprites();
        self.handle_mode7_transformation_matrix();
    }

    /// 0x8B8E0D
    pub(crate) fn handle_samus_during_intro(&mut self) {
        if self.m.cinematic_var15() != 0 {
            self.handle_controller_input_for_game_physics();
            if self.unported.is_some() {
                return;
            }
            self.handle_samus_movement_and_pause();
            let t = self.m.samus_invincibility_timer();
            if t != 0 {
                self.m.set_samus_invincibility_timer(t - 1);
            }
            let t = self.m.samus_knockback_timer();
            if t != 0 {
                self.m.set_samus_knockback_timer(t - 1);
            }
        }
    }

    /// 0x8B8E2D
    pub(crate) fn draw_intro_sprites(&mut self) {
        let v = self.m.cinematic_var15();
        if v == 0 {
            self.draw_cinematic_sprite_objects_intro();
        } else if v & 0x8000 != 0 {
            self.draw_samus_and_projectiles();
            self.draw_player_explosions2();
            self.draw_cinematic_sprite_objects_intro();
        } else {
            self.draw_cinematic_sprite_objects_intro();
            self.draw_samus_and_projectiles();
            self.draw_player_explosions2();
        }
    }

    /// 0x8B8532
    pub(crate) fn handle_mode7_transformation_matrix(&mut self) {
        let v5 = self.m.cinematic_var5();
        let v6 = self.m.cinematic_var6();
        let smult = |a: i16, b: u16| -> u16 { ((a as i32 * b as i16 as i32) as u32 >> 8) as u16 };
        let cos = SIN_COS_TABLE_8BIT_SEXT[(v5.wrapping_add(64) as u8) as usize + 64];
        let a = smult(cos, v6);
        self.m.set_reg_m7a(a);
        self.m.set_reg_m7d(a);
        let sin = SIN_COS_TABLE_8BIT_SEXT[(v5 as u8) as usize + 64];
        let b = smult(sin, v6);
        self.m.set_reg_m7b(b);
        self.m.set_reg_m7c(b.wrapping_neg());
        self.m.set_reg_bg1hofs(self.m.cinematic_var8());
        self.m.set_reg_bg1vofs(self.m.cinematic_var10());
    }

    // ------------------------------------------------------ BG objects

    /// `CallCinematicBgPreInstr`
    pub(crate) fn call_cinematic_bg_pre_instr(&mut self, ea: u32, k: u16) {
        match ea {
            fnCinematicFunction_nullsub_116 => {}
            fnCinematicBgPreInstr_SamusBlink => {
                let f = self.m.cinematic_function();
                if f == f16(fnCinematicFunction_Intro_Func15b) || f == f16(fnnullsub_121) {
                    let i = (k >> 1) as usize;
                    self.m.set_cinematicbg_instr_ptr(i, 0xD613);
                    self.m.set_cinematicbg_instr_timer(i, 1);
                    self.m.set_cinematicbg_preinstr(i, f16(fnCinematicFunction_nullsub_116));
                }
            }
            _ => self.hit_unported_at("CallCinematicBgPreInstr", ea),
        }
    }

    /// `CallCinematicBgInstr`: returns the next pointer (0 = stop).
    pub(crate) fn call_cinematic_bg_instr(&mut self, ea: u32, k: u16, j: u16) -> u16 {
        let i = (k >> 1) as usize;
        match ea {
            fnCinematicBgInstr_Goto => self.rom_u16(0x8C_0000 | j as u32),
            fnCinematicBgInstr_Delete => {
                self.m.set_cinematicbg_arr1(i, 0);
                self.m.set_cinematicbg_instr_ptr(i, 0);
                0
            }
            fnCinematicBgInstr_SetSomeStuffForSpriteObject_14 => {
                self.m.set_cinematicspr_instr_ptr(15, addr_unk_8BCC03);
                self.m.set_cinematicspr_instr_timer(15, 1);
                j
            }
            fnCinematicBgInstr_HandleCreateJpnText_Page1 => {
                self.m.set_cinematicbg_var1(0);
                let jp = self.m.japanese_text_flag();
                if jp != 0 {
                    self.spawn_mode7_object(addr_kMode7ObjectDef_8BD401, jp);
                }
                j
            }
            fnCinematicBgInstr_SpawnMarkerWaitInput_Page1 => {
                self.m.set_cinematicspr_instr_ptr(15, addr_unk_8BCC03);
                self.m.set_cinematicspr_instr_timer(15, 1);
                let jp = self.m.japanese_text_flag();
                if jp != 0 {
                    self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE73, jp);
                }
                self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_WaitInputSetupMotherBrainFight));
                j
            }
            _ => match self.intro2_bg_instr(ea, k, j) {
                Some(r) => r,
                None => {
                    self.hit_unported_at("CallCinematicBgInstr", ea);
                    0
                }
            },
        }
    }

    /// `CallProcessCinematicBgObject`
    pub(crate) fn call_process_cinematic_bg_object(&mut self, ea: u32, k: u16, j: u16, r18: u16) {
        match ea {
            fnProcessCinematicBgObject_Nothing => {}
            fnProcessCinematicBgObject_DrawChar => self.process_cinematic_bg_object_draw_char(k, j, r18),
            fnProcessCinematicBgObject_DrawToTextTilemap => self.draw_cinematic_tiles(TEXT_TILEMAP, j, r18),
            fnProcessCinematicBgObject_DrawToBgTilemap => self.draw_cinematic_tiles(CINEMATIC_BG_TILEMAP, j, r18),
            _ => self.hit_unported_at("CallProcessCinematicBgObject", ea),
        }
    }

    /// 0x8B962F
    pub(crate) fn handle_cinematic_bg_objects(&mut self) {
        if self.m.cinematic_enable_objs() & 0x8000 != 0 {
            let mut i: i32 = 6;
            while i >= 0 && self.unported.is_none() {
                self.m.set_cinematicbg_var2(i as u16);
                if self.m.cinematicbg_instr_ptr((i >> 1) as usize) != 0 {
                    self.process_cinematic_bg_objects_instrs(i as u16);
                    i = self.m.cinematicbg_var2() as i32;
                }
                i -= 2;
            }
            if self.m.cinematic_enable_bg_tilemap() & 0x8000 != 0 {
                self.update_cinematic_bg_tilemap();
            }
            self.update_samus_eyes_tilemap();
        }
    }

    /// 0x8B9659
    pub(crate) fn process_cinematic_bg_objects_instrs(&mut self, k: u16) {
        let pre = self.m.cinematicbg_preinstr((k >> 1) as usize) as u32 | 0x8B_0000;
        self.call_cinematic_bg_pre_instr(pre, k);
        let v1 = self.m.cinematicbg_var2();
        let v2 = (v1 >> 1) as usize;
        let t = self.m.cinematicbg_instr_timer(v2);
        self.m.set_cinematicbg_instr_timer(v2, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut v4 = self.m.cinematicbg_instr_ptr(v2);
        let v6 = loop {
            let w = self.rom_u16(0x8C_0000 | v4 as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            v4 = self.call_cinematic_bg_instr(w as u32 | 0x8B_0000, v1, v4.wrapping_add(2));
            if v4 == 0 || self.unported.is_some() {
                return;
            }
        };
        let i = (v1 >> 1) as usize;
        self.m.set_cinematicbg_instr_timer(i, v6);
        self.m.set_cinematicbg_arr1(i, self.rom_u16(0x8C_0000 | v4.wrapping_add(4) as u32));
        let r18 = self.rom_u16(0x8C_0000 | v4.wrapping_add(2) as u32);
        self.process_cinematic_bg_object(v1, r18);
        self.m.set_cinematicbg_instr_ptr(i, v4.wrapping_add(6));
    }

    /// 0x8B8839
    pub(crate) fn process_cinematic_bg_object(&mut self, v0: u16, r18: u16) {
        let j = self.m.cinematicbg_arr1((v0 >> 1) as usize);
        let f = self.rom_u16(0x8C_0000 | j as u32) as u32 | 0x8B_0000;
        self.call_process_cinematic_bg_object(f, v0, j, r18);
    }

    /// 0x8B8943: (column, row) packed in `r18` → tilemap offset.
    pub(crate) fn cinematic_get_tilemap_offset_for_tile(r18: u16) -> u16 {
        2 * (r18 as u8 as u16) + (r18 >> 8) * 0x40
    }

    /// `ProcessCinematicBgObject_DrawToBgTilemap` (0x8B88FD) /
    /// `…_DrawToTextTilemap` (0x8B88B7): copies a block of tiles from ROM.
    pub(crate) fn draw_cinematic_tiles(&mut self, base: u32, mut j: u16, r18: u16) {
        let mut offs = Self::cinematic_get_tilemap_offset_for_tile(r18);
        let mut r22 = offs;
        let cols = self.rom_u8(0x8C_0000 | j.wrapping_add(2) as u32) as u16;
        let mut rows = self.rom_u8(0x8C_0000 | j.wrapping_add(3) as u32) as u16;
        loop {
            let mut m = cols;
            loop {
                let v = self.rom_u16(0x8C_0000 | j.wrapping_add(4) as u32);
                self.set_ram_u16(base + offs as u32, v);
                j = j.wrapping_add(2);
                offs = offs.wrapping_add(2);
                m = m.wrapping_sub(1);
                if m == 0 {
                    break;
                }
            }
            rows = rows.wrapping_sub(1);
            if rows == 0 {
                break;
            }
            r22 = r22.wrapping_add(64);
            offs = r22;
        }
    }

    /// 0x8B884D — writes one letter of the text (with glow and typewriter sound).
    pub(crate) fn process_cinematic_bg_object_draw_char(&mut self, k: u16, j: u16, r18: u16) {
        let v1 = (self.m.cinematicbg_var1() == 0) as u16;
        self.m.set_cinematicbg_var1(v1);
        self.spawn_text_glow_object(j, r18);
        let p = 0x8C_0000 | self.m.cinematicbg_instr_ptr((k >> 1) as usize) as u32;
        let v3: u16 = if (self.rom_u16(p + 6) as i16) < 0 {
            self.m.set_cinematicbg_arr7(15, 8);
            8u16.wrapping_mul(self.rom_u8(p + 3) as u16 + 2)
        } else {
            self.m.set_cinematicbg_arr7(15, 8u16.wrapping_mul(self.rom_u8(p + 8) as u16));
            8u16.wrapping_mul(self.rom_u8(p + 9) as u16)
        };
        self.m.set_cinematicbg_arr8(15, v3.wrapping_sub(8));
        if self.rom_u16(p + 4) != 0xD67D && v1 != 0 {
            self.queue_sfx3_max6(0xD);
        }
        self.draw_cinematic_tiles(TEXT_TILEMAP, j, r18);
    }

    /// 0x8B95F0
    pub(crate) fn spawn_cinematic_bg_object(&mut self, j: u16, a: u16) -> u8 {
        self.m.set_cinematicbg_var3(a);
        let mut v3: u16 = 6;
        while self.m.cinematicbg_instr_ptr((v3 >> 1) as usize) != 0 {
            v3 = v3.wrapping_sub(2);
            if v3 & 0x8000 != 0 {
                return 1;
            }
        }
        let d = 0x8B_0000 | j as u32;
        let i = (v3 >> 1) as usize;
        self.m.set_cinematicbg_preinstr(i, self.rom_u16(d + 2));
        self.m.set_cinematicbg_instr_ptr(i, self.rom_u16(d + 4));
        self.m.set_cinematicbg_instr_timer(i, 1);
        self.m.set_cinematicbg_arr1(i, 0);
        self.m.set_cinematicbg_arr6(i, 0);
        let setup = self.rom_u16(d) as u32 | 0x8B_0000;
        if setup != fnCinematicFunction_nullsub_116 {
            self.hit_unported_at("CallCinematicBgObjectSetup", setup);
        }
        0
    }

    /// 0x8B95CE
    pub(crate) fn clear_cinematic_bg_objects(&mut self, a: u16) {
        for i in (0..2048).step_by(2) {
            self.set_ram_u16(TEXT_TILEMAP + i, a);
        }
        for i in 0..4 {
            self.m.set_cinematicbg_arr1(i, 0);
            self.m.set_cinematicbg_instr_ptr(i, 0);
        }
        self.m.set_cinematicbg_var1(0);
    }

    /// 0x8B87A0
    pub(crate) fn update_cinematic_bg_tilemap(&mut self) {
        if self.m.reg_bgmode() != 7 {
            let dst = self.m.cinematicbg_var3();
            self.queue_vram_write(1920, 0x7E_0000 | TEXT_TILEMAP, dst);
        }
    }

    /// 0x8B87D3
    pub(crate) fn update_samus_eyes_tilemap(&mut self) {
        if self.m.reg_bgmode() != 7 {
            self.queue_vram_write(128, 0x7E_0000 | (CINEMATIC_BG_TILEMAP + 832), 18848);
        }
    }

    // ------------------------------------------------ text glow

    /// 0x8B9828
    pub(crate) fn handle_text_glow_objects(&mut self) {
        let base = vars::CINEMATIC_VAR21.addr;
        let mut i: i32 = 14;
        while i >= 0 {
            self.m.set_cinematic_var19(i as u16);
            if self.ram_u16(base + i as u32) != 0 {
                self.process_text_glow_object();
                i = self.m.cinematic_var19() as i32;
            }
            i -= 2;
        }
    }

    /// 0x8B9849 — brightens the freshly written letter in 3 steps.
    pub(crate) fn process_text_glow_object(&mut self) {
        let v20 = vars::CINEMATIC_VAR20.addr;
        let v21 = vars::CINEMATIC_VAR21.addr;
        let v0 = self.m.cinematic_var19();
        let v1 = (v0 >> 1) as usize;
        let t = self.m.eproj_pre_instr(v1 + 2);
        self.m.set_eproj_pre_instr(v1 + 2, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let r28 = self.ram_u16(v20 + v0 as u32);
        let v3 = self.ram_u16(v21 + v0 as u32);
        let row = self.ram_u8(vars::EPROJ_X_SUBPOS.addr + v0 as u32);
        let mut r22 = 2 * (self.m.eproj_pre_instr(v1 + 10) as u8 as u16) + row as u16 * 0x40;
        let mut v4 = r22;
        let cols = self.rom_u8(0x8C_0000 | v3.wrapping_add(2) as u32) as i32;
        let mut rows = self.rom_u8(0x8C_0000 | v3.wrapping_add(3) as u32) as i32;
        loop {
            let mut n = cols;
            loop {
                let a = TEXT_TILEMAP + v4 as u32;
                let old = self.ram_u16(a);
                self.set_ram_u16(a, r28 | (old & 0xE3FF));
                v4 = v4.wrapping_add(2);
                n -= 1;
                if n == 0 {
                    break;
                }
            }
            rows -= 1;
            if rows == 0 {
                break;
            }
            r22 = r22.wrapping_add(64);
            v4 = r22;
        }
        let v6 = self.m.cinematic_var19() as u32;
        if self.ram_u16(v20 + v6) == 3072 {
            self.set_ram_u16(v21 + v6, 0);
        } else {
            let c = self.ram_u16(v20 + v6).wrapping_add(1024);
            self.set_ram_u16(v20 + v6, c);
            self.m.set_eproj_pre_instr((v6 >> 1) as usize + 2, 5);
        }
    }

    /// 0x8B97F7
    pub(crate) fn spawn_text_glow_object(&mut self, j: u16, r18: u16) {
        let v21 = vars::CINEMATIC_VAR21.addr;
        let mut v1: u16 = 14;
        while self.ram_u16(v21 + v1 as u32) != 0 {
            v1 = v1.wrapping_sub(2);
            if v1 & 0x8000 != 0 {
                return;
            }
        }
        self.set_ram_u16(v21 + v1 as u32, j);
        let v2 = (v1 >> 1) as usize;
        self.m.set_eproj_pre_instr(v2 + 2, 1);
        self.m.set_eproj_pre_instr(v2 + 10, r18 as u8 as u16);
        self.set_ram_u16(vars::EPROJ_X_SUBPOS.addr + v1 as u32, r18 >> 8);
        self.set_ram_u16(vars::CINEMATIC_VAR20.addr + v1 as u32, 0);
    }

    // ------------------------------------------------------- script

    /// 0x8B911B
    pub(crate) fn advance_slow_screen_fade_in(&mut self) -> u8 {
        let d = self.m.screen_fade_delay();
        let neg = ((d as u8).wrapping_sub(1) as i8) < 0;
        let nd = (d as u8).wrapping_sub(1);
        self.m.set_screen_fade_delay((d & 0xFF00) | nd as u16);
        if nd != 0 && !neg {
            return 0;
        }
        let v = self.m.reg_inidisp().wrapping_add(1) & 0x1F;
        if (v.wrapping_sub(15) as i8) < 0 {
            self.m.set_reg_inidisp(v);
            let c = self.m.screen_fade_counter() as u8;
            let d = self.m.screen_fade_delay();
            self.m.set_screen_fade_delay((d & 0xFF00) | c as u16);
            return 0;
        }
        self.m.set_reg_inidisp(15);
        let d = self.m.screen_fade_delay();
        self.m.set_screen_fade_delay(d & 0xFF00);
        let c = self.m.screen_fade_counter();
        self.m.set_screen_fade_counter(c & 0xFF00);
        1
    }

    /// Decrements `cinematic_var4`; `true` once it reaches 0 (or goes past).
    pub(crate) fn cinematic_var4_expired(&mut self) -> bool {
        let v = self.m.cinematic_var4().wrapping_sub(1);
        self.m.set_cinematic_var4(v);
        v == 0 || v & 0x8000 != 0
    }

    /// 0x8B80DA
    pub(crate) fn setup_ppu_intro(&mut self) {
        self.write_reg(INIDISP, 0x80);
        self.m.set_reg_inidisp(0x80);
        self.write_reg(OBSEL, 3);
        self.m.set_reg_obsel(3);
        self.write_reg(BGMODE, 9);
        self.m.set_reg_bgmode(9);
        self.write_reg(M7SEL, 0);
        self.m.set_reg_m7sel(0);
        for (r, v) in [(BG1SC, 0x50u8), (BG2SC, 0x48), (BG3SC, 0x4C), (BG4SC, 0), (BG12NBA, 0), (BG34NBA, 4)] {
            self.write_reg(r, v);
        }
        self.m.set_reg_bg1sc(0x50);
        self.m.set_reg_bg2sc(0x48);
        self.m.set_reg_bg3sc(0x4C);
        self.m.set_reg_bg4sc(0);
        self.m.set_reg_bg12nba(0);
        self.m.set_reg_bg34nba(4);
        self.write_reg(TM, 4);
        self.m.set_reg_tm(4);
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
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(0);
        self.m.set_reg_coldata(0, 32);
        self.m.set_reg_coldata(1, 64);
        self.m.set_reg_coldata(2, 0x80);
        self.m.set_reg_mosaic(0);
        for i in (0..0x7FE).step_by(2) {
            self.set_ram_u16(0x3000 + i, 0x2F);
        }
        self.m.set_oam_next_ptr(0);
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
        self.m.set_fx_layer_blending_config_a(0);
        self.m.set_reg_bg2hofs(0);
        self.m.set_reg_bg2vofs(0);
        self.m.set_reg_bg3hofs(0);
        self.m.set_reg_bg3vofs(0);
    }

    /// 0x8BBC08
    pub(crate) fn reset_button_assignments_to_default(&mut self) {
        let m = &mut self.m;
        m.set_button_config_shoot_x_saved(m.button_config_shoot_x());
        m.set_button_config_jump_a_saved(m.button_config_jump_a());
        m.set_button_config_run_b_saved(m.button_config_run_b());
        m.set_button_config_itemcancel_y_saved(m.button_config_itemcancel_y());
        m.set_button_config_itemswitch_saved(m.button_config_itemswitch());
        m.set_button_config_aim_down_l_saved(m.button_config_aim_down_l());
        m.set_button_config_aim_up_r_saved(m.button_config_aim_up_r());
        m.set_button_config_up(0x0800);
        m.set_button_config_down(0x0400);
        m.set_button_config_left(0x0200);
        m.set_button_config_right(0x0100);
        m.set_button_config_shoot_x(0x0040);
        m.set_button_config_jump_a(0x0080);
        m.set_button_config_run_b(0x8000);
        m.set_button_config_itemcancel_y(0x4000);
        m.set_button_config_itemswitch(0x2000);
        m.set_button_config_aim_down_l(0x0020);
        m.set_button_config_aim_up_r(0x0010);
    }

    /// 0x8BA395
    pub(crate) fn cinematic_function_intro_initial(&mut self) {
        self.setup_ppu_intro();
        self.m.set_cur_irq_handler(0);
        self.m.set_irqhandler_next_handler(0);
        self.m.set_area_index(0);
        self.m.set_room_width_in_blocks(16);
        self.m.set_room_height_in_blocks(16);
        self.samus_initialize();
        self.update_beam_tiles_and_palette();
        self.m.set_samus_max_missiles(900);
        self.m.set_samus_missiles(900);
        self.m.set_cinematic_var15(0);
        self.m.set_samus_draw_handler(f16(fnSamusDrawHandler_Default));
        self.reset_button_assignments_to_default();
        self.m.set_samus_invincibility_timer(0);
        self.m.set_samus_knockback_timer(0);
        let base = vars::CINEMATIC_VAR5.addr;
        for i in (0..=656).step_by(2) {
            self.set_ram_u16(base + i, 0);
        }
        for i in 0..256 {
            self.m.set_palette_buffer(i, self.rom_u16(PALETTES_INTRO + 2 * i as u32));
        }
        self.decompress_to_mem(0x95_F90E, 0x10000);
        self.decompress_to_mem(0x95_D089, 0x18000);
        self.decompress_to_mem(0x97_88CC, 0x19000);
        self.decompress_to_mem(0x96_FF14, 0x19800);
        self.decompress_to_mem(0x95_E4C2, 0x1B800);
        self.decompress_to_mem(0x97_8D12, 0x1E000);
        for (vram_hi, src, size) in [
            (0x00, 0x7F_0000, 0x8000),
            (0x40, 0x7F_8000, 0x0900),
            (0x48, 0x7F_9000, 0x0800),
            (0x4C, 0x7F_E000, 0x0800),
            (0x50, 0x7F_9800, 0x2000),
            (0x60, 0x9A_D200, 0x2000),
            (0x6E, 0x7F_B800, 0x2400),
        ] {
            self.write_reg(VMADDL, 0);
            self.write_reg(VMADDH, vram_hi);
            self.write_reg(VMAIN, 0x80);
            self.setup_dma_transfer(1, 1, 0x18, src, size);
            self.write_reg(MDMAEN, 2);
        }
        self.decompress_to_mem(0x95_D713, 0x1A000);
        self.enable_nmi();
        self.m.set_screen_fade_delay(3);
        self.m.set_screen_fade_counter(3);
        self.enable_hdma_objects();
        self.clear_palette_fx_objects();
        self.enable_palette_fx();
        self.m.set_door_def_ptr(0);
        self.m.set_layer1_x_pos(0);
        self.m.set_layer1_y_pos(0);
        self.m.set_cinematic_var16(0);
        // BTS[j*2 + 11262] = $7F:9000 + 2j (decompressed above)
        for j in (0..1024u32).rev() {
            let v = self.ram_u16(vars::BTS.addr + 11262 + 2 * j);
            self.set_ram_u16(CINEMATIC_BG_TILEMAP + 2 * j, v);
        }
        for k in (0..128u32).rev() {
            let v = self.rom_u16(INTRO_TILEMAP_TOP + 2 * k);
            self.set_ram_u16(TEXT_TILEMAP + 2 * k, v);
        }
        self.m.set_cinematic_var11(0xFFFF);
        self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_FadeIn));
        self.queue_music_delayed8(0);
        self.queue_music_delayed8(0xFF3F);
    }

    /// 0x8BA5A7
    pub(crate) fn cinematic_function_intro_fade_in(&mut self) {
        if self.has_queued_music() & 1 == 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_DrawInitJpn));
            self.m.set_screen_fade_delay(2);
            self.m.set_screen_fade_counter(2);
        }
    }

    /// 0x8BA5BD
    pub(crate) fn cinematic_function_intro_draw_init_jpn(&mut self) {
        if self.advance_slow_screen_fade_in() & 1 != 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_LastMetroidCaptivity));
            self.m.set_cinematic_var4(60);
            if self.m.japanese_text_flag() != 0 {
                self.queue_vram_write(256, 0x7E_3000, 20192);
            }
        }
    }

    /// 0x8BA5F8
    pub(crate) fn cinematic_function_intro_last_metroid_captivity(&mut self) {
        if self.cinematic_var4_expired() {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_QueueGalaxyIsAtPeace));
            self.m.set_cinematic_var4(200);
            self.queue_music_delayed8(5);
        }
    }

    /// 0x8BA613
    pub(crate) fn cinematic_func_intro_queue_galaxy_is_at_peace(&mut self) {
        if self.cinematic_var4_expired() {
            self.queue_music_delayed8(0);
            self.queue_music_delayed8(0xFF42);
            self.queue_music_delayed_y(5, 0xE);
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_WaitForQueueWait4secs));
        }
    }

    /// 0x8BA639
    pub(crate) fn cinematic_func_intro_wait_for_queue_wait4secs(&mut self) {
        if self.has_queued_music() & 1 == 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_FadeOut));
            self.m.set_cinematic_var4(240);
        }
    }

    /// 0x8BA64C
    pub(crate) fn cinematic_func_intro_fade_out(&mut self) {
        if self.cinematic_var4_expired() {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_WaitForFadeOut));
            self.m.set_screen_fade_delay(2);
            self.m.set_screen_fade_counter(2);
        }
    }

    /// 0x8BA663
    pub(crate) fn cinematic_func_intro_wait_for_fade_out(&mut self) {
        if self.advance_slow_screen_fade_out() & 1 != 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_SetupTextPage2));
        }
    }

    /// 0x8BA86A
    pub(crate) fn clear_japanese_text_tiles(&mut self) {
        // BTS[7822..7836] = 8 words at $7F:8290
        let src = vars::BTS.addr + 7822;
        let mut v0: u32 = 0;
        while v0 * 2 < 1536 {
            for i in 0..8 {
                let v = self.ram_u16(src + 2 * i);
                self.set_ram_u16(XRAY_TILEMAPS + 2 * (v0 + i), v);
            }
            v0 += 8;
        }
    }

    /// 0x8BA856
    pub(crate) fn clear_english_text_tilemap(&mut self) {
        for v0 in 128..768u32 {
            self.set_ram_u16(TEXT_TILEMAP + 2 * v0, 47);
        }
    }

    /// 0x8BA66F — sets up the text page ("I first battled the Metroids...").
    pub(crate) fn cinematic_func_intro_setup_text_page2(&mut self) {
        self.clear_japanese_text_tiles();
        self.write_reg(VMADDL, 0x80);
        self.write_reg(VMADDH, 0x41);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 1, 0x18, 0x7E_4000, 0x0600);
        self.write_reg(MDMAEN, 2);
        self.write_reg(TM, 0x16);
        self.m.set_reg_tm(22);
        self.clear_cinematic_bg_objects(0x2F);
        self.m.set_cinematic_enable_objs(self.m.cinematic_enable_objs() | 0x8000);
        self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() | 0x8000);
        self.m.set_cinematicbg_var3(addr_unk_604C00);
        for i in 0..128u32 {
            self.set_ram_u16(TEXT_TILEMAP + 2 * i, 15401);
            self.set_ram_u16(TEXT_TILEMAP + 2 * (i + 896), 15401);
        }
        for (n, v1) in (768u32..896).enumerate() {
            let v = self.rom_u16(INTRO_TEXT_FRAME + 2 * n as u32);
            self.set_ram_u16(TEXT_TILEMAP + 2 * v1, v);
        }
        // *(uint32 *)&ram3000.menu.menu_tilemap[286] = 0x1C291C29
        self.set_ram_u16(0x3600 + 286, 0x1C29);
        self.set_ram_u16(0x3600 + 288, 0x1C29);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCE6D, 0x1C29);
        self.m.set_cinematic_var4(127);
        self.spawn_cinematic_bg_object(addr_kCinematicBgObjectDef_8BCF63, 0x4C00);
        self.m.set_cinematic_var10(8);
        self.m.set_reg_bg2vofs(8);
        self.m.set_reg_bg3vofs(8);
        self.clear_english_text_tilemap();
        // SetSomeStuffForSpriteObject_16 (0x8BADEE): blinking text cursor.
        self.m.set_cinematicbg_arr7(15, 8);
        self.m.set_cinematicbg_arr8(15, 24);
        self.m.set_cinematicspr_instr_ptr(15, addr_word_8BCBFB);
        self.m.set_cinematicspr_instr_timer(15, 1);
        self.queue_music_delayed8(0);
        self.queue_music_delayed8(0xFF36);
        self.queue_music_delayed_y(5, 0xE);
        self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_WaitFadeinShowText));
    }

    /// 0x8BA82B
    pub(crate) fn cinematic_func_intro_wait_fadein_show_text(&mut self) {
        if self.has_queued_music() & 1 == 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Intro_WaitForFadeinSleep));
            self.m.set_screen_fade_delay(2);
            self.m.set_screen_fade_counter(2);
            self.spawn_cinematic_bg_object(addr_kCinematicBgObjectDef_8BCF3F, 0x4C00);
        }
    }

    /// 0x8BA84A
    pub(crate) fn cinematic_func_intro_wait_for_fadein_sleep(&mut self) {
        if self.advance_slow_screen_fade_in() & 1 != 0 {
            self.m.set_cinematic_function(f16(fnCinematicFunc_Nothing));
        }
    }

    /// 0x8BAEB8 — waits for a button to start the Mother Brain flashback.
    pub(crate) fn cinematic_function_intro_wait_input_setup_mother_brain_fight(&mut self) {
        let v16 = self.m.cinematic_var16();
        if v16 != 0 {
            self.m.set_cinematic_var16(v16 - 1);
            return;
        }
        if self.m.joypad1_newkeys() == 0 {
            return;
        }
        self.m.set_reg_bg1sc(80);
        self.m.set_samus_pose(2);
        self.samus_func_f433();
        self.samus_set_animation_frame_if_pose_changed();
        self.samus_commit_pose();
        self.m.set_samus_x_pos(155);
        self.m.set_samus_prev_x_pos(155);
        self.m.set_samus_y_pos(115);
        self.m.set_samus_prev_y_pos(115);
        self.m.set_cinematic_var8(0);
        self.m.set_cinematic_var13(127);
        self.m.set_cinematic_spawn_param(0);
        self.spawn_cinematic_sprite_object_inner(addr_kCinematicSpriteObjectDef_8BCE55, 0);
        self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF27, 0);
        // Mother Brain room of the cutscene (`kLevelData_MotherBrainRoomFromCutscene`).
        for i in 0..224u32 {
            let v = self.rom_u16(0x8C_BEC3 + 2 * i);
            self.set_ram_u16(vars::LEVEL_DATA.addr + 2 * i, v);
        }
        for i in 0..512u32 {
            self.set_ram_u8(vars::BTS.addr + i, 0);
        }
        self.m.set_hud_item_index(1);
        self.m.set_frame_handler_alfa(f16(fnSamus_FrameHandlerAlfa_Func12));
        self.m.set_frame_handler_beta(f16(fnSamus_Func15));
        self.reset_demo_data();
        self.enable_demo_input();
        self.load_demo_input_object(0, addr_stru_918784);
        self.m.set_cinematic_var15(0xFFFF);
        self.cinematic_function_intro_setup_transition_to_gameplay();
    }
}
