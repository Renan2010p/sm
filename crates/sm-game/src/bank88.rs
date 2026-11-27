//! Bank $88 — HDMA objects and layer effects (`sm_88.c`).
//!
//! An HDMA object is a program in ROM that, every frame, picks the table an
//! HDMA channel will use (gradients, waves, power bomb windows...).

use snes_hw::regs::*;

use crate::Game;
use crate::consts::*;

impl Game {
    /// 0x8884B9
    pub(crate) fn hdma_object_handler(&mut self) {
        self.handle_music_queue();
        if self.m.time_is_frozen_flag() == 0 && self.m.power_bomb_explosion_status() & 0x4000 != 0 {
            self.hit_unported("HdmaObjectHandler: power bomb explosion (SpawnHdmaObject)");
            return;
        }
        self.m.set_fx_layer_blending_config_c(self.m.fx_layer_blending_config_a());
        if self.m.hdma_objects_enable_flag() & 0x8000 != 0 {
            self.m.set_reg_hdmaen(0);
            let mut i = 0u16;
            loop {
                self.m.set_hdma_object_index(i);
                let bits = self.m.hdma_object_channels_bitmask((i >> 1) as usize) as u8;
                if bits != 0 {
                    self.m.set_reg_hdmaen(self.m.reg_hdmaen() | bits);
                    self.hdmaobj_instruction_handler(i as u8);
                    i = self.m.hdma_object_index();
                }
                i += 2;
                if i == 12 || self.unported.is_some() {
                    break;
                }
            }
            self.layer_blending_handler();
        }
    }

    /// 0x888288
    pub(crate) fn enable_hdma_objects(&mut self) {
        self.m.set_hdma_objects_enable_flag(self.m.hdma_objects_enable_flag() | 0x8000);
    }

    /// 0x888293
    pub(crate) fn disable_hdma_objects(&mut self) {
        self.m.set_hdma_objects_enable_flag(self.m.hdma_objects_enable_flag() & !0x8000);
    }

    /// 0x88829E (the wait for the end of vblank was removed in C: we run per frame).
    pub(crate) fn wait_until_end_of_vblank_and_clear_hdma(&mut self) {
        self.write_reg(MDMAEN, 0);
        self.write_reg(HDMAEN, 0);
        self.m.set_reg_hdmaen(0);
        for i in 0..6 {
            self.m.set_hdma_object_channels_bitmask(i, 0);
        }
    }

    /// 0x888000
    pub(crate) fn layer_blending_handler(&mut self) {
        let c = self.m.fx_layer_blending_config_c();
        if c as u8 != 0 || c & 0xF000 != 0 {
            self.hit_unported("LayerBlendingHandler (blending active)");
        }
    }

    /// 0x888435 — `args` = [dmap, bbad, instruction list (16-bit)].
    pub(crate) fn spawn_hdma_object(&mut self, db: u8, dmap_bbad: u16, instrs: u16) -> u16 {
        let (mut r18, mut r20): (u16, u16) = (1024, 32);
        let mut v3: u16 = 0;
        loop {
            if self.m.hdma_object_channels_bitmask((v3 >> 1) as usize) == 0 {
                return self.spawn_hdma_object_inner(v3, dmap_bbad, instrs, r18, r20, (db as u16) << 8);
            }
            let carry = r18 >> 15 != 0;
            r18 = r18.wrapping_mul(2);
            if carry {
                return 0xFFFF;
            }
            r20 += 16;
            v3 += 2;
            if v3 == 12 {
                return 0xFFFF;
            }
        }
    }

    /// 0x888477
    pub(crate) fn spawn_hdma_object_inner(
        &mut self,
        k: u16,
        dmap_bbad: u16,
        instrs: u16,
        r18: u16,
        r20: u16,
        r24: u16,
    ) -> u16 {
        let i = (k >> 1) as usize;
        self.m.set_hdma_object_pre_instructions(i, fnnullsub_293 as u16);
        self.m.set_hdma_object_pre_instruction_bank(i, 0x88);
        self.m.set_hdma_object_instruction_list_pointers(i, instrs);
        self.m.set_hdma_object_instruction_timers(i, 1);
        self.m.set_hdma_object_timers(i, 0);
        self.m.set_hdma_object_a(i, 0);
        self.m.set_hdma_object_b(i, 0);
        self.m.set_hdma_object_c(i, 0);
        self.m.set_hdma_object_d(i, 0);
        self.m.set_hdma_object_channels_bitmask(i, r18.swap_bytes());
        self.m.set_hdma_object_bank_slot(i, r24 | r20);
        self.write_reg_word(r20 + DMAP0, dmap_bbad);
        k
    }

    /// 0x88EB58
    pub(crate) fn spawn_title_screen_gradient_objs(&mut self) {
        self.spawn_hdma_object(0x88, 0x3200, 0xEB73);
        self.spawn_hdma_object(0x88, 0x3100, 0xEB85);
    }

    /// Bank of the instructions of object `k` (high byte of `hdma_object_bank_slot`).
    pub(crate) fn hdmaobj_bank(&self, k: u8) -> u32 {
        (self.m.hdma_object_bank_slot((k >> 1) as usize) >> 8) as u32
    }

    /// 0x88851C
    pub(crate) fn hdmaobj_instruction_handler(&mut self, k: u8) {
        let kh = (k >> 1) as usize;
        let pre =
            (self.m.hdma_object_pre_instruction_bank(kh) as u32) << 16 | self.m.hdma_object_pre_instructions(kh) as u32;
        self.call_hdmaobj_pre_instr(pre, k as u16);
        let t = self.m.hdma_object_instruction_timers(kh);
        self.m.set_hdma_object_instruction_timers(kh, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let bank = self.hdmaobj_bank(k) << 16;
        let mut p = self.m.hdma_object_instruction_list_pointers(kh);
        loop {
            let w = self.rom_u16(bank | p as u32);
            if w & 0x8000 == 0 {
                break;
            }
            match self.call_hdmaobj_instr(w as u32 | 0x88_0000, k as u16, p.wrapping_add(2)) {
                Some(np) => p = np,
                None => return,
            }
            if self.unported.is_some() {
                return;
            }
        }
        self.m.set_hdma_object_instruction_timers(kh, self.rom_u16(bank | p as u32));
        self.m.set_hdma_object_table_pointers(kh, self.rom_u16(bank | p.wrapping_add(2) as u32));
        self.m.set_hdma_object_instruction_list_pointers(kh, p.wrapping_add(4));
    }

    /// `CallHdmaobjInstr`: returns the next pointer (offset within the bank) or
    /// `None` to stop for this frame.
    pub(crate) fn call_hdmaobj_instr(&mut self, ea: u32, k: u16, j: u16) -> Option<u16> {
        let bank = self.hdmaobj_bank(k as u8) << 16;
        match ea {
            fnHdmaobjInsr_ConfigTitleSequenceGradientHDMA => {
                self.m.set_reg_cgwsel(0);
                self.configure_title_sequence_gradient_hdma();
                Some(j)
            }
            fnHdmaobjInstr_SetHdmaTableBank => {
                let slot = self.m.hdma_object_bank_slot((k >> 1) as usize) as u8 as u16;
                let v = self.rom_u8(bank | j as u32);
                self.write_reg(slot + A1B0, v);
                Some(j.wrapping_add(1))
            }
            fnHdmaobjInstr_SetPreInstr => {
                self.m.set_hdma_object_pre_instructions((k >> 1) as usize, self.rom_u16(bank | j as u32));
                // Writes only the low byte of the bank word (like the C code).
                let addr = sm_types::vars::HDMA_OBJECT_PRE_INSTRUCTION_BANK.addr + k as u32;
                let b = self.rom_u8(bank | j.wrapping_add(2) as u32);
                self.set_ram_u8(addr, b);
                Some(j.wrapping_add(3))
            }
            fnHdmaobjInstr_Delete => {
                self.m.set_hdma_object_channels_bitmask((k >> 1) as usize, 0);
                None
            }
            fnHdmaobjInstr_Sleep => {
                self.m.set_hdma_object_instruction_list_pointers((k >> 1) as usize, j.wrapping_sub(2));
                None
            }
            _ => {
                self.hit_unported_at("CallHdmaobjInstr", ea);
                None
            }
        }
    }

    /// `CallHdmaobjPreInstr` (24-bit address).
    pub(crate) fn call_hdmaobj_pre_instr(&mut self, ea: u32, _k: u16) {
        match ea {
            fnnullsub_293 => {}
            fnHdmaobjPreInstr_Backdrop_TitleSequenceGradient => {
                self.configure_title_sequence_gradient_hdma();
                self.title_gradient_advance_if_opening();
            }
            fnHdmaobjPreInstr_ColorMathControlB_TitleGradient => self.title_gradient_advance_if_opening(),
            fnHdmaobjPreInstr_IntroCutsceneCrossfade => {
                // 0x88EC1D
                if self.m.eproj_x_pos(0) == 1 {
                    let i = (self.m.hdma_object_index() >> 1) as usize;
                    let p = self.m.hdma_object_instruction_list_pointers(i);
                    self.m.set_hdma_object_instruction_list_pointers(i, p.wrapping_add(2));
                    self.m.set_hdma_object_instruction_timers(i, 1);
                }
            }
            _ => self.hit_unported_at("CallHdmaobjPreInstr", ea),
        }
    }

    pub(crate) fn title_gradient_advance_if_opening(&mut self) {
        if self.m.cinematic_function() == fnCinematicFunctionOpening as u16 {
            let i = (self.m.hdma_object_index() >> 1) as usize;
            let p = self.m.hdma_object_instruction_list_pointers(i);
            self.m.set_hdma_object_instruction_list_pointers(i, p.wrapping_add(2));
            self.m.set_hdma_object_instruction_timers(i, 1);
        }
    }
}
