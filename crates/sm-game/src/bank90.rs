//! Bank $90 — Samus: movement, weapons, beam (`sm_90.c`).

use crate::Game;
use crate::consts::*;

/// `kBeamTilePtrs` / `kBeamPalettePtrs`: per combination of equipped beams.
const BEAM_TILE_PTRS: u32 = 0x90_C3B1;
const BEAM_PALETTE_PTRS: u32 = 0x90_C3C9;

impl Game {
    /// 0x90AC8D — sends the current beam's tiles to VRAM and adjusts the palette.
    pub(crate) fn update_beam_tiles_and_palette(&mut self) {
        let v0 = 2 * (self.m.equipped_beams() & 0xFFF);
        let tiles = self.rom_u16(BEAM_TILE_PTRS + v0 as u32);
        self.queue_vram_write(256, 0x9A_0000 | tiles as u32, addr_unk_606300);
        self.write_beam_palette_y(v0);
    }

    /// 0x90ACCD
    pub(crate) fn write_beam_palette_y(&mut self, j: u16) {
        let r0 = self.rom_u16(BEAM_PALETTE_PTRS + j as u32);
        for i in 0..16u16 {
            let c = self.rom_u16(0x90_0000 | r0.wrapping_add(2 * i) as u32);
            self.m.set_palette_buffer(224 + i as usize, c);
        }
    }
}
