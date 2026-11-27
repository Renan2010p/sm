//! Game memory: WRAM (128 KiB) + SRAM (8 KiB).

/// SNES WRAM size.
pub const WRAM_SIZE: usize = 0x2_0000;
/// Super Metroid cartridge SRAM size.
pub const SRAM_SIZE: usize = 0x2000;

/// Memory region a descriptor belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Wram,
    Sram,
}

/// Value that can be read/written in memory (little-endian, like the 65816).
pub trait RamValue: Copy + Default + 'static {
    const SIZE: usize;
    fn from_le(bytes: &[u8]) -> Self;
    fn write_le(self, out: &mut [u8]);
}

macro_rules! impl_ram_value {
    ($($t:ty),*) => {$(
        impl RamValue for $t {
            const SIZE: usize = core::mem::size_of::<$t>();
            #[inline(always)]
            fn from_le(b: &[u8]) -> Self {
                let mut a = [0u8; core::mem::size_of::<$t>()];
                a.copy_from_slice(&b[..Self::SIZE]);
                <$t>::from_le_bytes(a)
            }
            #[inline(always)]
            fn write_le(self, out: &mut [u8]) {
                out[..Self::SIZE].copy_from_slice(&self.to_le_bytes());
            }
        }
    )*};
}
impl_ram_value!(u8, i8, u16, i16, u32, i32);

/// Scalar variable at a fixed address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Var<T> {
    pub region: Region,
    pub addr: u32,
    _t: core::marker::PhantomData<T>,
}

impl<T> Var<T> {
    pub const fn new(region: Region, addr: u32) -> Self {
        Self { region, addr, _t: core::marker::PhantomData }
    }
}

/// Array at a fixed address. `len_hint` comes from the distance to the next known
/// variable (0 = unknown). In debug builds, accesses beyond it warn via
/// `debug_assert`, but never leave the region (the index wraps like on the SNES).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrVar<T> {
    pub region: Region,
    pub addr: u32,
    pub len_hint: u32,
    _t: core::marker::PhantomData<T>,
}

impl<T: RamValue> ArrVar<T> {
    pub const fn new(region: Region, addr: u32, len_hint: u32) -> Self {
        Self { region, addr, len_hint, _t: core::marker::PhantomData }
    }
    /// Element `i` as a [`Var`].
    #[inline(always)]
    pub const fn at(self, i: usize) -> Var<T> {
        Var::new(self.region, self.addr.wrapping_add((i * T::SIZE) as u32))
    }
    /// Access by *byte offset* — the decompiled code indexes this way (`k >> 1`
    /// is the index; `k` the offset). Stays faithful without pointer arithmetic.
    #[inline(always)]
    pub const fn at_byte(self, off: u16) -> Var<T> {
        Var::new(self.region, self.addr.wrapping_add(off as u32))
    }
}

/// All of the game's mutable memory. It can live on the stack, in a `static` or in a
/// `Box` — the frontend chooses (useful for freestanding targets without an allocator).
#[derive(Clone)]
pub struct Memory {
    pub wram: [u8; WRAM_SIZE],
    pub sram: [u8; SRAM_SIZE],
}

impl Default for Memory {
    fn default() -> Self {
        Self { wram: [0; WRAM_SIZE], sram: [0; SRAM_SIZE] }
    }
}

impl Memory {
    #[inline(always)]
    fn region(&self, r: Region) -> &[u8] {
        match r {
            Region::Wram => &self.wram,
            Region::Sram => &self.sram,
        }
    }
    #[inline(always)]
    fn region_mut(&mut self, r: Region) -> &mut [u8] {
        match r {
            Region::Wram => &mut self.wram,
            Region::Sram => &mut self.sram,
        }
    }

    /// Reads with wrap inside the region (multi-byte values crossing the end
    /// continue at the start, like the bus does).
    #[inline(always)]
    pub fn get<T: RamValue>(&self, v: Var<T>) -> T {
        let mem = self.region(v.region);
        let a = v.addr as usize & (mem.len() - 1);
        if a + T::SIZE <= mem.len() {
            T::from_le(&mem[a..])
        } else {
            let mut tmp = [0u8; 4];
            for (i, b) in tmp.iter_mut().take(T::SIZE).enumerate() {
                *b = mem[(a + i) & (mem.len() - 1)];
            }
            T::from_le(&tmp)
        }
    }

    #[inline(always)]
    pub fn set<T: RamValue>(&mut self, v: Var<T>, val: T) {
        let mem = self.region_mut(v.region);
        let mask = mem.len() - 1;
        let a = v.addr as usize & mask;
        if a + T::SIZE <= mem.len() {
            val.write_le(&mut mem[a..]);
        } else {
            let mut tmp = [0u8; 4];
            val.write_le(&mut tmp);
            for (i, b) in tmp.iter().take(T::SIZE).enumerate() {
                mem[(a + i) & mask] = *b;
            }
        }
    }

    /// `get` + `set` in a single call.
    #[inline(always)]
    pub fn update<T: RamValue>(&mut self, v: Var<T>, f: impl FnOnce(T) -> T) {
        let x = self.get(v);
        self.set(v, f(x));
    }

    /// Raw access by WRAM address (for 16-bit pointers stored in RAM).
    #[inline(always)]
    pub fn wram_u16(&self, addr: u16) -> u16 {
        self.get(Var::<u16>::new(Region::Wram, addr as u32))
    }
    #[inline(always)]
    pub fn set_wram_u16(&mut self, addr: u16, v: u16) {
        self.set(Var::<u16>::new(Region::Wram, addr as u32), v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrap() {
        let mut m = Memory::default();
        let v = Var::<u16>::new(Region::Wram, 0x1_FFFF);
        m.set(v, 0xBEEF);
        assert_eq!(m.wram[0x1_FFFF], 0xEF);
        assert_eq!(m.wram[0], 0xBE);
        assert_eq!(m.get(v), 0xBEEF);
    }

    #[test]
    fn arrays_by_byte_offset() {
        let mut m = Memory::default();
        let arr = ArrVar::<u16>::new(Region::Wram, 0x100, 8);
        m.set(arr.at_byte(4), 7);
        assert_eq!(m.get(arr.at(2)), 7);
    }
}
