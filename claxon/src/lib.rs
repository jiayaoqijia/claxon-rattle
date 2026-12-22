// Copyright 2026 The claxon-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! A decoder of FLAC audio, with the names of the Rust crate `claxon` 0.4: `FlacReader`, its `streaminfo`, tags,
//! `samples` and `blocks`. The arithmetic that decides the samples, the CRCs, Rice values, sign extension, the fixed
//! and LPC predictors and the stereo decorrelation, is proved in `flac_math`.

mod frame;
mod input;
mod metadata;
mod subframe;

use std::fs;
use std::io;
use std::io::Read;
use std::path::Path;

pub use frame::{Block, FrameReader};
pub use metadata::StreamInfo;

/// Why a stream can't be read, as in `claxon`.
#[derive(Debug)]
pub enum Error {
    /// The stream couldn't be read, or ended too soon.
    IoError(io::Error),
    /// The stream breaks the format.
    FormatError(&'static str),
    /// The stream uses a part of FLAC that `claxon` doesn't decode.
    Unsupported(&'static str),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::IoError(e)
    }
}

/// A result with this crate's error.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn fmt_err<T>(msg: &'static str) -> Result<T> {
    Err(Error::FormatError(msg))
}

pub(crate) fn eof<T>() -> Result<T> {
    Err(Error::IoError(io::Error::new(io::ErrorKind::UnexpectedEof, "the stream ended too soon")))
}

/// A reader of a FLAC stream. It reads the whole stream when it is made, and its metadata.
pub struct FlacReader {
    data: Vec<u8>,
    /// Where the next frame starts. `samples` and `blocks` read on from here, as `claxon`'s do.
    pos: usize,
    streaminfo: StreamInfo,
    vendor: Option<String>,
    comments: Vec<(String, usize)>,
}

impl FlacReader {
    /// Reads a stream and its metadata.
    pub fn new<R: Read>(mut reader: R) -> Result<FlacReader> {
        let mut data = Vec::new();
        reader.read_to_end(&mut data)?;
        let m = metadata::read(&data)?;
        Ok(FlacReader { data, pos: m.end, streaminfo: m.streaminfo, vendor: m.vendor, comments: m.comments })
    }

    /// Reads the file at `path` and its metadata.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<FlacReader> {
        let file = fs::File::open(path)?;
        FlacReader::new(file)
    }

    /// The STREAMINFO block.
    pub fn streaminfo(&self) -> StreamInfo {
        self.streaminfo
    }

    /// The vendor string of the Vorbis comment block, if there is one.
    pub fn vendor(&self) -> Option<&str> {
        match &self.vendor {
            Some(v) => Some(v.as_str()),
            None => None,
        }
    }

    /// The tags of the Vorbis comment block, as (name, value) pairs in order.
    pub fn tags(&self) -> Vec<(&str, &str)> {
        let mut out: Vec<(&str, &str)> = Vec::new();
        let mut i = 0;
        while i < self.comments.len() {
            let (c, sep) = &self.comments[i];
            out.push((&c[..*sep], &c[*sep + 1..]));
            i += 1;
        }
        out
    }

    /// The values of the tags named `name`, ignoring ASCII case, in order.
    pub fn get_tag(&self, name: &str) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let tags = self.tags();
        let mut i = 0;
        while i < tags.len() {
            if tags[i].0.eq_ignore_ascii_case(name) {
                out.push(tags[i].1);
            }
            i += 1;
        }
        out
    }

    /// A reader of the audio, a block at a time.
    pub fn blocks(&mut self) -> FrameReader<'_> {
        FrameReader::new(&self.data, &mut self.pos)
    }

    /// The samples of every channel, interleaved, as `claxon` gives them. After an error, there are no more.
    pub fn samples(&mut self) -> FlacSamples<'_> {
        FlacSamples {
            frames: FrameReader::new(&self.data, &mut self.pos),
            block: Block::empty(),
            sample: 0,
            channel: 0,
            failed: false,
        }
    }
}

/// An iterator over the samples of a stream.
pub struct FlacSamples<'a> {
    frames: FrameReader<'a>,
    block: Block,
    sample: u32,
    channel: u32,
    failed: bool,
}

impl<'a> Iterator for FlacSamples<'a> {
    type Item = Result<i32>;

    fn next(&mut self) -> Option<Result<i32>> {
        if self.failed {
            return None;
        }
        self.channel += 1;
        if self.channel >= self.block.channels() {
            self.channel = 0;
            self.sample += 1;
            if self.sample >= self.block.duration() {
                self.sample = 0;
                let current = std::mem::replace(&mut self.block, Block::empty());
                match self.frames.read_next_or_eof(current.into_buffer()) {
                    Ok(Some(next)) => self.block = next,
                    Ok(None) => return None,
                    Err(e) => {
                        self.failed = true;
                        return Some(Err(e));
                    }
                }
            }
        }
        Some(Ok(self.block.sample(self.channel, self.sample)))
    }
}
