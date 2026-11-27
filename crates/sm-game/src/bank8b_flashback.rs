//! Bank $8B — the intro's playable flashback (Mother Brain/Metroids): crossfade
//! between text and gameplay, and the scene's sprite objects (`sm_8b.c`).

use sm_types::math::add_hi_lo;

use crate::Game;
use crate::bank8b_story::PALETTES_INTRO;
use crate::consts::*;

const fn f16(f: u32) -> u16 {
    f as u16
}

impl Game {
    /// `tilemap_stuff[i]`: palettes decomposed for fading.
    pub(crate) fn ts(&self, i: u32) -> u16 {
        self.m.tilemap_stuff(i as usize)
    }
    pub(crate) fn set_ts(&mut self, i: u32, v: u16) {
        self.m.set_tilemap_stuff(i as usize, v);
    }

    /// 0x8BB018
    pub(crate) fn cinematic_function_intro_setup_transition_to_gameplay(&mut self) {
        self.m.set_reg_tm(6);
        self.m.set_reg_ts(17);
        self.m.set_reg_cgwsel(2);
        self.m.set_reg_cgadsub(0);
        // 0x88EBF0 SpawnIntroCutsceneCrossfadeHdma
        self.spawn_hdma_object(0x88, 0x3100, 0xEC03);
        // 0x8BADE1 SetSomeStuffForSpriteObject_15
        self.m.set_cinematicbg_arr7(15, 8);
        self.m.set_cinematicbg_arr8(15, 248);
        self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_XfadeGameplayFade));
        for i in 0..256u32 {
            let c = self.rom_u16(PALETTES_INTRO + 2 * i);
            self.set_ts(256 + i, c);
        }
        self.decompose_palette_data_for_fading();
        self.clear_y_colors_from_index_x(0x28, 3);
        self.clear_y_colors_from_index_x(0xE0, 0x10);
        self.clear_y_colors_from_index_x(0x180, 0x20);
        self.clear_y_colors_from_index_x(0x1E0, 0x10);
        self.compose_fading_palettes();
    }

    /// 0x8B8C5E
    pub(crate) fn clear_y_colors_from_index_x(&mut self, k: u16, j: u16) {
        for n in 0..j as u32 {
            let v2 = (k >> 1) as u32 + n;
            for base in [256, 512, 768, 1024] {
                self.set_ts(v2 + base, 0);
            }
        }
    }

    /// 0x8B8CEA
    pub(crate) fn compose_fading_palettes(&mut self) {
        for v2 in 0..256u32 {
            let r = (self.ts(v2 + 512) >> 8) & 0x1F;
            let g = (self.ts(v2 + 768) >> 3) & 0x3E0;
            let b = (self.ts(v2 + 1024) << 2) & 0x7C00;
            let c = r | g | b;
            self.set_ts(v2, c);
            self.m.set_palette_buffer(v2 as usize, c);
        }
    }

    /// 0x8B8C09
    pub(crate) fn decompose_palette_data_for_fading(&mut self) {
        for v2 in 0..256u32 {
            let c = self.ts(v2 + 256);
            let (r, g, b) = (c & 0x1F, (c & 0x3E0) >> 5, (c & 0x7C00) >> 10);
            self.set_ts(v2 + 512, r << 8);
            self.set_ts(v2 + 1280, r << 3);
            self.set_ts(v2 + 768, g << 8);
            self.set_ts(v2 + 1536, g << 3);
            self.set_ts(v2 + 1024, b << 8);
            self.set_ts(v2 + 1792, b << 3);
        }
    }

    /// 0x8B8CB2
    pub(crate) fn fade_in_y_colors_from_index_x(&mut self, k: u16, j: u16) {
        for n in 0..j as u32 {
            let v2 = (k >> 1) as u32 + n;
            for (cur, step) in [(512, 1280), (768, 1536), (1024, 1792)] {
                let v = self.ts(v2 + step).wrapping_add(self.ts(v2 + cur)) & 0x1FFF;
                self.set_ts(v2 + cur, v);
            }
        }
    }

    /// 0x8B8C83
    pub(crate) fn fade_out_y_colors_from_index_x(&mut self, k: u16, j: u16) {
        for n in 0..j as u32 {
            let v2 = (k >> 1) as u32 + n;
            for (cur, step) in [(512, 1280), (768, 1536), (1024, 1792)] {
                let v = self.ts(v2 + cur).wrapping_sub(self.ts(v2 + step));
                self.set_ts(v2 + cur, v);
            }
        }
    }

    /// 0x8BB250
    pub(crate) fn cinematic_function_intro_xfade_gameplay_fade(&mut self) {
        if self.m.cinematic_var4() & 3 == 0 {
            self.fade_out_y_colors_from_index_x(0, 0x14);
            self.fade_out_y_colors_from_index_x(0x60, 0x10);
            self.fade_out_y_colors_from_index_x(0x1D2, 6);
            self.fade_in_y_colors_from_index_x(0x28, 3);
            self.fade_in_y_colors_from_index_x(0xE0, 0x10);
            self.fade_in_y_colors_from_index_x(0x180, 0x20);
            self.fade_in_y_colors_from_index_x(0x1E0, 0x10);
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
            if self.m.cinematic_var15() & 0x8000 != 0 {
                self.spawn_palfx_object(addr_kPalfx_E1BC);
            }
        }
    }

    /// 0x8BB846 — Metroid flashing when hit.
    pub(crate) fn cinematic_function_intro_func37(&mut self, k: u16) {
        let i = (k >> 1) as usize;
        let v1 = self.m.cinematicspr_arr6(i);
        if v1 != 0 {
            for n in 0..16usize {
                let c = if v1 & 1 != 0 { self.rom_u16(PALETTES_INTRO + 2 * (240 + n) as u32) } else { 0x7FFF };
                self.m.set_palette_buffer(240 + n, c);
            }
            self.m.set_cinematicspr_arr6(i, v1 - 1);
        }
    }

    /// 0x8BB877 — screen shake.
    pub(crate) fn cinematic_function_intro_func40(&mut self) {
        let v10 = self.m.cinematic_var10();
        self.m.set_cinematic_var10(if self.m.cinematic_var12() & 1 != 0 {
            v10.wrapping_sub(4)
        } else {
            v10.wrapping_add(4)
        });
    }

    pub(crate) fn add_hi_lo_arr(&mut self, i: usize, x: bool, v: u32) {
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

    /// Pre-instructions of the flashback sprite objects; `false` if not one of them.
    pub(crate) fn intro_spr_pre_instr(&mut self, ea: u32, k: u16) -> bool {
        let i = (k >> 1) as usize;
        match ea {
            fnCinematicFunction_Intro_Func36 => {
                // 0x8BB786: Metroid taking missiles
                self.cinematic_function_intro_func37(k);
                let mut v1: u16 = 8;
                while self.m.projectile_type((v1 >> 1) as usize) & 0xFFF != 256 {
                    v1 = v1.wrapping_sub(2);
                    if v1 & 0x8000 != 0 {
                        return true;
                    }
                }
                if (self.m.projectile_x_pos((v1 >> 1) as usize).wrapping_sub(84) as i16) < 0 {
                    self.kill_projectile(v1);
                    self.m.set_cinematicspr_arr6(i, 8);
                    let v3 = self.m.cinematicspr_goto_timer(i).wrapping_add(1);
                    self.m.set_cinematicspr_goto_timer(i, v3);
                    if v3 == 4 {
                        self.m.set_cinematicspr_goto_timer(i, 0);
                        self.m.set_cinematicspr_preinstr_func(i, f16(fnCinematicFunction_Intro_Func39));
                        for p in 0..3 {
                            self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF1B, p);
                        }
                        for p in 0..5 {
                            self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF15, p);
                        }
                    }
                }
            }
            fnCinematicFunction_Intro_Func39 => {
                // 0x8BB80F
                self.cinematic_function_intro_func37(k);
                self.cinematic_function_intro_func40();
                let v2 = self.m.cinematicspr_goto_timer(i).wrapping_add(1);
                self.m.set_cinematicspr_goto_timer(i, v2);
                if (v2.wrapping_sub(128) as i16) >= 0 {
                    self.m.set_cinematicspr_instr_timer(i, 1);
                    self.m.set_cinematicspr_instr_ptr(i, addr_off_8BCB19);
                }
            }
            fnCinematicFunction_Intro_Func44 => {
                // 0x8BB8D8: Rinka heading towards Samus
                self.add_hi_lo_arr(i, true, 0x8000);
                self.add_hi_lo_arr(i, false, 0x8000);
                let x = self.m.cinematicbg_arr7(i);
                if (x.wrapping_add(8).wrapping_sub(self.m.samus_x_pos().wrapping_sub(5)) as i16) < 0 {
                    if self.m.cinematicspr_preinstr_func(0) != f16(fnCinematicFunction_Intro_Func39) {
                        return true;
                    }
                } else {
                    self.m.set_samus_invincibility_timer(11);
                    self.m.set_samus_knockback_timer(11);
                    self.m.set_knockback_x_dir(1);
                }
                self.m.set_cinematicspr_instr_timer(i, 1);
                self.m.set_cinematicspr_instr_ptr(i, addr_off_8BCE53);
            }
            fnCinematicFunction_Intro_Func45 => {
                // 0x8BB93B
                const TAB0: [u16; 4] = [0, 0xffff, 0, 0xffff];
                let g = self.m.cinematicspr_goto_timer(i) as usize;
                self.add_hi_lo_arr(i, true, ((TAB0[g.min(3)] as u32) << 16) | 0x8000);
                self.add_hi_lo_arr(i, false, 0x8000);
                let y = self.m.cinematicbg_arr8(i);
                if (y.wrapping_sub(16) as i16) < 0
                    || (y.wrapping_sub(208) as i16) >= 0
                    || self.m.cinematicspr_preinstr_func(0) == f16(fnCinematicFunction_Intro_Func39)
                {
                    self.m.set_cinematicspr_instr_timer(i, 1);
                    self.m.set_cinematicspr_instr_ptr(i, addr_off_8BCE53);
                }
            }
            fnCinematicFunction_Intro_Func48 => {
                // 0x8BBA0F
                if self.m.cinematic_var13() == 0 {
                    self.m.set_cinematicspr_instr_timer(i, 1);
                    self.m.set_cinematicspr_instr_ptr(i, addr_off_8BCE53);
                }
            }
            _ => return false,
        }
        true
    }

    /// Setups of the flashback sprite objects; `false` if not one of them.
    pub(crate) fn intro_spr_setup(&mut self, ea: u32, j: u16) -> bool {
        let i = (j >> 1) as usize;
        let p = self.m.cinematic_spawn_param() as usize;
        match ea {
            fnCinematicFunction_Intro_Func35 => self.cinematic_sprite_set_pos(j, 56, 111, 3584),
            fnCinematicFunction_Intro_Func42 => {
                // 0x8BB896: Rinkas
                const T0: [u16; 4] = [0x70, 0xc0, 0x80, 0xe8];
                const T1: [u16; 4] = [0x50, 0x40, 0x38, 0x58];
                self.m.set_cinematicspr_goto_timer(i, p as u16);
                self.m.set_cinematicbg_arr7(i, T0[p.min(3)]);
                self.m.set_cinematicbg_arr8(i, T1[p.min(3)].wrapping_sub(8));
                self.m.set_cinematicbg_arr9(i, 3584);
            }
            fnCinematicFunction_Intro_Func46 => {
                // 0x8BB98D: Metroid explosions
                const T0: [u16; 5] = [0, 0x10, 0xfff0, 0xfff8, 8];
                const T1: [u16; 5] = [0, 0xfff0, 8, 0xfff0, 8];
                const T2: [u16; 5] = [1, 0x10, 0x20, 0x30, 0x40];
                let q = p.min(4);
                self.m.set_cinematicspr_goto_timer(i, p as u16);
                self.m.set_cinematicbg_arr7(i, T0[q].wrapping_add(56));
                self.m.set_cinematicbg_arr8(i, T1[q].wrapping_add(111));
                self.m.set_cinematicspr_instr_timer(i, T2[q]);
                self.m.set_cinematicbg_arr9(i, 2560);
            }
            fnCinematicFunction_Intro_Func47 => {
                // 0x8BB9D4
                const T0: [u16; 3] = [0x10, 0xfff0, 0xfff0];
                const T1: [u16; 3] = [0, 4, 0xfff8];
                const T2: [u16; 3] = [1, 8, 0x10];
                let q = p.min(2);
                self.m.set_cinematicspr_goto_timer(i, p as u16);
                self.m.set_cinematicbg_arr7(i, T0[q].wrapping_add(56));
                self.m.set_cinematicbg_arr8(i, T1[q].wrapping_add(111));
                self.m.set_cinematicspr_instr_timer(i, T2[q]);
                self.m.set_cinematicbg_arr9(i, 2560);
            }
            _ => return false,
        }
        true
    }

    /// Instructions of the flashback sprite objects; `None` if not one of them.
    pub(crate) fn intro_spr_instr(&mut self, ea: u32, k: u16, j: u16) -> Option<u16> {
        let i = (k >> 1) as usize;
        Some(match ea {
            fnCinematicSprInstr_SpawnIntroRinkas01 => {
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF21, 0);
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF21, 1);
                j
            }
            fnCinematicSprInstr_SpawnIntroRinkas23 => {
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF21, 2);
                self.spawn_cinematic_sprite_object(addr_kCinematicSpriteObjectDef_8BCF21, 3);
                j
            }
            fnCinematicSprInstr_Func43 => {
                let f = if self.m.cinematicspr_goto_timer(i) != 0 {
                    fnCinematicFunction_Intro_Func45
                } else {
                    fnCinematicFunction_Intro_Func44
                };
                self.m.set_cinematicspr_preinstr_func(i, f16(f));
                j
            }
            fnCinematicSprInstr_SetPreInstr => {
                self.m.set_cinematicspr_preinstr_func(i, self.rom_u16(0x8B_0000 | j as u32));
                j.wrapping_add(2)
            }
            fnCinematicSprInstr_StartIntroPage2 => {
                self.m.set_cinematic_function(f16(fnCinematicFunction_Intro_Page2));
                // 0x8BB354 Instr_StartIntroPage_Common
                self.m.set_cinematic_enable_bg_tilemap(self.m.cinematic_enable_bg_tilemap() & !0x8000);
                self.clear_japanese_text_tiles();
                // 0x8B8DE6 TransferJapaneseTextTilesToVram
                self.queue_vram_write(1536, 0x7E_4000, 16768);
                j
            }
            _ => return None,
        })
    }
}
