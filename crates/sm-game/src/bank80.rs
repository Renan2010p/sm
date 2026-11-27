//! Bank $80 — system routines (`sm_80.c`): reset, NMI, DMA queues,
//! joypad, music, decompression.

use sm_types::vars;
use snes_hw::regs::*;

use crate::{CoRet, Game};

/// Addresses of structs in WRAM (the generator only emits scalars/arrays).
const OAM_ENT: u32 = vars::OAM_ENT_ADDR;
const VRAM_WRITE_QUEUE: u32 = vars::VRAM_WRITE_QUEUE_ADDR;
const VRAM_READ_QUEUE: u32 = vars::VRAM_READ_QUEUE_ADDR;
const MODE7_WRITE_QUEUE: u32 = vars::MODE7_WRITE_QUEUE_ADDR;
/// `kMusicPointers` (one LongPtr per song).
const MUSIC_POINTERS: u32 = 0x8F_E7E1;

/// Coroutine: calls `$call`; if it asks to wait, stores `$pos` in the state and returns.
macro_rules! co_await {
    ($g:ident, $set:ident, $pos:expr, $call:expr) => {{
        let r: CoRet = $call;
        if r != 0 {
            $g.m.$set($pos);
            return r;
        }
    }};
}
pub(crate) use co_await;

impl Game {
    /// 0x808028. The music bank upload goes to the native sound driver
    /// (not ported yet); it does not touch WRAM.
    pub(crate) fn apu_upload_bank(&mut self, _addr: u32) {}

    /// 0x808111
    pub(crate) fn next_random(&mut self) -> u16 {
        let rn = self.m.random_number();
        let mut reg_word = (rn as u8 as u16) * 5;
        let reg = ((rn >> 8) as u8).wrapping_mul(5);
        let carry = (reg_word >> 8) + reg as u16 + 1;
        reg_word = (reg_word & 0x00FF) | (carry & 0xFF) << 8;
        let result = (carry >> 8).wrapping_add(reg_word).wrapping_add(17);
        self.m.set_random_number(result);
        result
    }

    /// 0x808338
    pub(crate) fn wait_for_nmi_async(&mut self) -> CoRet {
        if self.m.coroutine_completion_flags() != 0 {
            self.m.set_coroutine_completion_flags(0);
            return 0;
        }
        self.m.set_waiting_for_nmi(1);
        self.m.set_coroutine_completion_flags(1);
        1
    }

    /// 0x80834B
    pub(crate) fn enable_nmi(&mut self) {
        let v = self.m.reg_nmitimen() | 0x80;
        self.write_reg(NMITIMEN, v);
        self.m.set_reg_nmitimen(v);
    }

    /// 0x80835D
    #[allow(dead_code)]
    pub(crate) fn disable_nmi(&mut self) {
        let v = self.m.reg_nmitimen() & 0x7F;
        self.write_reg(NMITIMEN, v);
        self.m.set_reg_nmitimen(v);
    }

    /// 0x8083F6: fills `j` bytes (words) starting at `addr`.
    pub(crate) fn memset7e(&mut self, addr: u32, a: u16, mut j: u16) {
        let mut k = addr;
        loop {
            self.set_ram_u16(k, a);
            k += 2;
            j = j.wrapping_sub(2);
            if j == 0 {
                break;
            }
        }
    }

    /// 0x80841C — reset coroutine (state in `coroutine_state_0`, start 1).
    pub(crate) fn vector_reset_async(&mut self) -> CoRet {
        let mut pc = self.m.coroutine_state_0();
        loop {
            match pc {
                1 => {
                    self.write_reg(MEMSEL, 1);
                    self.m.set_reg_memsel(1);
                    // (the C port removed the 4-frame wait)
                    let bak = self.m.bug_fix_counter();
                    self.m.wram[..0x2000].fill(0);
                    self.m.set_bug_fix_counter(bak);
                    pc = 2;
                }
                2 => {
                    co_await!(self, set_coroutine_state_0, 2, self.initialize_io_display_logo_async());
                    pc = 3;
                }
                3 => {
                    // Soft reset entry point.
                    self.apu_upload_bank(0xCF_8000);
                    self.write_reg(INIDISP, 0x8F);
                    let bak = self.m.bug_fix_counter();
                    self.m.wram[..0x10000].fill(0);
                    self.m.set_bug_fix_counter(bak);
                    self.write_reg(NMITIMEN, 0);
                    self.m.set_reg_nmitimen(0);
                    self.m.set_reg_inidisp(0x8F);
                    self.initialize_cpu_io_regs();
                    self.initialize_ppu_io_regs();
                    self.write_lots_of_0x1c2f();
                    for i in 0..3 {
                        self.m.set_sfx_readpos(i, 0);
                        self.m.set_sfx_writepos(i, 0);
                        self.m.set_sfx_state(i, 0);
                        self.m.set_sfx_cur(i, 0);
                        self.m.set_sfx_clear_delay(i, 0);
                    }
                    self.m.set_sfx1_queue(0, 0);
                    self.m.set_sfx2_queue(0, 0);
                    self.m.set_sfx3_queue(0, 0);
                    self.m.set_oam_next_ptr(0);
                    self.m.set_reg_oamaddr_unused(0);
                    self.clear_oam_ext();
                    self.clear_unused_oam();
                    self.m.set_nmi_copy_samus_halves(0);
                    self.m.set_nmi_copy_samus_top_half_src(0);
                    self.m.set_nmi_copy_samus_bottom_half_src(0);
                    self.enable_nmi();
                    self.apu_write(APUI00, 0);
                    self.apu_write(APUI02, 0);
                    self.m.set_random_number(97);
                    self.m.set_music_timer(0);
                    for i in 0..8 {
                        self.m.set_music_queue_delay(i, 0);
                    }
                    self.m.set_enable_debug(0);
                    self.verify_sram();
                    self.m.set_debug_disable_sounds(0);
                    self.m.set_sound_handler_downtime(0);
                    break;
                }
                _ => break,
            }
        }
        self.m.set_coroutine_state_0(2);
        0
    }

    /// 0x80875D
    pub(crate) fn initialize_cpu_io_regs(&mut self) {
        self.write_reg(NMITIMEN, 1);
        self.m.set_reg_nmitimen(1);
        for r in [WRIO, WRMPYA, WRMPYB, WRDIVL, WRDIVH, WRDIVB, HTIMEL, HTIMEH, VTIMEL, VTIMEH, MDMAEN, HDMAEN] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_hdmaen(0);
        self.write_reg(MEMSEL, 1);
        self.m.set_reg_memsel(1);
    }

    /// 0x808792
    pub(crate) fn initialize_ppu_io_regs(&mut self) {
        self.write_reg(INIDISP, 0x8F);
        self.m.set_reg_inidisp(0x8F);
        self.write_reg(OBSEL, 3);
        self.m.set_reg_obsel(3);
        self.write_reg(OAMADDL, 0);
        self.write_reg(OAMADDH, 0x80);
        self.m.set_reg_oamaddr_unused(0x8000);
        self.write_reg(OAMDATA, 0);
        self.write_reg(OAMDATA, 0);
        self.write_reg(BGMODE, 9);
        self.m.set_reg_bgmode(9);
        self.write_reg(MOSAIC, 0);
        self.m.set_reg_mosaic(0);
        self.write_reg(BG1SC, 0x40);
        self.m.set_reg_bg1sc(0x40);
        self.write_reg(BG2SC, 0x44);
        self.m.set_reg_bg2sc(0x44);
        self.write_reg(BG3SC, 0x48);
        self.m.set_reg_bg3sc(0x48);
        self.write_reg(BG4SC, 0);
        self.m.set_reg_bg4sc(0);
        self.write_reg(BG12NBA, 0);
        self.m.set_reg_bg12nba(0);
        self.write_reg(BG34NBA, 5);
        self.m.set_reg_bg34nba(5);
        for r in [BG1HOFS, BG1VOFS, BG2HOFS, BG2VOFS, BG3HOFS, BG3VOFS, BG4HOFS, BG4VOFS] {
            self.write_reg(r, 0);
            self.write_reg(r, 0);
        }
        self.write_reg(VMAIN, 0);
        self.write_reg(M7SEL, 0);
        self.m.set_reg_m7sel(0);
        for r in [M7A, M7B, M7C, M7D, M7X, M7Y] {
            self.write_reg(r, 0);
        }
        self.write_reg(W12SEL, 0);
        self.m.set_reg_w12sel(0);
        self.write_reg(W34SEL, 0);
        self.m.set_reg_w34sel(0);
        self.write_reg(WOBJSEL, 0);
        self.m.set_reg_wobjsel(0);
        self.write_reg(WH0, 0);
        self.m.set_reg_wh0(0);
        self.write_reg(WH1, 0xF8);
        self.m.set_reg_wh1(0xF8);
        self.write_reg(WH2, 0);
        self.m.set_reg_wh2(0);
        self.write_reg(WH3, 0);
        self.m.set_reg_wh3(0);
        self.write_reg(WBGLOG, 0);
        self.m.set_reg_wbglog(0);
        self.write_reg(WOBJLOG, 0);
        self.m.set_reg_wobjlog(0);
        self.write_reg(TM, 0x11);
        self.m.set_reg_tm(0x11);
        self.write_reg(TMW, 0x11);
        self.m.set_reg_tmw(0x11);
        self.write_reg(TS, 2);
        self.m.set_reg_ts(2);
        self.write_reg(TSW, 2);
        self.m.set_reg_tsw(2);
        self.write_reg(CGWSEL, 2);
        self.m.set_next_gameplay_cgwsel(2);
        self.write_reg(CGADSUB, 0xA1);
        self.m.set_next_gameplay_cgadsub(0xA1);
        self.write_reg(COLDATA, 0xE0);
        self.write_reg(COLDATA, 0xE0);
        self.write_reg(COLDATA, 0x80);
        self.m.set_reg_coldata(0, 0x80);
        self.write_reg(COLDATA, 0x40);
        self.m.set_reg_coldata(1, 0x40);
        self.write_reg(COLDATA, 0x20);
        self.m.set_reg_coldata(2, 0x20);
        self.write_reg(SETINI, 0);
        self.m.set_reg_setini(0);
    }

    /// 0x8088D1
    pub(crate) fn write_lots_of_0x1c2f(&mut self) {
        self.memset7e(0x3000, 0x1C2F, 0x800);
        self.memset7e(0x4000, 0x1C2F, 0x800);
        self.memset7e(0x6000, 0x1C2F, 0x800);
    }

    /// `ClearUnusedOam`: hides (Y = $F0) the sprites not used this frame.
    pub(crate) fn clear_unused_oam(&mut self) {
        for i in (self.m.oam_next_ptr() as u32 >> 2)..0x80 {
            self.set_ram_u8(OAM_ENT + i * 4 + 1, 0xF0);
        }
        self.m.set_oam_next_ptr(0);
    }

    /// 0x808B1A
    pub(crate) fn clear_oam_ext(&mut self) {
        for i in 0..16 {
            self.m.set_oam_ext(i, 0);
        }
    }

    /// 0x808BBA
    pub(crate) fn nmi_process_mode7_queue(&mut self) {
        if self.m.mode7_vram_write_queue_tail() != 0 {
            self.nmi_process_mode7_queue_inner(MODE7_WRITE_QUEUE);
            self.set_ram_u16(MODE7_WRITE_QUEUE, 0);
            self.m.set_mode7_vram_write_queue_tail(0);
        }
    }

    /// 0x808BD3 — 9-byte (VRAM) and 7-byte (CGRAM) entries in WRAM.
    pub(crate) fn nmi_process_mode7_queue_inner(&mut self, mut p: u32) {
        loop {
            let mut v2;
            loop {
                v2 = self.ram_u8(p);
                if v2 & 0x80 == 0 {
                    break;
                }
                self.write_reg(DMAP1, v2 & 0x1F);
                self.write_reg_word(A1T1L, self.ram_u16(p + 1));
                self.write_reg(A1B1, self.ram_u8(p + 3));
                self.write_reg_word(DAS1L, self.ram_u16(p + 4));
                self.write_reg(BBAD1, if v2 & 0x40 != 0 { 0x19 } else { 0x18 });
                self.write_reg_word(VMADDL, self.ram_u16(p + 6));
                self.write_reg(VMAIN, self.ram_u8(p + 8));
                self.write_reg(MDMAEN, 2);
                p += 9;
            }
            if v2 & 0x40 == 0 {
                break;
            }
            self.write_reg(DMAP1, v2 & 0x1F);
            self.write_reg_word(A1T1L, self.ram_u16(p + 1));
            self.write_reg(A1B1, self.ram_u8(p + 3));
            self.write_reg_word(DAS1L, self.ram_u16(p + 4));
            self.write_reg(BBAD1, 0x22);
            self.write_reg(CGADD, self.ram_u8(p + 6));
            self.write_reg(MDMAEN, 2);
            p += 7;
        }
    }

    /// 0x808C83 — 7-byte entries: size, src (24-bit), vram_dst.
    pub(crate) fn nmi_process_vram_write_queue(&mut self) {
        let tail = self.m.vram_write_queue_tail() as u32;
        if tail != 0 {
            self.set_ram_u16(VRAM_WRITE_QUEUE + tail, 0);
            self.write_reg_word(DMAP1, 0x1801);
            let mut i = 0;
            loop {
                let e = VRAM_WRITE_QUEUE + i;
                let size = self.ram_u16(e);
                if size == 0 {
                    break;
                }
                self.write_reg_word(DAS1L, size);
                self.write_reg_word(A1T1L, self.ram_u16(e + 2));
                self.write_reg(A1B1, self.ram_u8(e + 4));
                let dst = self.ram_u16(e + 5);
                self.write_reg_word(VMAIN, if dst & 0x8000 != 0 { 0x81 } else { 0x80 });
                self.write_reg_word(VMADDL, dst);
                self.write_reg(MDMAEN, 2);
                i += 7;
            }
        }
        self.m.set_vram_write_queue_tail(0);
        self.nmi_process_horiz_scrolling_dma();
        self.nmi_process_vert_scrolling_dma();
    }

    /// One half of the scroll column/row DMA (shared by the 4 C variants).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn scroll_dma(
        &mut self,
        unwrapped_dst: u16,
        unwrapped_size: u16,
        first_buf: u16,
        second_buf: u16,
        second_dst: impl Fn(u16) -> u16,
        wrapped_first_src: u16,
        wrapped_size: u16,
        wrapped_dst: u16,
        wrapped_second_src: u16,
    ) {
        self.write_reg_word(VMADDL, unwrapped_dst);
        self.write_reg_word(DMAP1, 0x1801);
        self.write_reg_word(A1T1L, first_buf);
        self.write_reg(A1B1, 0x7E);
        self.write_reg_word(DAS1L, unwrapped_size);
        self.write_reg(MDMAEN, 2);
        self.write_reg_word(VMADDL, second_dst(unwrapped_dst));
        self.write_reg_word(DAS1L, unwrapped_size);
        self.write_reg_word(A1T1L, second_buf);
        self.write_reg(MDMAEN, 2);
        self.write_reg_word(A1T1L, wrapped_first_src);
        if wrapped_size != 0 {
            self.write_reg_word(DAS1L, wrapped_size);
            self.write_reg_word(VMADDL, wrapped_dst);
            self.write_reg(MDMAEN, 2);
            self.write_reg_word(VMADDL, second_dst(wrapped_dst));
            self.write_reg_word(DAS1L, wrapped_size);
            self.write_reg_word(A1T1L, wrapped_second_src);
            self.write_reg(MDMAEN, 2);
        }
    }

    /// 0x808CD8
    pub(crate) fn nmi_process_horiz_scrolling_dma(&mut self) {
        self.write_reg(VMAIN, 0x81);
        let m = &self.m;
        if m.bg1_update_col_enable() as u8 != 0 {
            let en = m.bg1_update_col_enable();
            self.m.set_bg1_update_col_enable(en & 0xFF00);
            let m = &self.m;
            let a = (
                m.bg1_update_col_unwrapped_dst(),
                m.bg1_update_col_unwrapped_size(),
                m.bg1_update_col_wrapped_left_src(),
                m.bg1_update_col_wrapped_size(),
                m.bg1_update_col_wrapped_dst(),
                m.bg1_update_col_wrapped_right_src(),
            );
            let (l, r) = (
                vars::BG1_COLUMN_UPDATE_TILEMAP_LEFT_HALVES.addr as u16,
                vars::BG1_COLUMN_UPDATE_TILEMAP_RIGHT_HALVES.addr as u16,
            );
            self.scroll_dma(a.0, a.1, l, r, |d| d.wrapping_add(1), a.2, a.3, a.4, a.5);
        }
        let m = &self.m;
        if m.bg2_update_col_enable() as u8 != 0 {
            let en = m.bg2_update_col_enable();
            self.m.set_bg2_update_col_enable(en & 0xFF00);
            let m = &self.m;
            let a = (
                m.bg2_update_col_unwrapped_dst(),
                m.bg2_update_col_unwrapped_size(),
                m.bg2_update_col_wrapped_left_src(),
                m.bg2_update_col_wrapped_size(),
                m.bg2_update_col_wrapped_dst(),
                m.bg2_update_col_wrapped_right_src(),
            );
            let (l, r) = (
                vars::BG2_COLUMN_UPDATE_TILEMAP_LEFT_HALVES.addr as u16,
                vars::BG2_COLUMN_UPDATE_TILEMAP_RIGHT_HALVES.addr as u16,
            );
            self.scroll_dma(a.0, a.1, l, r, |d| d.wrapping_add(1), a.2, a.3, a.4, a.5);
        }
    }

    /// 0x808DAC
    pub(crate) fn nmi_process_vert_scrolling_dma(&mut self) {
        self.write_reg(VMAIN, 0x80);
        let m = &self.m;
        if m.bg1_update_row_enable() as u8 != 0 {
            let en = m.bg1_update_row_enable();
            self.m.set_bg1_update_row_enable(en & 0xFF00);
            let m = &self.m;
            let a = (
                m.bg1_update_row_unwrapped_dst(),
                m.bg1_update_row_unwrapped_size(),
                m.bg1_update_row_wrapped_top_src(),
                m.bg1_update_row_wrapped_size(),
                m.bg1_update_row_wrapped_dst(),
                m.bg1_update_row_wrapped_bottom_src(),
            );
            let (t, b) = (
                vars::BG1_COLUMN_UPDATE_TILEMAP_TOP_HALVES.addr as u16,
                vars::BG1_COLUMN_UPDATE_TILEMAP_BOTTOM_HALVES.addr as u16,
            );
            self.scroll_dma(a.0, a.1, t, b, |d| d | 0x20, a.2, a.3, a.4, a.5);
        }
        let m = &self.m;
        if m.bg2_update_row_enable() as u8 != 0 {
            let en = m.bg2_update_row_enable();
            self.m.set_bg2_update_row_enable(en & 0xFF00);
            let m = &self.m;
            let a = (
                m.bg2_update_row_unwrapped_dst(),
                m.bg2_update_row_unwrapped_size(),
                m.bg2_update_row_wrapped_top_src(),
                m.bg2_update_row_wrapped_size(),
                m.bg2_update_row_wrapped_dst(),
                m.bg2_update_row_wrapped_bottom_src(),
            );
            let (t, b) = (
                vars::BG2_COLUMN_UPDATE_TILEMAP_TOP_HALVES.addr as u16,
                vars::BG2_COLUMN_UPDATE_TILEMAP_BOTTOM_HALVES.addr as u16,
            );
            self.scroll_dma(a.0, a.1, t, b, |d| d | 0x20, a.2, a.3, a.4, a.5);
        }
    }

    /// 0x808EA2 — 9-byte entries: vram_target, dma_parameters, src, size.
    pub(crate) fn nmi_process_vram_read_queue(&mut self) {
        let tail = self.m.vram_read_queue_tail() as u8;
        if tail != 0 {
            self.set_ram_u8(VRAM_READ_QUEUE + tail as u32, 0);
            self.write_reg(VMAIN, 0x80);
            let mut e = VRAM_READ_QUEUE;
            loop {
                let target = self.ram_u16(e);
                if target == 0 {
                    break;
                }
                self.write_reg_word(VMADDL, target);
                self.read_reg_word(RDVRAML);
                self.write_reg_word(DMAP1, self.ram_u16(e + 2));
                self.write_reg_word(A1T1L, self.ram_u16(e + 4));
                self.write_reg_word(A1T1H, self.ram_u16(e + 5));
                self.write_reg_word(DAS1L, self.ram_u16(e + 7));
                self.write_reg_word(DAS10, 0);
                self.write_reg_word(A2A1H, 0);
                self.write_reg(MDMAEN, 2);
                e += 9;
            }
            let t = self.m.vram_read_queue_tail();
            self.m.set_vram_read_queue_tail(t & 0xFF00);
        }
    }

    /// 0x808F0C
    pub(crate) fn handle_music_queue(&mut self) {
        let timer = self.m.music_timer();
        let was_one = timer == 1;
        self.m.set_music_timer(timer.wrapping_sub(1));
        if self.m.music_timer() & 0x8000 == 0 {
            if !was_one {
                return;
            }
            let entry = self.m.music_entry();
            if entry & 0x8000 != 0 {
                self.m.set_music_data_index(entry & 0xFF);
                self.m.set_cur_music_track(0xFF);
                let src = self.rom_u24(MUSIC_POINTERS + (entry & 0xFF) as u32);
                self.apu_upload_bank(src);
                self.m.set_cur_music_track(0);
                self.advance_music_queue();
                return;
            }
            let v1 = (entry & 0x7F) as u8;
            self.m.set_music_track_index(entry & 0x7F);
            self.apu_write(APUI00, v1);
            self.m.set_cur_music_track(v1);
            self.advance_music_queue();
            // (the C code falls through to the block below on this path)
            self.next_music_entry();
            return;
        }
        self.next_music_entry();
    }

    pub(crate) fn advance_music_queue(&mut self) {
        self.m.set_sound_handler_downtime(8);
        let pos = self.m.music_queue_read_pos();
        self.m.set_music_queue_track((pos >> 1) as usize, 0);
        self.m.set_music_queue_delay((pos >> 1) as usize, 0);
        self.m.set_music_queue_read_pos(pos.wrapping_add(2) & 0xE);
    }

    pub(crate) fn next_music_entry(&mut self) {
        let rp = self.m.music_queue_read_pos();
        if rp == self.m.music_queue_write_pos() {
            self.m.set_music_timer(0);
        } else {
            let i = (rp >> 1) as usize;
            self.m.set_music_entry(self.m.music_queue_track(i));
            self.m.set_music_timer(self.m.music_queue_delay(i));
        }
    }

    /// 0x8091A9 — `StartDmaCopy` = { chan, dmap, bbad, a1 (24-bit), das }.
    pub(crate) fn setup_dma_transfer(&mut self, chan: u8, dmap: u8, bbad: u8, a1: u32, das: u16) {
        let base = chan as u16 * 16;
        self.write_reg_word(base + DMAP0, dmap as u16 | (bbad as u16) << 8);
        self.write_reg_word(base + A1T0L, a1 as u16);
        self.write_reg(base + A1B0, (a1 >> 16) as u8);
        self.write_reg_word(base + DAS0L, das);
    }

    /// 0x8091EE
    pub(crate) fn nmi_update_io_registers(&mut self) {
        let m = &self.m;
        let simple = [
            (NMITIMEN, m.reg_nmitimen()),
            (INIDISP, m.reg_inidisp()),
            (OBSEL, m.reg_obsel()),
            (BGMODE, m.reg_bgmode()),
            (MOSAIC, m.reg_mosaic()),
            (BG1SC, m.reg_bg1sc()),
            (BG2SC, m.reg_bg2sc()),
            (BG3SC, m.reg_bg3sc()),
            (BG4SC, m.reg_bg4sc()),
            (BG12NBA, m.reg_bg12nba()),
            (BG34NBA, m.reg_bg34nba()),
            (M7SEL, m.reg_m7sel()),
            (W12SEL, m.reg_w12sel()),
            (W34SEL, m.reg_w34sel()),
            (WOBJSEL, m.reg_wobjsel()),
            (WH0, m.reg_wh0()),
            (WH1, m.reg_wh1()),
            (WH2, m.reg_wh2()),
            (WH3, m.reg_wh3()),
            (WBGLOG, m.reg_wbglog()),
            (WOBJLOG, m.reg_wobjlog()),
        ];
        for (r, v) in simple {
            self.write_reg(r, v);
        }
        let tm = self.m.reg_tm();
        self.m.set_gameplay_tm(tm);
        let m = &self.m;
        for (r, v) in [
            (TM, tm),
            (TMW, m.reg_tmw()),
            (TS, m.reg_ts()),
            (TSW, m.reg_tsw()),
            (CGWSEL, m.reg_cgwsel()),
            (CGADSUB, m.reg_cgadsub()),
        ] {
            self.write_reg(r, v);
        }
        self.m.set_gameplay_cgwsel(self.m.next_gameplay_cgwsel());
        self.m.set_gameplay_cgadsub(self.m.next_gameplay_cgadsub());
        for i in 0..3 {
            self.write_reg(COLDATA, self.m.reg_coldata(i));
        }
        self.write_reg(SETINI, self.m.reg_setini());
        let m = &self.m;
        let scrolls = [
            (BG1HOFS, m.reg_bg1hofs()),
            (BG1VOFS, m.reg_bg1vofs()),
            (BG2HOFS, m.reg_bg2hofs()),
            (BG2VOFS, m.reg_bg2vofs()),
            (BG3HOFS, m.reg_bg3hofs()),
            (BG3VOFS, m.reg_bg3vofs()),
            (BG4HOFS, m.reg_bg4hofs()),
            (BG4VOFS, m.reg_bg4vofs()),
        ];
        for (r, v) in scrolls {
            self.write_reg(r, v as u8);
            self.write_reg(r, (v >> 8) as u8);
        }
        let fake = self.m.reg_bgmode_fake();
        let h = self.m.hdma_data_table_in_ceres();
        self.m.set_hdma_data_table_in_ceres((h & 0x00FF) | (fake as u16) << 8);
        if self.m.reg_bgmode() & 7 == 7 || fake & 7 == 7 {
            let m = &self.m;
            let m7 = [
                (M7A, m.reg_m7a()),
                (M7B, m.reg_m7b()),
                (M7C, m.reg_m7c()),
                (M7D, m.reg_m7d()),
                (M7X, m.reg_m7x()),
                (M7Y, m.reg_m7y()),
            ];
            for (r, v) in m7 {
                self.write_reg(r, v as u8);
                self.write_reg(r, (v >> 8) as u8);
            }
        }
    }

    /// 0x80933A
    pub(crate) fn nmi_update_palettes_and_oam(&mut self) {
        self.write_reg_word(DMAP0, 0x400);
        self.write_reg_word(A1T0L, OAM_ENT as u16);
        self.write_reg(A1B0, 0);
        self.write_reg_word(DAS0L, 0x220);
        self.write_reg_word(OAMADDL, 0);
        self.write_reg_word(DMAP1, 0x2200);
        self.write_reg_word(A1T1L, vars::PALETTE_BUFFER.addr as u16);
        self.write_reg(A1B1, 0x7E);
        self.write_reg_word(DAS1L, 0x200);
        self.write_reg(CGADD, 0);
        self.write_reg(MDMAEN, 3);
    }

    /// Half of Samus' animation: `SamusTileAnimationTileDefs` in bank $92.
    pub(crate) fn transfer_samus_half(&mut self, def_ptr: u16, vram_a: u16, vram_b: u16) {
        let td = 0x92_0000 | def_ptr as u32;
        let src = self.rom_u16(td);
        let bank = self.rom_u8(td + 2);
        let part1 = self.rom_u16(td + 3);
        let part2 = self.rom_u16(td + 5);
        self.write_reg_word(VMADDL, vram_a);
        self.write_reg_word(DMAP1, 0x1801);
        self.write_reg_word(A1T1L, src);
        self.write_reg(A1B1, bank);
        self.write_reg_word(DAS1L, part1);
        self.write_reg(MDMAEN, 2);
        self.write_reg_word(VMADDL, vram_b);
        self.write_reg_word(A1T1L, src.wrapping_add(part1));
        if part2 != 0 {
            self.write_reg_word(DAS1L, part2);
            self.write_reg(MDMAEN, 2);
        }
    }

    /// 0x809376
    pub(crate) fn nmi_transfer_samus_to_vram(&mut self) {
        self.write_reg(VMAIN, 0x80);
        let halves = self.m.nmi_copy_samus_halves();
        if halves as u8 != 0 {
            self.transfer_samus_half(self.m.nmi_copy_samus_top_half_src(), 0x6000, 0x6100);
        }
        if halves >> 8 != 0 {
            self.transfer_samus_half(self.m.nmi_copy_samus_bottom_half_src(), 0x6080, 0x6180);
        }
    }

    /// 0x809416
    pub(crate) fn nmi_process_animtiles_vram_transfers(&mut self) {
        if self.m.animtiles_enable_flag() & 0x8000 != 0 {
            let mut i: i32 = 10;
            while i & 0x80 == 0 {
                let v1 = (i >> 1) as usize;
                if self.m.animtiles_ids(v1) != 0 && self.m.animtiles_src_ptr(v1) != 0 {
                    self.write_reg_word(A1T0L, self.m.animtiles_src_ptr(v1));
                    self.write_reg(A1B0, 0x87);
                    self.write_reg_word(DMAP0, 0x1801);
                    self.write_reg_word(DAS0L, self.m.animtiles_sizes(v1));
                    self.write_reg_word(VMADDL, self.m.animtiles_vram_ptr(v1));
                    self.write_reg(VMAIN, 0x80);
                    self.write_reg(MDMAEN, 1);
                    self.m.set_animtiles_src_ptr(v1, 0);
                }
                i -= 2;
            }
        }
    }

    /// 0x809459
    pub(crate) fn read_joypad_inputs(&mut self) {
        let w = self.read_reg_word(JOY1L);
        self.m.set_joypad1_lastkeys(w);
        let prev = self.m.joypad1_prev();
        self.m.set_joypad1_newkeys(w & (prev ^ w));
        self.m.set_joypad1_newkeys2_unused(w & (prev ^ w));
        if w != 0 && w == prev {
            let c = self.m.joypad1_keyrepeat_ctr().wrapping_sub(1);
            self.m.set_joypad1_keyrepeat_ctr(c);
            if c == 0 {
                self.m.set_joypad1_newkeys2_unused(self.m.joypad1_lastkeys());
                self.m.set_joypad1_keyrepeat_ctr(self.m.joypad_ctr_repeat_next());
            }
        } else {
            self.m.set_joypad1_keyrepeat_ctr(self.m.joypad_ctr_repeat_first());
        }
        self.m.set_joypad1_prev(self.m.joypad1_lastkeys());
        if self.m.enable_debug() != 0 {
            // Original game's debug mode (controller 2, ammo swap...).
            self.hit_unported("ReadJoypadInputs (enable_debug)");
        }
    }

    /// 0x809583
    pub(crate) fn vector_nmi(&mut self) {
        if self.m.waiting_for_nmi() != 0 {
            self.nmi_update_palettes_and_oam();
            self.nmi_transfer_samus_to_vram();
            self.nmi_process_animtiles_vram_transfers();
            self.nmi_update_io_registers();
            for i in 0..6 {
                if self.m.hdma_object_channels_bitmask(i) != 0 {
                    let slot = self.m.hdma_object_bank_slot(i) as u8 as u16;
                    self.write_reg_word(slot.wrapping_add(17154), self.m.hdma_object_table_pointers(i));
                }
            }
            if self.m.reg_bgmode() == 7 || self.m.reg_bgmode_fake() == 7 {
                self.nmi_process_mode7_queue();
            }
            self.nmi_process_vram_write_queue();
            self.nmi_process_vram_read_queue();
            self.write_reg(HDMAEN, self.m.reg_hdmaen());
            self.m.set_waiting_for_nmi(0);
            self.m.set_nmi_frames_missed(0);
            self.m.set_nmi_frame_counter_byte(self.m.nmi_frame_counter_byte().wrapping_add(1));
            self.m.set_nmi_frame_counter_word(self.m.nmi_frame_counter_word().wrapping_add(1));
        } else {
            let missed = self.m.nmi_frames_missed().wrapping_add(1);
            self.m.set_nmi_frames_missed(missed);
            if missed >= self.m.nmi_frames_missed_max() {
                self.m.set_nmi_frames_missed_max(missed);
            }
        }
        self.m.set_nmi_frame_counter_including_lag(self.m.nmi_frame_counter_including_lag().wrapping_add(1));
    }

    /// `Vector_IRQ`: dispatches `kIrqHandlers[cur_irq_handler / 2]`.
    pub(crate) fn vector_irq(&mut self) {
        match self.m.cur_irq_handler() >> 1 {
            0 => {
                // 0x80966E IrqHandler_0_Nothing
                let a = self.m.irqhandler_next_handler();
                self.m.set_irqhandler_next_handler(0);
                self.irq_handler_set_result(a, 0, 0);
            }
            _ => self.hit_unported("Vector_IRQ (handlers 2..26)"),
        }
    }

    pub(crate) fn irq_handler_set_result(&mut self, a: u16, y: u16, x: u16) {
        self.m.set_cur_irq_handler(a);
        self.write_reg_word(VTIMEL, y);
        self.write_reg_word(HTIMEL, x);
    }

    /// 0x80B119 — the game's LZ decompressor, from ROM to WRAM.
    pub(crate) fn decompress_to_mem(&mut self, src: u32, dst: u32) {
        let mut s = src;
        let mut next = |g: &Game| -> u8 {
            let b = g.rom_u8(s);
            if s & 0xFFFF == 0xFFFF {
                s = s.wrapping_add(0x8000);
            }
            s = s.wrapping_add(1);
            b
        };
        let mut dst_pos: u32 = 0;
        loop {
            let b = next(self);
            if b == 0xFF {
                break;
            }
            let (cmd, mut len) = if b & 0xE0 == 0xE0 {
                ((b << 3) & 0xE0, (((b as u32 & 3) << 8) | next(self) as u32) + 1)
            } else {
                (b & 0xE0, (b as u32 & 0x1F) + 1)
            };
            if cmd & 0x80 != 0 {
                let want_xor = if cmd & 0x20 != 0 { 0xFF } else { 0 };
                let mut src_pos = if cmd >= 0xC0 {
                    dst_pos.wrapping_sub(next(self) as u32)
                } else {
                    let lo = next(self) as u32;
                    lo + next(self) as u32 * 256
                };
                while len > 0 {
                    let v = self.ram_u8(dst + src_pos) ^ want_xor;
                    self.set_ram_u8(dst + dst_pos, v);
                    src_pos = src_pos.wrapping_add(1);
                    dst_pos += 1;
                    len -= 1;
                }
            } else {
                match cmd {
                    0x20 => {
                        let v = next(self);
                        for _ in 0..len {
                            self.set_ram_u8(dst + dst_pos, v);
                            dst_pos += 1;
                        }
                    }
                    0x40 => {
                        let (v1, v2) = (next(self), next(self));
                        for k in 0..len {
                            self.set_ram_u8(dst + dst_pos, if k & 1 == 0 { v1 } else { v2 });
                            dst_pos += 1;
                        }
                    }
                    0x60 => {
                        let mut v = next(self);
                        for _ in 0..len {
                            self.set_ram_u8(dst + dst_pos, v);
                            v = v.wrapping_add(1);
                            dst_pos += 1;
                        }
                    }
                    _ => {
                        for _ in 0..len {
                            let v = next(self);
                            self.set_ram_u8(dst + dst_pos, v);
                            dst_pos += 1;
                        }
                    }
                }
            }
        }
    }

    /// 0x808261
    pub(crate) fn verify_sram(&mut self) {
        self.m.set_num_demo_sets(3);
        if self.load_from_sram(0) != 0 && self.load_from_sram(1) != 0 && self.load_from_sram(2) != 0 {
            self.m.sram[0x1FE0..0x1FEC].copy_from_slice(b"madadameyohn");
            self.sram_dirty = true;
        } else if &self.m.sram[0x1FE0..0x1FEC] == b"supermetroid" {
            self.m.set_num_demo_sets(4);
        }
    }

    /// 0x808B4F — copies Mode 7 transfer entries from ROM into the queue.
    pub(crate) fn queue_mode7_transfers(&mut self, db: u8, k: u16) {
        let mut p = (db as u32) << 16 | k as u32;
        let mut dst = MODE7_WRITE_QUEUE + self.m.mode7_vram_write_queue_tail() as u32;
        loop {
            let f = self.rom_u8(p);
            let n = if f & 0x80 != 0 {
                9
            } else if f & 0x40 != 0 {
                7
            } else {
                break;
            };
            self.set_ram_u8(dst + n, 0);
            for i in 0..n {
                let b = self.rom_u8(p + i);
                self.set_ram_u8(dst + i, b);
            }
            p += n;
            dst += n;
        }
        self.m.set_mode7_vram_write_queue_tail((dst - MODE7_WRITE_QUEUE) as u16);
    }

    /// 0x808FC1
    pub(crate) fn queue_music_delayed8(&mut self, a: u16) {
        let wp = self.m.music_queue_write_pos();
        if self.m.game_state() < 40 && (wp.wrapping_add(2) & 0xE) != self.m.music_queue_read_pos() {
            let i = (wp >> 1) as usize;
            self.m.set_music_queue_track(i, a);
            self.m.set_music_queue_delay(i, 8);
            self.m.set_music_queue_write_pos((wp as u8 as u16).wrapping_add(2) & 0xE);
        }
    }

    /// 0x808EF4
    pub(crate) fn has_queued_music(&self) -> u8 {
        (0..8).any(|i| self.m.music_queue_delay(i) != 0) as u8
    }

    /// 0x808FF7
    pub(crate) fn queue_music_delayed_y(&mut self, a: u16, j: u16) {
        if self.m.game_state() < 0x28 {
            let wp = self.m.music_queue_write_pos();
            let i = (wp >> 1) as usize;
            self.m.set_music_queue_track(i, a);
            self.m.set_music_queue_delay(i, j.max(8));
            self.m.set_music_queue_write_pos(wp.wrapping_add(2) & 0xE);
        }
    }

    /// 0x80914D
    pub(crate) fn queue_sfx3_max6(&mut self, a: u16) {
        self.queue_sfx_internal(2, a << 8 | 6);
    }

    /// 0x809021
    pub(crate) fn queue_sfx1_max15(&mut self, a: u16) {
        self.queue_sfx_internal(0, a << 8 | 15);
    }

    /// 0x80902B
    pub(crate) fn queue_sfx1_max9(&mut self, a: u16) {
        self.queue_sfx_internal(0, a << 8 | 9);
    }

    /// 0x8090CB
    pub(crate) fn queue_sfx2_max6(&mut self, a: u16) {
        self.queue_sfx_internal(1, a << 8 | 6);
    }

    /// 0x809125
    pub(crate) fn queue_sfx3_max15(&mut self, a: u16) {
        self.queue_sfx_internal(2, a << 8 | 15);
    }

    /// 0x808233
    pub(crate) fn check_event_happened(&mut self, a: u16) -> u16 {
        // 0x80818E PrepareBitAccess
        self.m.set_bitmask(1 << (a & 7));
        let idx = (a >> 3) as u32;
        let ev = self.ram_u8(sm_types::vars::EVENTS_THAT_HAPPENED.addr + idx) as u16;
        (self.m.bitmask() & ev != 0) as u16
    }

    /// 0x809049
    pub(crate) fn queue_sfx1_max6(&mut self, a: u16) {
        self.queue_sfx_internal(0, a << 8 | 6);
    }

    /// 0x809051 / 0x8090D3 / 0x809155 — `QueueSfx{1,2,3}_Internal`: the three
    /// queues are identical; `q` selects the queue (sfx1/2/3_queue are contiguous, 16 bytes each).
    pub(crate) fn queue_sfx_internal(&mut self, q: usize, a: u16) {
        self.m.set_sfx_max_queued(q, a as u8);
        let (wp, rp) = (self.m.sfx_writepos(q), self.m.sfx_readpos(q));
        if (wp.wrapping_sub(rp) & 0xF) < a as u8 {
            let v2 = (a >> 8) as u8;
            if self.m.debug_disable_sounds() == 0
                && self.m.game_state() < 0x28
                && self.m.power_bomb_explosion_status() & 0x8000 == 0
            {
                let v1 = wp;
                let mut v3 = wp.wrapping_add(1);
                if v3 >= 0x10 {
                    v3 = 0;
                }
                if v3 == rp {
                    if v2 < self.m.sfx1_queue(q * 16 + v1 as usize) {
                        self.m.set_sfx1_queue(q * 16 + v1 as usize, v2);
                    }
                } else {
                    self.m.set_sfx1_queue(q * 16 + wp as usize, v2);
                    self.m.set_sfx_writepos(q, v3);
                    self.m.set_sfx1_queue(q * 16 + v3 as usize, 0);
                }
            }
        }
    }
}
