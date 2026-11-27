//! The "hardware" the game's native code talks to.
//!
//! In the C port, `WriteReg(reg, v)` goes to `snes_write` of a SNES
//! emulator. Here there is no emulated CPU: only the peripherals — PPU, DMA/HDMA,
//! multiplier/divider, joypad and APU ports — in a struct with no global
//! state. The game code still reads/writes WRAM directly;
//! DMA receives the [`Memory`] and the [`Rom`] as parameters (separate borrows,
//! no `Rc<RefCell>`).
#![no_std]

pub mod dma;
pub mod regs;

use sm_rom::Rom;
use sm_types::{Addr24, Memory};
use snes_ppu::Ppu;

pub use dma::DmaChannel;

#[derive(Clone)]
pub struct Hw {
    pub ppu: Ppu,
    pub dma: [DmaChannel; 8],
    /// WRAM port address ($2181-$2183).
    pub ram_adr: u32,
    pub h_irq_enabled: bool,
    pub v_irq_enabled: bool,
    pub nmi_enabled: bool,
    pub auto_joy_read: bool,
    pub h_timer: u16,
    pub v_timer: u16,
    pub in_nmi: bool,
    pub in_irq: bool,
    pub in_vblank: bool,
    pub ppu_latch: bool,
    pub multiply_a: u8,
    pub multiply_result: u16,
    pub divide_a: u16,
    pub divide_result: u16,
    pub fast_mem: bool,
    pub open_bus: u8,
    /// Joypads in the $4218/$421A format (B = bit 15 … R = bit 4).
    pub joypad1: u16,
    pub joypad2: u16,
    /// Last values the CPU wrote to $2140-$2143 (sound commands).
    pub apu_ports: [u8; 4],
    pub nmi_wanted: bool,
    pub irq_wanted: bool,
    pub h_pos: u16,
    pub v_pos: u16,
}

impl Default for Hw {
    fn default() -> Self {
        Self::new()
    }
}

impl Hw {
    pub fn new() -> Self {
        Self {
            ppu: Ppu::new(),
            dma: [DmaChannel::RESET; 8],
            ram_adr: 0,
            h_irq_enabled: false,
            v_irq_enabled: false,
            nmi_enabled: false,
            auto_joy_read: false,
            h_timer: 0x1FF,
            v_timer: 0x1FF,
            in_nmi: false,
            in_irq: false,
            in_vblank: false,
            ppu_latch: false,
            multiply_a: 0xFF,
            multiply_result: 0xFE01,
            divide_a: 0xFFFF,
            divide_result: 0x101,
            fast_mem: false,
            open_bus: 0,
            joypad1: 0,
            joypad2: 0,
            apu_ports: [0; 4],
            nmi_wanted: false,
            irq_wanted: false,
            h_pos: 0,
            v_pos: 0,
        }
    }

    /// `snes_reset(hard)`: everything returns to the power-on state (widescreen is kept).
    pub fn reset(&mut self) {
        let extra = self.ppu.extra_columns();
        *self = Self::new();
        self.ppu.set_extra_columns(extra);
    }

    // ------------------------------------------------------------ bus A

    /// Read on bus A (`snes_read`).
    pub fn read(&mut self, mem: &Memory, rom: &Rom, addr: u32) -> u8 {
        let bank = (addr >> 16) as u8;
        let adr = addr as u16;
        if bank == 0x7E || bank == 0x7F {
            return mem.wram[((bank as usize & 1) << 16) | adr as usize];
        }
        if bank < 0x40 || (0x80..0xC0).contains(&bank) {
            match adr {
                0x0000..=0x1FFF => return mem.wram[adr as usize],
                0x2100..=0x21FF => return self.read_bbus(mem, adr as u8),
                0x4200..=0x421F => return self.read_reg(adr),
                0x4300..=0x437F => return self.dma_read(adr),
                _ => {}
            }
        }
        cart_read(mem, rom, bank, adr)
    }

    /// Write on bus A (`snes_write`).
    pub fn write(&mut self, mem: &mut Memory, rom: &Rom, addr: u32, val: u8) {
        let bank = (addr >> 16) as u8;
        let adr = addr as u16;
        if bank == 0x7E || bank == 0x7F {
            mem.wram[((bank as usize & 1) << 16) | adr as usize] = val;
        }
        if bank < 0x40 || (0x80..0xC0).contains(&bank) {
            match adr {
                0x0000..=0x1FFF => mem.wram[adr as usize] = val,
                0x2100..=0x21FF => self.write_bbus(mem, adr as u8, val),
                0x4200..=0x421F => self.write_reg(mem, rom, adr, val),
                0x4300..=0x437F => self.dma_write(adr, val),
                _ => {}
            }
        }
        // Cartridge SRAM (LoROM: banks $70-$7D and $F0-$FF, $0000-$7FFF).
        if ((0x70..0x7E).contains(&bank) || bank >= 0xF0) && adr < 0x8000 {
            let n = mem.sram.len();
            mem.sram[((((bank as usize) & 0xF) << 15) | adr as usize) & (n - 1)] = val;
        }
    }

    // ------------------------------------------------------------ bus B

    pub fn read_bbus(&mut self, mem: &Memory, adr: u8) -> u8 {
        match adr {
            0x00..=0x3F => self.ppu.read(adr, self.open_bus, (self.h_pos, self.v_pos)),
            // APU port reads: the native game never does them (the C code asserts).
            0x40..=0x7F => self.apu_ports[adr as usize & 3],
            0x80 => {
                let v = mem.wram[self.ram_adr as usize];
                self.ram_adr = (self.ram_adr + 1) & 0x1FFFF;
                v
            }
            _ => self.open_bus,
        }
    }

    pub fn write_bbus(&mut self, mem: &mut Memory, adr: u8, val: u8) {
        match adr {
            0x00..=0x3F => self.ppu.write(adr, val),
            0x40..=0x7F => self.apu_ports[adr as usize & 3] = val,
            0x80 => {
                mem.wram[self.ram_adr as usize] = val;
                self.ram_adr = (self.ram_adr + 1) & 0x1FFFF;
            }
            0x81 => self.ram_adr = (self.ram_adr & 0x1FF00) | val as u32,
            0x82 => self.ram_adr = (self.ram_adr & 0x100FF) | (val as u32) << 8,
            0x83 => self.ram_adr = (self.ram_adr & 0x0FFFF) | ((val as u32 & 1) << 16),
            _ => {}
        }
    }

    // ------------------------------------------------------------ $4200-$421F

    fn read_reg(&mut self, adr: u16) -> u8 {
        match adr {
            0x4210 => 0x2 | (self.in_nmi as u8) << 7 | (self.open_bus & 0x70),
            0x4211 => {
                let v = (self.in_irq as u8) << 7 | (self.open_bus & 0x7F);
                self.in_irq = false;
                self.irq_wanted = false;
                v
            }
            0x4212 => ((self.h_pos >= 1024) as u8) << 6 | (self.in_vblank as u8) << 7 | (self.open_bus & 0x3E),
            0x4213 => (self.ppu_latch as u8) << 7,
            0x4214 => self.divide_result as u8,
            0x4215 => (self.divide_result >> 8) as u8,
            0x4216 => self.multiply_result as u8,
            0x4217 => (self.multiply_result >> 8) as u8,
            0x4218 => self.joypad1 as u8,
            0x4219 => (self.joypad1 >> 8) as u8,
            0x421A..=0x421F => 0,
            _ => self.open_bus,
        }
    }

    fn write_reg(&mut self, mem: &mut Memory, rom: &Rom, adr: u16, val: u8) {
        match adr {
            0x4200 => {
                self.auto_joy_read = val & 1 != 0;
                self.h_irq_enabled = val & 0x10 != 0;
                self.v_irq_enabled = val & 0x20 != 0;
                self.nmi_enabled = val & 0x80 != 0;
                if !self.h_irq_enabled && !self.v_irq_enabled {
                    self.in_irq = false;
                    self.irq_wanted = false;
                }
            }
            0x4201 => {
                if val & 0x80 == 0 && self.ppu_latch {
                    self.ppu.read(0x37, self.open_bus, (self.h_pos, self.v_pos));
                }
                self.ppu_latch = val & 0x80 != 0;
            }
            0x4202 => self.multiply_a = val,
            0x4203 => self.multiply_result = self.multiply_a as u16 * val as u16,
            0x4204 => self.divide_a = (self.divide_a & 0xFF00) | val as u16,
            0x4205 => self.divide_a = (self.divide_a & 0x00FF) | (val as u16) << 8,
            0x4206 => {
                if val == 0 {
                    self.divide_result = 0xFFFF;
                    self.multiply_result = self.divide_a;
                } else {
                    self.divide_result = self.divide_a / val as u16;
                    self.multiply_result = self.divide_a % val as u16;
                }
            }
            0x4207 => self.h_timer = (self.h_timer & 0x100) | val as u16,
            0x4208 => self.h_timer = (self.h_timer & 0x0FF) | ((val as u16 & 1) << 8),
            0x4209 => self.v_timer = (self.v_timer & 0x100) | val as u16,
            0x420A => self.v_timer = (self.v_timer & 0x0FF) | ((val as u16 & 1) << 8),
            0x420B => self.run_dma(mem, rom, val),
            0x420C => {
                for (i, ch) in self.dma.iter_mut().enumerate() {
                    ch.hdma_active = val & (1 << i) != 0;
                }
            }
            0x420D => self.fast_mem = val & 1 != 0,
            _ => {}
        }
    }
}

/// `cart_readLorom`.
pub fn cart_read(mem: &Memory, rom: &Rom, bank: u8, adr: u16) -> u8 {
    if ((0x70..0x7E).contains(&bank) || bank >= 0xF0) && adr < 0x8000 {
        let n = mem.sram.len();
        return mem.sram[((((bank as usize) & 0xF) << 15) | adr as usize) & (n - 1)];
    }
    // Banks $00-$3F/$80-$BF below $8000 are not ROM (the C code aborts); here
    // they fall into the mirror, without panicking.
    rom.u8(Addr24(((bank as u32) << 16) | adr as u32))
}
