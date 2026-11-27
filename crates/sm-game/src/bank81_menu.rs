//! Bank $81 — file select menu (`sm_81.c`) and menu helpers.

use sm_types::vars;
use snes_hw::regs::*;

use crate::Game;
use crate::consts::*;

/// `kMenuPalettes`
const MENU_PALETTES: u32 = 0x8E_E400;
/// `kZebesAndStarsTilemap`
const ZEBES_AND_STARS_TILEMAP: u32 = 0x8E_DC00;
/// `g_off_82C569`: menu spritemap pointers (bank $82).
const MENU_SPRITEMAPS: u32 = 0x82_C569;
/// `ram3000.pause_menu_map_tilemap[768]` = `ram3000.menu.menu_tilemap` ($7E:3600).
pub(crate) const MENU_TILEMAP: u32 = 0x3600;
/// `enemy_data[0].palette_index`: reused by the menus as a tile attribute.
pub(crate) const ENEMY0_PALETTE_INDEX: u32 = 0x0F96;

const MENU_SELECTION_MISSILE_XY: [u16; 12] = [0x30, 0xe, 0x58, 0xe, 0x80, 0xe, 0xa3, 0xe, 0xbb, 0xe, 0xd3, 0xe];

const BUTTON_UP: u16 = 0x0800;
const BUTTON_DOWN: u16 = 0x0400;
const BUTTON_A: u16 = 0x0080;
const BUTTON_START: u16 = 0x1000;
const BUTTON_B: u16 = 0x8000;

impl Game {
    /// 0x808924
    pub(crate) fn handle_fade_out(&mut self) {
        let c = self.m.screen_fade_counter();
        if (c.wrapping_sub(1) as i16) < 0 {
            self.m.set_screen_fade_counter(self.m.screen_fade_delay());
            let ini = self.m.reg_inidisp();
            if ini & 0xF != 0 {
                self.m.set_reg_inidisp(if ini & 0xF == 1 { 0x80 } else { (ini & 0xF) - 1 });
            }
        } else {
            self.m.set_screen_fade_counter(c - 1);
        }
    }

    /// 0x80894D
    pub(crate) fn handle_fade_in(&mut self) {
        let c = self.m.screen_fade_counter();
        if (c.wrapping_sub(1) as i16) < 0 {
            self.m.set_screen_fade_counter(self.m.screen_fade_delay());
            let v = self.m.reg_inidisp().wrapping_add(1) & 0xF;
            if v != 0 {
                self.m.set_reg_inidisp(v);
            }
        } else {
            self.m.set_screen_fade_counter(c - 1);
        }
    }

    pub(crate) fn screen_off(&mut self) {
        self.m.set_reg_inidisp(self.m.reg_inidisp() | 0x80);
    }

    pub(crate) fn screen_on(&mut self) {
        self.m.set_reg_inidisp(self.m.reg_inidisp() & !0x80);
    }

    /// Menu tilemap word at offset `k` (bytes) from $7E:3600.
    pub(crate) fn set_menu_tile(&mut self, k: u16, v: u16) {
        self.set_ram_u16(MENU_TILEMAP + k as u32, v);
    }

    /// 0x81B3E2 — copies a menu tilemap from ROM (-2 = next row, -1 = end).
    pub(crate) fn load_menu_tilemap(&mut self, k: u16, mut j: u16) {
        let mut k_bak = k;
        let mut k = k;
        let attr = self.ram_u16(ENEMY0_PALETTE_INDEX);
        loop {
            let v2 = loop {
                let v = self.rom_u16(0x81_0000 | j as u32);
                if v != 0xFFFE {
                    break v;
                }
                j = j.wrapping_add(2);
                k_bak = k_bak.wrapping_add(64);
                k = k_bak;
            };
            if v2 == 0xFFFF {
                break;
            }
            self.set_menu_tile(k, attr | v2);
            k = k.wrapping_add(2);
            j = j.wrapping_add(2);
        }
    }

    /// 0x81969F
    pub(crate) fn queue_transfer_of_menu_tilemap_to_vram_bg1(&mut self) {
        let dst = ((self.m.reg_bg1sc() & 0xFC) as u16) << 8;
        self.queue_vram_write(2048, 0x7E_0000 | MENU_TILEMAP, dst);
    }

    /// Appends a 7-byte entry to the VRAM write queue.
    /// (The C code stores the bank as a word: the following byte, which starts
    /// `vram_dst`, gets 0 and is overwritten right after.)
    pub(crate) fn queue_vram_write(&mut self, size: u16, src: u32, vram_dst: u16) {
        let tail = self.m.vram_write_queue_tail();
        let e = vars::VRAM_WRITE_QUEUE_ADDR + tail as u32;
        self.set_ram_u16(e, size);
        self.set_ram_u16(e + 2, src as u16);
        self.set_ram_u16(e + 4, (src >> 16) as u8 as u16);
        self.set_ram_u16(e + 5, vram_dst);
        self.m.set_vram_write_queue_tail(tail.wrapping_add(7));
    }

    /// 0x81891F — menu spritemap (no off-screen test).
    pub(crate) fn draw_menu_spritemap(&mut self, a: u16, k: u16, j: u16, chr: u16) {
        let mut pp = 0x82_0000 | self.rom_u16(MENU_SPRITEMAPS + 2 * a as u32) as u32;
        let mut n = self.rom_u16(pp);
        pp += 2;
        let mut idx = self.m.oam_next_ptr() as u32;
        while n != 0 {
            let w0 = self.rom_u16(pp);
            let e = vars::OAM_ENT_ADDR + idx;
            let x = k.wrapping_add(w0);
            self.set_ram_u8(e, x as u8);
            let bits = (((x & 0x100) >> 8) | (((w0 as i16) < 0) as u16 * 2)) << (2 * ((idx >> 2) & 7));
            let ei = (idx >> 5) as usize;
            self.m.set_oam_ext(ei, self.m.oam_ext(ei) | bits);
            self.set_ram_u8(e + 1, (j as u8).wrapping_add(self.rom_u8(pp + 2)));
            self.set_ram_u16(e + 2, chr | (self.rom_u16(pp + 3) & 0xF1FF));
            pp += 5;
            idx = (idx + 4) & 0x1FF;
            n -= 1;
        }
        self.m.set_oam_next_ptr(idx as u16);
    }

    // ---------------------------------------------------------- file

    /// `FileSelectMenu`: `kFileSelectMenuFuncs[menu_index]`.
    pub(crate) fn file_select_menu(&mut self) {
        match self.m.menu_index() {
            0 => self.file_select_menu_0_fade_out_config_gfx(),
            1 => self.file_select_menu_1_load_file_select_menu_bg2(),
            2 => self.file_select_menu_2_init_main(),
            3 => self.file_select_menu_3_fade_in_to_main(),
            4 => self.file_select_menu_4_main(),
            31 => self.file_select_menu_31_turn_samus_helmet(),
            32 => self.file_select_menu_32_fade_out_to_options(),
            _ => self.hit_unported("FileSelectMenu (copy/erase file, exit)"),
        }
    }

    /// 0x81944E
    pub(crate) fn file_select_menu_0_fade_out_config_gfx(&mut self) {
        self.handle_fade_out();
        if self.m.reg_inidisp() & 0xF != 0 {
            return;
        }
        self.screen_off();
        self.queue_sfx3_max6(1);
        self.disable_hdma_objects();
        self.wait_until_end_of_vblank_and_clear_hdma();
        self.m.set_menu_index(self.m.menu_index().wrapping_add(1));
        self.map_vram_for_menu();
        self.load_initial_menu_tiles();
        for set in [
            Game::set_reg_bg1hofs_,
            Game::set_reg_bg2hofs_,
            Game::set_reg_bg3hofs_,
            Game::set_reg_bg1vofs_,
            Game::set_reg_bg2vofs_,
            Game::set_reg_bg3vofs_,
        ] {
            set(self, 0);
        }
        self.load_file_select_palettes();
    }

    pub(crate) fn set_reg_bg1hofs_(&mut self, v: u16) {
        self.m.set_reg_bg1hofs(v)
    }
    pub(crate) fn set_reg_bg2hofs_(&mut self, v: u16) {
        self.m.set_reg_bg2hofs(v)
    }
    pub(crate) fn set_reg_bg3hofs_(&mut self, v: u16) {
        self.m.set_reg_bg3hofs(v)
    }
    pub(crate) fn set_reg_bg1vofs_(&mut self, v: u16) {
        self.m.set_reg_bg1vofs(v)
    }
    pub(crate) fn set_reg_bg2vofs_(&mut self, v: u16) {
        self.m.set_reg_bg2vofs(v)
    }
    pub(crate) fn set_reg_bg3vofs_(&mut self, v: u16) {
        self.m.set_reg_bg3vofs(v)
    }

    /// 0x819486
    pub(crate) fn load_file_select_palettes(&mut self) {
        for i in 0..256 {
            self.m.set_palette_buffer(i, self.rom_u16(MENU_PALETTES + 2 * i as u32));
        }
    }

    /// 0x818DDB
    pub(crate) fn load_initial_menu_tiles(&mut self) {
        for (vram_hi, src, size) in
            [(0x00, 0x8E_8000, 0x5600), (0x30, 0xB6_8000, 0x2000), (0x60, 0xB6_C000, 0x2000), (0x40, 0x8E_D600, 0x0600)]
        {
            self.write_reg(VMADDL, 0);
            self.write_reg(VMADDH, vram_hi);
            self.write_reg(VMAIN, 0x80);
            self.setup_dma_transfer(1, 1, 0x18, src, size);
            self.write_reg(MDMAEN, 2);
        }
    }

    /// 0x818DBA
    pub(crate) fn map_vram_for_menu(&mut self) {
        self.m.set_reg_ts(0);
        self.m.set_reg_obsel(3);
        self.m.set_reg_bg1sc(81);
        self.m.set_reg_bg2sc(88);
        self.m.set_reg_bg3sc(92);
        self.m.set_reg_bg12nba(0);
        self.m.set_reg_bg34nba(4);
        self.m.set_reg_tm(19);
    }

    /// 0x819E93
    pub(crate) fn file_select_menu_1_load_file_select_menu_bg2(&mut self) {
        for i in (0..1024u32).rev() {
            let v = self.rom_u16(ZEBES_AND_STARS_TILEMAP + 2 * i);
            self.set_ram_u16(MENU_TILEMAP + 2 * i, v);
        }
        let dst = ((self.m.reg_bg2sc() & 0xFC) as u16) << 8;
        self.queue_vram_write(2048, 0x7E_0000 | MENU_TILEMAP, dst);
        self.m.set_menu_index(self.m.menu_index().wrapping_add(1));
        self.m.set_eproj_enable_flag(1);
        self.m.set_eproj_id(0, 0);
    }

    /// 0x81A087
    pub(crate) fn draw_file_selection_health(&mut self, a: u16, k: u16) {
        let attr = self.ram_u16(ENEMY0_PALETTE_INDEX);
        if a != 0 {
            self.file_select_clear_rest_of_menu_tilemap_row(k);
            self.load_menu_tilemap(k.wrapping_add(64), addr_kMenuTilemap_NoData);
        } else {
            self.load_menu_tilemap(k, addr_kMenuTilemap_Energy);
            let health = self.m.samus_health();
            let (mut n, q) = (health / 100, health % 100);
            let mut mh = (self.m.samus_max_health() / 100) as i32;
            let mut m = 7;
            let mut v3 = k.wrapping_add(8).wrapping_add(64);
            loop {
                mh -= 1;
                if mh < 0 {
                    break;
                }
                let mut v4 = 153;
                if n != 0 {
                    n -= 1;
                    v4 = 152;
                }
                self.set_menu_tile(v3, attr | v4);
                v3 = v3.wrapping_add(2);
                m -= 1;
                if m == 0 {
                    v3 = v3.wrapping_sub(78);
                    m = 8;
                }
            }
            let (tens, ones) = (q / 10, q % 10);
            self.set_ram_u16(0x3000 + 2 * 802 + k as u32, attr | (ones + 8288));
            self.set_ram_u16(0x3000 + 2 * 801 + k as u32, attr | (tens + 8288));
        }
    }

    /// 0x81A14E
    pub(crate) fn draw_file_selection_time(&mut self, a: u16, k: u16) {
        if a == 0 {
            let attr = self.ram_u16(ENEMY0_PALETTE_INDEX);
            let h = self.m.game_time_hours();
            self.set_ram_u16(0x3000 + 2 * 769 + k as u32, attr | (h % 10 + 8288));
            self.set_ram_u16(0x3000 + 2 * 768 + k as u32, attr | (h / 10 + 8288));
            self.load_menu_tilemap(k.wrapping_add(4), addr_word_81B4A8);
            let mi = self.m.game_time_minutes();
            self.set_ram_u16(0x3000 + 2 * 772 + k as u32, attr | (mi % 10 + 8288));
            self.set_ram_u16(0x3000 + 2 * 771 + k as u32, attr | (mi / 10 + 8288));
        }
    }

    /// 0x81B3C5
    pub(crate) fn file_select_clear_rest_of_menu_tilemap_row(&mut self, mut v0: u16) {
        let mut n = 32 - ((v0 & 0x3F) >> 1);
        loop {
            self.set_menu_tile(v0, 15);
            v0 = v0.wrapping_add(2);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
    }

    /// One slot (A/B/C) of the file screen.
    pub(crate) fn file_select_slot(
        &mut self,
        slot: u16,
        name_k: u16,
        name: u16,
        health_k: u16,
        time_k: u16,
        label_k: u16,
    ) {
        self.set_ram_u16(ENEMY0_PALETTE_INDEX, 0);
        self.load_menu_tilemap(name_k, name);
        let c = self.load_from_sram(slot) as u16;
        let ns = (self.m.nonempty_save_slots() >> 1) | (c << 15);
        self.m.set_nonempty_save_slots(ns);
        self.draw_file_selection_health(ns & 0x8000, health_k);
        self.draw_file_selection_time(ns & 0x8000, time_k);
        self.load_menu_tilemap(label_k, addr_kMenuTilemap_TIME);
    }

    /// 0x819EF3
    pub(crate) fn file_select_menu_16(&mut self) {
        let mut i: i32 = 2046;
        while i >= 0 {
            self.set_menu_tile(i as u16, 15);
            i -= 2;
        }
        self.m.set_nonempty_save_slots(0xFFFF);
        self.set_ram_u16(ENEMY0_PALETTE_INDEX, 0);
        self.load_menu_tilemap(0x56, addr_kMenuTilemap_SamusData);
        self.file_select_slot(0, 0x146, addr_kMenuTilemap_SamusA, 0x15C, 0x1B4, 0x176);
        self.file_select_slot(1, 0x286, addr_kMenuTilemap_SamusB, 0x29C, 0x2F4, 0x2B6);
        self.file_select_slot(2, 0x3C6, addr_kMenuTilemap_SamusC, 0x3DC, 0x434, 0x3F6);
        let ns = (!self.m.nonempty_save_slots()).swap_bytes() >> 5;
        self.m.set_nonempty_save_slots(ns);
        if ns != 0 {
            self.set_ram_u16(ENEMY0_PALETTE_INDEX, 0);
            self.load_menu_tilemap(0x508, addr_kMenuTilemap_DataCopy);
            self.set_ram_u16(ENEMY0_PALETTE_INDEX, 0);
            self.load_menu_tilemap(0x5C8, addr_kMenuTilemap_DataClear);
        }
        self.set_ram_u16(ENEMY0_PALETTE_INDEX, 0);
        self.load_menu_tilemap(0x688, addr_kMenuTilemap_Exit);
        self.queue_transfer_of_menu_tilemap_to_vram_bg1();
        self.m.set_eproj_enable_flag(1);
        self.m.set_eproj_unk198f(0);
        self.m.set_eproj_index(0);
        self.m.set_eproj_init_param_1(0);
        self.m.set_eproj_unk1995(0);
        for i in [0, 1, 2, 3, 4, 5, 10, 6, 11] {
            self.m.set_eproj_id(i, 0);
        }
        for (i, v) in [(7, 100), (8, 100), (9, 100), (12, 47), (13, 87), (14, 127)] {
            self.m.set_eproj_id(i, v);
        }
        self.m.set_screen_fade_delay(1);
        self.m.set_screen_fade_counter(1);
        self.screen_on();
        self.m.set_menu_index(self.m.menu_index().wrapping_add(1));
        for i in [15, 16, 17] {
            self.m.set_eproj_id(i, 0);
        }
    }

    /// 0x819ED6
    pub(crate) fn file_select_menu_2_init_main(&mut self) {
        let s = self.m.sram_save_slot_selected();
        let v0 = if (s as i16) < 0
            || (s.wrapping_sub(3) as i16) >= 0
            || self.m.sram_save_slot_selected_complement() & s != 0
        {
            0
        } else {
            s
        };
        self.m.set_selected_save_slot(v0);
        self.file_select_menu_16();
    }

    /// 0x819DC3
    pub(crate) fn draw_file_select_samus_helmets(&mut self) {
        self.m.set_eproj_index(0);
        self.draw_file_select_slot_samus_helmet(4);
        self.m.set_eproj_init_param_1(0);
        self.draw_file_select_slot_samus_helmet(6);
        self.m.set_eproj_unk1995(0);
        self.draw_file_select_slot_samus_helmet(8);
    }

    /// 0x819DE4 — `k` is a byte offset from `eproj_enable_flag`.
    pub(crate) fn draw_file_select_slot_samus_helmet(&mut self, k: u16) {
        const SPRITEMAPS: [u16; 9] = [0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x33, 0x33];
        let ctr = vars::EPROJ_ENABLE_FLAG.addr + k as u32;
        let v1 = self.ram_u16(ctr);
        let v3 = (k >> 1) as usize;
        if v1 != 0 {
            let v2 = v1 - 1;
            self.set_ram_u16(ctr, v2);
            if v2 == 0 {
                self.set_ram_u16(ctr, 8);
                let id = self.m.eproj_id(v3);
                let mut v4 = id.wrapping_add(1);
                if (id.wrapping_sub(7) as i16) >= 0 {
                    self.set_ram_u16(ctr, 0);
                    v4 = 7;
                }
                self.m.set_eproj_id(v3, v4);
            }
        }
        let frame = SPRITEMAPS[(self.m.eproj_id(v3) as usize).min(8)];
        let (x, y) = (self.m.eproj_id(v3 + 5), self.m.eproj_id(v3 + 10));
        self.draw_menu_spritemap(frame, x, y, 3584);
    }

    pub(crate) fn set_missile_xy_for_slot(&mut self) {
        let v = (2 * self.m.selected_save_slot() as usize) & 0x7FFF;
        self.m.set_eproj_id(10, MENU_SELECTION_MISSILE_XY.get(v).copied().unwrap_or(0));
        self.m.set_eproj_id(5, MENU_SELECTION_MISSILE_XY.get(v + 1).copied().unwrap_or(0));
    }

    /// 0x81A058
    pub(crate) fn file_select_menu_3_fade_in_to_main(&mut self) {
        self.draw_file_select_samus_helmets();
        self.set_missile_xy_for_slot();
        self.draw_menu_selection_missile();
        self.draw_border_around_samus_data();
        self.handle_fade_in();
        if self.m.reg_inidisp() & 0xF == 15 {
            self.m.set_menu_index(self.m.menu_index().wrapping_add(1));
        }
    }

    /// 0x81A1C2
    pub(crate) fn file_select_menu_4_main(&mut self) {
        self.draw_border_around_samus_data();
        self.draw_menu_selection_missile();
        self.draw_file_select_slot_samus_helmet(4);
        self.draw_file_select_slot_samus_helmet(6);
        self.draw_file_select_slot_samus_helmet(8);
        let newk = self.m.joypad1_newkeys();
        let slot = self.m.selected_save_slot();
        if newk & (BUTTON_START | BUTTON_A) == 0 {
            if newk & BUTTON_UP != 0 {
                let v1 = if self.m.nonempty_save_slots() != 0 {
                    if (slot.wrapping_sub(1) as i16) < 0 { 5 } else { slot - 1 }
                } else if (slot.wrapping_sub(1) as i16) >= 0 {
                    if (slot.wrapping_sub(5) as i16) >= 0 { 2 } else { slot - 1 }
                } else {
                    5
                };
                self.m.set_selected_save_slot(v1);
                self.queue_sfx1_max6(0x37);
            } else if newk & BUTTON_DOWN != 0 {
                let v2 = if self.m.nonempty_save_slots() != 0 {
                    if (slot.wrapping_sub(5) as i16) >= 0 { 0 } else { slot + 1 }
                } else if (slot.wrapping_sub(2) as i16) >= 0 {
                    if (slot.wrapping_sub(5) as i16) < 0 { 5 } else { 0 }
                } else {
                    slot + 1
                };
                self.m.set_selected_save_slot(v2);
                self.queue_sfx1_max6(0x37);
            } else if newk & BUTTON_B != 0 {
                self.queue_sfx1_max6(0x37);
                self.m.set_menu_index(33);
                self.queue_sfx1_max6(0x37);
            }
            self.set_missile_xy_for_slot();
            return;
        }
        if (slot.wrapping_sub(3) as i16) < 0 {
            self.queue_sfx1_max6(0x2A);
            self.m.set_menu_index(self.m.menu_index().wrapping_add(27));
            self.set_ram_u16(vars::EPROJ_ENABLE_FLAG.addr + 2 * (slot as u32 + 2), 1);
            self.set_sram_u16(0x1FEC, slot);
            self.set_sram_u16(0x1FEE, !slot);
            if self.load_from_sram(slot) != 0 {
                self.new_save_file();
                self.m.set_has_area_map(0);
            } else {
                self.load_mirror_of_explored_map_tiles();
            }
            self.set_missile_xy_for_slot();
            return;
        }
        self.hit_unported("FileSelectMenu_4_Main: copy/erase/exit");
    }

    /// 0x80858C
    pub(crate) fn load_mirror_of_explored_map_tiles(&mut self) {
        let area = self.m.area_index();
        let mut v1 = area.swap_bytes();
        let mut v2: u16 = 0;
        loop {
            let w = self.ram_u16(vars::EXPLORED_MAP_TILES_SAVED.addr + (v1 & !1) as u32);
            self.set_ram_u16(vars::MAP_TILES_EXPLORED.addr + v2 as u32, w);
            v1 = v1.wrapping_add(2);
            v2 += 2;
            if (v2.wrapping_sub(256) as i16) >= 0 {
                break;
            }
        }
        let b = self.ram_u8(vars::MAP_STATION_BYTE_ARRAY.addr + area as u32);
        self.m.set_has_area_map(b as u16);
    }

    /// 0x81B2CB
    pub(crate) fn new_save_file(&mut self) {
        let m = &mut self.m;
        m.set_samus_max_health(99);
        m.set_samus_health(99);
        for set in [
            sm_types::Memory::set_samus_max_missiles,
            sm_types::Memory::set_samus_missiles,
            sm_types::Memory::set_samus_max_super_missiles,
            sm_types::Memory::set_samus_super_missiles,
            sm_types::Memory::set_samus_max_power_bombs,
            sm_types::Memory::set_samus_power_bombs,
            sm_types::Memory::set_hud_item_index,
            sm_types::Memory::set_collected_beams,
            sm_types::Memory::set_equipped_beams,
            sm_types::Memory::set_collected_items,
            sm_types::Memory::set_equipped_items,
            sm_types::Memory::set_reserve_health_mode,
            sm_types::Memory::set_samus_max_reserve_health,
            sm_types::Memory::set_samus_reserve_health,
            sm_types::Memory::set_samus_reserve_missiles,
            sm_types::Memory::set_game_time_frames,
            sm_types::Memory::set_game_time_seconds,
            sm_types::Memory::set_game_time_minutes,
            sm_types::Memory::set_game_time_hours,
            sm_types::Memory::set_japanese_text_flag,
            sm_types::Memory::set_moonwalk_flag,
            sm_types::Memory::set_hud_auto_cancel_flag,
        ] {
            set(m, 0);
        }
        m.set_button_config_up(0x0800);
        m.set_button_config_down(0x0400);
        m.set_button_config_left(0x0200);
        m.set_button_config_right(0x0100);
        m.set_button_config_jump_a(0x0080);
        m.set_button_config_run_b(0x8000);
        m.set_button_config_shoot_x(0x0040);
        m.set_button_config_itemcancel_y(0x4000);
        m.set_button_config_itemswitch(0x2000);
        m.set_button_config_aim_up_r(0x0010);
        m.set_button_config_aim_down_l(0x0020);
        m.set_debug_flag(1);
        m.set_unused_word_7e09e8(1);
        let mut v0: u32 = 0;
        while v0 < 8 {
            self.set_ram_u16(vars::ROOM_CHOZO_BITS.addr + v0, 0);
            self.set_ram_u16(vars::ITEM_BIT_ARRAY.addr + v0, 0);
            self.set_ram_u16(vars::OPENED_DOOR_BIT_ARRAY.addr + v0, 0);
            self.m.set_unused_word_7ed8f0((v0 >> 1) as usize, 0);
            self.set_ram_u16(vars::MAP_STATION_BYTE_ARRAY.addr + v0, 0);
            self.set_ram_u16(vars::USED_SAVE_STATIONS_AND_ELEVATORS.addr + v0, 0);
            self.set_ram_u16(vars::USED_SAVE_STATIONS_AND_ELEVATORS.addr + v0 + 8, 0);
            v0 += 2;
        }
        while v0 < 64 {
            self.set_ram_u16(vars::ROOM_CHOZO_BITS.addr + v0, 0);
            self.set_ram_u16(vars::ITEM_BIT_ARRAY.addr + v0, 0);
            self.set_ram_u16(vars::OPENED_DOOR_BIT_ARRAY.addr + v0, 0);
            v0 += 2;
        }
        for i in 0..896 {
            self.m.set_explored_map_tiles_saved(i, 0);
        }
    }

    /// 0x819D77
    pub(crate) fn file_select_menu_31_turn_samus_helmet(&mut self) {
        self.draw_menu_selection_missile();
        self.draw_border_around_samus_data();
        self.draw_file_select_slot_samus_helmet(4);
        self.draw_file_select_slot_samus_helmet(6);
        self.draw_file_select_slot_samus_helmet(8);
        if self.m.joypad1_newkeys() & (BUTTON_START | BUTTON_A) != 0
            || (self.m.eproj_id(2) == 7 && self.m.eproj_index() == 0)
            || (self.m.eproj_id(3) == 7 && self.m.eproj_init_param_1() == 0)
            || (self.m.eproj_id(4) == 7 && self.m.eproj_unk1995() == 0)
        {
            self.m.set_menu_index(self.m.menu_index().wrapping_add(1));
        }
    }

    /// 0x8194A3
    pub(crate) fn file_select_menu_32_fade_out_to_options(&mut self) {
        self.draw_menu_selection_missile();
        self.draw_border_around_samus_data();
        self.draw_file_select_samus_helmets();
        self.handle_fade_out();
        if self.m.reg_inidisp() & 0xF == 0 {
            self.m.set_game_state(2);
            self.m.set_menu_index(0);
            for i in (0..48).step_by(2) {
                self.set_ram_u16(vars::EPROJ_ENABLE_FLAG.addr + i, 0);
            }
        }
    }
}
