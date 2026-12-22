// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Writes 10 seconds of two-channel 16-bit audio at 44.1 kHz as FLAC, in mid-side stereo with the fixed predictor of
//! order 2 and the best Rice parameter for each block, saves it at the path given, and times `claxon` reading it.
#[allow(dead_code)]
#[path = "../../../tests/oracle/src/writer.rs"]
mod writer;

use std::hint::black_box;
use std::time::Instant;
use writer::*;

const RATE: u32 = 44100;
const SECONDS: u32 = 10;
const BLOCK: u32 = 4096;
const RUNS: usize = 15;

fn signal() -> (Vec<i64>, Vec<i64>) {
    let n = (RATE * SECONDS) as usize;
    let mut seed = 0x1234_5678_9abc_def0u64;
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let t = i as f64 / RATE as f64;
        let noise = (seed % 401) as f64 - 200.0;
        let a = 9000.0 * (2.0 * std::f64::consts::PI * 220.0 * t).sin() + 4000.0 * (2.0 * std::f64::consts::PI * 330.0 * t).sin();
        let b = 7000.0 * (2.0 * std::f64::consts::PI * 277.0 * t).sin() + 0.5 * a;
        l.push((a + noise) as i64);
        r.push((b - noise) as i64);
    }
    (l, r)
}

fn fixed2(x: &[i64]) -> Sub {
    let res: Vec<i64> = (2..x.len()).map(|i| x[i] - 2 * x[i - 1] + x[i - 2]).collect();
    let mut best = (u64::MAX, 0);
    for p in 0..15u32 {
        let bits: u64 = res.iter().map(|&v| (zigzag(v) >> p) + 1 + p as u64).sum();
        if bits < best.0 {
            best = (bits, p);
        }
    }
    Sub::Fixed(2, x[..2].to_vec(), Residual { method: 0, order: 0, parts: vec![(best.1, res)] })
}

fn encode() -> Vec<u8> {
    let (l, r) = signal();
    let mut out = b"fLaC".to_vec();
    let info = StreamInfo {
        min_block: BLOCK as u16,
        max_block: BLOCK as u16,
        min_frame: 0,
        max_frame: 0,
        sample_rate: RATE,
        channels: 2,
        bps: 16,
        samples: l.len() as u64,
        md5: [0; 16],
    };
    streaminfo(&mut out, true, &info);
    let mut start = 0;
    let mut number = 0;
    while start < l.len() {
        let end = (start + BLOCK as usize).min(l.len());
        let mid: Vec<i64> = (start..end).map(|i| (l[i] + r[i]) >> 1).collect();
        let side: Vec<i64> = (start..end).map(|i| l[i] - r[i]).collect();
        let n = (end - start) as u32;
        let h = Header {
            variable: false,
            bs_code: bs_code(n),
            block_size: n,
            sr_code: 9,
            sr_value: 0,
            ch_code: 10,
            bps_code: 4,
            number,
        };
        frame(&mut out, &h, &[(16, 0, fixed2(&mid)), (17, 0, fixed2(&side))]);
        start = end;
        number += 1;
    }
    out
}

fn time(bytes: &[u8]) -> (u64, i64) {
    let mut best = u64::MAX;
    let mut sum = 0i64;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut r = claxon::FlacReader::new(black_box(bytes)).unwrap();
        let mut s = 0i64;
        for x in r.samples() {
            s += (x.unwrap() as i64).abs();
        }
        best = best.min(start.elapsed().as_nanos() as u64);
        sum = s;
    }
    (best, sum)
}

fn main() {
    let bytes = encode();
    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(path, &bytes).unwrap();
    }
    let (t, sum) = time(&bytes);
    println!("{:<28} {:>8}", "bytes", bytes.len());
    println!("{:<28} {:>8} µs", "read 10 s of stereo", t / 1000);
    println!("{:<28} {:>8}", "sum of |sample|", sum);
}
