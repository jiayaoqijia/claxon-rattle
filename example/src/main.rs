// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Reads a FLAC stream of 261 bytes, two channels of 192 samples in mid-side stereo that the oracle wrote, and prints
// its metadata and samples. Then it calls the proved arithmetic of `flac_math` itself.
use claxon::FlacReader;

const STREAM: [u8; 261] = [
    102, 76, 97, 67, 0, 0, 0, 34, 0, 192, 0, 192, 0, 0, 0, 0, 0, 0, 10, 196, 66, 240, 0, 0, 0, 192, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 132, 0, 0, 60, 21, 0, 0, 0, 99, 108, 97, 120, 111, 110, 45, 114, 97, 116, 116,
    108, 101, 32, 101, 120, 97, 109, 112, 108, 101, 2, 0, 0, 0, 10, 0, 0, 0, 84, 73, 84, 76, 69, 61, 82, 97, 109,
    112, 13, 0, 0, 0, 65, 82, 84, 73, 83, 84, 61, 78, 111, 98, 111, 100, 121, 255, 248, 25, 168, 0, 162, 20, 0, 100,
    0, 110, 0, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217,
    145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145,
    151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151,
    217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 151, 217, 145, 149, 11, 255, 248, 0, 2,
    181, 32, 0, 0, 2, 41, 36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 146, 73,
    36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 146, 73, 36, 144, 127, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 128, 116, 83,
];

fn main() {
    let mut reader = FlacReader::new(&STREAM[..]).unwrap();
    let info = reader.streaminfo();
    println!(
        "read {} bytes: {} channels of {} bits at {} Hz, {} samples a channel",
        STREAM.len(),
        info.channels,
        info.bits_per_sample,
        info.sample_rate,
        info.samples.unwrap_or(0)
    );
    println!("vendor {:?}, title {:?}", reader.vendor().unwrap_or(""), reader.get_tag("TITLE"));
    let mut samples: Vec<i32> = Vec::new();
    {
        let mut it = reader.samples();
        while let Some(s) = it.next() {
            samples.push(s.unwrap());
        }
    }
    println!(
        "{} samples, left and right interleaved: first {:?}, last {:?}",
        samples.len(),
        &samples[..6],
        &samples[samples.len() - 2..]
    );
    println!("CRC-8 of [0xff, 0xf8, 0x19, 0xa8, 0x00]: {:#04x}", flac_math::crc8(&[0xff, 0xf8, 0x19, 0xa8, 0x00]));
    println!("CRC-16 of b\"123456789\": {:#06x}", flac_math::crc16(b"123456789"));
    let mut rice: Vec<i32> = Vec::new();
    let mut v = 0;
    while v < 5 {
        rice.push(flac_math::rice_signed(v) as i32);
        v += 1;
    }
    println!("Rice values 0 to 4: {:?}", rice);
    println!("5 and 11 as 4-bit numbers: {} {}", flac_math::extend(5, 4) as i32, flac_math::extend(11, 4) as i32);
    let fixed = flac_math::fixed(2, &[1, 2, 0, 0, 0]);
    println!("fixed order 2 from 1, 2 and residuals 0: {:?}", fixed);
    let (l, r) = flac_math::mid_side(5, 3);
    println!("mid 5, side 3: left {} right {}", l as i32, r as i32);
}
