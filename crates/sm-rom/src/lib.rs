//! Super Metroid ROM: loading, copier header removal, verification and
//! ROM hack detection. `no_std` + `alloc`.
//!
//! The game *never* gets the ROM embedded in the binary: users supply their own.
#![no_std]
extern crate alloc;

pub mod patch;

use alloc::boxed::Box;
use alloc::vec::Vec;
use sha1::{Digest, Sha1};
use sm_types::Addr24;

/// SHA-1 of the headerless NTSC (U/JU) ROM the C port uses as its reference.
pub const VANILLA_SHA1: [u8; 20] = hex20("da957f0d63d14cb441d215462904c4fa8519c613");

const fn hex20(s: &str) -> [u8; 20] {
    const fn nib(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("invalid hex"),
        }
    }
    let b = s.as_bytes();
    let mut out = [0u8; 20];
    let mut i = 0;
    while i < 20 {
        out[i] = nib(b[2 * i]) << 4 | nib(b[2 * i + 1]);
        i += 1;
    }
    out
}

/// Maximum addressable size in LoROM (banks $80-$FF → 4 MiB).
pub const MAX_ROM_SIZE: usize = 0x40_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RomError {
    TooSmall(usize),
    TooLarge(usize),
    NotLoRom,
    Patch(patch::PatchError),
}

impl core::fmt::Display for RomError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooSmall(n) => write!(f, "ROM too small ({n} bytes)"),
            Self::TooLarge(n) => write!(f, "ROM too large ({n} bytes; max 4 MiB)"),
            Self::NotLoRom => write!(f, "internal header does not look like LoROM"),
            Self::Patch(e) => write!(f, "patch: {e}"),
        }
    }
}
impl core::error::Error for RomError {}

/// Classification of the loaded ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RomKind {
    /// Bit-for-bit identical to the reference ROM.
    Vanilla,
    /// Modified ROM. Data-only hacks work; changes to 65816 code
    /// are detected with [`Rom::range_matches`] and reported (see ARCHITECTURE.md).
    Hack,
}

/// Immutable ROM, shareable across threads (`Sync`) without copying.
pub struct Rom {
    /// Image mirrored up to the next power of 2 (like the cartridge/`snes_loadRom`).
    data: Box<[u8]>,
    /// Real file size (without mirroring).
    len: usize,
    sha1: [u8; 20],
    kind: RomKind,
}

/// Mirrors `data` up to the next power of 2, repeating the last incomplete
/// block (e.g. 3 MiB → 4 MiB with the 3rd MiB repeated), same as the C code.
fn mirror_to_pow2(mut data: Vec<u8>) -> Vec<u8> {
    let target = data.len().next_power_of_two();
    let mut len = data.len();
    data.resize(target, 0);
    let mut test = 1;
    while len != target {
        if len & test != 0 {
            data.copy_within(len - test..len, len);
            len += test;
        }
        test *= 2;
    }
    data
}

impl Rom {
    /// Loads bytes from a `.smc/.sfc`, stripping the 512-byte header if present.
    pub fn load(mut bytes: Vec<u8>) -> Result<Self, RomError> {
        if bytes.len() % 0x8000 == 0x200 {
            bytes.drain(..0x200);
        }
        if bytes.len() < 0x8000 {
            return Err(RomError::TooSmall(bytes.len()));
        }
        if bytes.len() > MAX_ROM_SIZE {
            return Err(RomError::TooLarge(bytes.len()));
        }
        // Map mode at $00:FFD5 (offset 0x7FD5): 0x20/0x30 = LoROM.
        if bytes[0x7FD5] & 0x0F != 0 {
            return Err(RomError::NotLoRom);
        }
        let sha1: [u8; 20] = Sha1::digest(&bytes).into();
        let kind = if sha1 == VANILLA_SHA1 { RomKind::Vanilla } else { RomKind::Hack };
        let len = bytes.len();
        Ok(Self { data: mirror_to_pow2(bytes).into_boxed_slice(), len, sha1, kind })
    }

    /// Applies a patch (IPS/BPS detected by magic) to this ROM and reloads.
    pub fn with_patch(self, patch_bytes: &[u8]) -> Result<Self, RomError> {
        let out = patch::apply(self.bytes(), patch_bytes).map_err(RomError::Patch)?;
        Self::load(out)
    }

    pub fn kind(&self) -> RomKind {
        self.kind
    }
    pub fn sha1(&self) -> &[u8; 20] {
        &self.sha1
    }
    /// Bytes of the original file (without mirroring).
    pub fn bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
    /// Internal title (21 ASCII bytes at $00:FFC0).
    pub fn title(&self) -> &[u8] {
        &self.data[0x7FC0..0x7FD5]
    }

    /// ROM slice starting at a bus address. Reads past the end
    /// mirror (like the cartridge), never panic.
    #[inline]
    pub fn slice_from(&self, addr: Addr24) -> &[u8] {
        let off = addr.lorom_offset() & (self.data.len() - 1);
        &self.data[off..]
    }

    #[inline(always)]
    pub fn u8(&self, addr: Addr24) -> u8 {
        self.data[addr.lorom_offset() & (self.data.len() - 1)]
    }
    #[inline(always)]
    pub fn u16(&self, addr: Addr24) -> u16 {
        let lo = self.u8(addr);
        let hi = self.u8(Addr24(addr.0.wrapping_add(1)));
        u16::from_le_bytes([lo, hi])
    }
    #[inline(always)]
    pub fn u24(&self, addr: Addr24) -> u32 {
        self.u16(addr) as u32 | (self.u8(Addr24(addr.0.wrapping_add(2))) as u32) << 16
    }

    /// `true` if the bytes `[addr, addr+len)` match the vanilla ROM
    /// `reference`. Used to warn which code functions a hack changed
    /// (the native port does not reproduce those).
    pub fn range_matches(&self, reference: &Rom, addr: Addr24, len: usize) -> bool {
        let a = addr.lorom_offset();
        match (self.data.get(a..a + len), reference.data.get(a..a + len)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn fake_rom() -> Vec<u8> {
        let mut v = vec![0u8; 0x10000];
        v[0x7FD5] = 0x30;
        v[0x8000] = 0x34;
        v[0x8001] = 0x12;
        v
    }

    #[test]
    fn strips_copier_header_and_reads() {
        let mut v = vec![0xEEu8; 0x200];
        v.extend(fake_rom());
        let rom = Rom::load(v).unwrap();
        assert_eq!(rom.kind(), RomKind::Hack);
        assert_eq!(rom.u16(Addr24(0x81_8000)), 0x1234);
    }

    #[test]
    fn mirrors_like_cartridge() {
        let m = mirror_to_pow2((0..6u8).collect());
        assert_eq!(m, [0, 1, 2, 3, 4, 5, 4, 5]);
        let m = mirror_to_pow2((0..3u8).collect());
        assert_eq!(m, [0, 1, 2, 2]);
    }
}
