//! Test oracle: the C port as the reference.
//!
//! All of the project's `unsafe` lives here, limited to calling C functions with
//! pointers this module itself allocates and keeps alive.

#[cfg(oracle)]
pub mod ppu {
    use core::ffi::c_void;

    #[repr(C)]
    struct CPpu {
        _opaque: [u8; 0],
    }

    unsafe extern "C" {
        fn ppu_init(snes: *mut c_void) -> *mut CPpu;
        fn ppu_free(ppu: *mut CPpu);
        fn ppu_reset(ppu: *mut CPpu);
        fn ppu_write(ppu: *mut CPpu, adr: u8, val: u8);
        fn ppu_runLine(ppu: *mut CPpu, line: i32);
        fn ppu_handleVblank(ppu: *mut CPpu);
        fn PpuBeginDrawing(ppu: *mut CPpu, pixels: *mut u8, pitch: usize, flags: u32);
    }

    /// The C port's PPU, with the framebuffer (256×240 XRGB) owned by this struct.
    pub struct CReferencePpu {
        raw: *mut CPpu,
        pixels: Box<[u32; 256 * 240]>,
    }

    impl CReferencePpu {
        pub fn new() -> Self {
            // SAFETY: ppu_init only mallocs; ppu_reset initializes every field
            // (the `snes` pointer is only used in ppu_read, which we never call).
            let raw = unsafe { ppu_init(core::ptr::null_mut()) };
            assert!(!raw.is_null());
            let mut s = Self { raw, pixels: Box::new([0; 256 * 240]) };
            // SAFETY: `raw` is valid; the buffer lives as long as `s` and is not moved
            // (it is in a Box); pitch = 256 * 4 bytes fits the 240 lines.
            unsafe {
                ppu_reset(s.raw);
                PpuBeginDrawing(s.raw, s.pixels.as_mut_ptr().cast(), 256 * 4, 0);
            }
            s
        }

        pub fn write(&mut self, adr: u8, val: u8) {
            // SAFETY: `raw` is valid; ppu_write only touches its own struct.
            unsafe { ppu_write(self.raw, adr, val) }
        }

        /// Line 0 starts the frame; 1..=224 draw into buffer line `line - 1`.
        pub fn run_line(&mut self, line: i32) {
            assert!((0..=239).contains(&line));
            // SAFETY: `raw` is valid; lines ≤ 239 write inside the 240-line buffer.
            unsafe { ppu_runLine(self.raw, line) }
        }

        pub fn handle_vblank(&mut self) {
            // SAFETY: `raw` is valid.
            unsafe { ppu_handleVblank(self.raw) }
        }

        pub fn row(&self, y: usize) -> &[u32] {
            &self.pixels[y * 256..(y + 1) * 256]
        }
    }

    impl Default for CReferencePpu {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for CReferencePpu {
        fn drop(&mut self) {
            // SAFETY: `raw` came from ppu_init and is not used afterwards.
            unsafe { ppu_free(self.raw) }
        }
    }
}

/// The whole C port game (native mode), as the reference for the Rust code.
///
/// The C code uses global state: only **one** instance may exist per process.
#[cfg(oracle)]
pub mod game {
    use std::ffi::CString;
    use std::sync::atomic::{AtomicBool, Ordering};

    unsafe extern "C" {
        fn sm_c_init(rom_path: *const core::ffi::c_char) -> i32;
        fn sm_c_run_frame(input: u16);
        fn sm_c_ram() -> *mut u8;
        fn sm_c_sram() -> *mut u8;
        fn sm_c_vram() -> *mut u16;
        fn sm_c_cgram() -> *mut u16;
        fn sm_c_oam() -> *mut u16;
        fn sm_c_high_oam() -> *mut u8;
        fn sm_c_pixels() -> *mut u32;
        fn sm_c_trace_set_frame(f: i32);
        fn sm_c_trace_get(slot: i32, rel: *mut isize, first: *mut i32) -> i32;
    }

    static TAKEN: AtomicBool = AtomicBool::new(false);

    pub struct CGame {
        _private: (),
    }

    /// Converts the joypad from the $4218 format (B = bit 15) to the C one (B = bit 0).
    pub fn to_c_input(pad: u16) -> u16 {
        pad.reverse_bits()
    }

    impl CGame {
        /// Loads the ROM. Returns `None` if an instance already exists or the ROM fails.
        pub fn new(rom_path: &str) -> Option<Self> {
            if TAKEN.swap(true, Ordering::SeqCst) {
                return None;
            }
            let path = CString::new(rom_path).ok()?;
            // SAFETY: NUL-terminated string, valid for the duration of the call.
            let ok = unsafe { sm_c_init(path.as_ptr()) };
            (ok != 0).then_some(Self { _private: () })
        }

        /// One frame with the joypad in the $4218 format.
        pub fn run_frame(&mut self, pad: u16) {
            // SAFETY: single initialized instance; the C code is single-threaded and only
            // `&mut self` reaches this point.
            unsafe { sm_c_run_frame(to_c_input(pad)) }
        }

        // SAFETY (all views below): the pointers point to static global C arrays
        // of the given size; the C code only modifies them
        // inside `run_frame`, which requires `&mut self`, so no `&self`
        // view can coexist with a write.
        pub fn wram(&self) -> &[u8] {
            unsafe { core::slice::from_raw_parts(sm_c_ram(), 0x20000) }
        }
        pub fn sram(&self) -> &[u8] {
            unsafe { core::slice::from_raw_parts(sm_c_sram(), 0x2000) }
        }
        pub fn vram(&self) -> &[u16] {
            unsafe { core::slice::from_raw_parts(sm_c_vram(), 0x8000) }
        }
        pub fn cgram(&self) -> &[u16] {
            unsafe { core::slice::from_raw_parts(sm_c_cgram(), 0x100) }
        }
        pub fn oam(&self) -> &[u16] {
            unsafe { core::slice::from_raw_parts(sm_c_oam(), 0x100) }
        }
        pub fn high_oam(&self) -> &[u8] {
            unsafe { core::slice::from_raw_parts(sm_c_high_oam(), 0x20) }
        }
        /// Last frame rendered by the C PPU (256×224 XRGB).
        pub fn pixels(&self) -> &[u32] {
            unsafe { core::slice::from_raw_parts(sm_c_pixels(), 256 * 224) }
        }

        /// Coverage (only with `SM_ORACLE_TRACE=1`): (address relative to
        /// `sm_c_init`, first frame in which the function ran).
        pub fn trace(&self) -> Vec<(isize, i32)> {
            let mut v = Vec::new();
            for slot in 0..32768 {
                let (mut rel, mut first) = (0isize, 0i32);
                // SAFETY: pointers to valid locals; the function only reads the table.
                if unsafe { sm_c_trace_get(slot, &mut rel, &mut first) } != 0 {
                    v.push((rel, first));
                }
            }
            v
        }
        pub fn trace_set_frame(&mut self, f: i32) {
            // SAFETY: only writes an integer global of the harness.
            unsafe { sm_c_trace_set_frame(f) }
        }

        pub fn ram_u16(&self, addr: usize) -> u16 {
            u16::from_le_bytes([self.wram()[addr], self.wram()[addr + 1]])
        }
    }
}

/// Uncompressed RGB PNG (debugging tool for the tests).
pub fn write_png(path: &str, w: usize, h: usize, px: &[u32]) -> std::io::Result<()> {
    use std::io::Write;
    fn crc32(data: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
            }
        }
        !c
    }
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for row in px.chunks(w).take(h) {
        raw.push(0);
        for &p in row {
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, c) in chunks.iter().enumerate() {
        z.push((i + 1 == chunks.len()) as u8);
        let n = c.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = std::fs::File::create(path)?;
    out.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut chunk = |ty: &[u8], data: &[u8]| -> std::io::Result<()> {
        out.write_all(&(data.len() as u32).to_be_bytes())?;
        let mut body = ty.to_vec();
        body.extend_from_slice(data);
        out.write_all(&body)?;
        out.write_all(&crc32(&body).to_be_bytes())
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr)?;
    chunk(b"IDAT", &z)?;
    chunk(b"IEND", &[])
}

/// Input script for the tests: `"1700:start,1800:a+right"`. Each
/// entry holds the buttons for 4 frames starting at the given frame.
/// Returns the joypad ($4218 format) for each frame.
pub struct InputScript {
    presses: Vec<(u64, u16)>,
}

impl InputScript {
    pub const HOLD: u64 = 4;

    pub fn parse(s: &str) -> Self {
        let mut presses = Vec::new();
        for item in s.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            let (f, b) = item.split_once(':').expect("expected frame:buttons");
            let mut bits = 0u16;
            for name in b.split('+') {
                bits |= match name {
                    "b" => 0x8000,
                    "y" => 0x4000,
                    "select" => 0x2000,
                    "start" => 0x1000,
                    "up" => 0x0800,
                    "down" => 0x0400,
                    "left" => 0x0200,
                    "right" => 0x0100,
                    "a" => 0x0080,
                    "x" => 0x0040,
                    "l" => 0x0020,
                    "r" => 0x0010,
                    other => panic!("unknown button: {other}"),
                };
            }
            presses.push((f.parse().expect("numeric frame"), bits));
        }
        Self { presses }
    }

    pub fn from_env(var: &str) -> Self {
        Self::parse(&std::env::var(var).unwrap_or_default())
    }

    pub fn pad(&self, frame: u64) -> u16 {
        self.presses.iter().filter(|(f, _)| frame >= *f && frame < f + Self::HOLD).fold(0, |acc, (_, b)| acc | b)
    }
}

/// Runs C and Rust side by side from boot with the same button script and
/// compares WRAM, SRAM, VRAM, CGRAM, OAM and the image every frame.
///
/// `Ok(n)`: `n` identical frames (stops at the 1st unported Rust code or at
/// `max_frames`). `Err`: description of the 1st divergence.
#[cfg(oracle)]
pub fn diff_from_boot(rom_path: &str, script: &InputScript, max_frames: u64) -> Result<u64, String> {
    use std::sync::Arc;
    let bytes = std::fs::read(rom_path).map_err(|e| format!("{rom_path}: {e}"))?;
    let mut c = game::CGame::new(rom_path).ok_or("the C game was already started in this process")?;
    let mut r = sm_game::Game::new(Arc::new(sm_rom::Rom::load(bytes).map_err(|e| e.to_string())?));

    fn first_diff<T: PartialEq + Copy>(a: &[T], b: &[T]) -> Option<usize> {
        a.iter().zip(b).position(|(x, y)| x != y)
    }

    let mut frames_ok = 0;
    for frame in 0..max_frames {
        let pad = script.pad(frame);
        c.run_frame(pad);
        r.run_frame(sm_game::Joypad::from_bits(pad));
        if let Some(name) = r.unported() {
            let addr =
                r.unported_addr().map(|a| format!(" at ${:02X}:{:04X}", a >> 16, a & 0xFFFF)).unwrap_or_default();
            eprintln!("frame {frame}: Rust reached an unported function: {name}{addr}");
            break;
        }
        let ppu = r.ppu().mem();
        let report = |what: &str, i: usize, cv: String, rv: String, loc: String| {
            Err(format!(
                "frame {frame}: {what} differs at index {i:#X}{loc}: C={cv} Rust={rv} ({frames_ok} identical frames before)"
            ))
        };
        if let Some(i) = first_diff(c.wram(), &r.m.wram[..]) {
            return report(
                "WRAM",
                i,
                format!("{:02X}", c.wram()[i]),
                format!("{:02X}", r.m.wram[i]),
                format!(" ({})", var_name(i)),
            );
        }
        if let Some(i) = first_diff(c.sram(), &r.m.sram[..]) {
            return report("SRAM", i, format!("{:02X}", c.sram()[i]), format!("{:02X}", r.m.sram[i]), String::new());
        }
        if let Some(i) = first_diff(c.vram(), &ppu.vram[..]) {
            return report("VRAM", i, format!("{:04X}", c.vram()[i]), format!("{:04X}", ppu.vram[i]), String::new());
        }
        if let Some(i) = first_diff(c.cgram(), &ppu.cgram[..]) {
            return report("CGRAM", i, format!("{:04X}", c.cgram()[i]), format!("{:04X}", ppu.cgram[i]), String::new());
        }
        if let Some(i) = first_diff(c.oam(), &ppu.oam[..]) {
            return report("OAM", i, format!("{:04X}", c.oam()[i]), format!("{:04X}", ppu.oam[i]), String::new());
        }
        if let Some(i) = first_diff(c.high_oam(), &ppu.high_oam[..]) {
            return report(
                "OAM alta",
                i,
                format!("{:02X}", c.high_oam()[i]),
                format!("{:02X}", ppu.high_oam[i]),
                String::new(),
            );
        }
        let px = r.ppu().frame().pixels();
        if let Some(i) = first_diff(c.pixels(), px) {
            return report(
                "PIXELS",
                i,
                format!("{:06X}", c.pixels()[i]),
                format!("{:06X}", px[i]),
                format!(" (x={}, y={})", i % 256, i / 256),
            );
        }
        frames_ok += 1;
    }
    Ok(frames_ok)
}

/// Name of the WRAM variable containing `addr` (looked up in the generated vars.rs).
pub fn var_name(addr: usize) -> String {
    let src = include_str!("../../sm-types/src/vars.rs");
    let mut best: Option<(usize, &str)> = None;
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("pub const ") else { continue };
        let Some((name, tail)) = rest.split_once(':') else { continue };
        let Some(hex) = tail.split("0x").nth(1) else { continue };
        let Ok(a) = usize::from_str_radix(&hex[..5], 16) else { continue };
        if !tail.contains("Wram") && !name.ends_with("_ADDR") {
            continue;
        }
        if a <= addr && best.is_none_or(|(b, _)| a > b) {
            best = Some((a, name));
        }
    }
    match best {
        Some((a, n)) => format!("{n}+{:#X}", addr - a),
        None => "?".into(),
    }
}
