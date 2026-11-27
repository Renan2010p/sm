//! Joypad in the $4218 register format (as the game reads it).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Joypad(u16);

impl Joypad {
    pub const R: u16 = 0x0010;
    pub const L: u16 = 0x0020;
    pub const X: u16 = 0x0040;
    pub const A: u16 = 0x0080;
    pub const RIGHT: u16 = 0x0100;
    pub const LEFT: u16 = 0x0200;
    pub const DOWN: u16 = 0x0400;
    pub const UP: u16 = 0x0800;
    pub const START: u16 = 0x1000;
    pub const SELECT: u16 = 0x2000;
    pub const Y: u16 = 0x4000;
    pub const B: u16 = 0x8000;

    pub const fn from_bits(b: u16) -> Self {
        Self(b)
    }
    pub const fn bits(self) -> u16 {
        self.0
    }
    pub fn set(&mut self, button: u16, pressed: bool) {
        if pressed { self.0 |= button } else { self.0 &= !button }
    }
    /// Removes simultaneous opposite directions (the C code does the same in `RtlRunFrame`).
    pub const fn sanitized(self) -> Self {
        let mut b = self.0;
        if b & (Self::LEFT | Self::RIGHT) == Self::LEFT | Self::RIGHT {
            b &= !(Self::LEFT | Self::RIGHT);
        }
        if b & (Self::UP | Self::DOWN) == Self::UP | Self::DOWN {
            b &= !(Self::UP | Self::DOWN);
        }
        Self(b)
    }
}
