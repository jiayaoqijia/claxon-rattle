# Third-party sources

What is new here is under the [GNU General Public License, version 3](LICENSE). This page lists what comes from
elsewhere, and whose terms still hold for it.

## The Rust crate `claxon`

Copyright 2014 Ruud van Asseldonk and the crate's contributors, under the [Apache License 2.0](licenses/claxon/LICENSE).

| Files | Follow |
|:--|:--|
| `claxon/src/lib.rs` | The names of version 0.4.3's `FlacReader`, `streaminfo`, `vendor`, `tags`, `get_tag`, `samples`, `blocks` and `Error`, and the way its sample iterator walks the channels and stops after an error |
| `claxon/src/metadata.rs` | The crate's reading of the stream header, STREAMINFO and the Vorbis comment, with its checks, their order and their messages |
| `claxon/src/frame.rs` | The crate's reading of frame headers, with their codes, checks and messages, and its `Block` |
| `claxon/src/subframe.rs` | The crate's reading of subframes and residuals, with its checks and messages |
| `flac_math` | The crate's wrapping arithmetic for the fixed predictors, LPC in 64 bits, and the three kinds of stereo |

The code is written anew; no file is a copy. `tests/oracle` and `bench/rust` depend on the crate, and `cargo`
downloads it; no copy of it is in this repository. Their FLAC writer is new, and the 261 bytes of
`example/src/main.rs` are a stream that it wrote.

## The FLAC format

The stream and frame layout, the CRC polynomials, the Rice codes and the fixed predictors follow the format as
[xiph.org](https://xiph.org/flac/format.html) and RFC 9639 describe it. No text of either is copied here.

## Needed to build

[Rattle](https://github.com/anthropics/rattle) and its standard library are under the Apache License 2.0. They aren't
part of this repository, but a program that you build contains parts of them.
