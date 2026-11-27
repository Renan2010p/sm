//! PPU windows: splits the line into up to 5 regions and tells in which of them a
//! layer is masked. Snes9x's algorithm, like `PpuWindows_Calc` in C.

use crate::regs::Regs;

const W1_INV: u32 = 1;
const W1_ENA: u32 = 2;
const W2_INV: u32 = 4;
const W2_ENA: u32 = 8;

/// `edges[i]..edges[i+1]` is region `i` (screen coordinates, may be
/// negative with widescreen). Bit `i` of `bits` = layer hidden in the region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Windows {
    pub edges: [i16; 8],
    pub nr: usize,
    pub bits: u8,
}

/// BG3 (layer 2) is Super Metroid's HUD: it never draws in the extra columns.
fn span(r: &Regs, layer: usize) -> (i16, i16) {
    if layer != 2 { (-(r.extra_left_cur as i16), 256 + r.extra_right_cur as i16) } else { (0, 256) }
}

impl Windows {
    pub fn clear(r: &Regs, layer: usize) -> Self {
        let (l, rt) = span(r, layer);
        let mut edges = [0; 8];
        edges[0] = l;
        edges[1] = rt;
        Self { edges, nr: 1, bits: 0 }
    }

    pub fn for_layer(r: &Regs, layer: usize, sub: usize) -> Self {
        if r.screen_windowed[sub] & (1 << layer) != 0 { Self::calc(r, layer) } else { Self::clear(r, layer) }
    }

    pub fn calc(r: &Regs, layer: usize) -> Self {
        let flags = r.windowsel >> (layer * 4);
        let mut w = Self::clear(r, layer);
        let right = w.edges[1];
        let (w1l, w1r) = (r.window1_left as i16, r.window1_right as i16 + 1);
        let (w2l, w2r) = (r.window2_left as i16, r.window2_right as i16 + 1);

        let w1_ena = flags & W1_ENA != 0 && r.window1_left <= r.window1_right;
        if w1_ena {
            if w1l > w.edges[0] {
                w.edges[w.nr] = w1l;
                w.nr += 1;
                w.edges[w.nr] = right;
            }
            if w1r < right {
                w.edges[w.nr] = w1r;
                w.nr += 1;
                w.edges[w.nr] = right;
            }
        }
        let w2_ena = flags & W2_ENA != 0 && r.window2_left <= r.window2_right;
        if w2_ena {
            let mut i = 0;
            i = w.insert_from(i, w2l);
            w.insert_from(i, w2r);
        }

        let mut w1_bits = if w1_ena { w.span_bits(w1l, w1r) } else { 0 };
        if flags & (W1_ENA | W1_INV) == W1_ENA | W1_INV {
            w1_bits = !w1_bits;
        }
        let mut w2_bits = if w2_ena { w.span_bits(w2l, w2r) } else { 0 };
        if flags & (W2_ENA | W2_INV) == W2_ENA | W2_INV {
            w2_bits = !w2_bits;
        }
        w.bits = w1_bits | w2_bits;
        w
    }

    /// Searches for `t` starting at `i`; if a larger edge comes first, inserts `t`
    /// there. Returns the position where it stopped (same as the C `for`).
    fn insert_from(&mut self, mut i: usize, t: i16) -> usize {
        while i <= self.nr && t != self.edges[i] {
            if t < self.edges[i] {
                for j in (i..=self.nr).rev() {
                    self.edges[j + 1] = self.edges[j];
                }
                self.nr += 1;
                self.edges[i] = t;
                break;
            }
            i += 1;
        }
        i
    }

    fn span_bits(&self, from: i16, to: i16) -> u8 {
        let edges = &self.edges[..=self.nr];
        let Some(i) = edges.iter().position(|&e| e == from) else { return 0 };
        let Some(j) = edges[i..].iter().position(|&e| e == to).map(|k| k + i) else { return 0 };
        ((((1u32 << (j - i)) - 1) << i) & 0xFF) as u8
    }
}
