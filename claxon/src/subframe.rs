// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Subframes: constant, verbatim, fixed and LPC, with their residuals, as `claxon` reads them. Sign extension, Rice
//! values and both predictors are `flac_math`'s.

use crate::input::Bits;
use crate::{fmt_err, Error, Result};

enum Kind {
    Constant,
    Verbatim,
    Fixed(u32),
    Lpc(u32),
}

/// Decodes one subframe of `bps` bits a sample into `buffer`, whose length is the block size.
pub(crate) fn decode(bits: &mut Bits, bps: u32, buffer: &mut [i32]) -> Result<()> {
    if bits.read_bit()? {
        return fmt_err("invalid subframe header");
    }
    let n = bits.read(6)?;
    let kind = if n == 0 {
        Kind::Constant
    } else if n == 1 {
        Kind::Verbatim
    } else if (n & 0b111110 == 0b000010) || (n & 0b111100 == 0b000100) || (n & 0b110000 == 0b010000) {
        return fmt_err("invalid subframe header, encountered reserved value");
    } else if n & 0b111000 == 0b001000 {
        let order = n & 0b000111;
        if order > 4 {
            return fmt_err("invalid subframe header, encountered reserved value");
        }
        Kind::Fixed(order)
    } else {
        Kind::Lpc((n & 0b011111) + 1)
    };
    let wasted = if bits.read_bit()? { bits.read_unary()?.wrapping_add(1) } else { 0 };
    if wasted > 31 {
        return fmt_err("wasted bits per sample must not exceed 31");
    }
    if wasted >= bps {
        return fmt_err("subframe has no non-wasted bits");
    }
    let sf_bps = bps - wasted;
    match kind {
        Kind::Constant => {
            let s = flac_math::extend(bits.read(sf_bps)?, sf_bps) as i32;
            let mut i = 0;
            while i < buffer.len() {
                buffer[i] = s;
                i += 1;
            }
        }
        Kind::Verbatim => verbatim(bits, sf_bps, buffer)?,
        Kind::Fixed(order) => {
            if buffer.len() < order as usize {
                return fmt_err("invalid fixed subframe, order is larger than block size");
            }
            verbatim(bits, sf_bps, &mut buffer[..order as usize])?;
            let len = buffer.len();
            residual(bits, len, &mut buffer[order as usize..])?;
            let words = to_words(buffer);
            let out = flac_math::fixed(order, &words);
            from_words(&out, buffer);
        }
        Kind::Lpc(order) => {
            if buffer.len() < order as usize {
                return fmt_err("invalid LPC subframe, lpc order is larger than block size");
            }
            verbatim(bits, sf_bps, &mut buffer[..order as usize])?;
            let precision = bits.read(4)? + 1;
            if precision - 1 == 15 {
                return fmt_err("invalid subframe, qlp precision value invalid");
            }
            let shift = flac_math::extend(bits.read(5)?, 5);
            if shift >= 2147483648 {
                return Err(Error::Unsupported(
                    "a negative quantized linear predictor coefficient shift is not supported, please file a bug.",
                ));
            }
            let mut coefs: Vec<u16> = vec![0; order as usize];
            let mut k = order as usize;
            while k > 0 {
                k -= 1;
                coefs[k] = (flac_math::extend(bits.read(precision)?, precision) % 65536) as u16;
            }
            let len = buffer.len();
            residual(bits, len, &mut buffer[order as usize..])?;
            let words = to_words(buffer);
            let out = flac_math::lpc(&coefs, shift, &words);
            from_words(&out, buffer);
        }
    }
    if wasted > 0 {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = buffer[i].wrapping_shl(wasted);
            i += 1;
        }
    }
    Ok(())
}

fn verbatim(bits: &mut Bits, bps: u32, buffer: &mut [i32]) -> Result<()> {
    let mut i = 0;
    while i < buffer.len() {
        buffer[i] = flac_math::extend(bits.read(bps)?, bps) as i32;
        i += 1;
    }
    Ok(())
}

fn to_words(buffer: &[i32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(buffer.len());
    let mut i = 0;
    while i < buffer.len() {
        out.push(buffer[i] as u32);
        i += 1;
    }
    out
}

fn from_words(words: &[u32], buffer: &mut [i32]) {
    let mut i = 0;
    while i < buffer.len() && i < words.len() {
        buffer[i] = words[i] as i32;
        i += 1;
    }
}

/// The residuals of a subframe of `block_size` samples into `buffer`, which follows the warm-up samples.
fn residual(bits: &mut Bits, block_size: usize, buffer: &mut [i32]) -> Result<()> {
    let kind = bits.read(2)?;
    if kind > 1 {
        return fmt_err("invalid residual, encountered reserved value");
    }
    let order = bits.read(4)?;
    let n_partitions = 1usize << order;
    let per = block_size >> order;
    if block_size & (n_partitions - 1) != 0 {
        return fmt_err("invalid partition order");
    }
    let warm = block_size - buffer.len();
    if warm > per {
        return fmt_err("invalid residual");
    }
    let (param_bits, escape) = if kind == 0 { (4, 15) } else { (5, 31) };
    let mut start = 0;
    let mut len = per - warm;
    let mut part = 0;
    while part < n_partitions {
        let param = bits.read(param_bits)?;
        if param == escape {
            return Err(Error::Unsupported("unencoded binary is not yet implemented"));
        }
        let mut i = start;
        while i < start + len {
            let q = bits.read_unary()?;
            let r = bits.read(param)?;
            buffer[i] = flac_math::rice_signed((q << param) | r) as i32;
            i += 1;
        }
        start += len;
        len = per;
        part += 1;
    }
    Ok(())
}
