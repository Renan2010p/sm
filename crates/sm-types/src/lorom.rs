//! Cartridge LoROM addressing (Super Metroid = LoROM, 3 MiB).

/// 24-bit 65816 bus address (`$BB:HHLL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Addr24(pub u32);

impl Addr24 {
    #[inline(always)]
    pub const fn new(bank: u8, addr: u16) -> Self {
        Self(((bank as u32) << 16) | addr as u32)
    }
    #[inline(always)]
    pub const fn bank(self) -> u8 {
        (self.0 >> 16) as u8
    }
    #[inline(always)]
    pub const fn addr(self) -> u16 {
        self.0 as u16
    }
    /// Offset in the ROM file (headerless), same computation as the C `RomFixedPtr`.
    #[inline(always)]
    pub const fn lorom_offset(self) -> usize {
        ((((self.0 >> 16) << 15) | (self.0 & 0x7FFF)) & 0x3F_FFFF) as usize
    }
    /// Inverse of [`Self::lorom_offset`], returning the FastROM mirror ($80+).
    #[inline(always)]
    pub const fn from_lorom_offset(off: usize) -> Self {
        let bank = (off >> 15) as u32 | 0x80;
        Self((bank << 16) | 0x8000 | (off as u32 & 0x7FFF))
    }
}

impl core::fmt::Display for Addr24 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "${:02X}:{:04X}", self.bank(), self.addr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        assert_eq!(Addr24(0x80_8000).lorom_offset(), 0);
        assert_eq!(Addr24(0x81_8000).lorom_offset(), 0x8000);
        assert_eq!(Addr24(0x00_8000).lorom_offset(), 0);
        assert_eq!(Addr24::from_lorom_offset(0x8123), Addr24(0x81_8123));
    }
}
