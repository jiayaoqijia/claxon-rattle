// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Reads each stream that the oracle wrote with the port, writes what it read in the oracle's form, and compares
//! with what `claxon` 0.4.3 read: the metadata, every sample until the end or an error, and every block.
use claxon::{Error, FlacReader};

fn take<'a>(b: &mut &'a [u8]) -> &'a [u8] {
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let d = &b[4..4 + n];
    *b = &b[4 + n..];
    d
}

fn kind(e: &Error) -> Vec<u8> {
    let mut v = Vec::new();
    match e {
        Error::IoError(_) => v.push(1),
        Error::FormatError(m) => {
            v.push(2);
            v.extend_from_slice(m.as_bytes());
        }
        Error::Unsupported(m) => {
            v.push(3);
            v.extend_from_slice(m.as_bytes());
        }
    }
    v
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

fn opt32(v: Option<u32>) -> Option<u64> {
    match v {
        Some(x) => Some(x as u64),
        None => None,
    }
}

fn summary(bytes: &[u8]) -> (Vec<u8>, bool) {
    let mut s = Vec::new();
    let mut r = match FlacReader::new(bytes) {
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
    opt(&mut s, opt32(i.min_frame_size));
    opt(&mut s, opt32(i.max_frame_size));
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
    let tags = r.tags();
    let mut k = 0;
    while k < tags.len() {
        put_str(&mut s, tags[k].0);
        put_str(&mut s, tags[k].1);
        k += 1;
    }
    let titles = r.get_tag("title");
    let mut k = 0;
    while k < titles.len() {
        put_str(&mut s, titles[k]);
        k += 1;
    }
    let mut n = 0u32;
    let mut samples = Vec::new();
    let mut end = vec![0u8];
    {
        let mut it = r.samples();
        while let Some(x) = it.next() {
            match x {
                Ok(v) => {
                    samples.extend_from_slice(&v.to_le_bytes());
                    n += 1;
                }
                Err(e) => end = kind(&e),
            }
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let src = std::fs::read(&args[1]).unwrap();
    let mut b = src.as_slice();
    let mut dump: Vec<u8> = Vec::new();
    let (mut same, mut total, mut damaged_same, mut clean, mut undamaged_differ) = (0, 0, 0, 0, 0);
    while !b.is_empty() {
        let flac = take(&mut b);
        let want = take(&mut b);
        let damaged = total % 5 == 4;
        total += 1;
        let (got, read_all) = summary(flac);
        if args.len() > 2 {
            dump.extend_from_slice(&(got.len() as u32).to_le_bytes());
            dump.extend_from_slice(&got);
        }
        if got.as_slice() == want {
            same += 1;
            if damaged {
                damaged_same += 1;
            }
            if read_all {
                clean += 1;
            }
        } else {
            if !damaged {
                undamaged_differ += 1;
            }
            eprintln!("stream {}{}: the port read other things", total - 1, if damaged { " (damaged)" } else { "" });
        }
    }
    if args.len() > 2 {
        std::fs::write(&args[2], &dump).unwrap();
    }
    println!(
        "{} streams: {} read as claxon 0.4.3 reads them ({} of them damaged, {} with every sample read), {} different",
        total, same, damaged_same, clean, total - same
    );
    println!("  undamaged streams that differ: {} of {}", undamaged_differ, total - total / 5);
}
