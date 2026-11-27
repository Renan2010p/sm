//! Bank $93 — projectile data and instructions (`sm_93.c`).

use sm_types::vars;

use crate::Game;
use crate::consts::*;

const PROJECTILE_DATA_NON_BEAMS: u32 = 0x93_83F1;
const PROJECTILE_DATA_CHARGED_BEAMS: u32 = 0x93_83D9;
const PROJECTILE_DATA_UNCHARGED_BEAMS: u32 = 0x93_83C1;
/// `g_stru_938679` / `g_stru_938691`: { damages (u32), instr_ptr }.
const PROJ_EXPLOSION_SMALL: u32 = 0x93_8679;
const PROJ_EXPLOSION_SUPER: u32 = 0x93_8691;

impl Game {
    /// 0x938000
    pub(crate) fn initialize_projectile(&mut self, k: u16) {
        let v1 = (k >> 1) as usize;
        let dir = (self.m.projectile_dir(v1) & 0xF) as u32;
        let t = self.m.projectile_type(v1);
        let v3 = if t & 0xF00 != 0 {
            self.rom_u16(PROJECTILE_DATA_NON_BEAMS + 2 * ((t >> 8) & 0xF) as u32)
        } else if t & 0x10 != 0 {
            self.rom_u16(PROJECTILE_DATA_CHARGED_BEAMS + 2 * (t & 0xF) as u32)
        } else {
            self.rom_u16(PROJECTILE_DATA_UNCHARGED_BEAMS + 2 * (t & 0xF) as u32)
        };
        let pd = 0x93_0000 | v3 as u32;
        let damage = self.rom_u16(pd);
        if (damage as i16) < 0 {
            self.hit_unported("InvalidInterrupt_Crash (invalid projectile damage)");
            return;
        }
        self.m.set_projectile_damage(v1, damage);
        let v7 = self.rom_u16(pd + 2 + 2 * dir);
        self.m.set_projectile_bomb_instruction_ptr(v1, v7);
        self.m.set_projectile_x_radius(v1, self.rom_u8(0x93_0000 | v7.wrapping_add(4) as u32) as u16);
        self.m.set_projectile_y_radius(v1, self.rom_u8(0x93_0000 | v7.wrapping_add(5) as u32) as u16);
        self.m.set_projectile_bomb_instruction_timers(v1, 1);
    }

    /// 0x9381E9 — `ProjectileInstr` { timer, spritemap, x_radius, y_radius, field_6 }.
    pub(crate) fn run_projectile_instructions(&mut self) {
        let v0 = self.m.projectile_index();
        let v1 = (v0 >> 1) as usize;
        let t = self.m.projectile_bomb_instruction_timers(v1);
        self.m.set_projectile_bomb_instruction_timers(v1, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut v3 = self.m.projectile_bomb_instruction_ptr(v1);
        loop {
            let timer = self.rom_u16(0x93_0000 | v3 as u32);
            if timer & 0x8000 == 0 {
                break;
            }
            let ea = timer as u32 | 0x93_0000;
            v3 = match ea {
                fnProj93Instr_Goto => self.rom_u16(0x93_0000 | v3.wrapping_add(2) as u32),
                fnProj93Instr_Delete => {
                    self.clear_projectile(v0);
                    0
                }
                _ => {
                    self.hit_unported_at("CallProj93Instr", ea);
                    0
                }
            };
            if v3 == 0 {
                return;
            }
        }
        let p = 0x93_0000 | v3 as u32;
        self.m.set_projectile_bomb_instruction_timers(v1, self.rom_u16(p));
        self.m.set_projectile_spritemap_pointers(v1, self.rom_u16(p + 2));
        self.m.set_projectile_x_radius(v1, self.rom_u8(p + 4) as u16);
        self.m.set_projectile_y_radius(v1, self.rom_u8(p + 5) as u16);
        self.m.set_projectile_bomb_instruction_ptr(v1, v3.wrapping_add(8));
    }

    /// 0x9381D1
    pub(crate) fn projectile_insts_get_value(&self, k: u16) -> u16 {
        let i = (k >> 1) as usize;
        let ip = self.m.projectile_bomb_instruction_ptr(i);
        let cur_timer = self.rom_u16(0x93_0000 | ip as u32);
        let delta: u16 =
            if self.m.projectile_bomb_instruction_timers(i) == 1 && (cur_timer as i16) >= 0 { 0 } else { 8 };
        self.rom_u16(0x93_0000 | ip.wrapping_sub(delta).wrapping_add(6) as u32)
    }

    /// 0x9380CF
    pub(crate) fn kill_projectile_inner(&mut self, k: u16) {
        let v1 = (k >> 1) as usize;
        let t = self.m.projectile_type(v1);
        if t & 0xF00 != 0 {
            if self.m.cinematic_function() == 0 {
                self.queue_sfx2_max6(7);
            }
            self.m.set_projectile_type(v1, (t & 0xF0FF) | 0x800);
            if t & 0x200 != 0 {
                // HIWORD(g_stru_938691.damages)
                self.m.set_projectile_bomb_instruction_ptr(v1, self.rom_u16(PROJ_EXPLOSION_SUPER + 2));
                self.m.set_earthquake_type(20);
                self.m.set_earthquake_timer(30);
            } else {
                // *(&g_stru_938679.instr_ptr + 1)
                self.m.set_projectile_bomb_instruction_ptr(v1, self.rom_u16(PROJ_EXPLOSION_SMALL + 6));
            }
            if (self.m.cooldown_timer().wrapping_sub(21) as i16) >= 0 {
                self.m.set_cooldown_timer(20);
            }
        } else {
            self.m.set_projectile_type(v1, (t & 0xF0FF) | 0x700);
            self.m.set_projectile_bomb_instruction_ptr(v1, self.rom_u16(PROJ_EXPLOSION_SMALL + 2));
            self.queue_sfx2_max6(0xC);
        }
        self.m.set_projectile_bomb_instruction_timers(v1, 1);
        self.m.set_projectile_damage(v1, 8);
    }

    /// 0x938254 — draws projectiles/explosions (flickering on alternate frames).
    pub(crate) fn draw_player_explosions2(&mut self) {
        let mut v0: u16 = 8;
        self.m.set_projectile_index(8);
        loop {
            let v1 = (v0 >> 1) as usize;
            let mut draw = self.m.projectile_bomb_instruction_ptr(v1) != 0;
            if draw {
                let t = self.m.projectile_type(v1);
                let fc = self.m.nmi_frame_counter_word();
                // kProjectileType_TypeMask = 0xF00
                if t & (0xF00 | 0x10) != 0 {
                    if ((t & 0xF00).wrapping_sub(768) as i16) >= 0 {
                        draw = false;
                    }
                } else if t & 0xC != 0 {
                    draw = if v0 & 2 != 0 { fc & 2 != 0 } else { fc & 2 == 0 };
                } else {
                    draw = if v0 & 2 != 0 { fc & 1 == 0 } else { fc & 1 != 0 };
                }
            }
            if draw {
                if self.m.ceres_status() & 0x8000 != 0 {
                    self.hit_unported("CalcExplosion_Mode7");
                    return;
                }
                let r20 = self.m.projectile_x_pos(v1).wrapping_sub(self.m.layer1_x_pos());
                let v3 = self.m.projectile_y_pos(v1).wrapping_sub(self.m.layer1_y_pos());
                if v3 & 0xFF00 == 0 && self.m.projectile_spritemap_pointers(v1) & 0x8000 != 0 {
                    let sp = 0x93_0000 | self.m.projectile_spritemap_pointers(v1) as u32;
                    self.draw_grapple_or_projectile_spritemap(sp, r20, v3);
                }
                v0 = self.m.projectile_index();
            }
            v0 = v0.wrapping_sub(2);
            self.m.set_projectile_index(v0);
            if v0 & 0x8000 != 0 {
                break;
            }
        }
        self.samus_draw_shinespark_crash_echo_projectiles();
        self.handle_projectile_trails();
    }

    /// 0x818A5F
    pub(crate) fn draw_grapple_or_projectile_spritemap(&mut self, mut pp: u32, x_r20: u16, y_r18: u16) {
        let mut idx = self.m.oam_next_ptr() as u32;
        let mut n = self.rom_u16(pp);
        pp += 2;
        while n != 0 {
            let w0 = self.rom_u16(pp);
            let x = x_r20.wrapping_add(w0);
            let e = vars::OAM_ENT_ADDR + idx;
            self.set_ram_u8(e, x as u8);
            let bits = (((x & 0x100) >> 8) | (((w0 as i16) < 0) as u16 * 2)) << (2 * ((idx >> 2) & 7));
            let ei = (idx >> 5) as usize;
            self.m.set_oam_ext(ei, self.m.oam_ext(ei) | bits);
            self.set_ram_u8(e + 1, (y_r18 as u8).wrapping_add(self.rom_u8(pp + 2)));
            self.set_ram_u16(e + 2, self.rom_u16(pp + 3));
            pp += 5;
            idx = (idx + 4) & 0x1FF;
            n -= 1;
        }
        self.m.set_oam_next_ptr(idx as u16);
    }
}
