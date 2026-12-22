// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! A writer of FLAC streams for the tests and the bench: bits, CRCs, metadata blocks and frames of every kind of
//! subframe. It writes what it is told, also streams that break the format, so that the decoders' checks are tried.

pub struct Bits {
    pub bytes: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    pub fn new() -> Bits {
        Bits { bytes: Vec::new(), acc: 0, n: 0 }
    }

    pub fn put(&mut self, v: u64, bits: u32) {
        let mut k = bits;
        while k > 0 {
            k -= 1;
            self.acc = self.acc << 1 | (v >> k) & 1;
            self.n += 1;
            if self.n == 8 {
                self.bytes.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }

    pub fn unary(&mut self, zeros: u32) {
        for _ in 0..zeros {
            self.put(0, 1);
        }
        self.put(1, 1);
    }

    pub fn align(&mut self) {
        while self.n != 0 {
            self.put(0, 1);
        }
    }
}

pub fn crc8(d: &[u8]) -> u8 {
    let mut c: u8 = 0;
    for &b in d {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { c << 1 ^ 7 } else { c << 1 };
        }
    }
    c
}

pub fn crc16(d: &[u8]) -> u16 {
    let mut c: u16 = 0;
    for &b in d {
        c ^= (b as u16) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { c << 1 ^ 0x8005 } else { c << 1 };
        }
    }
    c
}

/// A metadata block's header.
pub fn block_header(out: &mut Vec<u8>, last: bool, kind: u8, length: u32) {
    out.push((last as u8) << 7 | kind);
    out.extend_from_slice(&length.to_be_bytes()[1..]);
}

pub struct StreamInfo {
    pub min_block: u16,
    pub max_block: u16,
    pub min_frame: u32,
    pub max_frame: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bps: u32,
    pub samples: u64,
    pub md5: [u8; 16],
}

pub fn streaminfo(out: &mut Vec<u8>, last: bool, s: &StreamInfo) {
    block_header(out, last, 0, 34);
    let mut b = Bits::new();
    b.put(s.min_block as u64, 16);
    b.put(s.max_block as u64, 16);
    b.put(s.min_frame as u64, 24);
    b.put(s.max_frame as u64, 24);
    b.put(s.sample_rate as u64, 20);
    b.put((s.channels - 1) as u64, 3);
    b.put((s.bps - 1) as u64, 5);
    b.put(s.samples, 36);
    out.extend_from_slice(&b.bytes);
    out.extend_from_slice(&s.md5);
}

pub fn vorbis_comment(out: &mut Vec<u8>, last: bool, vendor: &[u8], comments: &[Vec<u8>]) {
    let mut body = Vec::new();
    body.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    body.extend_from_slice(vendor);
    body.extend_from_slice(&(comments.len() as u32).to_le_bytes());
    for c in comments {
        body.extend_from_slice(&(c.len() as u32).to_le_bytes());
        body.extend_from_slice(c);
    }
    block_header(out, last, 4, body.len() as u32);
    out.extend_from_slice(&body);
}

/// The UTF-8-like number of a frame header.
pub fn var_int(out: &mut Vec<u8>, v: u64) {
    if v < 0x80 {
        out.push(v as u8);
        return;
    }
    let mut n = 2;
    while n < 7 && v >= 1u64 << (5 * n + 1) {
        n += 1;
    }
    let first_bits = 7 - n;
    out.push(((0xff00u32 >> n) as u8) | (v >> (6 * (n - 1))) as u8 & ((1u8 << first_bits) - 1));
    for i in (0..n - 1).rev() {
        out.push(0x80 | (v >> (6 * i)) as u8 & 0x3f);
    }
}

pub enum Sub {
    Constant(i64),
    Verbatim(Vec<i64>),
    /// Order, warm-up samples, residual.
    Fixed(u32, Vec<i64>, Residual),
    /// Precision, shift, coefficients (as written: newest first), warm-up, residual.
    Lpc(u32, i32, Vec<i64>, Vec<i64>, Residual),
}

pub struct Residual {
    /// 0 for 4-bit parameters, 1 for 5-bit ones.
    pub method: u32,
    pub order: u32,
    /// For each partition: its parameter and its residuals.
    pub parts: Vec<(u32, Vec<i64>)>,
}

pub fn zigzag(v: i64) -> u64 {
    if v >= 0 { (v as u64) << 1 } else { ((-v - 1) as u64) << 1 | 1 }
}

pub fn subframe(b: &mut Bits, bps: u32, wasted: u32, s: &Sub) {
    b.put(0, 1);
    let code = match s {
        Sub::Constant(_) => 0,
        Sub::Verbatim(_) => 1,
        Sub::Fixed(o, _, _) => 8 + o,
        Sub::Lpc(_, _, c, _, _) => 32 + c.len() as u32 - 1,
    };
    b.put(code as u64, 6);
    if wasted > 0 {
        b.put(1, 1);
        b.unary(wasted - 1);
    } else {
        b.put(0, 1);
    }
    let w = bps - wasted;
    let mask = if w >= 64 { u64::MAX } else { (1u64 << w) - 1 };
    match s {
        Sub::Constant(v) => b.put(*v as u64 & mask, w),
        Sub::Verbatim(vs) => {
            for v in vs {
                b.put(*v as u64 & mask, w);
            }
        }
        Sub::Fixed(_, warm, r) => {
            for v in warm {
                b.put(*v as u64 & mask, w);
            }
            residual(b, r);
        }
        Sub::Lpc(prec, shift, coefs, warm, r) => {
            for v in warm {
                b.put(*v as u64 & mask, w);
            }
            b.put((*prec - 1) as u64, 4);
            b.put(*shift as u64 & 31, 5);
            for c in coefs {
                b.put(*c as u64 & ((1u64 << prec) - 1), *prec);
            }
            residual(b, r);
        }
    }
}

pub fn residual(b: &mut Bits, r: &Residual) {
    b.put(r.method as u64, 2);
    b.put(r.order as u64, 4);
    let pbits = if r.method == 0 { 4 } else { 5 };
    for (param, vs) in &r.parts {
        b.put(*param as u64, pbits);
        for v in vs {
            let z = zigzag(*v);
            b.unary((z >> param) as u32);
            b.put(z & ((1u64 << param) - 1), *param);
        }
    }
}

pub struct Header {
    pub variable: bool,
    /// The 4-bit block-size code and, for codes 6 and 7, the size.
    pub bs_code: u8,
    pub block_size: u32,
    /// The 4-bit sample-rate code and, for codes 12 to 14, the value written.
    pub sr_code: u8,
    pub sr_value: u32,
    /// The 4-bit channel code and the 3-bit bps code.
    pub ch_code: u8,
    pub bps_code: u8,
    pub number: u64,
}

/// A frame: its header, the subframes (each with its bps and wasted bits) and both CRCs.
pub fn frame(out: &mut Vec<u8>, h: &Header, subs: &[(u32, u32, Sub)]) {
    let start = out.len();
    out.push(0xff);
    out.push(0xf8 | h.variable as u8);
    out.push(h.bs_code << 4 | h.sr_code);
    out.push(h.ch_code << 4 | h.bps_code << 1);
    var_int(out, h.number);
    if h.bs_code == 6 {
        out.push((h.block_size - 1) as u8);
    } else if h.bs_code == 7 {
        out.extend_from_slice(&((h.block_size - 1) as u16).to_be_bytes());
    }
    if h.sr_code == 12 {
        out.push(h.sr_value as u8);
    } else if h.sr_code == 13 || h.sr_code == 14 {
        out.extend_from_slice(&(h.sr_value as u16).to_be_bytes());
    }
    let c = crc8(&out[start..]);
    out.push(c);
    let mut b = Bits::new();
    for (bps, wasted, s) in subs {
        subframe(&mut b, *bps, *wasted, s);
    }
    b.align();
    out.extend_from_slice(&b.bytes);
    let c = crc16(&out[start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

/// The block-size code for a size, with 8 or 16 bits at the end of the header where no code fits.
pub fn bs_code(n: u32) -> u8 {
    match n {
        192 => 1,
        576 => 2,
        1152 => 3,
        2304 => 4,
        4608 => 5,
        256 => 8,
        512 => 9,
        1024 => 10,
        2048 => 11,
        4096 => 12,
        8192 => 13,
        16384 => 14,
        32768 => 15,
        n if n <= 256 => 6,
        _ => 7,
    }
}
