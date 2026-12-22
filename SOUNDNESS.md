# What the proofs show

Rattle checks a proof about each program that it builds. This page says what the proofs here claim, what they rest on
and what they leave open. Rattle's own [threat
model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
has the details.

## What is proved

**The arithmetic that turns the bits of a frame into samples is exact.** In [`flac_math`](flac_math/src/lib.rt), where
a sample is a 32-bit word, the two's complement of the number that it stands for:

- `crc8` and `crc16` give the CRC-8 of a frame header and the CRC-16 of a frame, as the format defines them: the
  polynomials x^8 + x^2 + x + 1 and x^16 + x^15 + x^2 + 1, most significant bit first, from 0.
- `rice_signed` gives the value of a residual from its Rice code, and `extend` the value of a field of 1 to 32 bits as
  a signed number, and 0 for none or more.
- `left_side`, `right_side` and `mid_side` give the channels that a stereo frame stores as a difference or as its mean
  and difference, modulo 2^32, as `claxon` computes them, the low bit of side restored in mid-side.
- `fixed` gives the samples of a subframe with a fixed predictor of order 0 to 4: its warm-up samples, and then each
  residual plus the prediction from the samples before it, in wrapping 32-bit arithmetic.
- `lpc` gives the samples of an LPC subframe: its warm-up samples, and then each residual plus the sum of its 16-bit
  coefficients times the samples before it, in wrapping 64-bit arithmetic, shifted right with its sign, as `claxon`
  computes them with `i64`.

**Every program that Bazel builds here has no undefined behaviour, whatever its input.** Those are the ones in
`example`, `tests/vector_test` and `bench`. None reads or writes out of bounds, or uses freed or uninitialised memory.

- The proof covers a program with every crate below it: `claxon`, `flac_math` and Rattle's standard library.
- It reaches down to the x86-64 executable.
- No crate here has `unsafe` code, calls foreign code, sets `proved = False`, lists modules as `unproved` or adds an
  axiom.

A program of yours that uses the library needs its own build, and gets its own proof.

## What is not proved

| Question | What there is instead |
|:--|:--|
| Does the decoder give the samples that the stream holds? | The parts above are proved. The stream header, the metadata blocks, the frame and subframe headers, the bit reader and the reading of warm-up samples, coefficients and residuals are Rust in Rattle's dialect with no contract. 3,000 streams are compared with `claxon` 0.4.3, and all give the same samples |
| Does the decoder refuse what `claxon` refuses? | Tested on the same streams, a fifth of which are damaged: all give the same error, with the same message, after the same samples |
| Is the MD5 sum of the audio checked? | No, as in the crate |
| Does `claxon/src` ever panic? | Nothing proves that it doesn't. In the dialect a panic, such as an overflow, aborts the program, and that is safe. None happened in the tests |
| Is it fast? | [Benchmarks](README.md#benchmarks), and nothing is proved |
| Can a program run out of memory or stack? | Nothing. Either one ends the program, and the theorem allows that |

## What the proofs rest on

- **The definitions** in `flac_math/specs`, and the FLAC format and `claxon` 0.4.3 as they read them.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs. It is new.
- **Rattle's front end**, which turns the source into the form that the proofs are about, with the desugaring of the
  Rust dialect that `claxon/src` is written in. It isn't proved correct, and is known to compile some programs
  wrongly. Such a program still gets its proof, but of something other than what the source says. The tests run a
  program that was proved, so they would show a wrong result.
- **The definitions**: what that form means, the logic, and the contracts of the standard library.
- **The machine model**: an x86-64-v3 processor and Linux, as Rattle describes them.
- **The build**: Rattle's own executable, Bazel and its caches.

## Known problems

- Rattle is a research preview. Its authors list known holes, such as stale proof caches, and expect more.
- The proofs were checked with commit `3237c1496` of Rattle only, and on one kind of machine.

## Check it yourself

The [quickstart](README.md#quickstart) has the steps. Trust Bazel's exit status: `bazel build //...` ends with 0 only
if every proof was accepted. If any axiom was used, Rattle prints it and lists it in `NAME.verdict.axioms`. There
should be none.
