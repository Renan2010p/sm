//! Headless capture: `sm-shot [--input "1700:start,1800:a"] rom.smc FRAME out.png [FRAME out.png ...]`
//! Runs the game headless up to each requested frame and saves the image as PNG.
//! `--input`: each `frame:buttons` entry holds the buttons for 4 frames.

use std::io::Write;
use std::sync::Arc;

use sm_game::{Game, Joypad};
use snes_ppu::Frame;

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

/// 8-bit RGB PNG with "stored" deflate (no compression): simple and dependency-free.
fn write_png(path: &str, f: &Frame) -> std::io::Result<()> {
    let (w, h) = (f.width(), f.height());
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for &p in f.row(y) {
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

/// Script `frame:button+button,...` → joypad per frame.
fn parse_input(s: &str) -> Vec<(u64, u16)> {
    s.split(',')
        .filter(|x| !x.trim().is_empty())
        .map(|item| {
            let (f, b) = item.trim().split_once(':').expect("expected frame:buttons");
            let bits = b.split('+').fold(0u16, |acc, n| {
                acc | match n {
                    "b" => Joypad::B,
                    "y" => Joypad::Y,
                    "select" => Joypad::SELECT,
                    "start" => Joypad::START,
                    "up" => Joypad::UP,
                    "down" => Joypad::DOWN,
                    "left" => Joypad::LEFT,
                    "right" => Joypad::RIGHT,
                    "a" => Joypad::A,
                    "x" => Joypad::X,
                    "l" => Joypad::L,
                    "r" => Joypad::R,
                    o => panic!("unknown button: {o}"),
                }
            });
            (f.parse().expect("numeric frame"), bits)
        })
        .collect()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let script = match args.iter().position(|a| a == "--input") {
        Some(i) => {
            let s = parse_input(&args[i + 1]);
            args.drain(i..i + 2);
            s
        }
        None => Vec::new(),
    };
    if args.len() < 3 || args.len().is_multiple_of(2) {
        eprintln!("usage: sm-shot rom.smc FRAME out.png [FRAME out.png ...]");
        std::process::exit(2);
    }
    let rom = sm_rom::Rom::load(std::fs::read(&args[0]).expect("read ROM")).expect("invalid ROM");
    let mut game = Game::new(Arc::new(rom));
    let mut shots: Vec<(u64, &str)> =
        args[1..].chunks(2).map(|p| (p[0].parse().expect("numeric FRAME"), p[1].as_str())).collect();
    shots.sort_by_key(|s| s.0);
    for (target, path) in shots {
        while game.frame_counter <= target {
            let f = game.frame_counter;
            let pad = script.iter().filter(|(s, _)| f >= *s && f < s + 4).fold(0, |a, (_, b)| a | b);
            game.run_frame(Joypad::from_bits(pad));
            if let Some(name) = game.unported() {
                eprintln!("frame {}: not ported yet ({name})", game.frame_counter);
                break;
            }
        }
        write_png(path, game.ppu().frame()).expect("save PNG");
        println!("frame {target} → {path}");
    }
}
