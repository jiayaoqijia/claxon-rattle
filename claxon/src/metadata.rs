// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! The stream header and the metadata blocks, with `claxon`'s checks.

use crate::{eof, fmt_err, Error, Result};

/// The STREAMINFO block, as `claxon` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: Option<u32>,
    pub max_frame_size: Option<u32>,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub samples: Option<u64>,
    pub md5sum: [u8; 16],
}

pub(crate) struct Metadata {
    pub(crate) streaminfo: StreamInfo,
    pub(crate) vendor: Option<String>,
    pub(crate) comments: Vec<(String, usize)>,
    pub(crate) end: usize,
}

fn be(d: &[u8], at: usize, n: usize) -> Result<u64> {
    if at + n > d.len() {
        return eof();
    }
    let mut v: u64 = 0;
    let mut i = 0;
    while i < n {
        v = (v << 8) | d[at + i] as u64;
        i += 1;
    }
    Ok(v)
}

fn le32(d: &[u8], at: usize) -> Result<u32> {
    if at + 4 > d.len() {
        return eof();
    }
    Ok(d[at] as u32 | (d[at + 1] as u32) << 8 | (d[at + 2] as u32) << 16 | (d[at + 3] as u32) << 24)
}

fn streaminfo(d: &[u8], at: usize) -> Result<StreamInfo> {
    let min_block_size = be(d, at, 2)? as u16;
    let max_block_size = be(d, at + 2, 2)? as u16;
    let min_frame_size = be(d, at + 4, 3)? as u32;
    let max_frame_size = be(d, at + 7, 3)? as u32;
    let sr_msb = be(d, at + 10, 2)? as u32;
    let sr_lsb = be(d, at + 12, 1)? as u32;
    let sample_rate = sr_msb << 4 | sr_lsb >> 4;
    let channels = ((sr_lsb >> 1) & 7) + 1;
    let b = be(d, at + 13, 1)? as u32;
    let bits_per_sample = ((sr_lsb & 1) << 4 | b >> 4) + 1;
    let n_samples = ((b & 15) as u64) << 32 | be(d, at + 14, 4)?;
    if at + 34 > d.len() {
        return eof();
    }
    let mut md5sum = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        md5sum[i] = d[at + 18 + i];
        i += 1;
    }
    if min_block_size > max_block_size {
        return fmt_err("inconsistent bounds, min block size > max block size");
    }
    if min_block_size < 16 {
        return fmt_err("invalid block size, must be at least 16");
    }
    if min_frame_size > max_frame_size && max_frame_size != 0 {
        return fmt_err("inconsistent bounds, min frame size > max frame size");
    }
    if sample_rate == 0 || sample_rate > 655350 {
        return fmt_err("invalid sample rate");
    }
    Ok(StreamInfo {
        min_block_size,
        max_block_size,
        min_frame_size: if min_frame_size == 0 { None } else { Some(min_frame_size) },
        max_frame_size: if max_frame_size == 0 { None } else { Some(max_frame_size) },
        sample_rate,
        channels,
        bits_per_sample,
        samples: if n_samples == 0 { None } else { Some(n_samples) },
        md5sum,
    })
}

fn utf8(bytes: &[u8]) -> Result<String> {
    match String::from_utf8(bytes.to_vec()) {
        Ok(s) => Ok(s),
        Err(_) => fmt_err("Vorbis comment or vendor string is not valid UTF-8"),
    }
}

fn vorbis(d: &[u8], at: usize, length: u32) -> Result<(String, Vec<(String, usize)>)> {
    if length < 8 {
        return fmt_err("Vorbis comment block is too short");
    }
    if length > 10 * 1024 * 1024 {
        return Err(Error::Unsupported("Vorbis comment blocks larger than 10 MiB are not supported"));
    }
    let mut p = at;
    let vendor_len = le32(d, p)?;
    p += 4;
    if vendor_len > length - 8 {
        return fmt_err("vendor string too long");
    }
    if p + vendor_len as usize > d.len() {
        return eof();
    }
    let vendor = utf8(&d[p..p + vendor_len as usize])?;
    p += vendor_len as usize;
    let mut comments_len = le32(d, p)?;
    p += 4;
    if comments_len >= length / 4 {
        return fmt_err("too many entries for Vorbis comment block");
    }
    let mut comments: Vec<(String, usize)> = Vec::new();
    let mut bytes_left = length - 8 - vendor_len;
    while bytes_left >= 4 && comments.len() < comments_len as usize {
        let comment_len = le32(d, p)?;
        p += 4;
        bytes_left -= 4;
        if comment_len > bytes_left {
            return fmt_err("Vorbis comment too long for Vorbis comment block");
        }
        if comment_len == 0 {
            comments_len -= 1;
            continue;
        }
        if p + comment_len as usize > d.len() {
            return eof();
        }
        let bytes = &d[p..p + comment_len as usize];
        p += comment_len as usize;
        bytes_left -= comment_len;
        let mut sep = bytes.len();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'=' {
                sep = i;
                break;
            }
            i += 1;
        }
        if sep == bytes.len() {
            return fmt_err("Vorbis comment does not contain '='");
        }
        let mut i = 0;
        while i < sep {
            if bytes[i] < 0x20 || bytes[i] > 0x7d {
                return fmt_err("Vorbis comment field name contains invalid byte");
            }
            i += 1;
        }
        comments.push((utf8(bytes)?, sep));
    }
    if bytes_left != 0 {
        return fmt_err("Vorbis comment block has excess data");
    }
    if comments.len() != comments_len as usize {
        return fmt_err("Vorbis comment block contains wrong number of entries");
    }
    Ok((vendor, comments))
}

/// Reads `fLaC` and the metadata blocks, and gives where the frames start.
pub(crate) fn read(d: &[u8]) -> Result<Metadata> {
    let magic = be(d, 0, 4)?;
    if magic != 0x664c6143 {
        if magic & 0xffffff00 == 0x49443300 {
            return fmt_err("stream starts with ID3 header rather than FLAC header");
        }
        return fmt_err("invalid stream header");
    }
    let mut p = 4;
    let mut info: Option<StreamInfo> = None;
    let mut vendor: Option<String> = None;
    let mut comments: Vec<(String, usize)> = Vec::new();
    let mut first = true;
    loop {
        let head = be(d, p, 1)? as u8;
        let length = be(d, p + 1, 3)? as u32;
        let last = head >> 7 == 1;
        let kind = head & 0x7f;
        p += 4;
        match kind {
            0 => {
                if length != 34 {
                    return fmt_err("invalid streaminfo metadata block length");
                }
                let s = streaminfo(d, p)?;
                if !first {
                    return fmt_err("encountered second streaminfo block");
                }
                info = Some(s);
            }
            2 => {
                if length < 4 {
                    return fmt_err("application block length must be at least 4 bytes");
                }
                if length > 10 * 1024 * 1024 {
                    return Err(Error::Unsupported("application blocks larger than 10 MiB are not supported"));
                }
            }
            4 => {
                let (v, c) = vorbis(d, p, length)?;
                if first {
                    return fmt_err("streaminfo block missing");
                }
                if vendor.is_some() {
                    return fmt_err("encountered second Vorbis comment block");
                }
                vendor = Some(v);
                comments = c;
            }
            127 => return fmt_err("invalid metadata block type"),
            _ => {}
        }
        if p + length as usize > d.len() {
            return eof();
        }
        p += length as usize;
        if first && info.is_none() {
            return fmt_err("streaminfo block missing");
        }
        first = false;
        if last {
            break;
        }
    }
    match info {
        Some(streaminfo) => Ok(Metadata { streaminfo, vendor, comments, end: p }),
        None => fmt_err("streaminfo block missing"),
    }
}
