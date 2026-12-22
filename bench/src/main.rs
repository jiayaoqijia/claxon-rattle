// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Reads the FLAC stream at the path given, 10 seconds of two-channel 16-bit audio that bench/rust writes and times
// with `claxon`, and prints the best time of 15 and a sum of the samples.
use claxon::FlacReader;
use std::hint::black_box;
use std::time::Instant;

const RUNS: usize = 15;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let mut best = u64::MAX;
    let mut sum: i64 = 0;
    let mut k = 0;
    while k < RUNS {
        let start = Instant::now();
        let mut r = FlacReader::new(black_box(&bytes[..])).unwrap();
        let mut s: i64 = 0;
        {
            let mut it = r.samples();
            while let Some(x) = it.next() {
                s += (x.unwrap() as i64).abs();
            }
        }
        best = best.min(start.elapsed().as_nanos() as u64);
        sum = s;
        k += 1;
    }
    println!("{:<28} {:>8} µs", "read 10 s of stereo", best / 1000);
    println!("{:<28} {:>8}", "sum of |sample|", sum);
}
