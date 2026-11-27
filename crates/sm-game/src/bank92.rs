//! Bank $92 — Samus tile animation (`sm_92.c`) and drawing her spritemap.

use sm_types::vars;

use crate::Game;

const SAMUS_ANIMATION_DEFINITION_PTRS: u32 = 0x92_D94E;
const SAMUS_TILE_DEFS_TOP_HALF: u32 = 0x92_D91E;
const SAMUS_TILE_DEFS_BOTTOM_HALF: u32 = 0x92_D938;
/// `kSamusSpritemapTable`
const SAMUS_SPRITEMAP_TABLE: u32 = 0x92_808D;

impl Game {
    /// 0x928000 — picks the Samus tiles that the NMI will copy to VRAM.
    pub(crate) fn set_samus_tiles_defs_for_cur_anim(&mut self) {
        let base = self.rom_u16(SAMUS_ANIMATION_DEFINITION_PTRS + 2 * self.m.samus_pose() as u32);
        let ad = 0x92_0000 | (4 * self.m.samus_anim_frame()).wrapping_add(base) as u32;
        let (top_idx, top_pos, bot_idx, bot_pos) =
            (self.rom_u8(ad), self.rom_u8(ad + 1), self.rom_u8(ad + 2), self.rom_u8(ad + 3));
        let top = (7 * top_pos as u16).wrapping_add(self.rom_u16(SAMUS_TILE_DEFS_TOP_HALF + 2 * top_idx as u32));
        self.m.set_nmi_copy_samus_top_half_src(top);
        let h = self.m.nmi_copy_samus_halves();
        self.m.set_nmi_copy_samus_halves((h & 0xFF00) | 1);
        if bot_idx != 255 {
            let bot = (7 * bot_pos as u16).wrapping_add(self.rom_u16(SAMUS_TILE_DEFS_BOTTOM_HALF + 2 * bot_idx as u32));
            self.m.set_nmi_copy_samus_bottom_half_src(bot);
            let h = self.m.nmi_copy_samus_halves();
            self.m.set_nmi_copy_samus_halves((h & 0x00FF) | 0x100);
        }
    }

    /// 0x8189AE
    pub(crate) fn draw_samus_spritemap(&mut self, a: u16, x_pos: u16, y_pos: u16) {
        let ptr = self.rom_u16(SAMUS_SPRITEMAP_TABLE + 2 * a as u32);
        if ptr == 0 {
            return;
        }
        let mut pp = 0x92_0000 | ptr as u32;
        let mut idx = self.m.oam_next_ptr() as u32;
        let mut n = self.rom_u16(pp);
        pp += 2;
        while n != 0 {
            let w0 = self.rom_u16(pp);
            let x = x_pos.wrapping_add(w0);
            let e = vars::OAM_ENT_ADDR + idx;
            self.set_ram_u8(e, x as u8);
            let bits = (((x & 0x100) >> 8) | (((w0 as i16) < 0) as u16 * 2)) << (2 * ((idx >> 2) & 7));
            let ei = (idx >> 5) as usize;
            self.m.set_oam_ext(ei, self.m.oam_ext(ei) | bits);
            self.set_ram_u8(e + 1, (y_pos as u8).wrapping_add(self.rom_u8(pp + 2)));
            self.set_ram_u16(e + 2, self.rom_u16(pp + 3));
            pp += 5;
            idx = (idx + 4) & 0x1FF;
            n -= 1;
        }
        self.m.set_oam_next_ptr(idx as u16);
    }
}
