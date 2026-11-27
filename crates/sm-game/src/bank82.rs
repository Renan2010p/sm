//! Bank $82 — main loop and game states (`sm_82.c`).

use snes_hw::regs::*;

use crate::{CoRet, Game};

impl Game {
    /// `RunOneFrameOfGameInner`: manual coroutine — `coroutine_state_0` = 1..3
    /// during reset, ≥ 10 to resume `kGameStateFuncs[game_state]`.
    pub(crate) fn run_one_frame_of_game_inner(&mut self) -> CoRet {
        let st = self.m.coroutine_state_0();
        let resume_switch = if (1..=3).contains(&st) {
            let r = self.vector_reset_async();
            if r != 0 {
                return r;
            }
            false
        } else if st >= 10 {
            true
        } else if st != 0 {
            self.hit_unported("RunOneFrameOfGameInner: coroutine_state_0 invalid");
            return 0;
        } else {
            false
        };

        let st = if resume_switch {
            st
        } else {
            self.m.set_coroutine_state_1(0);
            self.m.set_coroutine_state_2(0);
            self.m.set_coroutine_state_3(0);
            self.m.set_coroutine_state_4(0);
            self.read_joypad_inputs();
            self.hdma_object_handler();
            self.next_random();
            self.clear_oam_ext();
            self.m.set_oam_next_ptr(0);
            self.m.set_nmi_copy_samus_halves(0);
            self.m.set_nmi_copy_samus_top_half_src(0);
            self.m.set_nmi_copy_samus_bottom_half_src(0);
            let st = self.m.game_state().wrapping_add(10) as u8;
            self.m.set_coroutine_state_0(st);
            st
        };
        if self.unported.is_some() {
            return 0;
        }
        let r = self.call_game_state(st.wrapping_sub(10));
        if r != 0 || self.unported.is_some() {
            return r;
        }
        self.handle_sound_effects();
        self.clear_unused_oam();
        self.show_spare_cpu();
        self.m.set_coroutine_state_0(0);
        0
    }

    /// 0x828948
    pub(crate) fn run_one_frame_of_game(&mut self) {
        let r = self.run_one_frame_of_game_inner();
        if self.unported.is_some() {
            return;
        }
        if r == 0 {
            self.m.set_waiting_for_nmi(1);
        }
        self.vector_nmi();
    }

    /// `kGameStateFuncs`.
    pub(crate) fn call_game_state(&mut self, state: u8) -> CoRet {
        match state {
            0 => self.game_state_0_reset_async(),
            3 => 0, // GameState_3_Null
            2 => {
                self.game_state_2_game_options_menu();
                0
            }
            4 => {
                self.file_select_menu();
                0
            }
            // kGameStateFuncs[30] and [37] point to the same function.
            30 | 37 => {
                self.game_state_37_ceres_goes_boom_with_samus();
                0
            }
            1 => {
                self.game_state_1_opening_cinematic();
                0
            }
            _ => {
                let name = crate::GameState::from_u16(state as u16).map_or("invalid GameState", |g| g.name());
                self.hit_unported(name);
                0
            }
        }
    }

    /// 0x828AE4
    pub(crate) fn game_state_0_reset_async(&mut self) -> CoRet {
        self.m.set_unused_word_7e0df8(0);
        self.m.set_unused_word_7e0dfa(0);
        self.m.set_unused_word_7e0dfc(0);
        self.m.set_cinematic_function(FN_CINEMATIC_FUNCTION_OPENING);
        self.m.set_demo_set(if self.m.num_demo_sets() == 4 { 3 } else { 0 });
        self.m.set_game_state(self.m.game_state().wrapping_add(1));
        0
    }

    /// 0x8289EF
    pub(crate) fn handle_sound_effects(&mut self) {
        let d = self.m.sound_handler_downtime();
        if ((d as u8).wrapping_sub(1) as i8) >= 0 {
            self.m.set_sound_handler_downtime((d & 0xFF00) | (d as u8).wrapping_sub(1) as u16);
            for (i, port) in [APUI01, APUI02, APUI03].into_iter().enumerate() {
                self.apu_write(port, 0);
                self.m.set_sfx_cur(i, 0);
            }
        } else {
            for j in 0..3 {
                match self.m.sfx_state(j) {
                    0 => self.sfx_handlers_0_send_to_apu(j),
                    1 => {
                        // 0x828A55 (modified in the C port: does not wait for the APU ack)
                        self.m.set_sfx_state(j, self.m.sfx_state(j).wrapping_add(1));
                        self.m.set_sfx_clear_delay(j, 6);
                    }
                    2 => {
                        // 0x828A6C
                        let d = self.m.sfx_clear_delay(j);
                        self.m.set_sfx_clear_delay(j, d.wrapping_sub(1));
                        if d == 1 {
                            self.m.set_sfx_cur(j, 0);
                            self.m.set_sfx_state(j, self.m.sfx_state(j).wrapping_add(1));
                        }
                    }
                    3 => {
                        // 0x828A7C
                        self.m.set_sfx_state(j, 0);
                        self.sfx_handlers_0_send_to_apu(j);
                    }
                    4 => {
                        // 0x828A90
                        let d = self.m.sfx_clear_delay(j);
                        self.m.set_sfx_clear_delay(j, d.wrapping_sub(1));
                        if d == 1 {
                            self.m.set_sfx_state(j, 0);
                        }
                    }
                    _ => self.hit_unported("SfxHandlers: invalid state"),
                }
            }
        }
    }

    /// 0x828A2C
    pub(crate) fn sfx_handlers_0_send_to_apu(&mut self, j: usize) {
        if self.m.sfx_readpos(j) != self.m.sfx_writepos(j) {
            let v2 = self.m.sfx_readpos(j).wrapping_add(j as u8 * 16);
            let v3 = self.m.sfx1_queue(v2 as usize);
            self.apu_write(APUI01 + j as u16, v3);
            self.m.set_sfx_cur(j, v3);
            self.m.set_sfx_readpos(j, v2.wrapping_add(1) & 0xF);
            self.m.set_sfx_state(j, self.m.sfx_state(j).wrapping_add(1));
        }
    }

    /// 0x828AB0
    pub(crate) fn show_spare_cpu(&mut self) {
        self.m.set_joypad1_input_samusfilter(self.m.joypad1_lastkeys());
    }
}

/// `FUNC16(CinematicFunctionOpening)` — 0x8B9B68.
const FN_CINEMATIC_FUNCTION_OPENING: u16 = 0x9B68;
