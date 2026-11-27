//! IPS and BPS patching — the standard distribution format for hacks.

use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    UnknownFormat,
    Truncated,
    BadChecksum { what: &'static str },
    SourceMismatch,
}

impl core::fmt::Display for PatchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownFormat => f.write_str("unknown format (expected IPS or BPS)"),
            Self::Truncated => f.write_str("truncated patch"),
            Self::BadChecksum { what } => write!(f, "invalid CRC32 ({what})"),
            Self::SourceMismatch => f.write_str("BPS patch made for a different ROM"),
        }
    }
}

pub fn apply(src: &[u8], patch: &[u8]) -> Result<Vec<u8>, PatchError> {
    if patch.starts_with(b"PATCH") {
        apply_ips(src, patch)
    } else if patch.starts_with(b"BPS1") {
        apply_bps(src, patch)
    } else {
        Err(PatchError::UnknownFormat)
    }
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], PatchError> {
        let s = self.d.get(self.p..self.p + n).ok_or(PatchError::Truncated)?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, PatchError> {
        Ok(self.take(1)?[0])
    }
    fn be(&mut self, n: usize) -> Result<usize, PatchError> {
        Ok(self.take(n)?.iter().fold(0usize, |a, &b| a << 8 | b as usize))
    }
    fn vlq(&mut self) -> Result<usize, PatchError> {
        let (mut data, mut shift) = (0usize, 1usize);
        loop {
            let x = self.u8()? as usize;
            data = data
                .checked_add((x & 0x7F).checked_mul(shift).ok_or(PatchError::Truncated)?)
                .ok_or(PatchError::Truncated)?;
            if x & 0x80 != 0 {
                return Ok(data);
            }
            shift <<= 7;
            data += shift;
        }
    }
}

/// Output limit so a malicious patch cannot allocate without bound.
const MAX_OUT: usize = 16 << 20;

fn apply_ips(src: &[u8], patch: &[u8]) -> Result<Vec<u8>, PatchError> {
    let mut out = src.to_vec();
    let mut r = Reader { d: patch, p: 5 };
    loop {
        if r.d.get(r.p..r.p + 3) == Some(b"EOF") {
            r.p += 3;
            if let Ok(trunc) = r.be(3) {
                out.truncate(trunc);
            }
            return Ok(out);
        }
        let off = r.be(3)?;
        let len = r.be(2)?;
        let (data, len) = if len == 0 {
            let n = r.be(2)?;
            (None, n)
        } else {
            (Some(r.take(len)?), len)
        };
        let end = off + len;
        if end > MAX_OUT {
            return Err(PatchError::Truncated);
        }
        if out.len() < end {
            out.resize(end, 0);
        }
        match data {
            Some(d) => out[off..end].copy_from_slice(d),
            None => {
                let v = r.u8()?;
                out[off..end].fill(v);
            }
        }
    }
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

fn apply_bps(src: &[u8], patch: &[u8]) -> Result<Vec<u8>, PatchError> {
    if patch.len() < 4 + 12 {
        return Err(PatchError::Truncated);
    }
    let body_end = patch.len() - 12;
    let le = |i: usize| u32::from_le_bytes(patch[i..i + 4].try_into().unwrap_or([0; 4]));
    let (src_crc, dst_crc, patch_crc) = (le(body_end), le(body_end + 4), le(body_end + 8));
    if crc32(&patch[..body_end + 8]) != patch_crc {
        return Err(PatchError::BadChecksum { what: "patch" });
    }
    if crc32(src) != src_crc {
        return Err(PatchError::SourceMismatch);
    }
    let mut r = Reader { d: &patch[..body_end], p: 4 };
    let src_size = r.vlq()?;
    let dst_size = r.vlq()?;
    let meta = r.vlq()?;
    r.take(meta)?;
    if src_size != src.len() || dst_size > MAX_OUT {
        return Err(PatchError::SourceMismatch);
    }
    let mut out = Vec::with_capacity(dst_size);
    let (mut src_rel, mut dst_rel) = (0isize, 0isize);
    while r.p < r.d.len() {
        let cmd = r.vlq()?;
        let len = (cmd >> 2) + 1;
        if out.len() + len > dst_size {
            return Err(PatchError::Truncated);
        }
        match cmd & 3 {
            0 => {
                let o = out.len();
                out.extend_from_slice(src.get(o..o + len).ok_or(PatchError::Truncated)?);
            }
            1 => out.extend_from_slice(r.take(len)?),
            kind => {
                let d = r.vlq()?;
                let delta = if d & 1 != 0 { -((d >> 1) as isize) } else { (d >> 1) as isize };
                if kind == 2 {
                    src_rel += delta;
                    let s = usize::try_from(src_rel).map_err(|_| PatchError::Truncated)?;
                    out.extend_from_slice(src.get(s..s + len).ok_or(PatchError::Truncated)?);
                    src_rel += len as isize;
                } else {
                    dst_rel += delta;
                    for _ in 0..len {
                        let s = usize::try_from(dst_rel).map_err(|_| PatchError::Truncated)?;
                        let b = *out.get(s).ok_or(PatchError::Truncated)?;
                        out.push(b);
                        dst_rel += 1;
                    }
                }
            }
        }
    }
    if out.len() != dst_size || crc32(&out) != dst_crc {
        return Err(PatchError::BadChecksum { what: "output" });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn ips_basic_and_rle() {
        let src = vec![0u8; 8];
        let mut p = b"PATCH".to_vec();
        p.extend([0, 0, 1, 0, 2, 0xAA, 0xBB]); // offset 1, 2 bytes
        p.extend([0, 0, 5, 0, 0, 0, 3, 0x11]); // RLE offset 5, 3x 0x11
        p.extend(b"EOF");
        assert_eq!(apply(&src, &p).unwrap(), vec![0, 0xAA, 0xBB, 0, 0, 0x11, 0x11, 0x11]);
    }

    #[test]
    fn crc_known() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(apply(&[], b"nope"), Err(PatchError::UnknownFormat));
        assert_eq!(apply(&[], b"PATCH\0\0"), Err(PatchError::Truncated));
    }
}
