// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! The bits of a frame, most significant first.

use crate::{eof, Result};

pub(crate) struct Bits<'a> {
    data: &'a [u8],
    /// The position of the next bit, counted from the start of `data`.
    pub(crate) bit: usize,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(data: &'a [u8], byte: usize) -> Bits<'a> {
        Bits { data, bit: byte * 8 }
    }

    pub(crate) fn read_bit(&mut self) -> Result<bool> {
        let byte = self.bit / 8;
        if byte >= self.data.len() {
            return eof();
        }
        let b = (self.data[byte] >> (7 - (self.bit % 8) as u8)) & 1;
        self.bit += 1;
        Ok(b == 1)
    }

    /// The next `n` bits, 0 to 32, as a number.
    pub(crate) fn read(&mut self, n: u32) -> Result<u32> {
        let mut v: u64 = 0;
        let mut k = 0;
        while k < n {
            let byte = self.bit / 8;
            if byte >= self.data.len() {
                return eof();
            }
            let off = self.bit % 8;
            let left = 8 - off as u32;
            if off == 0 && n - k >= 8 {
                v = (v << 8) | self.data[byte] as u64;
                self.bit += 8;
                k += 8;
            } else {
                let take = if left < n - k { left } else { n - k };
                let bits = (self.data[byte] as u32 >> (left - take)) & ((1u32 << take) - 1);
                v = (v << take) | bits as u64;
                self.bit += take as usize;
                k += take;
            }
        }
        Ok(v as u32)
    }

    /// The number of zeros before the next one, which it takes too.
    pub(crate) fn read_unary(&mut self) -> Result<u32> {
        let mut n: u32 = 0;
        loop {
            let byte = self.bit / 8;
            if byte >= self.data.len() {
                return eof();
            }
            if self.bit % 8 == 0 && self.data[byte] == 0 {
                n = n.wrapping_add(8);
                self.bit += 8;
            } else if (self.data[byte] >> (7 - (self.bit % 8) as u8)) & 1 == 1 {
                self.bit += 1;
                return Ok(n);
            } else {
                n = n.wrapping_add(1);
                self.bit += 1;
            }
        }
    }

    /// The byte after the last bit read, or after the current byte if it was read in part.
    pub(crate) fn next_byte(&self) -> usize {
        (self.bit + 7) / 8
    }
}
