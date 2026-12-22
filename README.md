<p align="center">
  <img src="docs/logo.svg" width="112" alt="" />
</p>

<h1 align="center">claxon-rattle</h1>

<p align="center">
  <strong>FLAC audio, read with its CRCs, Rice codes, predictors and stereo decorrelation proved</strong>
  <br />
  The Rust crate <a href="https://github.com/ruuda/claxon"><code>claxon</code></a>, rewritten in <a href="https://github.com/anthropics/rattle">Rattle</a>
</p>

<p align="center">
  <a href="#formal-verification"><img src="https://img.shields.io/badge/proofs-machine--checked-brightgreen" alt="proofs: machine-checked" /></a>
  <img src="https://img.shields.io/badge/unsafe-none-brightgreen" alt="unsafe: none" />
  <img src="https://img.shields.io/badge/axioms-none-brightgreen" alt="axioms: none" />
  <a href="#tests"><img src="https://img.shields.io/badge/tested%20against%20claxon%200.4.3-3000%20of%203000%20the%20same-blue" alt="tested against claxon 0.4.3: 3000 of 3000 the same" /></a>
  <a href="#security"><img src="https://img.shields.io/badge/status-research%2C%20unaudited-orange" alt="status: research, unaudited" /></a>
</p>

<p align="center">
  <a href="https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56"><img src="https://img.shields.io/badge/Rattle-3237c1496-blue?logo=anthropic&amp;logoColor=white" alt="Rattle: 3237c1496" /></a>
  <a href="https://github.com/ruuda/claxon"><img src="https://img.shields.io/badge/port%20of-claxon-dea584?logo=rust&amp;logoColor=white" alt="port of: claxon" /></a>
  <img src="https://img.shields.io/badge/platform-x86--64%20Linux-555555?logo=linux&amp;logoColor=white" alt="platform: x86-64 Linux" />
  <a href="#use-it-with-an-ai-model"><img src="https://img.shields.io/badge/AI%20skill-included-d97757?logo=claude&amp;logoColor=white" alt="AI skill: included" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-a42e2b?logo=gnu&amp;logoColor=white" alt="license: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> &middot;
  <a href="#formal-verification">Formal verification</a> &middot;
  <a href="#what-it-took">What it took</a> &middot;
  <a href="#design">Design</a> &middot;
  <a href="#api">API</a> &middot;
  <a href="#tests">Tests</a> &middot;
  <a href="#benchmarks">Benchmarks</a> &middot;
  <a href="#use-it-with-an-ai-model">AI skill</a> &middot;
  <a href="#faq">FAQ</a>
</p>

---

> [!WARNING]
> **This is a research project, and it isn't ready for production.** Rattle is itself a research preview, and
> nobody has audited this code for security. The interface may change without notice. Use it on inputs that you trust.

> [!IMPORTANT]
> **Tested, but not proved:** the decoder in `claxon` itself: the stream header, the metadata blocks with their
> checks, the frame and subframe headers, the bit reader, and the reading of warm-up samples, coefficients and
> residuals. It is Rust in Rattle's dialect, so it is proved free of undefined behaviour, and 3,000 streams are
> compared with the crate `claxon` 0.4.3: all 3,000 give the same metadata, the same samples and the same error.
> **Proved:** what it calls to decide the samples, in `flac_math`: the CRC-8 and CRC-16 of each frame, the values of
> Rice codes, sign extension, the fixed and LPC predictors, and the three kinds of stereo decorrelation.
> **Missing:** reading a stream as it comes (the port reads it whole first), escape-coded residuals and negative LPC
> shifts (refused by the crate too), and the crate's options and lower-level reading functions. The
> [whole list](#what-is-missing) is below.

FLAC keeps audio without loss. Each frame predicts its samples from the ones before, with a fixed polynomial or with
linear prediction, and stores what the prediction missed in Rice codes; two channels are often stored as their mean and
difference, and a CRC guards every frame. A decoder checks the CRCs, decodes the residuals, runs the predictor and
undoes the stereo coding. This library does that, with the names of the crate `claxon`. A predictor coefficient applied
to the wrong sample, a sign extended from the wrong bit, a Rice value off by one or a lost low bit in mid-side stereo
gives wrong audio, and in C a read out of bounds. Here those steps have contracts that are proved, and the code that
uses them is proved never to read or write out of bounds.

```rust
use claxon::FlacReader;

fn main() {
    let mut reader = FlacReader::open("song.flac").unwrap();
    let info = reader.streaminfo();
    let mut sum: i64 = 0;
    let mut samples = reader.samples();
    while let Some(sample) = samples.next() {
        sum += sample.unwrap() as i64; // one channel after the other, at info.bits_per_sample bits
    }
    println!("{} channels at {} Hz, sum {}", info.channels, info.sample_rate, sum);
}
```

[`example/src/main.rs`](example/src/main.rs) does the same with a small stream of its own, which every build compiles
and checks, and the quickstart runs.

| Claim | Status |
|:--|:--|
| Frame headers and frames are checked with CRC-8 and CRC-16 as the FLAC format defines them | **Proved** (`flac_math`) |
| Residuals take their values from Rice codes, and samples their signs, as the format says | **Proved** (`flac_math`) |
| The fixed and LPC predictors and the stereo decorrelation compute what `claxon` computes, wrapping included | **Proved** (`flac_math`) |
| No program built here has undefined behaviour, whatever bytes it reads | **Proved** |
| The decoder gives what `claxon` 0.4.3 gives | **Tested**: 3,000 of 3,000 streams the same, 600 of them damaged |
| Speed | **Measured**: see [Benchmarks](#benchmarks) |

## Features

- **Read** FLAC streams with 1 to 8 channels and 8, 12, 16, 20 or 24 bits a sample, fixed or variable block sizes up
  to 65,535, and every sample rate code.
- **Metadata:** STREAMINFO, and the Vorbis comment with its vendor string and tags, with `claxon`'s checks of both.
  Padding, application, seek table, cue sheet and picture blocks are checked as the crate checks them and skipped.
- **Subframes:** constant, verbatim, fixed predictors of order 0 to 4, LPC of order 1 to 32, wasted bits, and
  residuals in Rice partitions with 4- or 5-bit parameters.
- **Stereo:** independent channels, left-side, right-side and mid-side.
- **Errors** as the crate gives them: the same kind, the same message, and the same samples before them. After an
  error the reader stands where the crate's does.
- No `unsafe`, no axioms.

## Quickstart

You need x86-64 Linux with AVX2, gcc, Python 3, Git, Rust with Cargo, and
[Bazelisk](https://bazel.build/install/bazelisk), installed as `bazel`. Rattle has no package manager and no binary
release, so build its compiler from source first. That takes four to six hours, needs [rustup](https://rustup.rs) and
32 GiB of memory, and has to be done once. Rattle's
[README](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source)
says more.

```
# Rattle, at the commit that this repository is proved with
git clone https://github.com/anthropics/rattle.git
git -C rattle checkout 3237c1496
(cd rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd rattle/rattle && ./bootstrap.sh)
```

Then get this repository beside it, check every proof, and run the tests. Cargo fetches the crate of the comparison,
at the version of its lock file:

```bash
git clone https://github.com/jiayaoqijia/claxon-rattle.git
cd claxon-rattle
bazel build //...
bazel-bin/example/example

# Write the test streams and what claxon 0.4.3 reads from them, and read them here
mkdir -p build
cargo run --locked --release --manifest-path tests/oracle/Cargo.toml -- build/fixtures
bazel-bin/tests/vector_test/vector_test build/fixtures
```

The first build also checks the proofs of Rattle's standard library, which took about an hour on 8 cores. This
repository's own proofs take a few minutes more.

### In your own project

Add this to your `MODULE.bazel`, with the real paths:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "../rattle/rattle")

bazel_dep(name = "claxon_rattle")
local_path_override(module_name = "claxon_rattle", path = "../claxon-rattle")
```

Then put `"@claxon_rattle//claxon"` in a target's `deps`, beside `"@rattle//library/std"`, and
`"@claxon_rattle//flac_math"` if your code calls it.

## Formal verification

`bazel build` checks the proof of every contract, and makes no executable if one fails. `flac_math` rests on
definitions in its `specs` folder, which are plain arithmetic on natural numbers and lists. A sample is a 32-bit word,
the two's complement of the number that it stands for, so `claxon`'s wrapping arithmetic is arithmetic modulo 2^32.
This is the core of the fixed predictors, from [`flac_math/specs/Lib.antt`](flac_math/specs/Lib.antt):

```
-- The prediction from the k oldest of o samples before sample `base + o`, in wrapping arithmetic.
fixed_dot o out base (suc k) = (fixed_dot o out base k + coef o k * at out (base + k) % M) % M

-- The first n samples of a subframe with a fixed predictor of order o: the first o are the warm-up samples of d, and
-- each later one is the residual in d plus the prediction from the o samples before it.
fixed o d (suc n) = fixed o d n ++ [ cond (ltb n o) (at d n) ((fixed_dot o (fixed o d n) (n - o) o + at d n) % M) ]
```

`fixed` in [`flac_math/src/lib.rt`](flac_math/src/lib.rt) computes the samples with two loops, and its contract says
that it gives `fixed (min order 4) data (length data)`. `lpc` is the same with 16-bit coefficients, sums in 64-bit
wrapping arithmetic and an arithmetic shift, as `claxon` computes them with `i64`.

```mermaid
flowchart LR
    src["<b>flac_math/src</b><br/>code with contracts"] --> rattle["<b>rattle</b><br/>the compiler"]
    specs["<b>flac_math/specs</b><br/>FLAC arithmetic"] --> rattle
    dec["<b>claxon/src</b><br/>decoder, Rust dialect"] --> rattle
    rattle --> goals["proof goals"]
    goals --> antt{"<b>AnTT</b><br/>the proof checker"}
    proofs["<b>flac_math/proofs</b><br/>answers to the goals"] --> antt
    antt -- "each goal is proved" --> exe["x86-64 executable"]
    antt -- "a goal is open" --> stop["no executable"]
    classDef good fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef bad fill:#ffe3e3,stroke:#c92a2a,color:#1b1b1b
    class exe good
    class stop bad
```

### What is proved

| Library | Function | Contract |
|:--|:--|:--|
| [`flac_math`](flac_math/src/lib.rt) | `crc8(data)` | `crc 8 7 data`: the CRC-8 of a frame header, polynomial x^8 + x^2 + x + 1, most significant bit first, from 0 |
| | `crc16(data)` | `crc 16 0x8005 data`: the CRC-16 of a frame, polynomial x^16 + x^15 + x^2 + 1, the same way |
| | `rice_signed(v)` | `rice_signed v`: 0, 1, 2, 3, 4 … stand for 0, -1, 1, -2, 2 … |
| | `extend(v, bits)` | `extend v bits`: the low `bits` bits as a signed number of that width, widened to 32 bits; 0 for none or more than 32 |
| | `left_side`, `right_side`, `mid_side` | the other channel, or both, from the stored ones, modulo 2^32, with the low bit of side restored in mid-side |
| | `fixed(order, data)` | `fixed …`: the warm-up samples, then each residual plus the prediction of order 0 to 4 from the samples before it |
| | `lpc(coefs, shift, data)` | `lpc …`: the warm-up samples, then each residual plus the sum of 16-bit coefficients times the samples before it, in 64 bits, shifted |

Every program that Bazel builds here, which are the example, the test and the benchmark, is proved to have no undefined
behaviour, with `claxon` and every library below it: no read or write out of bounds, and no use of freed or
uninitialised memory. [SOUNDNESS.md](SOUNDNESS.md) says exactly what that covers.

### What is only tested

`claxon/src` is Rust in Rattle's dialect, with no contracts. A panic there aborts the program, and none happened in
any test. The stream header, the metadata blocks and their checks, the frame and subframe headers, the UTF-8-like
frame numbers, the bit reader, the reading of warm-up samples, LPC coefficients and Rice partitions, wasted bits, and
which bytes of a stream have been read when an error stops it are tested only.

### What the proofs rest on

- **The definitions** in `flac_math/specs`, and the FLAC format and `claxon` as they read them.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs, **Rattle's front end** and its Rust dialect, which turn the source into the form
  that the proofs are about, the **machine model** of x86-64 and Linux, and **the build**: Rattle's executable, Bazel
  and its caches. [SOUNDNESS.md](SOUNDNESS.md) has the details.

## What it took

Lines, without comments and blank ones:

| Part | Code | Contracts | Specification | Proofs |
|:--|--:|--:|--:|--:|
| `flac_math` | 162 | 17 | 58 | 123 |
| `claxon`, in Rust's dialect | 870 | | | |

Most goals fell to the default tactic once each loop had its invariant: the samples so far are the specification's list
up to that index, and the running sum is the specification's sum up to that coefficient. Five short lemmas step each
recursive definition from `n` to `n + 1`. The CRCs took one answer each by hand: that one more shift of the register is
one more step of the specification, after either branch of the code.

## Design

```mermaid
flowchart TD
    h["fLaC, then the metadata blocks: STREAMINFO, the Vorbis comment, the others skipped"] --> f["each frame header, checked with flac_math::crc8"]
    f --> s["each subframe: warm-up samples (flac_math::extend), coefficients, Rice partitions (flac_math::rice_signed)"]
    s --> p["flac_math::fixed or flac_math::lpc, then wasted bits"]
    p --> st["flac_math::left_side, right_side or mid_side"]
    st --> c["the whole frame checked with flac_math::crc16"]
    c --> o["samples, interleaved, or blocks"]
```

The reader reads the whole stream into memory when it is made, and its metadata. `samples` and `blocks` then decode
one frame at a time from a position that they share, as the crate's do, so `blocks` goes on where `samples` stopped.
After an error the position is the end of the bytes that the crate would have read.

## API

| Item | What it does |
|:--|:--|
| `FlacReader::new(reader)`, `FlacReader::open(path)` | Reads a stream and its metadata |
| `streaminfo()` | The STREAMINFO block: block and frame sizes, sample rate, channels, bits a sample, samples, MD5 |
| `vendor()`, `tags()`, `get_tag(name)` | The Vorbis comment: its vendor string, every tag as (name, value), and the values of one name, ignoring ASCII case |
| `samples()` | Every sample, interleaved by channel, as `Result<i32>`; after an error, no more |
| `blocks()`, `read_next_or_eof(buffer)` | The next frame as a `Block`, or `None` at the end: `time`, `duration`, `channels`, `len`, `channel`, `sample`, `into_buffer` |
| `Error` | `IoError`, `FormatError` and `Unsupported`, with the crate's messages |

### What is missing

- Reading a stream as it comes: the port reads it whole first.
- Escape-coded residual partitions and negative LPC shifts, which the crate refuses too, and frames whose header leaves
  the bits a sample to STREAMINFO, likewise.
- `FlacReaderOptions`, `new_ext`, `open_ext`, `into_inner`, `Block::stereo_samples`, and the crate's public modules
  `frame`, `input`, `metadata` and `subframe` with their lower-level readers.
- A check of the MD5 sum, which the crate doesn't make either.
- Proofs of `claxon/src`.

### How it differs

The API is most of that of `claxon` 0.4.3. `tags()` and `get_tag()` give a `Vec` where the crate gives an iterator,
and `samples()` and `blocks()` borrow the stream in memory where the crate borrows its reader. The results are the
same on every test stream, damaged ones and errors included.

## Use it with an AI model

[`skills/claxon-rattle`](skills/claxon-rattle/SKILL.md) is a skill for Claude Code and other tools that read
[Agent Skills](https://agentskills.io). It tells the model how to add the library to a project, what each function
promises, and what a proof can build on. In Claude Code:

```
/plugin marketplace add jiayaoqijia/claxon-rattle
/plugin install claxon-rattle@claxon-rattle
```

Or copy the folder into your tool's folder of skills:

```bash
cp -r skills/claxon-rattle ~/.claude/skills/
```

Then ask for what you need, for example:

> Read the FLAC files in this folder and tell me the peak level of each channel.

Rattle's own [two skills](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/skills)
help with the language and its proofs, so install them too.

## Layout

```
claxon/             the decoder, in Rust's dialect
flac_math/          CRCs, Rice values, sign extension, predictors and stereo: src, specs, proofs
example/            a small stream decoded
tests/oracle/       writes the test streams, and reads them with claxon 0.4.3
tests/vector_test/  reads them here and compares
bench/              the benchmark, and bench/rust for the crate
evidence/           the planted bugs
```

## Tests

The [oracle](tests/oracle/src/main.rs) writes 3,000 streams with a FLAC writer of its own, with correct CRCs: 1 to 8
channels or stereo in all four modes, 8 to 24 bits a sample, block sizes from 1 to 4,097 in fixed or variable blocking,
every sample rate code, constant, verbatim, fixed and LPC subframes of every order, wasted bits, Rice partitions of
orders 0 to 8 with 4- and 5-bit parameters, and metadata with padding, application and seek table blocks and Vorbis
comments. A few streams carry a fault that the crate refuses, such as a reserved code, an escape-coded partition or a
tag without `=`. Every fifth stream is damaged: a flipped bit, a cut, or a random byte. It reads each with `claxon`
0.4.3: the metadata, every sample until the end or an error, and then every block that the reader still gives, with the
kind and message of each error. The [vector test](tests/vector_test/src/main.rs) does the same here and compares the
two byte for byte. On Linux, from a fresh clone:

```
3000 streams: 3000 read as claxon 0.4.3 reads them (600 of them damaged, 1884 with every sample read), 0 different
  undamaged streams that differ: 0 of 2400
```

Every stream gives the same metadata, samples, blocks and errors. 1,884 of them are read to their last sample, and the
other 1,116 stop at the same error in both.

### Planted bugs

20 bugs were planted in `flac_math`, one build each, with at least one in every public function: `crc8`, `crc16`,
`rice_signed`, `extend`, `left_side`, `right_side`, `mid_side`, `fixed` and `lpc`. The build refused all 20. 16 count,
each refused with an open goal of a contract or a loop, where the goal fails over the values shown. The other 4 broke
only something else: two changed polynomials broke the hand-written answer about a CRC's inner loop, a changed test
renamed a step that the answer names (the one log that says `has no field`), and a constant of 2^32 doesn't fit in a
`u32`. A harmless twin, the same code spelled another way, was accepted, and the originals build again. Each bug and
its refusal is in [evidence/planted-bugs.tsv](evidence/planted-bugs.tsv).

## Benchmarks

Time to read 10 seconds of two-channel 16-bit audio at 44.1 kHz, a mix of tones and noise in mid-side stereo with the
fixed predictor of order 2 and blocks of 4,096 samples (909,149 bytes), and to sum the absolute values of its 882,000
samples; the lower the better. `Rust` is `claxon` 0.4.3 compiled by rustc 1.97 with LTO. Rattle always assumes a
processor with AVX2, and the last column lets rustc assume it too.

| Call | This crate | Rust | Rust with AVX2 |
|:--|--:|--:|--:|
| `samples`, every sample | 39.4 ms | **24.8 ms** | 32.6 ms |

These are the best of 15 runs, three times over, on a shared cloud machine (Intel Xeon at 2.20 GHz) that was busy with
other builds, so the numbers are rough. All three give the same sum. This port is about 1.6 times slower than the
crate, and 1.2 times slower than the crate built for AVX2, which was itself slower here than without it. It copies each
subframe into words and back to run the proved predictors, and reads bits one field at a time with bounds checks, so
those are where to look first. `bazel-bin/bench/bench` and `cargo run --release` in `bench/rust` run the two programs.

## FAQ

### Is the whole decoder proved?

No. The CRCs, the Rice values, sign extension, the predictors and the stereo decorrelation are proved, and the rest is
proved free of undefined behaviour and tested. A stream that makes the decoder return wrong samples without breaking
memory safety is possible in principle, and only the tests speak against it.

### Is it ready for production?

No. See the warning at the top, and [SECURITY.md](SECURITY.md).

### Can I use it from Rust or C?

Not directly. Rattle builds Rattle programs, and `claxon/src` is Rust only in Rattle's dialect. A Rust program can
keep using `claxon`.

### How much memory does it need?

The whole stream, and one frame of samples at four bytes each, a few times over while a predictor runs. Vorbis comment
and application blocks of more than 10 MiB are refused, as the crate refuses them.

### Why is there no CI badge?

Checking the proofs needs a large Linux machine, so there is no CI. The quickstart is what a reviewer runs.

## Security

Please report security problems privately, as [SECURITY.md](SECURITY.md) says, and not in a public issue. RustSec lists
one advisory for `claxon`, [RUSTSEC-2018-0004](https://rustsec.org/advisories/RUSTSEC-2018-0004.html), fixed in 0.4.1:
a partition order that doesn't divide the block size could leave part of the buffer unwritten. The port keeps the
check that fixed it, and in Rattle every buffer is written before it is read.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License and credits

GPL-3.0-only, see [LICENSE](LICENSE). The crate `claxon` is by Ruud van Asseldonk, under the Apache License 2.0.
[THIRD_PARTY.md](THIRD_PARTY.md) lists what this port follows from it, and the FLAC format. Rattle is by Anthropic.
