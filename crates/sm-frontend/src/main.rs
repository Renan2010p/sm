//! `sm [rom.smc] [--patch hack.ips|.bps]...`

mod sim;
mod video;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use sm_game::Joypad;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

fn load_rom() -> Result<Option<sm_rom::Rom>, String> {
    let mut args = std::env::args().skip(1);
    let mut rom_path = None;
    let mut patches = Vec::new();
    while let Some(a) = args.next() {
        if a == "--patch" {
            patches.push(args.next().ok_or("--patch requires a file")?);
        } else {
            rom_path = Some(a);
        }
    }
    let path = rom_path.unwrap_or_else(|| "sm.smc".into());
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            log::warn!("no ROM ({path}: {e}); running the test pattern only");
            return Ok(None);
        }
    };
    let mut rom = sm_rom::Rom::load(bytes).map_err(|e| format!("{path}: {e}"))?;
    for p in patches {
        let pb = std::fs::read(&p).map_err(|e| format!("{p}: {e}"))?;
        rom = rom.with_patch(&pb).map_err(|e| format!("{p}: {e}"))?;
        log::info!("patch applied: {p}");
    }
    log::info!("ROM \"{}\" — {:?}", String::from_utf8_lossy(rom.title()).trim(), rom.kind());
    Ok(Some(rom))
}

fn key_to_button(k: KeyCode) -> Option<u16> {
    Some(match k {
        KeyCode::ArrowUp => Joypad::UP,
        KeyCode::ArrowDown => Joypad::DOWN,
        KeyCode::ArrowLeft => Joypad::LEFT,
        KeyCode::ArrowRight => Joypad::RIGHT,
        KeyCode::KeyX => Joypad::A,
        KeyCode::KeyZ => Joypad::B,
        KeyCode::KeyS => Joypad::X,
        KeyCode::KeyA => Joypad::Y,
        KeyCode::KeyC => Joypad::L,
        KeyCode::KeyV => Joypad::R,
        KeyCode::Enter => Joypad::START,
        KeyCode::ShiftRight => Joypad::SELECT,
        _ => return None,
    })
}

struct App {
    sim: sim::SimHandle,
    window: Option<Arc<Window>>,
    video: Option<video::Video>,
    pad: Joypad,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Super Metroid (Rust)")
            .with_inner_size(winit::dpi::LogicalSize::new(256 * 4, 224 * 4));
        let window = Arc::new(el.create_window(attrs).expect("create window"));
        self.video = Some(pollster::block_on(video::Video::new(window.clone())).expect("initialize wgpu"));
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(sz) => {
                if let Some(v) = &mut self.video {
                    v.resize(sz.width, sz.height);
                }
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state, repeat: false, .. },
                ..
            } => {
                if code == KeyCode::Escape {
                    el.exit();
                } else if let Some(b) = key_to_button(code) {
                    self.pad.set(b, state == ElementState::Pressed);
                    self.sim.input.store(self.pad.bits(), Ordering::Relaxed);
                }
            }
            WindowEvent::RedrawRequested => {
                if let (Some(v), Some(frame)) = (&mut self.video, self.sim.latest_frame()) {
                    v.upload(&frame);
                    self.sim.recycle(frame);
                }
                if let Some(v) = &mut self.video {
                    v.present();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(ControlFlow::Poll);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let rom = match load_rom() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let sim = sim::spawn(rom.map(Arc::new));
    let el = EventLoop::new().expect("event loop");
    let mut app = App { sim, window: None, video: None, pad: Joypad::default() };
    el.run_app(&mut app).expect("event loop");
}
