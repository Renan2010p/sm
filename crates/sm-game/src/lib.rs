//! Super Metroid game logic in native Rust.
//!
//! Each ROM bank becomes a module (`bank80`, `bank82`...), mirroring
//! `sm_80.c`, `sm_82.c`... from snesrev/sm for side-by-side review. There is no
//! global state: everything goes through `&mut Game`.
//!
//! Functions not ported yet don't crash the program: [`Game::unported`] records
//! the name of the first one reached and the game stops advancing at that point.
#![no_std]
// The `fnXxx`/`addr_kXxx` constants keep the C port's names to make
// side-by-side review easier, including when used in `match`.
#![allow(non_upper_case_globals)]
extern crate alloc;

mod bank80;
mod bank81;
mod bank81_menu;
mod bank82;
mod bank82_menu;
mod bank88;
mod bank8b;
mod bank8b_flashback;
mod bank8b_intro;
mod bank8b_story;
mod bank8b_story2;
mod bank8d;
mod bank90;
mod bank90_samus;
mod bank91;
mod bank91_samus;
mod bank92;
mod bank93;
mod bank94;
mod bank9b;
mod banka0;
mod consts;
pub mod input;
pub mod state;
mod tables;

use alloc::boxed::Box;
use alloc::sync::Arc;
use sm_rom::Rom;
use sm_types::{Addr24, Memory};
use snes_hw::Hw;

pub use input::Joypad;
pub use state::GameState;

/// Coroutine result: 0 = finished, ≠0 = waits for the next frame.
pub(crate) type CoRet = u8;

/// Value of `bug_fix_counter` ($7E:00C2) that the C port writes on the 1st frame.
const CURRENT_BUG_FIX_COUNTER: u16 = 1;

/// The whole game state. Clone = instant save state.
#[derive(Clone)]
pub struct Game {
    pub m: Box<Memory>,
    pub rom: Arc<Rom>,
    pub hw: Box<Hw>,
    pub frame_counter: u64,
    unported: Option<&'static str>,
    unported_addr: Option<u32>,
    /// SRAM changed and should be saved by the frontend.
    pub sram_dirty: bool,
}

impl Game {
    pub fn new(rom: Arc<Rom>) -> Self {
        let mut g = Self {
            m: Box::default(),
            rom,
            hw: Box::default(),
            frame_counter: 0,
            unported: None,
            unported_addr: None,
            sram_dirty: false,
        };
        // Same as SnesInit: zeroed RAM and a pending reset coroutine.
        g.m.set_coroutine_state_0(1);
        g
    }

    pub fn game_state(&self) -> Option<GameState> {
        GameState::from_u16(self.m.game_state())
    }

    /// First unported function the game tried to run.
    pub fn unported(&self) -> Option<&'static str> {
        self.unported
    }

    /// ROM address ($BB:HHHH) of the unported function, when known.
    pub fn unported_addr(&self) -> Option<u32> {
        self.unported_addr
    }

    /// Records a function that is not ported yet; the current frame is aborted.
    pub(crate) fn hit_unported(&mut self, name: &'static str) {
        if self.unported.is_none() {
            self.unported = Some(name);
        }
    }

    /// Like [`Self::hit_unported`], also storing the dispatched address.
    pub(crate) fn hit_unported_at(&mut self, name: &'static str, ea: u32) {
        if self.unported.is_none() {
            self.unported = Some(name);
            self.unported_addr = Some(ea);
        }
    }

    pub fn ppu(&self) -> &snes_ppu::Ppu {
        &self.hw.ppu
    }

    /// One frame (60 Hz): logic, NMI and drawing of the 224 lines
    /// (`RtlRunFrame` + `RtlRunFrameCompare` in the C port's native mode).
    pub fn run_frame(&mut self, input: Joypad) {
        if self.unported.is_some() {
            return;
        }
        let bfc = self.m.bug_fix_counter();
        if bfc != CURRENT_BUG_FIX_COUNTER && bfc < CURRENT_BUG_FIX_COUNTER {
            self.m.set_bug_fix_counter(CURRENT_BUG_FIX_COUNTER);
        }
        self.hw.joypad1 = input.sanitized().bits();
        self.run_one_frame_of_game();
        self.draw_frame_to_ppu();
        self.frame_counter = self.frame_counter.wrapping_add(1);
    }

    /// `DrawFrameToPpu`: walks the lines applying HDMA and IRQ, up to vblank.
    fn draw_frame_to_ppu(&mut self) {
        self.hw.v_pos = 0;
        self.hw.h_pos = 0;
        while !self.hw.nmi_wanted && self.hw.v_pos < 262 {
            {
                let Game { m, rom, hw, .. } = self;
                let rom: &Rom = rom;
                let v = hw.v_pos;
                // hPos = 0: start of the line.
                if v == 0 {
                    hw.in_vblank = false;
                    hw.in_nmi = false;
                    hw.init_hdma(m, rom);
                } else if v == 225 || v == 240 {
                    let starting = if v == 225 { !hw.ppu.check_overscan() } else { !hw.in_vblank };
                    if starting {
                        hw.ppu.handle_vblank();
                        hw.in_vblank = true;
                        hw.in_nmi = true;
                        hw.nmi_wanted = true;
                    }
                }
                // hPos = 512: the line is drawn.
                if !hw.in_vblank {
                    if v == 0 {
                        hw.ppu.begin_frame();
                    } else {
                        hw.ppu.run_line(v as usize);
                    }
                }
                // hPos = 1024: start of hblank.
                hw.h_pos = 1024;
                if !hw.in_vblank {
                    hw.do_hdma(m, rom);
                }
                hw.h_pos = 0;
                hw.v_pos += 1;
            }
            if self.hw.v_irq_enabled && self.hw.v_pos - 1 == self.hw.v_timer {
                self.vector_irq();
                if self.unported.is_some() {
                    break;
                }
            }
        }
        self.hw.nmi_wanted = false;
        self.hw.ppu.flush();
    }

    // ------------------------------------------------- "hardware" access

    /// `WriteReg`: write to a register ($21xx, $42xx, $43xx).
    #[inline]
    pub(crate) fn write_reg(&mut self, reg: u16, v: u8) {
        self.hw.write(&mut self.m, &self.rom, reg as u32, v);
    }
    #[inline]
    pub(crate) fn write_reg_word(&mut self, reg: u16, v: u16) {
        self.write_reg(reg, v as u8);
        self.write_reg(reg.wrapping_add(1), (v >> 8) as u8);
    }
    #[inline]
    pub(crate) fn read_reg(&mut self, reg: u16) -> u8 {
        self.hw.read(&self.m, &self.rom, reg as u32)
    }
    #[inline]
    pub(crate) fn read_reg_word(&mut self, reg: u16) -> u16 {
        self.read_reg(reg) as u16 | (self.read_reg(reg.wrapping_add(1)) as u16) << 8
    }

    /// `RtlApuWrite`: command for the sound driver (ports $2140-$2143).
    pub(crate) fn apu_write(&mut self, reg: u16, v: u8) {
        self.hw.apu_ports[(reg & 3) as usize] = v;
    }

    // ------------------------------------------------------------------ ROM

    #[inline]
    pub(crate) fn rom_u8(&self, addr: u32) -> u8 {
        self.rom.u8(Addr24(addr))
    }
    #[inline]
    pub(crate) fn rom_u16(&self, addr: u32) -> u16 {
        self.rom.u16(Addr24(addr))
    }
    #[inline]
    pub(crate) fn rom_u24(&self, addr: u32) -> u32 {
        self.rom.u24(Addr24(addr))
    }

    // ------------------------------------------------------------ raw RAM

    #[inline]
    pub(crate) fn ram_u8(&self, addr: u32) -> u8 {
        self.m.wram[addr as usize & 0x1FFFF]
    }
    #[inline]
    pub(crate) fn set_ram_u8(&mut self, addr: u32, v: u8) {
        self.m.wram[addr as usize & 0x1FFFF] = v;
    }
    #[inline]
    pub(crate) fn ram_u16(&self, addr: u32) -> u16 {
        self.ram_u8(addr) as u16 | (self.ram_u8(addr + 1) as u16) << 8
    }
    #[inline]
    pub(crate) fn set_ram_u16(&mut self, addr: u32, v: u16) {
        self.set_ram_u8(addr, v as u8);
        self.set_ram_u8(addr + 1, (v >> 8) as u8);
    }
    #[inline]
    pub(crate) fn sram_u16(&self, off: usize) -> u16 {
        let s = &self.m.sram;
        s[off & 0x1FFF] as u16 | (s[(off + 1) & 0x1FFF] as u16) << 8
    }
    #[inline]
    pub(crate) fn set_sram_u16(&mut self, off: usize, v: u16) {
        self.m.sram[off & 0x1FFF] = v as u8;
        self.m.sram[(off + 1) & 0x1FFF] = (v >> 8) as u8;
        self.sram_dirty = true;
    }
}
