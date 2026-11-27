//! Simulation thread: runs the game at ~60.0988 Hz regardless of the monitor
//! refresh rate and hands finished frames to the video thread.
//!
//! Fully safe communication: input through an `AtomicU16`, frames through channels
//! with buffer recycling (zero allocations in steady state).

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use sm_game::{Game, Joypad};
use snes_ppu::Frame;

/// NTSC: 21.477 MHz / (1364 * 262) ≈ 60.0988 Hz.
const FRAME_TIME: Duration = Duration::from_nanos(16_639_263);

pub struct SimHandle {
    pub input: Arc<AtomicU16>,
    frames: Receiver<Box<Frame>>,
    recycle: SyncSender<Box<Frame>>,
}

impl SimHandle {
    /// Most recent frame; intermediate ones are dropped if video falls behind.
    pub fn latest_frame(&self) -> Option<Box<Frame>> {
        let mut last = None;
        loop {
            match self.frames.try_recv() {
                Ok(f) => {
                    if let Some(old) = last.replace(f) {
                        self.recycle(old);
                    }
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return last,
            }
        }
    }
    pub fn recycle(&self, f: Box<Frame>) {
        let _ = self.recycle.try_send(f);
    }
}

pub fn spawn(rom: Option<Arc<sm_rom::Rom>>) -> SimHandle {
    let input = Arc::new(AtomicU16::new(0));
    let (frame_tx, frame_rx) = sync_channel::<Box<Frame>>(3);
    let (recycle_tx, recycle_rx) = sync_channel::<Box<Frame>>(3);
    let inp = input.clone();
    std::thread::Builder::new()
        .name("sm-sim".into())
        .spawn(move || run(rom, inp, frame_tx, recycle_rx))
        .expect("spawn sim");
    SimHandle { input, frames: frame_rx, recycle: recycle_tx }
}

fn run(
    rom: Option<Arc<sm_rom::Rom>>,
    input: Arc<AtomicU16>,
    out: SyncSender<Box<Frame>>,
    recycled: Receiver<Box<Frame>>,
) {
    let mut game = rom.map(Game::new);
    let mut reported_unported = false;
    let mut next = Instant::now();
    let mut t: u32 = 0;
    loop {
        let pad = Joypad::from_bits(input.load(Ordering::Relaxed));
        let mut frame = recycled.try_recv().unwrap_or_default();
        if let Some(g) = &mut game {
            g.run_frame(pad);
            if let (Some(name), false) = (g.unported(), reported_unported) {
                let addr =
                    g.unported_addr().map(|a| format!(" at ${:02X}:{:04X}", a >> 16, a & 0xFFFF)).unwrap_or_default();
                log::warn!(
                    "frame {}: the game reached code that is not ported yet ({name}{addr}); paused here",
                    g.frame_counter
                );
                reported_unported = true;
            }
            // Copy into the recycled buffer (reuses the allocation).
            (*frame).clone_from(g.ppu().frame());
        } else {
            // No ROM: animated test pattern, rendered in parallel per scanline.
            let tint = if pad.bits() != 0 { 0x40 } else { 0 };
            frame.render_rows(|y, row| {
                for (x, px) in row.iter_mut().enumerate() {
                    let (xx, yy) = (x as u32, y as u32);
                    let r = (xx + t) & 0xFF;
                    let g = (yy + t / 2) & 0xFF;
                    let b = ((xx ^ yy) + tint) & 0xFF;
                    *px = r << 16 | g << 8 | b;
                }
            });
        }
        t = t.wrapping_add(1);
        if out.send(frame).is_err() {
            return; // window closed
        }
        next += FRAME_TIME;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > Duration::from_millis(250) {
            next = now; // don't try to catch up after a long stall
        }
    }
}
