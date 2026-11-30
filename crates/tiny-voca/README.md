# tiny-voca-rust

English text in, a 24 kHz mono `f32` waveform out — the tiny-voca speech model
running on the CPU in pure Rust, with no third-party crates.

The whole chain is here: text normalisation, the word tables, letter-to-sound
for unknown words, homograph disambiguation, the two-stage acoustic decoder,
and a source-filter waveform head. The weights are compiled into the crate.

## Use

```toml
[dependencies]
tiny-voca-rust = { path = "..." }
```

```rust
use tiny_voca::{synthesize_passage, PEAK, Options, Utterance};

// Text of any length: split into sentences, read, joined, peak-limited.
let utterance: Utterance = synthesize_passage(text, &Options::default(), Some(PEAK))?;
// utterance.samples: Vec<f32> at 24 kHz; utterance.frames: frames it came from.
```

`Options` carries the speaker index, `speed`, `pitch_shift` (natural log units),
`pitch_range`, `pitch_jitter` and `seed`.

Three entry points, for three needs:

- `synthesize_passage` — text of any length. Sentences are cut, a text that
  ends without a mark gets a full stop, a sentence too long for one call is cut
  after commas and then between words, and a sentence with nothing to
  pronounce is skipped. `peak`: `Some(bound)` scales the whole waveform down
  when it would clip, `None` returns the model's output as it is.
- `synthesize_text` — one call of the model. The text has to fit `MAX_TOKENS`
  and its frames `MAX_FRAMES`; the samples may peak above 1.0.
- `synthesize` — a token sequence, when the caller already has one.

All three return `Result<Utterance, Error>`: an empty token sequence, more
tokens or frames than the model takes, an id outside the inventory, a stress
level out of range, a noise stream of the wrong length and a text with nothing
to pronounce are reported as `Error`.

### Teaching a pronunciation

```rust
use tiny_voca::text::engine::Phonemizer;

let mut front_end = Phonemizer::new();
front_end.add_override("blorp", "b l ɔː ɹ p");            // phones
front_end.add_override("hello", "HH AH1 L OW0");          // CMUdict notation
front_end.add_overrides("tung tung tung sahur\tT UW1 NG | T UW2 NG | T UW2 NG | S AA0 HH UH1 R");
```

A taught pronunciation wins over the tables, the homographs, the dictionary and
letter-to-sound, and makes the spelling a word to the normalizer.
`Phonemizer::with_join_phrases(false)` keeps every word its own unit instead of
joining the pairs in `phrases.txt`.

### Which build produced a token

`tiny_voca::text::identity()` returns the token-convention version and
fingerprints of the embedded tables and weights. Record it next to anything
derived from the output, so tokens from two builds are never mixed.

## Build

`rust-version = "1.85"`, edition 2024. No dependencies, so `cargo build` needs
nothing but the toolchain.

`--features force-scalar` turns the vector kernels off, so the portable path can
be timed end to end.

## Tests

```
cargo test
```

That runs everything that stands on its own, including golden cases whose
expected phones were taken from the reference implementation.

The level-by-level comparison against the reference needs its dumped tensors,
which are not in this repository. Those tests build only with:

```
cargo test --features reference-fixtures
```

Without the dumps they fail rather than pass silently.

## Licence and notices

Apache-2.0. The weights, the pronunciation dictionary and the text tables are
other people's work: see [`NOTICE`](NOTICE) and [`THIRD-PARTY.md`](THIRD-PARTY.md).
