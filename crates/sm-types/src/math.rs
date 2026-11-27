//! Arithmetic with the exact semantics of the 65816 / SNES hardware.
//! Everything is explicitly `wrapping`: overflow is never UB or a panic.

/// `sign16(x)` from the decompiled code: bit 15 set.
#[inline(always)]
pub const fn sign16(x: u16) -> bool {
    (x as i16) < 0
}
#[inline(always)]
pub const fn sign8(x: u8) -> bool {
    (x as i8) < 0
}

/// Multiplication via the $4202/$4203 registers.
#[inline(always)]
pub const fn mult8x8(a: u8, b: u8) -> u16 {
    a as u16 * b as u16
}

/// Division via the $4204/$4206 registers. Division by zero yields 0xFFFF like the hardware.
#[inline(always)]
pub const fn snes_divide(a: u16, b: u8) -> u16 {
    if b == 0 { 0xFFFF } else { a / b as u16 }
}

/// Hardware division remainder. Division by zero returns the dividend.
#[inline(always)]
pub const fn snes_modulus(a: u16, b: u8) -> u16 {
    if b == 0 { a } else { a % b as u16 }
}

/// Equivalent to `AddToHiLo`: adds 32 bits to a (hi, lo) pair of 16-bit words.
#[inline(always)]
pub const fn add_hi_lo(hi: u16, lo: u16, v: u32) -> (u16, u16) {
    let t = ((hi as u32) << 16 | lo as u32).wrapping_add(v);
    ((t >> 16) as u16, t as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hw_div() {
        assert_eq!(snes_divide(10, 0), 0xFFFF);
        assert_eq!(snes_modulus(10, 0), 10);
        assert_eq!(add_hi_lo(0, 0xFFFF, 1), (1, 0));
    }
}
