//! Tests with the real ROM. Looks for `sm.smc` at the workspace root or in `$SM_ROM`;
//! if it is missing the tests pass without checking anything (the ROM is not distributed).

use sm_rom::{Rom, RomKind};
use sm_types::Addr24;

fn rom() -> Option<Rom> {
    let path = std::env::var("SM_ROM").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../sm.smc").into());
    let bytes = std::fs::read(&path).ok()?;
    Some(Rom::load(bytes).expect("invalid ROM"))
}

macro_rules! need_rom {
    () => {
        match rom() {
            Some(r) => r,
            None => {
                eprintln!("sm.smc missing — test skipped");
                return;
            }
        }
    };
}

#[test]
fn vanilla_header() {
    let rom = need_rom!();
    assert_eq!(rom.kind(), RomKind::Vanilla);
    assert_eq!(rom.bytes().len(), 3 << 20);
    assert_eq!(rom.title(), b"Super Metroid        ");
}

#[test]
fn vectors_match_decompiled_addresses() {
    let rom = need_rom!();
    // Native vectors at $00:FFxx; addresses annotated in sm_80.c.
    assert_eq!(rom.u16(Addr24(0x00_FFFC)), 0x841C, "Vector_RESET_Async // 0x80841C");
    assert_eq!(rom.u16(Addr24(0x00_FFEA)), 0x9583, "Vector_NMI // 0x809583");
    // The FastROM ($80+) and SlowROM ($00+) mirrors point to the same bytes.
    assert_eq!(rom.u24(Addr24(0x80_841C)), rom.u24(Addr24(0x00_841C)));
}

#[test]
fn ips_patch_turns_rom_into_hack() {
    let rom = need_rom!();
    let vanilla = Rom::load(rom.bytes().to_vec()).unwrap();
    // 1-byte patch at $82:8948 (RunOneFrameOfGame).
    let off = Addr24(0x82_8948).lorom_offset();
    let old = rom.bytes()[off];
    let mut p = b"PATCH".to_vec();
    p.extend([(off >> 16) as u8, (off >> 8) as u8, off as u8, 0, 1, old ^ 0xFF]);
    p.extend(b"EOF");
    let hacked = rom.with_patch(&p).unwrap();
    assert_eq!(hacked.kind(), RomKind::Hack);
    // Per-function detection: only the changed function stops matching vanilla.
    assert!(!hacked.range_matches(&vanilla, Addr24(0x82_8948), 4));
    assert!(hacked.range_matches(&vanilla, Addr24(0x80_841C), 64));
}
