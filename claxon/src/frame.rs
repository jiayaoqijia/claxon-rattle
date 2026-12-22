// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Frames: the header with its CRC-8, the subframes of each channel, the stereo decorrelation and the CRC-16, with
//! `claxon`'s checks. The CRCs and the decorrelation are `flac_math`'s.

use crate::input::Bits;
use crate::{eof, fmt_err, subframe, Error, Result};

/// The samples of one frame, channel after channel.
pub struct Block {
    first_sample_number: u64,
    block_size: u32,
    channels: u32,
    buffer: Vec<i32>,
}

impl Block {
    /// A block of no samples.
    pub fn empty() -> Block {
        Block { first_sample_number: 0, block_size: 0, channels: 0, buffer: Vec::new() }
    }

    /// The number of the block's first sample in each channel.
    pub fn time(&self) -> u64 {
        self.first_sample_number
    }

    /// The number of samples in all channels together.
    pub fn len(&self) -> u32 {
        self.block_size * self.channels
    }

    /// The number of samples in each channel.
    pub fn duration(&self) -> u32 {
        self.block_size
    }

    /// The number of channels.
    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// The samples of channel `ch`.
    pub fn channel(&self, ch: u32) -> &[i32] {
        let bs = self.block_size as usize;
        &self.buffer[ch as usize * bs..(ch as usize + 1) * bs]
    }

    /// Sample `sample` of channel `ch`.
    pub fn sample(&self, ch: u32, sample: u32) -> i32 {
        self.buffer[ch as usize * self.block_size as usize + sample as usize]
    }

    /// The buffer of samples, for the next block to use.
    pub fn into_buffer(self) -> Vec<i32> {
        self.buffer
    }
}

/// A reader of frames.
pub struct FrameReader<'a> {
    data: &'a [u8],
    /// Where the next frame starts: the reader's own position, which every reader of frames moves on.
    pos: &'a mut usize,
}

enum Channels {
    Independent(u32),
    LeftSide,
    RightSide,
    MidSide,
}

fn var_int(d: &[u8], p: &mut usize) -> Result<u64> {
    if *p >= d.len() {
        *p = d.len();
        return eof();
    }
    let first = d[*p];
    *p += 1;
    let mut extra: u32 = 0;
    let mut mask_data: u8 = 0x7f;
    let mut mask_mark: u8 = 0x80;
    while first & mask_mark != 0 {
        extra += 1;
        mask_data >>= 1;
        mask_mark >>= 1;
    }
    if extra > 0 {
        if extra == 1 {
            return fmt_err("invalid variable-length integer");
        }
        extra -= 1;
    }
    let mut result = ((first & mask_data) as u64) << (6 * extra);
    let mut i = extra;
    while i > 0 {
        i -= 1;
        if *p >= d.len() {
            *p = d.len();
            return eof();
        }
        let byte = d[*p];
        *p += 1;
        if byte & 0xc0 != 0x80 {
            return fmt_err("invalid variable-length integer");
        }
        result |= ((byte & 0x3f) as u64) << (6 * i);
    }
    Ok(result)
}

impl<'a> FrameReader<'a> {
    pub(crate) fn new(data: &'a [u8], pos: &'a mut usize) -> FrameReader<'a> {
        FrameReader { data, pos }
    }

    /// The next frame, or `None` at the end of the stream. `buffer` is reused for its samples. After an error, the
    /// reader stands after the bytes that it read, as `claxon`'s does.
    pub fn read_next_or_eof(&mut self, buffer: Vec<i32>) -> Result<Option<Block>> {
        let start = *self.pos;
        if start + 2 > self.data.len() {
            *self.pos = self.data.len();
            return Ok(None);
        }
        let mut used = start;
        match read_frame(self.data, start, buffer, &mut used) {
            Ok(b) => {
                *self.pos = used;
                Ok(Some(b))
            }
            Err(e) => {
                *self.pos = used;
                Err(e)
            }
        }
    }
}

/// Reads the frame at `start`. `used` is set to the end of the bytes read, also when it fails.
fn read_frame(d: &[u8], start: usize, buffer: Vec<i32>, used: &mut usize) -> Result<Block> {
    {
        let sync = (d[start] as u32) << 8 | d[start + 1] as u32;
        *used = start + 2;
        if sync & 0xfffc != 0xfff8 {
            return fmt_err("frame sync code missing");
        }
        if sync & 2 != 0 {
            return fmt_err("invalid frame header, encountered reserved value");
        }
        let variable = sync & 1 == 1;
        let mut p = start + 2;
        if p >= d.len() {
            { *used = d.len(); return eof(); }
        }
        let bs_sr = d[p];
        p += 1;
        *used = p;
        let mut block_size: u32 = 0;
        let mut bs8 = false;
        let mut bs16 = false;
        let code = bs_sr >> 4;
        if code == 0 {
            return fmt_err("invalid frame header, encountered reserved value");
        } else if code == 1 {
            block_size = 192;
        } else if code <= 5 {
            block_size = 576 << (code - 2);
        } else if code == 6 {
            bs8 = true;
        } else if code == 7 {
            bs16 = true;
        } else {
            block_size = 256 << (code - 8);
        }
        let mut sr8 = false;
        let mut sr16 = false;
        let mut sr10 = false;
        let src = bs_sr & 15;
        if src == 12 {
            sr8 = true;
        } else if src == 13 {
            sr16 = true;
        } else if src == 14 {
            sr10 = true;
        } else if src == 15 {
            return fmt_err("invalid frame header");
        }
        if p >= d.len() {
            { *used = d.len(); return eof(); }
        }
        let cb = d[p];
        p += 1;
        *used = p;
        let ca = cb >> 4;
        let channels = if ca < 8 {
            Channels::Independent(ca as u32 + 1)
        } else if ca == 8 {
            Channels::LeftSide
        } else if ca == 9 {
            Channels::RightSide
        } else if ca == 10 {
            Channels::MidSide
        } else {
            return fmt_err("invalid frame header, encountered reserved value");
        };
        let bps = match (cb & 0x0e) >> 1 {
            0 => 0,
            1 => 8,
            2 => 12,
            4 => 16,
            5 => 20,
            6 => 24,
            _ => return fmt_err("invalid frame header, encountered reserved value"),
        };
        if cb & 1 != 0 {
            return fmt_err("invalid frame header, encountered reserved value");
        }
        let number = match var_int(d, &mut p) {
            Ok(n) => n,
            Err(e) => {
                *used = p;
                return Err(e);
            }
        };
        *used = p;
        if !variable && number > 0x7fffffff {
            return fmt_err("invalid frame header, frame number too large");
        }
        if bs8 {
            if p >= d.len() {
                { *used = d.len(); return eof(); }
            }
            block_size = d[p] as u32 + 1;
            p += 1;
        }
        if bs16 {
            if p + 2 > d.len() {
                { *used = d.len(); return eof(); }
            }
            let bs = (d[p] as u32) << 8 | d[p + 1] as u32;
            p += 2;
            *used = p;
            if bs == 0xffff {
                return fmt_err("invalid block size, exceeds 65535");
            }
            block_size = bs + 1;
        }
        if sr8 {
            p += 1;
        }
        if sr16 || sr10 {
            p += 2;
        }
        if p >= d.len() {
            { *used = d.len(); return eof(); }
        }
        *used = p + 1;
        if flac_math::crc8(&d[start..p]) != d[p] as u32 {
            return fmt_err("frame header CRC mismatch");
        }
        p += 1;
        let n_ch = match channels {
            Channels::Independent(n) => n,
            _ => 2,
        };
        let bs = block_size as usize;
        let total = n_ch as usize * bs;
        let mut buffer = buffer;
        buffer.clear();
        buffer.resize(total, 0);
        if bps == 0 {
            return Err(Error::Unsupported("header without bits per sample info"));
        }
        let mut bits = Bits::new(d, p);
        if let Err(e) = subframes(&mut bits, channels, bps, bs, &mut buffer) {
            *used = bits.next_byte();
            return Err(e);
        }
        let end = bits.next_byte();
        if end + 2 > d.len() {
            { *used = d.len(); return eof(); }
        }
        let crc = (d[end] as u32) << 8 | d[end + 1] as u32;
        *used = end + 2;
        if flac_math::crc16(&d[start..end]) != crc {
            return fmt_err("frame CRC mismatch");
        }
        let time = if variable { number } else { block_size as u64 * number };
        Ok(Block { first_sample_number: time, block_size, channels: n_ch, buffer })
    }
}

fn subframes(bits: &mut Bits, channels: Channels, bps: u32, bs: usize, buffer: &mut [i32]) -> Result<()> {
    match channels {
        Channels::Independent(n) => {
            let mut ch = 0;
            while ch < n as usize {
                subframe::decode(bits, bps, &mut buffer[ch * bs..(ch + 1) * bs])?;
                ch += 1;
            }
        }
        Channels::LeftSide => {
            subframe::decode(bits, bps, &mut buffer[..bs])?;
            subframe::decode(bits, bps + 1, &mut buffer[bs..bs * 2])?;
            let mut i = 0;
            while i < bs {
                buffer[bs + i] = flac_math::left_side(buffer[i] as u32, buffer[bs + i] as u32) as i32;
                i += 1;
            }
        }
        Channels::RightSide => {
            subframe::decode(bits, bps + 1, &mut buffer[..bs])?;
            subframe::decode(bits, bps, &mut buffer[bs..bs * 2])?;
            let mut i = 0;
            while i < bs {
                buffer[i] = flac_math::right_side(buffer[i] as u32, buffer[bs + i] as u32) as i32;
                i += 1;
            }
        }
        Channels::MidSide => {
            subframe::decode(bits, bps, &mut buffer[..bs])?;
            subframe::decode(bits, bps + 1, &mut buffer[bs..bs * 2])?;
            let mut i = 0;
            while i < bs {
                let (l, r) = flac_math::mid_side(buffer[i] as u32, buffer[bs + i] as u32);
                buffer[i] = l as i32;
                buffer[bs + i] = r as i32;
                i += 1;
            }
        }
    }
    Ok(())
}
