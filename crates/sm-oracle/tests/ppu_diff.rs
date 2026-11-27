//! Differential test: the same random sequence of register writes
//! goes to the C PPU and to the Rust one; the frames must be identical.
#![cfg(oracle)]

use sm_oracle::ppu::CReferencePpu;
use snes_ppu::{Ppu, VISIBLE_LINES};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn byte(&mut self) -> u8 {
        (self.next() >> 32) as u8
    }
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 33) as u32 % n
    }
    fn chance(&mut self, pct: u32) -> bool {
        self.below(100) < pct
    }
}

struct Both {
    c: CReferencePpu,
    r: Ppu,
}

impl Both {
    fn write(&mut self, adr: u8, val: u8) {
        self.c.write(adr, val);
        self.r.write(adr, val);
    }
}

/// Random value for a register, biased towards "playable" configurations.
fn reg_value(rng: &mut Rng, adr: u8) -> u8 {
    let v = rng.byte();
    match adr {
        0x00 => {
            if rng.chance(85) { 0x0F - (rng.below(3) as u8) } else { v } // almost always visible
        }
        0x05 => {
            if rng.chance(75) {
                0x01 | (v & 0x08)
            } else {
                0x07
            }
        }
        0x06 => 0,        // mosaic: neither implements it in the fast renderer
        0x33 => v & 0x46, // no screen interlace/pseudo-hires (unsupported)
        _ => v,
    }
}

const RENDER_REGS: &[u8] = &[
    0x00, 0x01, 0x05, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x1A, 0x1B,
    0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
    0x31, 0x32, 0x33,
];

fn fill_memory(rng: &mut Rng, b: &mut Both) {
    b.write(0x15, 0x80);
    b.write(0x16, 0);
    b.write(0x17, 0);
    for _ in 0..0x8000 {
        let (lo, hi) = (rng.byte(), rng.byte());
        // Sparse VRAM: lots of transparent pixels, like in a real game.
        let keep = rng.chance(60);
        b.write(0x18, if keep { lo } else { 0 });
        b.write(0x19, if keep { hi } else { 0 });
    }
    b.write(0x21, 0);
    for _ in 0..512 {
        let v = rng.byte();
        b.write(0x22, v);
    }
    b.write(0x02, 0);
    b.write(0x03, 0);
    for _ in 0..544 {
        let v = rng.byte();
        b.write(0x04, v);
    }
}

fn run_case(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut b = Both { c: CReferencePpu::new(), r: Ppu::new() };
    fill_memory(&mut rng, &mut b);
    for &adr in RENDER_REGS {
        let v = reg_value(&mut rng, adr);
        b.write(adr, v);
        if matches!(adr, 0x0D..=0x14 | 0x1B..=0x20) {
            let v = reg_value(&mut rng, adr); // double-write registers
            b.write(adr, v);
        }
    }

    for frame in 0..2 {
        b.c.run_line(0);
        b.r.begin_frame();
        for line in 1..=VISIBLE_LINES {
            // Simulated HDMA: a few writes between lines.
            if rng.chance(30) {
                for _ in 0..=rng.below(3) {
                    let adr = RENDER_REGS[rng.below(RENDER_REGS.len() as u32) as usize];
                    let v = reg_value(&mut rng, adr);
                    b.write(adr, v);
                }
            }
            // Now and then, a CGRAM/VRAM write in the middle of the frame.
            if rng.chance(3) {
                let (i, lo, hi) = (rng.byte(), rng.byte(), rng.byte());
                b.write(0x21, i);
                b.write(0x22, lo);
                b.write(0x22, hi);
            }
            b.c.run_line(line as i32);
            b.r.run_line(line);
        }
        b.c.handle_vblank();
        b.r.handle_vblank();
        let regs = b.r.regs;
        let f = b.r.end_frame();
        NONBLACK.fetch_add(f.pixels().iter().filter(|&&p| p != 0).count(), std::sync::atomic::Ordering::Relaxed);
        TOTAL.fetch_add(f.pixels().len(), std::sync::atomic::Ordering::Relaxed);
        for y in 0..VISIBLE_LINES {
            let (cr, rr) = (b.c.row(y), f.row(y));
            if cr != rr {
                let x = cr.iter().zip(rr).position(|(a, b)| a != b).unwrap();
                panic!(
                    "seed {seed} frame {frame}: line {y} differs from x={x}: C={:06X} Rust={:06X}\nregs Rust: {:#?}",
                    cr[x], rr[x], regs
                );
            }
        }
    }
}

static NONBLACK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TOTAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[test]
fn rust_ppu_matches_c_ppu_on_random_scenes() {
    let n: u64 = std::env::var("PPU_DIFF_CASES").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    for seed in 0..n {
        run_case(seed);
    }
    // Make sure the test compares real images, not black screens.
    let (nb, total) =
        (NONBLACK.load(std::sync::atomic::Ordering::Relaxed), TOTAL.load(std::sync::atomic::Ordering::Relaxed));
    eprintln!("non-black pixels: {nb} of {total} ({:.0}%)", nb as f64 * 100.0 / total as f64);
    assert!(nb * 4 > total, "random scenes too dark for the test to mean anything");
}

/// `cargo test -p sm-oracle --release -- --ignored --nocapture bench`
#[test]
#[ignore]
fn bench_render_c_vs_rust() {
    use std::time::Instant;
    const FRAMES: u32 = 2000;
    let mut rng = Rng(12345);
    let mut b = Both { c: CReferencePpu::new(), r: Ppu::new() };
    fill_memory(&mut rng, &mut b);
    // Typical game scene: mode 1, BG1+BG2+BG3+OBJ, color math on BG3 (HUD/fog).
    for (adr, v) in [
        (0x00, 0x0F),
        (0x01, 0x02),
        (0x05, 0x09),
        (0x07, 0x51),
        (0x08, 0x49),
        (0x09, 0x5A),
        (0x0B, 0x00),
        (0x0C, 0x04),
        (0x2C, 0x17),
        (0x2D, 0x04),
        (0x30, 0x02),
        (0x31, 0x02),
    ] {
        b.write(adr, v);
    }
    // Overrides for investigation: BENCH_REGS="2c=01,31=00"
    if let Ok(over) = std::env::var("BENCH_REGS") {
        for kv in over.split(',').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap();
            b.write(u8::from_str_radix(k, 16).unwrap(), u8::from_str_radix(v, 16).unwrap());
        }
    }
    let t = Instant::now();
    for _ in 0..FRAMES {
        b.c.run_line(0);
        for line in 1..=224 {
            b.c.run_line(line);
        }
    }
    let c = t.elapsed();
    let t = Instant::now();
    for _ in 0..FRAMES {
        b.r.begin_frame();
        for line in 1..=VISIBLE_LINES {
            b.r.run_line(line);
        }
        std::hint::black_box(b.r.end_frame());
    }
    let r = t.elapsed();
    let per = |d: std::time::Duration| d.as_secs_f64() * 1e6 / FRAMES as f64;
    eprintln!("C:    {:7.1} µs/frame", per(c));
    eprintln!(
        "Rust: {:7.1} µs/frame ({}) → {:.2}x",
        per(r),
        if cfg!(feature = "parallel") { "parallel" } else { "1 thread" },
        per(c) / per(r)
    );
}
