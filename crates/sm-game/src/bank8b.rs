//! Bank $8B — cinematics, starting with the "Nintendo" screen (`sm_8b.c`).

use snes_hw::regs::*;

use crate::bank80::co_await;
use crate::{CoRet, Game};

/// Logo screen palette (`g_word_8CE1E9`).
const LOGO_PALETTE: u32 = 0x8C_E1E9;
/// `addr_kSpriteMap_NintendoLogo` in bank $8C.
const SPRITEMAP_NINTENDO_LOGO: u16 = 0x80BB;

impl Game {
    /// 0x8B90B8
    pub(crate) fn advance_fast_screen_fade_out(&mut self) -> u8 {
        let ini = self.m.reg_inidisp();
        if ini & 0xF != 0 {
            let v = (ini & 0xF).wrapping_sub(self.m.screen_fade_counter() as u8);
            if (v as i8) > 0 {
                self.m.set_reg_inidisp(v);
                return 0;
            }
            self.m.set_reg_inidisp(0x80);
        }
        1
    }

    /// 0x8B9100
    pub(crate) fn advance_fast_screen_fade_in(&mut self) -> u8 {
        let v = (self.m.screen_fade_counter().wrapping_add(self.m.reg_inidisp() as u16) & 0x1F) as u8;
        if (v.wrapping_sub(15) as i8) < 0 {
            self.m.set_reg_inidisp(v);
            0
        } else {
            self.m.set_reg_inidisp(15);
            1
        }
    }

    /// 0x8B936B
    pub(crate) fn add_nintendo_logo_to_oam(&mut self) {
        self.draw_spritemap(0x8C, SPRITEMAP_NINTENDO_LOGO, 128, 112, 0);
    }

    /// Common body of the 3 logo loops: builds this frame's OAM.
    pub(crate) fn logo_frame_sprites(&mut self) {
        self.clear_oam_ext();
        self.m.set_oam_next_ptr(0);
        self.add_nintendo_logo_to_oam();
    }

    /// 0x8B9146 — initializes video and shows the Nintendo logo.
    /// State in `coroutine_state_1`; positions 1..6 are the frame waits
    /// (100+ are internal labels, never stored in RAM).
    pub(crate) fn initialize_io_display_logo_async(&mut self) -> CoRet {
        let mut pc = self.m.coroutine_state_1();
        loop {
            match pc {
                0 => {
                    self.init_io_for_logo();
                    pc = 100;
                }
                // Fade-in.
                100 => {
                    self.logo_frame_sprites();
                    if self.advance_fast_screen_fade_in() & 1 != 0 {
                        pc = 101;
                    } else {
                        self.clear_unused_oam();
                        pc = 1;
                    }
                }
                1 => {
                    co_await!(self, set_coroutine_state_1, 1, self.wait_for_nmi_async());
                    pc = 100;
                }
                101 => {
                    self.clear_unused_oam();
                    pc = 2;
                }
                2 => {
                    co_await!(self, set_coroutine_state_1, 2, self.wait_for_nmi_async());
                    self.m.set_game_options_screen_index(120);
                    pc = 102;
                }
                // Logo held still for 120 frames.
                102 => {
                    self.logo_frame_sprites();
                    let n = self.m.game_options_screen_index().wrapping_sub(1);
                    self.m.set_game_options_screen_index(n);
                    if n == 0 {
                        pc = 103;
                    } else {
                        self.clear_unused_oam();
                        pc = 3;
                    }
                }
                3 => {
                    co_await!(self, set_coroutine_state_1, 3, self.wait_for_nmi_async());
                    pc = 102;
                }
                103 => {
                    self.clear_unused_oam();
                    pc = 4;
                }
                4 => {
                    co_await!(self, set_coroutine_state_1, 4, self.wait_for_nmi_async());
                    self.m.set_screen_fade_delay(1);
                    self.m.set_screen_fade_counter(1);
                    pc = 104;
                }
                // Fade-out.
                104 => {
                    self.logo_frame_sprites();
                    if self.advance_fast_screen_fade_out() & 1 != 0 {
                        pc = 105;
                    } else {
                        self.clear_unused_oam();
                        pc = 5;
                    }
                }
                5 => {
                    co_await!(self, set_coroutine_state_1, 5, self.wait_for_nmi_async());
                    pc = 104;
                }
                105 => {
                    self.clear_unused_oam();
                    pc = 6;
                }
                6 => {
                    co_await!(self, set_coroutine_state_1, 6, self.wait_for_nmi_async());
                    self.write_reg(INIDISP, 0x8F);
                    self.m.set_reg_inidisp(0x8F);
                    break;
                }
                _ => break,
            }
        }
        self.m.set_coroutine_state_1(0);
        0
    }

    /// First part of `InitializeIoDisplayLogo_Async` (before the 1st loop).
    pub(crate) fn init_io_for_logo(&mut self) {
        self.write_reg(INIDISP, 0x8F);
        self.m.set_reg_inidisp(0x8F);
        self.m.set_oam_next_ptr(0);
        self.clear_oam_ext();
        self.clear_unused_oam();
        self.m.set_nmi_copy_samus_halves(0);
        self.m.set_nmi_copy_samus_top_half_src(0);
        self.m.set_nmi_copy_samus_bottom_half_src(0);
        self.write_reg(NMITIMEN, 1);
        self.m.set_reg_nmitimen(1);
        for r in [WRIO, WRMPYA, WRMPYB, WRDIVL, WRDIVH, WRDIVB, HTIMEL, HTIMEH, VTIMEL, VTIMEH, MDMAEN, HDMAEN] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_hdmaen(0);
        self.write_reg(MEMSEL, 1);
        self.m.set_reg_memsel(1);
        self.write_reg(OBSEL, 3);
        self.m.set_reg_obsel(3);
        self.write_reg(OAMADDL, 0);
        self.write_reg(OAMADDH, 0x80);
        self.m.set_reg_oamaddr_unused(0x8000);
        self.write_reg(OAMDATA, 0);
        self.write_reg(OAMDATA, 0);
        self.write_reg(BGMODE, 1);
        self.m.set_reg_bgmode(1);
        self.write_reg(MOSAIC, 0);
        self.m.set_reg_mosaic(0);
        for r in [BG1SC, BG2SC, BG3SC, BG4SC, BG12NBA, BG34NBA] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_bg1sc(0);
        self.m.set_reg_bg2sc(0);
        self.m.set_reg_bg3sc(0);
        self.m.set_reg_bg4sc(0);
        self.m.set_reg_bg12nba(0);
        self.m.set_reg_bg34nba(0);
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
        for r in [W12SEL, W34SEL, WOBJSEL, WH0, WH1, WH2, WH3, WBGLOG, WOBJLOG] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_w12sel(0);
        self.m.set_reg_w34sel(0);
        self.m.set_reg_wobjsel(0);
        self.m.set_reg_wh0(0);
        self.m.set_reg_wh1(0);
        self.m.set_reg_wh2(0);
        self.m.set_reg_wh3(0);
        self.m.set_reg_wbglog(0);
        self.m.set_reg_wobjlog(0);
        self.write_reg(TM, 0x10);
        self.m.set_reg_tm(0x10);
        for r in [TMW, TS, TSW, CGWSEL, CGADSUB] {
            self.write_reg(r, 0);
        }
        self.m.set_reg_tmw(0);
        self.m.set_reg_ts(0);
        self.m.set_reg_tsw(0);
        self.m.set_next_gameplay_cgwsel(0);
        self.m.set_next_gameplay_cgadsub(0);
        self.write_reg(COLDATA, 0xE0);
        self.m.set_reg_coldata(0, 32);
        self.m.set_reg_coldata(1, 64);
        self.m.set_reg_coldata(2, 0x80);
        self.write_reg(SETINI, 0);
        self.m.set_reg_setini(0);

        // Logo graphics: decompress to $7F:5000 and send to VRAM $6000.
        self.decompress_to_mem(0x95_80D8, 0x15000);
        self.write_reg(VMADDL, 0);
        self.write_reg(VMADDH, 0x60);
        self.write_reg(VMAIN, 0x80);
        self.setup_dma_transfer(1, 1, 0x18, 0x7F_5000, 0x4000);
        self.write_reg(MDMAEN, 2);
        self.m.set_reg_inidisp(0x80);
        for i in 0..256 {
            let c = self.rom_u16(LOGO_PALETTE + 2 * i as u32);
            self.m.set_palette_buffer(i, c);
        }
        self.enable_nmi();
        self.m.set_screen_fade_delay(1);
        self.m.set_screen_fade_counter(1);
    }
}
