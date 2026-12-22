// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Writes random FLAC streams of every kind of metadata block, frame and subframe, damages every 5th, and records
//! what `claxon` 0.4.3 reads from each: the metadata, every sample until the end or an error, and every block's time
//! and size. `vector_test` reads the same streams with the port and compares.
//!
//! `oracle FILE` writes the streams; `oracle example` writes the example's stream to standard output.
mod writer;

use std::io::Write;
use writer::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
    /// A signed number of `bits` bits.
    fn signed(&mut self, bits: u32) -> i64 {
        let v = self.next() & ((1u64 << bits) - 1);
        ((v << (64 - bits)) as i64) >> (64 - bits)
    }
}

fn residual(rng: &mut Rng, block_size: u32, warm: u32) -> Residual {
    let method = rng.below(2) as u32;
    let mut max_order = 0;
    while max_order < 8 && block_size % (1 << (max_order + 1)) == 0 && (block_size >> (max_order + 1)) >= warm {
        max_order += 1;
    }
    let mut order = rng.below(max_order as u64 + 1) as u32;
    if rng.chance(300) {
        order = rng.below(16) as u32;
    }
    let per = block_size >> order;
    let mut parts = Vec::new();
    for p in 0..1u32 << order {
        let n = if p == 0 { per.saturating_sub(warm) } else { per };
        let mut param = rng.below(if method == 0 { 15 } else { 21 }) as u32;
        if rng.chance(2000) {
            param = if method == 0 { 15 } else { 31 };
        }
        let spread = (param + 2).min(30);
        let mut vs = Vec::new();
        for _ in 0..n {
            vs.push(rng.signed(spread + 1) / 2);
        }
        parts.push((param, vs));
    }
    Residual { method, order, parts }
}

fn sub(rng: &mut Rng, bs: u32, w: u32) -> Sub {
    let kind = rng.below(10);
    let fill = |rng: &mut Rng, n: u32| -> Vec<i64> { (0..n).map(|_| rng.signed(w)).collect() };
    if kind == 0 {
        Sub::Constant(rng.signed(w))
    } else if kind == 1 {
        Sub::Verbatim(fill(rng, bs))
    } else if kind < 5 {
        let o = rng.below(5).min(bs as u64) as u32;
        let warm = fill(rng, o);
        Sub::Fixed(o, warm, residual(rng, bs, o))
    } else {
        let top = if rng.chance(3) { 32 } else { 12 };
        let o = (1 + rng.below(top)).min(bs as u64) as u32;
        let prec = 1 + rng.below(15) as u32;
        let shift = if rng.chance(300) { -1 } else { rng.below(16) as i32 };
        let coefs = (0..o).map(|_| rng.signed(prec)).collect();
        let warm = fill(rng, o);
        Sub::Lpc(prec, shift, coefs, warm, residual(rng, bs, o))
    }
}

fn make(rng: &mut Rng) -> Vec<u8> {
    let bps_codes = [(1u8, 8u32), (2, 12), (4, 16), (5, 20), (6, 24)];
    let (bps_code, bps) = bps_codes[rng.below(5) as usize];
    let stereo = rng.chance(2);
    let channels = if stereo { 2 } else { 1 + rng.below(8) as u32 };
    let sizes = [192u32, 576, 1152, 256, 512, 1024, 4096, 16, 17, 100, 255, 256, 1000, 4097];
    let block_size = if rng.chance(3) { 1 + rng.below(300) as u32 } else { sizes[rng.below(sizes.len() as u64) as usize] };
    let frames = 1 + rng.below(4);
    let mut out = b"fLaC".to_vec();
    let info = StreamInfo {
        min_block: block_size.max(16).min(65535) as u16,
        max_block: block_size.max(16).min(65535) as u16,
        min_frame: if rng.chance(2) { 0 } else { rng.below(1000) as u32 },
        max_frame: if rng.chance(2) { 0 } else { 1000 + rng.below(100000) as u32 },
        sample_rate: if rng.chance(150) { 0 } else { 1 + rng.below(655350) as u32 },
        channels,
        bps,
        samples: if rng.chance(3) { 0 } else { frames * block_size as u64 },
        md5: [rng.below(256) as u8; 16],
    };
    let extra = rng.below(4);
    streaminfo(&mut out, extra == 0, &info);
    for k in 0..extra {
        let last = k + 1 == extra;
        match rng.below(5) {
            0 => {
                let n = rng.below(40) as u32;
                block_header(&mut out, last, 1, n);
                out.extend(std::iter::repeat(0).take(n as usize));
            }
            1 => {
                let n = 4 + rng.below(30) as u32;
                block_header(&mut out, last, 2, n);
                for _ in 0..n {
                    out.push(rng.below(256) as u8);
                }
            }
            2 => {
                let n = 18 * rng.below(3) as u32;
                block_header(&mut out, last, 3, n);
                for _ in 0..n {
                    out.push(rng.below(256) as u8);
                }
            }
            _ => {
                let names = ["TITLE", "ARTIST", "album", "Genre", "DATE", "TRACKNUMBER", "comment"];
                let values = ["Fjord", "Ünïcödé", "", "a=b", "1999", "x"];
                let mut cs = Vec::new();
                for _ in 0..rng.below(5) {
                    let mut c = names[rng.below(7) as usize].as_bytes().to_vec();
                    c.push(b'=');
                    c.extend_from_slice(values[rng.below(6) as usize].as_bytes());
                    if rng.chance(100) {
                        c[0] = 0x7e;
                    }
                    cs.push(c);
                }
                if rng.chance(60) {
                    cs.push(b"NOSEPARATOR".to_vec());
                }
                vorbis_comment(&mut out, last, b"reference libFLAC 1.4.3 20230623", &cs);
            }
        }
    }
    let variable = rng.chance(3);
    let mut time = 0u64;
    for f in 0..frames {
        let code = bs_code(block_size);
        let rates = [(0u8, 0u32), (9, 0), (10, 0), (4, 0), (12, 44), (13, 44100), (14, 4410), (1, 0), (11, 0)];
        let (sr_code, sr_value) = rates[rng.below(rates.len() as u64) as usize];
        let ch_code = if stereo { [1u8, 8, 9, 10][rng.below(4) as usize] } else { (channels - 1) as u8 };
        let mut h = Header {
            variable,
            bs_code: code,
            block_size,
            sr_code,
            sr_value,
            ch_code,
            bps_code,
            number: if variable { time } else { f },
        };
        if rng.chance(150) {
            match rng.below(4) {
                0 => h.bps_code = [0, 3, 7][rng.below(3) as usize],
                1 => h.ch_code = 11 + rng.below(5) as u8,
                2 => h.sr_code = 15,
                _ => h.bs_code = 0,
            }
        }
        let mut subs = Vec::new();
        for ch in 0..channels {
            let side = (ch_code == 8 && ch == 1) || (ch_code == 9 && ch == 0) || (ch_code == 10 && ch == 1);
            let sbps = bps + side as u32;
            let mut wasted = if rng.chance(5) { 1 + rng.below(3.min(sbps as u64 - 1)) as u32 } else { 0 };
            if rng.chance(400) {
                wasted = sbps;
            }
            let w = sbps.saturating_sub(wasted).max(1);
            subs.push((sbps, wasted, sub(rng, block_size, w)));
        }
        frame(&mut out, &h, &subs);
        time += block_size as u64;
    }
    out
}

fn kind(e: &claxon::Error) -> Vec<u8> {
    match e {
        claxon::Error::IoError(_) => vec![1],
        claxon::Error::FormatError(m) => [&[2u8][..], m.as_bytes()].concat(),
        claxon::Error::Unsupported(m) => [&[3u8][..], m.as_bytes()].concat(),
    }
}

fn put_str(s: &mut Vec<u8>, t: &str) {
    s.extend_from_slice(&(t.len() as u32).to_le_bytes());
    s.extend_from_slice(t.as_bytes());
}

fn opt(s: &mut Vec<u8>, v: Option<u64>) {
    match v {
        Some(x) => {
            s.push(1);
            s.extend_from_slice(&x.to_le_bytes());
        }
        None => s.push(0),
    }
}

/// What claxon reads from a stream, written as bytes.
fn summary(bytes: &[u8]) -> (Vec<u8>, bool) {
    let mut s = Vec::new();
    let mut r = match claxon::FlacReader::new(bytes) {
        Ok(r) => r,
        Err(e) => {
            let k = kind(&e);
            put_str(&mut s, std::str::from_utf8(&k[1..]).unwrap());
            s.push(k[0]);
            return (s, false);
        }
    };
    put_str(&mut s, "");
    s.push(0);
    let i = r.streaminfo();
    s.extend_from_slice(&i.min_block_size.to_le_bytes());
    s.extend_from_slice(&i.max_block_size.to_le_bytes());
    opt(&mut s, i.min_frame_size.map(|x| x as u64));
    opt(&mut s, i.max_frame_size.map(|x| x as u64));
    s.extend_from_slice(&i.sample_rate.to_le_bytes());
    s.extend_from_slice(&i.channels.to_le_bytes());
    s.extend_from_slice(&i.bits_per_sample.to_le_bytes());
    opt(&mut s, i.samples);
    s.extend_from_slice(&i.md5sum);
    match r.vendor() {
        Some(v) => {
            s.push(1);
            put_str(&mut s, v);
        }
        None => s.push(0),
    }
    for (name, value) in r.tags() {
        put_str(&mut s, name);
        put_str(&mut s, value);
    }
    for v in r.get_tag("title") {
        put_str(&mut s, v);
    }
    let mut n = 0u32;
    let mut samples = Vec::new();
    let mut end = vec![0u8];
    for x in r.samples() {
        match x {
            Ok(v) => {
                samples.extend_from_slice(&v.to_le_bytes());
                n += 1;
            }
            Err(e) => end = kind(&e),
        }
    }
    s.extend_from_slice(&n.to_le_bytes());
    s.extend_from_slice(&samples);
    s.extend_from_slice(&end);
    let clean = end[0] == 0;
    let mut blocks = r.blocks();
    let mut buffer = Vec::new();
    loop {
        match blocks.read_next_or_eof(buffer) {
            Ok(Some(b)) => {
                s.extend_from_slice(&b.time().to_le_bytes());
                s.extend_from_slice(&b.duration().to_le_bytes());
                s.extend_from_slice(&b.channels().to_le_bytes());
                s.extend_from_slice(&b.len().to_le_bytes());
                buffer = b.into_buffer();
            }
            Ok(None) => {
                s.push(0);
                break;
            }
            Err(e) => {
                s.extend_from_slice(&kind(&e));
                break;
            }
        }
    }
    (s, clean)
}

fn example() -> Vec<u8> {
    // Two channels of 16 bits at 44.1 kHz, one frame of 192 samples in mid-side stereo: a fixed predictor of order 2
    // on the mid channel and LPC of order 2 on the side.
    let mut out = b"fLaC".to_vec();
    let info = StreamInfo {
        min_block: 192,
        max_block: 192,
        min_frame: 0,
        max_frame: 0,
        sample_rate: 44100,
        channels: 2,
        bps: 16,
        samples: 192,
        md5: [0; 16],
    };
    streaminfo(&mut out, false, &info);
    vorbis_comment(&mut out, true, b"claxon-rattle example", &[b"TITLE=Ramp".to_vec(), b"ARTIST=Nobody".to_vec()]);
    let mid = Residual { method: 0, order: 0, parts: vec![(2, (0..190).map(|i| (i % 7) as i64 - 3).collect())] };
    let side = Residual { method: 0, order: 1, parts: vec![(1, vec![1; 94]), (0, vec![0; 96])] };
    let h = Header {
        variable: false,
        bs_code: 1,
        block_size: 192,
        sr_code: 9,
        sr_value: 0,
        ch_code: 10,
        bps_code: 4,
        number: 0,
    };
    let subs = vec![(16, 0, Sub::Fixed(2, vec![100, 110], mid)), (17, 0, Sub::Lpc(12, 10, vec![1024, 0], vec![-4, 2], side))];
    frame(&mut out, &h, &subs);
    out
}

fn main() {
    let arg = std::env::args().nth(1).unwrap();
    if arg == "example" {
        let out = example();
        let mut r = claxon::FlacReader::new(&out[..]).unwrap();
        let v: Vec<i32> = r.samples().map(|x| x.unwrap()).collect();
        eprintln!("{} bytes, {} samples, first {:?}, last {:?}", out.len(), v.len(), &v[..6], &v[v.len() - 2..]);
        std::io::stdout().write_all(&out).unwrap();
        return;
    }
    let mut rng = Rng(0x9e3779b97f4a7c15);
    let mut file = Vec::new();
    let (mut clean, mut failed) = (0, 0);
    for k in 0..3000 {
        let mut bytes = make(&mut rng);
        if k % 5 == 4 {
            let at = 4 + rng.below(bytes.len() as u64 - 4) as usize;
            match rng.below(3) {
                0 => bytes[at] ^= 1 << rng.below(8),
                1 => bytes.truncate(at),
                _ => bytes[at] = rng.below(256) as u8,
            }
        }
        let (s, read_all) = summary(&bytes);
        if read_all {
            clean += 1;
        } else {
            failed += 1;
        }
        file.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        file.extend_from_slice(&bytes);
        file.extend_from_slice(&(s.len() as u32).to_le_bytes());
        file.extend_from_slice(&s);
    }
    std::fs::write(&arg, &file).unwrap();
    eprintln!("3000 streams, {} bytes: claxon read the samples of {} to the end and stopped at an error in {}", file.len(), clean, failed);
}
