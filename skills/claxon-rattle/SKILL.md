---
name: claxon-rattle
description: "Use claxon-rattle, a FLAC decoder for Rattle. Use when Rattle code (.rt or .rs files) reads FLAC audio, when porting Rust code that uses the `claxon` crate, or when a proof needs FLAC's CRC-8 or CRC-16, Rice values, sign extension, fixed or LPC prediction, or stereo decorrelation."
license: GPL-3.0-only
---

# claxon-rattle

Reads FLAC streams, with the names of the Rust crate `claxon` 0.4: the STREAMINFO block, the Vorbis comment, and the
samples of every frame, with 1 to 8 channels, 8 to 24 bits a sample, every kind of subframe and all four stereo modes.
What decides the samples is proved in the small library `flac_math`: the CRCs of each frame, the values of Rice codes,
sign extension, the fixed and LPC predictors, and the stereo decorrelation. The metadata and frame code in `claxon` is
Rust in Rattle's dialect: proved free of undefined behaviour, and tested against the crate `claxon` 0.4.3, but without
a contract that says what it reads.

## Set up

Rattle builds on x86-64 Linux only. On another system, work in a Linux machine that has a built checkout of
[Rattle](https://github.com/anthropics/rattle). This library is proved with Rattle's commit `3237c1496`.

1. Look for a checkout of `claxon-rattle`. If there is none, clone `https://github.com/jiayaoqijia/claxon-rattle.git`
   beside the project.
2. Add this to the project's `MODULE.bazel`, with the real paths. Every module has to use the same `rattle`.

   ```starlark
   bazel_dep(name = "rattle")
   local_path_override(module_name = "rattle", path = "../rattle/rattle")

   bazel_dep(name = "claxon_rattle")
   local_path_override(module_name = "claxon_rattle", path = "../claxon-rattle")
   ```

3. Add `"@claxon_rattle//claxon"` to the `deps` of the target in `BUILD.bazel`, beside `"@rattle//library/std"`. Add
   `"@claxon_rattle//flac_math"` too if your code calls it.

## Call it

[`example/src/main.rs`](../../example/src/main.rs) is a whole program that every build compiles and checks:

```rust
use claxon::FlacReader;

let mut reader = FlacReader::open("song.flac")?;  // or FlacReader::new(bytes), any reader
let info = reader.streaminfo();                   // sample_rate, channels, bits_per_sample, samples, …
let title = reader.get_tag("TITLE");              // a Vec of the values, ignoring ASCII case
let mut samples = reader.samples();
while let Some(s) = samples.next() {
    let s: i32 = s?;                              // channels interleaved, at bits_per_sample bits
}
```

- **The whole stream is read into memory** when the reader is made; there is no reading as it comes.
- `samples()` and `blocks()` share one position, as in the crate: `blocks()` goes on where `samples()` stopped.
- `tags()` and `get_tag()` give a `Vec` where the crate gives an iterator. There is no `FlacReaderOptions`, `new_ext`,
  `into_inner` or `stereo_samples`, and the crate's `frame`, `metadata` and `subframe` modules aren't public.
- Escape-coded residuals, negative LPC shifts and frames that leave the bits a sample to STREAMINFO give
  `Error::Unsupported`, as in the crate. The MD5 sum isn't checked, as in the crate.

## Prove with it

`claxon`'s own functions have no contracts, so a proof can't build on what they return. `flac_math` can be called
directly. A sample there is a `u32`, the two's complement of the `i32`:

| Function | Contract, in terms of `flac_math`'s `specs` |
|:--|:--|
| `flac_math::crc8(data)` | `crc 8 7 data (length data)`: CRC-8 with x^8 + x^2 + x + 1, most significant bit first, from 0 |
| `flac_math::crc16(data)` | `crc 16 32773 data (length data)`: CRC-16 with x^16 + x^15 + x^2 + 1, the same way |
| `flac_math::rice_signed(v)` | `rice_signed v`: `v / 2` for even `v`, `2^32 - 1 - v / 2` for odd |
| `flac_math::extend(v, bits)` | `extend v bits`: the low `bits` bits as a signed number, widened to 32 bits; 0 for none or more than 32 |
| `flac_math::left_side(l, s)`, `right_side(s, r)` | `(l - s) mod 2^32`, `(s + r) mod 2^32` |
| `flac_math::mid_side(m, s)` | `(mid_left m s, mid_right m s)`: `(2m + (s & 1) ± s) / 2` with the sign kept, modulo 2^32 |
| `flac_math::fixed(order, data)` | `fixed (min order 4) data (length data)`: warm-up samples, then residual plus prediction of that order |
| `flac_math::lpc(coefs, shift, data)` | `lpc coefs (min shift 63) data (length data)`: warm-up samples, then residual plus the 64-bit sum of coefficients (oldest sample first) times samples, shifted with its sign |

## Check your work

- `bazel run //PACKAGE:NAME.dev` lists open goals in seconds to minutes, but gives no verdict. Only `bazel build` with
  exit status 0 does.
- The first build also checks Rattle's standard library, which takes an hour or more on 8 cores.
- If a goal stays open, strengthen an invariant or add a lemma. Don't weaken a contract, and don't use `unproved`,
  `proved = False` or an axiom, because then the proof says nothing.
- Rattle's own `rattle` and `antt` skills explain contracts, invariants and tactics.

## License

The library is under GPL-3.0. Tell the user if their project isn't under a compatible license, because a program that
contains the library can then not be distributed.
