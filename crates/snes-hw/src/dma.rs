//! DMA and HDMA (`snes/dma.c`). General DMA runs in full at the time of the write to
//! $420B, like the C port (CPU timing doesn't matter without an emulated CPU).

use sm_rom::Rom;
use sm_types::Memory;

use crate::Hw;

const B_ADR_OFFSETS: [[u8; 4]; 8] =
    [[0, 0, 0, 0], [0, 1, 0, 1], [0, 0, 0, 0], [0, 0, 1, 1], [0, 1, 2, 3], [0, 1, 0, 1], [0, 0, 0, 0], [0, 0, 1, 1]];
const TRANSFER_LENGTH: [u8; 8] = [1, 2, 2, 4, 4, 4, 2, 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DmaChannel {
    pub b_adr: u8,
    pub a_adr: u16,
    pub a_bank: u8,
    /// DMA size; for indirect HDMA, the indirect address.
    pub size: u16,
    pub ind_bank: u8,
    pub table_adr: u16,
    pub rep_count: u8,
    pub unused_byte: u8,
    pub hdma_active: bool,
    pub mode: u8,
    pub fixed: bool,
    pub decrement: bool,
    pub indirect: bool,
    pub from_b: bool,
    pub unused_bit: bool,
    pub do_transfer: bool,
    pub terminated: bool,
}

impl DmaChannel {
    pub const RESET: Self = Self {
        b_adr: 0xFF,
        a_adr: 0xFFFF,
        a_bank: 0xFF,
        size: 0xFFFF,
        ind_bank: 0xFF,
        table_adr: 0xFFFF,
        rep_count: 0xFF,
        unused_byte: 0xFF,
        hdma_active: false,
        mode: 7,
        fixed: true,
        decrement: true,
        indirect: true,
        from_b: true,
        unused_bit: true,
        do_transfer: false,
        terminated: false,
    };
}

impl Hw {
    pub(crate) fn dma_read(&self, adr: u16) -> u8 {
        let c = &self.dma[((adr & 0x70) >> 4) as usize];
        match adr & 0xF {
            0x0 => {
                c.mode
                    | (c.fixed as u8) << 3
                    | (c.decrement as u8) << 4
                    | (c.unused_bit as u8) << 5
                    | (c.indirect as u8) << 6
                    | (c.from_b as u8) << 7
            }
            0x1 => c.b_adr,
            0x2 => c.a_adr as u8,
            0x3 => (c.a_adr >> 8) as u8,
            0x4 => c.a_bank,
            0x5 => c.size as u8,
            0x6 => (c.size >> 8) as u8,
            0x7 => c.ind_bank,
            0x8 => c.table_adr as u8,
            0x9 => (c.table_adr >> 8) as u8,
            0xA => c.rep_count,
            0xB | 0xF => c.unused_byte,
            _ => self.open_bus,
        }
    }

    pub(crate) fn dma_write(&mut self, adr: u16, val: u8) {
        let c = &mut self.dma[((adr & 0x70) >> 4) as usize];
        match adr & 0xF {
            0x0 => {
                c.mode = val & 7;
                c.fixed = val & 0x08 != 0;
                c.decrement = val & 0x10 != 0;
                c.unused_bit = val & 0x20 != 0;
                c.indirect = val & 0x40 != 0;
                c.from_b = val & 0x80 != 0;
            }
            0x1 => c.b_adr = val,
            0x2 => c.a_adr = (c.a_adr & 0xFF00) | val as u16,
            0x3 => c.a_adr = (c.a_adr & 0x00FF) | (val as u16) << 8,
            0x4 => c.a_bank = val,
            0x5 => c.size = (c.size & 0xFF00) | val as u16,
            0x6 => c.size = (c.size & 0x00FF) | (val as u16) << 8,
            0x7 => c.ind_bank = val,
            0x8 => c.table_adr = (c.table_adr & 0xFF00) | val as u16,
            0x9 => c.table_adr = (c.table_adr & 0x00FF) | (val as u16) << 8,
            0xA => c.rep_count = val,
            0xB | 0xF => c.unused_byte = val,
            _ => {}
        }
    }

    fn transfer_byte(&mut self, mem: &mut Memory, rom: &Rom, a_adr: u16, a_bank: u8, b_adr: u8, from_b: bool) {
        let a = (a_bank as u32) << 16 | a_adr as u32;
        if from_b {
            let v = self.read_bbus(mem, b_adr);
            self.write(mem, rom, a, v);
        } else {
            let v = self.read(mem, rom, a);
            self.write_bbus(mem, b_adr, v);
        }
    }

    /// Write to $420B: runs the flagged channels, in order.
    pub(crate) fn run_dma(&mut self, mem: &mut Memory, rom: &Rom, channels: u8) {
        for i in 0..8 {
            if channels & (1 << i) == 0 {
                continue;
            }
            let mut off = 0usize;
            loop {
                let c = self.dma[i];
                let b = c.b_adr.wrapping_add(B_ADR_OFFSETS[c.mode as usize][off]);
                self.transfer_byte(mem, rom, c.a_adr, c.a_bank, b, c.from_b);
                off = (off + 1) & 3;
                let c = &mut self.dma[i];
                if !c.fixed {
                    c.a_adr = if c.decrement { c.a_adr.wrapping_sub(1) } else { c.a_adr.wrapping_add(1) };
                }
                c.size = c.size.wrapping_sub(1);
                if c.size == 0 {
                    break; // size 0 = 65536 bytes
                }
            }
        }
    }

    fn read_table(&mut self, mem: &mut Memory, rom: &Rom, i: usize) -> u8 {
        let c = self.dma[i];
        self.dma[i].table_adr = c.table_adr.wrapping_add(1);
        self.read(mem, rom, (c.a_bank as u32) << 16 | c.table_adr as u32)
    }

    /// Start of frame (`dma_initHdma`).
    pub fn init_hdma(&mut self, mem: &mut Memory, rom: &Rom) {
        for i in 0..8 {
            if self.dma[i].hdma_active {
                self.dma[i].table_adr = self.dma[i].a_adr;
                let rep = self.read_table(mem, rom, i);
                self.dma[i].rep_count = rep;
                if rep == 0 {
                    self.dma[i].terminated = true;
                    continue;
                }
                if self.dma[i].indirect {
                    let lo = self.read_table(mem, rom, i) as u16;
                    let hi = self.read_table(mem, rom, i) as u16;
                    self.dma[i].size = lo | hi << 8;
                }
                self.dma[i].do_transfer = true;
            } else {
                self.dma[i].do_transfer = false;
            }
            self.dma[i].terminated = false;
        }
    }

    /// Start of hblank on each visible line (`dma_doHdma`).
    pub fn do_hdma(&mut self, mem: &mut Memory, rom: &Rom) {
        for i in 0..8 {
            let c = self.dma[i];
            if !c.hdma_active || c.terminated {
                continue;
            }
            if c.do_transfer {
                let n = TRANSFER_LENGTH[c.mode as usize] as usize;
                for &off in &B_ADR_OFFSETS[c.mode as usize][..n] {
                    let c = self.dma[i];
                    let b = c.b_adr.wrapping_add(off);
                    if c.indirect {
                        self.dma[i].size = c.size.wrapping_add(1);
                        self.transfer_byte(mem, rom, c.size, c.ind_bank, b, c.from_b);
                    } else {
                        self.dma[i].table_adr = c.table_adr.wrapping_add(1);
                        self.transfer_byte(mem, rom, c.table_adr, c.a_bank, b, c.from_b);
                    }
                }
            }
            let ch = &mut self.dma[i];
            ch.rep_count = ch.rep_count.wrapping_sub(1);
            ch.do_transfer = ch.rep_count & 0x80 != 0;
            if ch.rep_count & 0x7F == 0 {
                let rep = self.read_table(mem, rom, i);
                self.dma[i].rep_count = rep;
                if self.dma[i].indirect {
                    let lo = self.read_table(mem, rom, i) as u16;
                    let hi = self.read_table(mem, rom, i) as u16;
                    self.dma[i].size = lo | hi << 8;
                }
                if rep == 0 {
                    self.dma[i].terminated = true;
                }
                self.dma[i].do_transfer = true;
            }
        }
    }
}
