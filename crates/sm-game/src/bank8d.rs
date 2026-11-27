//! Bank $8D — palette effect objects ("palfx", `sm_8d.c`): small
//! programs in ROM that rewrite `palette_buffer` colors over time.

use crate::Game;
use crate::consts::*;

impl Game {
    /// 0x8DC4C2
    pub(crate) fn enable_palette_fx(&mut self) {
        let v = self.m.flag_for_palette_fx_objects();
        self.m.set_flag_for_palette_fx_objects(v | 0x8000);
    }

    /// 0x8DC4CD
    pub(crate) fn disable_palette_fx(&mut self) {
        let v = self.m.flag_for_palette_fx_objects();
        self.m.set_flag_for_palette_fx_objects(v & !0x8000);
    }

    /// 0x8DC4D8
    pub(crate) fn clear_palette_fx_objects(&mut self) {
        for i in 0..8 {
            self.m.set_palettefx_ids(i, 0);
        }
    }

    /// 0x8DC4E9
    pub(crate) fn spawn_palfx_object(&mut self, j: u16) {
        let mut v1: u16 = 14;
        while self.m.palettefx_ids((v1 >> 1) as usize) != 0 {
            v1 = v1.wrapping_sub(2);
            if v1 & 0x8000 != 0 {
                return;
            }
        }
        let i = (v1 >> 1) as usize;
        let def = 0x8D_0000 | j as u32; // PalFxDef { func, instrs }
        self.m.set_palettefx_ids(i, j);
        self.m.set_palettefx_color_indexes(i, 0);
        self.m.set_palettefx_pre_instr(i, fnPalPreInstr_nullsub_129 as u16);
        self.m.set_palettefx_instr_list_ptrs(i, self.rom_u16(def + 2));
        self.m.set_palettefx_instr_timers(i, 1);
        self.m.set_palettefx_timers(i, 0);
        let func = self.rom_u16(def) as u32 | 0x8D_0000;
        self.call_palfx_func(func, 0xFFFF, v1);
    }

    /// `CallPalfxFunc`
    pub(crate) fn call_palfx_func(&mut self, ea: u32, _k: u16, _j: u16) {
        match ea {
            fnnullsub_131 => {}
            fnPalInit_E1BC => {
                // 0x8DE204
                self.m.set_palettefx_pre_instr((_j >> 1) as usize, fnPalPreInstr_E1BC as u16);
            }
            _ => self.hit_unported_at("CallPalfxFunc", ea),
        }
    }

    /// `CallPalFxPreInstr`
    pub(crate) fn call_palfx_pre_instr(&mut self, ea: u32, _k: u16) {
        match ea {
            fnPalPreInstr_nullsub_129 => {}
            fnPalPreInstr_E1BC => {
                // 0x8DE20B
                if self.m.cinematic_function() == fnCinematicFunction_Intro_Page2 as u16 {
                    let i = (_k >> 1) as usize;
                    self.m.set_palettefx_instr_list_ptrs(i, addr_off_8DE192);
                    self.m.set_palettefx_instr_timers(i, 1);
                }
            }
            _ => self.hit_unported_at("CallPalFxPreInstr", ea),
        }
    }

    /// `CallPalInstr`: returns (k, j); j = 0 ends the list.
    pub(crate) fn call_pal_instr(&mut self, ea: u32, k: u16, j: u16) -> (u16, u16) {
        match ea {
            fnPalInstr_Wait => {
                let idx = (self.m.palettefx_index() >> 1) as usize;
                self.m.set_palettefx_instr_list_ptrs(idx, j.wrapping_add(4));
                (0, 0)
            }
            fnPalInstr_Delete => {
                self.m.set_palettefx_ids((k >> 1) as usize, 0);
                (k, 0)
            }
            fnPalInstr_Goto => (k, self.rom_u16(0x8D_0000 | j as u32)),
            fnPalInstr_SetColorIndex => {
                self.m.set_palettefx_color_indexes((k >> 1) as usize, self.rom_u16(0x8D_0000 | j as u32));
                (k, j.wrapping_add(2))
            }
            _ => {
                self.hit_unported_at("CallPalInstr", ea);
                (k, 0)
            }
        }
    }

    /// 0x8DC527
    pub(crate) fn palette_fx_handler(&mut self) {
        if self.m.flag_for_palette_fx_objects() & 0x8000 != 0 {
            let mut i: i32 = 14;
            while i >= 0 && self.unported.is_none() {
                self.m.set_palettefx_index(i as u16);
                if self.m.palettefx_ids((i >> 1) as usize) != 0 {
                    self.palfx_process_one(i as u16);
                    i = self.m.palettefx_index() as i32;
                }
                i -= 2;
            }
        }
    }

    /// 0x8DC54A
    pub(crate) fn palfx_process_one(&mut self, k: u16) {
        let pre = self.m.palettefx_pre_instr((k >> 1) as usize) as u32 | 0x8D_0000;
        self.call_palfx_pre_instr(pre, k);
        let mut v1 = self.m.palettefx_index();
        let t = self.m.palettefx_instr_timers((v1 >> 1) as usize);
        self.m.set_palettefx_instr_timers((v1 >> 1) as usize, t.wrapping_sub(1));
        if t != 1 {
            return;
        }
        let mut j = self.m.palettefx_instr_list_ptrs((v1 >> 1) as usize);
        let v6 = loop {
            let w = self.rom_u16(0x8D_0000 | j as u32);
            if w & 0x8000 == 0 {
                break w;
            }
            let (nk, nj) = self.call_pal_instr(w as u32 | 0x8D_0000, v1, j.wrapping_add(2));
            v1 = nk;
            j = nj;
            if j == 0 || self.unported.is_some() {
                return;
            }
        };
        let v8 = (v1 >> 1) as usize;
        self.m.set_palettefx_instr_timers(v8, v6);
        let mut color_idx = self.m.palettefx_color_indexes(v8);
        loop {
            let v11 = loop {
                let v = self.rom_u16(0x8D_0000 | j.wrapping_add(2) as u32);
                if v & 0x8000 != 0 {
                    break v;
                }
                self.m.set_palette_buffer((color_idx >> 1) as usize, v);
                color_idx = color_idx.wrapping_add(2);
                j = j.wrapping_add(2);
            };
            let (nk, nj) = self.call_pal_instr(v11 as u32 | 0x8D_0000, color_idx, j);
            color_idx = nk;
            j = nj;
            if j == 0 || self.unported.is_some() {
                break;
            }
        }
    }
}
