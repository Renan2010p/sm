//! Bank $82 — options menu ("OPTION MODE") and menu helpers (`sm_82.c`).

use sm_types::vars;
use snes_hw::regs::*;

use crate::Game;
use crate::consts::*;

/// `off_82F2ED`: cursor positions per options screen.
const OPTIONS_CURSOR_TABLES: u32 = 0x82_F2ED;
/// `kMenuPalettes`
const MENU_PALETTES: u32 = 0x8E_E400;

const BUTTON_UP: u16 = 0x0800;
const BUTTON_DOWN: u16 = 0x0400;
const BUTTON_A: u16 = 0x0080;
const BUTTON_START: u16 = 0x1000;
const BUTTON_L: u16 = 0x0020;

const DRAW_MENU_SELECTION_MISSILE_ENABLE: [u16; 4] = [8, 8, 8, 8];
const DRAW_MENU_SELECTION_MISSILE_SPRITEMAP: [u16; 4] = [0x37, 0x36, 0x35, 0x34];

impl Game {
    /// 0x82BA35
    pub(crate) fn draw_border_around_samus_data(&mut self) {
        self.draw_menu_spritemap(0x48, 0x80, 0x10, 3584);
    }

    /// 0x82BA6E
    pub(crate) fn draw_menu_selection_missile(&mut self) {
        let en = self.m.eproj_enable_flag();
        if en != 0 {
            let en = en - 1;
            self.m.set_eproj_enable_flag(en);
            if en == 0 {
                let id = ((self.m.eproj_id(0) as u8).wrapping_add(1) & 3) as u16;
                self.m.set_eproj_id(0, id);
                self.m.set_eproj_enable_flag(DRAW_MENU_SELECTION_MISSILE_ENABLE[id as usize]);
            }
        }
        let frame = DRAW_MENU_SELECTION_MISSILE_SPRITEMAP[(self.m.eproj_id(0) & 3) as usize];
        let (x, y) = (self.m.eproj_id(5), self.m.eproj_id(10));
        self.draw_menu_spritemap(frame, x, y, 3584);
    }

    /// `GameState_2_GameOptionsMenu`
    pub(crate) fn game_state_2_game_options_menu(&mut self) {
        match self.m.game_options_screen_index() {
            0 => self.game_options_menu_func_0(),
            1 => self.game_options_menu_1_loading_options_screen(),
            2 => self.game_options_menu_2_fade_in_options_screen(),
            3 => self.game_options_menu_3_options_screen(),
            4 => self.game_options_menu_4_start_game(),
            12 => self.game_options_menu_c_fade_out_options_screen_to_start(),
            _ => self.hit_unported("kGameOptionsMenuFuncs (controller/special settings)"),
        }
        if self.unported.is_some() {
            return;
        }
        self.options_menu_func1();
        self.draw_options_menu_spritemaps();
        if (self.m.game_options_screen_index().wrapping_sub(2) as i16) >= 0 {
            self.options_menu_add_to_vram_queue();
        }
    }

    /// 0x828CA1
    pub(crate) fn draw_options_menu_spritemaps(&mut self) {
        for i in (0..8).rev() {
            let d = self.m.optionsmenu_cur_data(i);
            if d != 0 {
                let (x, y, chr) = (self.m.optionsmenu_arr8(i), self.m.optionsmenu_arr9(i), self.m.optionsmenu_arr10(i));
                self.draw_spritemap(0x82, d, x, y, chr);
            }
        }
    }

    /// 0x82EBDB
    pub(crate) fn game_options_menu_func_0(&mut self) {
        self.handle_fade_out();
        let ini = self.m.reg_inidisp();
        if ini == 0x80 {
            self.enable_nmi();
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
            self.m.set_game_options_screen_index(self.m.game_options_screen_index().wrapping_add(1));
        } else if ini == 14 {
            let ts = self.m.reg_ts() as u16;
            if ts & 4 == 0 {
                self.create_options_menu_object(ts, addr_stru_82F4D6);
            }
        }
    }

    /// 0x828C11
    pub(crate) fn options_menu_func1(&mut self) {
        let mut i: i32 = 14;
        while i >= 0 && self.unported.is_none() {
            self.m.set_optionsmenu_index(i as u16);
            if self.m.optionsmenu_instr_ptr((i >> 1) as usize) != 0 {
                self.options_menu_func2(i as u16);
                i = self.m.optionsmenu_index() as i32;
            }
            i -= 2;
        }
    }

    /// `CreateOptionsMenuObject_`
    pub(crate) fn create_options_menu_object(&mut self, a: u16, j: u16) -> u8 {
        self.m.set_options_menu_init_param(a);
        let mut v3: u16 = 14;
        while self.m.optionsmenu_instr_ptr((v3 >> 1) as usize) != 0 {
            v3 = v3.wrapping_sub(2);
            if v3 & 0x8000 != 0 {
                return 1;
            }
        }
        let d = 0x82_0000 | j as u32;
        let i = (v3 >> 1) as usize;
        self.m.set_optionsmenu_arr1(i, self.rom_u16(d + 2));
        self.m.set_optionsmenu_instr_ptr(i, self.rom_u16(d + 4));
        self.m.set_optionsmenu_instr_timer(i, 1);
        self.m.set_optionsmenu_cur_data(i, 0);
        self.m.set_optionsmenu_arr5(i, 0);
        self.m.set_optionsmenu_arr6(i, 0);
        self.m.set_optionsmenu_arr7(i, 0);
        let f = self.rom_u16(d) as u32 | 0x82_0000;
        self.call_options_entry_func(f, v3);
        0
    }

    /// `CallOptionsEntryFunc`
    pub(crate) fn call_options_entry_func(&mut self, ea: u32, j: u16) {
        let i = (j >> 1) as usize;
        match ea {
            fnsub_82F296 => {
                self.m.set_eproj_y_pos(i + 13, 24);
                self.m.set_eproj_x_vel(i + 3, 56);
                self.m.set_eproj_x_vel(i + 11, 3584);
            }
            fnsub_82F34B => {
                self.m.set_eproj_y_pos(i + 13, 124);
                self.m.set_eproj_x_vel(i + 3, 16);
                self.m.set_eproj_x_vel(i + 11, 3584);
            }
            _ => self.hit_unported_at("CallOptionsEntryFunc", ea),
        }
    }

    /// `DeleteAllOptionsMenuObjects_`
    pub(crate) fn delete_all_options_menu_objects(&mut self) {
        for i in 0..8 {
            self.m.set_eproj_y_pos(i + 5, 0);
            self.m.set_eproj_y_vel(i + 17, 0);
        }
    }

    /// 0x82EC11
    pub(crate) fn game_options_menu_1_loading_options_screen(&mut self) {
        self.m.set_reg_bg12nba(0);
        self.m.set_reg_tm(19);
        self.m.set_reg_ts(0);
        self.m.set_reg_tmw(0);
        self.m.set_reg_tsw(0);
        self.m.set_next_gameplay_cgwsel(0);
        self.m.set_next_gameplay_cgadsub(0);
        self.m.set_reg_cgwsel(0);
        self.m.set_reg_cgadsub(0);
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0x58);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 1, 0x18, 0x8E_DC00, 0x0800);
        self.write_reg(MDMAEN, 2);
        self.m.set_reg_bg1hofs(0);
        self.m.set_reg_bg1vofs(0);
        self.m.set_reg_bg2hofs(0);
        self.m.set_reg_bg2vofs(0);
        self.m.set_debug_invincibility(0);
        for i in 0..256 {
            self.m.set_palette_buffer(i, self.rom_u16(MENU_PALETTES + 2 * i as u32));
        }
        self.decompress_to_mem(0x97_8DF4, 0x1C000);
        self.decompress_to_mem(0x97_8FCD, 0x1C800);
        self.decompress_to_mem(0x97_91C4, 0x1D000);
        self.decompress_to_mem(0x97_938D, 0x1D800);
        self.decompress_to_mem(0x97_953A, 0x1E000);
        // custom_background[j + 5375] = $7F:C000 + 2j
        for j in (0..1024u32).rev() {
            let v = self.ram_u16(vars::CUSTOM_BACKGROUND.addr + 2 * (j + 5375));
            self.set_ram_u16(0x3000 + 2 * j, v);
        }
        self.m.set_menu_option_index(0);
        self.delete_all_options_menu_objects();
        self.create_options_menu_object(0, addr_stru_82F4B8);
        self.create_options_menu_object(0, addr_stru_82F4C4);
        self.m.set_game_options_screen_index(self.m.game_options_screen_index().wrapping_add(1));
        self.options_menu_func4();
    }

    /// 0x828C2B
    pub(crate) fn options_menu_func2(&mut self, k: u16) {
        let pre = self.m.optionsmenu_arr1((k >> 1) as usize) as u32 | 0x82_0000;
        self.call_options_pre_instr(pre, k);
        let v1 = self.m.optionsmenu_index();
        let v2 = (v1 >> 1) as usize;
        let t = self.m.optionsmenu_instr_timer(v2);
        self.m.set_optionsmenu_instr_timer(v2, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut v4 = self.m.optionsmenu_instr_ptr(v2);
        let w0 = loop {
            let w = self.rom_u16(0x82_0000 | v4 as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            v4 = self.call_options_instr(w as u32 | 0x82_0000, v1, v4.wrapping_add(2));
            if v4 == 0 || self.unported.is_some() {
                return;
            }
        };
        let i = (v1 >> 1) as usize;
        self.m.set_optionsmenu_instr_timer(i, w0);
        self.m.set_optionsmenu_cur_data(i, self.rom_u16(0x82_0000 | v4.wrapping_add(2) as u32));
        self.m.set_optionsmenu_instr_ptr(i, v4.wrapping_add(4));
    }

    /// `CallOptionsInstr`
    pub(crate) fn call_options_instr(&mut self, ea: u32, k: u16, j: u16) -> u16 {
        match ea {
            fnOptionsInstr_SetPreInstr => {
                self.m.set_optionsmenu_arr1((k >> 1) as usize, self.rom_u16(0x82_0000 | j as u32));
                j.wrapping_add(2)
            }
            fnOptionsInstr_Goto => self.rom_u16(0x82_0000 | j as u32),
            fnOptionsInstr_Destroy => {
                self.m.set_optionsmenu_cur_data((k >> 1) as usize, 0);
                self.m.set_optionsmenu_instr_ptr((k >> 1) as usize, 0);
                0
            }
            fnOptionsInstr_8C64 => {
                self.m.set_optionsmenu_instr_ptr((k >> 1) as usize, j.wrapping_sub(2));
                0
            }
            _ => {
                self.hit_unported_at("CallOptionsInstr", ea);
                0
            }
        }
    }

    /// `CallOptionsPreInstr`
    pub(crate) fn call_options_pre_instr(&mut self, ea: u32, k: u16) {
        let i = (k >> 1) as usize;
        match ea {
            fnOptionsPreInstr_nullsub_57 => {}
            fnOptionsPreInstr_F2A9 => {
                if self.m.game_state() == 2 {
                    let idx = self.m.game_options_screen_index() as u32;
                    let v3 = self.rom_u16(OPTIONS_CURSOR_TABLES + 2 * idx);
                    if v3 != 0 {
                        let p = 0x82_0000 | v3.wrapping_add(4 * self.m.menu_option_index()) as u32;
                        self.m.set_eproj_y_pos(i + 13, self.rom_u16(p));
                        self.m.set_eproj_x_vel(i + 3, self.rom_u16(p + 2));
                    } else {
                        self.m.set_eproj_y_pos(i + 13, 384);
                        self.m.set_eproj_x_vel(i + 3, 16);
                    }
                } else {
                    self.m.set_eproj_e(i + 15, 1);
                    self.m.set_eproj_y_vel(i + 17, addr_off_82F4B6);
                }
            }
            fnOptionsPreInstr_F376 => {
                if self.m.game_state() != 2 || (self.m.game_options_screen_index() == 6 && self.m.reg_inidisp() == 0x80)
                {
                    self.m.set_eproj_e(i + 15, 1);
                    self.m.set_eproj_y_vel(i + 17, addr_off_82F4B6);
                }
            }
            _ => self.hit_unported_at("CallOptionsPreInstr", ea),
        }
    }

    /// 0x82EDED
    pub(crate) fn options_menu_func4(&mut self) {
        let (a1, a2) = if self.m.japanese_text_flag() != 0 { (0x400, 0) } else { (0, 0x400) };
        self.options_menu_func5(a1, 0x288, 0x18);
        self.options_menu_func5(a1, 0x2C8, 0x18);
        self.options_menu_func5(a2, 0x348, 0x32);
        self.options_menu_func5(a2, 0x388, 0x32);
    }

    /// 0x82ED28 — swaps the palette of a tilemap range (active/inactive text).
    pub(crate) fn options_menu_func5(&mut self, a: u16, mut k: u16, mut j: u16) {
        loop {
            let addr = 0x3000 + k as u32;
            let v = self.ram_u16(addr);
            self.set_ram_u16(addr, a | (v & 0xE3FF));
            k = k.wrapping_add(2);
            j = j.wrapping_sub(2);
            if j == 0 {
                break;
            }
        }
    }

    /// 0x82ECFF — options tilemap ($7E:3000) to VRAM $5000.
    pub(crate) fn options_menu_add_to_vram_queue(&mut self) {
        self.queue_vram_write(2048, 0x7E_3000, 0x5000);
    }

    /// 0x82ECE4
    pub(crate) fn game_options_menu_2_fade_in_options_screen(&mut self) {
        self.handle_fade_in();
        if self.m.reg_inidisp() == 15 {
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
            self.m.set_game_options_screen_index(self.m.game_options_screen_index().wrapping_add(1));
        }
    }

    /// 0x82EE55 (`GameOptionsMenu_3_OptionsScreen`)
    pub(crate) fn game_options_menu_3_options_screen(&mut self) {
        let newk = self.m.joypad1_newkeys();
        if newk & BUTTON_UP != 0 {
            self.queue_sfx1_max6(0x37);
            let v = self.m.menu_option_index().wrapping_sub(1);
            self.m.set_menu_option_index(if v & 0x8000 != 0 { 4 } else { v });
        } else if newk & BUTTON_DOWN != 0 {
            self.queue_sfx1_max6(0x37);
            let v = self.m.menu_option_index().wrapping_add(1);
            self.m.set_menu_option_index(if v == 5 { 0 } else { v });
        }
        if newk & 0x8000 != 0 {
            self.m.set_game_options_screen_index(11);
        } else if newk & (BUTTON_A | BUTTON_START) != 0 {
            self.queue_sfx1_max6(0x38);
            match self.m.menu_option_index() {
                0 => self.game_options_menu_item_func_0(),
                _ => self.hit_unported("kGameOptionsMenuItemFuncs (language/controller/special)"),
            }
        }
    }

    /// 0x82EDB1
    pub(crate) fn game_options_menu_item_func_0(&mut self) {
        if (self.m.enable_debug() != 0 && self.m.joypad1_lastkeys() & BUTTON_L == 0) || self.m.loading_game_state() == 5
        {
            self.m.set_game_options_screen_index(4);
        } else {
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
            self.m.set_game_options_screen_index(12);
        }
    }

    /// 0x82EEB4
    pub(crate) fn game_options_menu_4_start_game(&mut self) {
        self.m.set_game_options_screen_index(0);
        if self.m.enable_debug() != 0 && self.m.joypad1_lastkeys() & 0x20 == 0 {
            self.hit_unported("GameOptionsMenu_4_StartGame (debug mode)");
        } else if self.m.loading_game_state() != 0 {
            self.hit_unported("GameOptionsMenu_4_StartGame (continue save)");
        } else {
            self.m.set_game_state(30);
            self.m.set_cinematic_function(fnCinematicFunction_Intro_Initial as u16);
            self.m.set_menu_option_index(0);
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
        }
    }

    /// 0x82EE92
    pub(crate) fn game_options_menu_c_fade_out_options_screen_to_start(&mut self) {
        self.handle_fade_out();
        if self.m.reg_inidisp() == 0x80 {
            self.enable_nmi();
            self.m.set_screen_fade_delay(0);
            self.m.set_screen_fade_counter(0);
            self.m.set_game_options_screen_index(4);
        }
    }
}
