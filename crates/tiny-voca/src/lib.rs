//! Text to a 24 kHz mono waveform, using only `std`: the front end turns text
//! into phone tokens ([`phonemize`]), the model turns those into audio
//! ([`synthesize`]), and [`synthesize_text`] runs both.
//!
//! The model weights are embedded at compile time (see [`weights`]); nothing is
//! read from disk at run time and no third-party crate is linked.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod cpu;
pub mod dsp;
pub mod model;
pub mod ops;
pub mod parallel;
pub mod rng;
pub mod text;
pub mod wav;
pub mod weights;

pub use model::{Model, Options, TokenSequence};
pub use text::phonemize::{Phonemized, phonemize};

use model::CHANNELS;

/// Things the caller can get wrong.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No tokens: there is nothing to say.
    EmptyTokens,
    /// `stress` must have exactly one value per token.
    StressLength { tokens: usize, stress: usize },
    /// The encoder accepts at most `manifest::MAX_TOKENS` tokens.
    TooManyTokens { tokens: usize, maximum: usize },
    /// Token id outside the 76-symbol inventory.
    UnknownToken { position: usize, id: u32 },
    /// `Options::speaker` must index `manifest::SPEAKERS`.
    UnknownSpeaker { index: usize, voices: usize },
    /// `Options::speed` must be finite and within `[0.25, 4]`.
    InvalidSpeed(f32),
    /// `Options::pitch_range` must be within `[0, 3]`.
    InvalidPitchRange(f32),
    /// Every token predicted zero frames.
    NoFrames,
    /// The result exceeds `manifest::MAX_FRAMES`; split the input.
    TooManyFrames { frames: usize, maximum: usize },
    /// An injected noise stream must be exactly `frames * hop` samples.
    NoiseLength { expected: usize, got: usize },
    /// `stress` must be 0, 1 or 2.
    UnknownStress { position: usize, value: u8 },
    /// `Options::pitch_shift` must be finite.
    InvalidPitchShift(f32),
    /// `Options::pitch_jitter` must be finite and not negative.
    InvalidPitchJitter(f32),
    /// One word alone is longer than the model can read, so no cut helps.
    OneWordTooLong(String),
    /// The text has nothing to pronounce.
    Text(text::phonemize::TextError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::EmptyTokens => write!(f, "the token sequence is empty"),
            Error::StressLength { tokens, stress } => {
                write!(f, "{tokens} tokens but {stress} stress values")
            }
            Error::TooManyTokens { tokens, maximum } => {
                write!(f, "{tokens} tokens exceeds the limit of {maximum}")
            }
            Error::UnknownToken { position, id } => {
                write!(
                    f,
                    "token {id} at position {position} is not in the inventory"
                )
            }
            Error::UnknownSpeaker { index, voices } => {
                write!(f, "speaker {index} is not one of the {voices} voices")
            }
            Error::InvalidSpeed(speed) => write!(f, "speed {speed} is outside [0.25, 4]"),
            Error::InvalidPitchRange(range) => write!(f, "pitch range {range} is outside [0, 3]"),
            Error::NoFrames => write!(f, "the token sequence has no audible frames"),
            Error::TooManyFrames { frames, maximum } => {
                write!(f, "{frames} frames exceeds the limit of {maximum}")
            }
            Error::NoiseLength { expected, got } => {
                write!(f, "noise has {got} samples, expected {expected}")
            }
            Error::UnknownStress { position, value } => {
                write!(f, "stress {value} at position {position} is not 0, 1 or 2")
            }
            Error::InvalidPitchShift(shift) => write!(f, "pitch shift {shift} is not finite"),
            Error::InvalidPitchJitter(jitter) => {
                write!(
                    f,
                    "pitch jitter {jitter} is not a finite, non-negative amount"
                )
            }
            Error::OneWordTooLong(word) => {
                write!(f, "one word is too long to speak: {word:?}")
            }
            Error::Text(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

/// One synthesized utterance.
#[derive(Debug, Clone)]
pub struct Utterance {
    /// `frames * manifest::HOP` samples at `manifest::SAMPLE_RATE`.
    pub samples: Vec<f32>,
    /// Acoustic frames, i.e. `samples.len() / manifest::HOP`.
    pub frames: usize,
    /// Predicted frame count per token, including the zeros of pauses.
    pub durations: Vec<i32>,
    /// Per-frame `[log F0, voicing, energy]` after widening.
    pub prosody: Vec<f32>,
}

/// Pitch wobble for the oscillator, in log-F0 units.
///
/// Two thirds slow drift, one third frame-level, rescaled to `semitones`. The
/// reference normalises the slow component by its own standard deviation; the
/// stream itself is not reproduced.
fn pitch_wobble(rows: usize, semitones: f32, seed: u64) -> Vec<f32> {
    // One frame has no spread, so the slow component cannot be normalised; leave
    // its pitch alone rather than multiplying by the floor of the deviation.
    if rows < 2 {
        return vec![0.0; rows];
    }
    let mut generator = rng::Rng::new(seed ^ 7919);
    let fast = generator.normal_vec(rows);
    let raw = generator.normal_vec(rows + 16);
    let mut slow = Vec::with_capacity(rows);
    for row in 0..rows {
        let sum: f32 = raw[row..row + 17].iter().sum();
        slow.push(sum / 17.0);
    }
    let mean = slow.iter().sum::<f32>() / rows as f32;
    let variance = slow.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>()
        / (rows.saturating_sub(1)).max(1) as f32;
    let deviation = variance.sqrt().max(1e-6);
    let scale = semitones * std::f32::consts::LN_2 / 12.0;
    slow.iter()
        .zip(&fast)
        .map(|(slow, fast)| (2.0 * slow / deviation + fast) / 5.0f32.sqrt() * scale)
        .collect()
}

/// Run the whole chain for one utterance.
///
/// `noise` is the noise source, one sample per output sample. Pass `None` to
/// draw it from the library's own generator, seeded by `Options::seed`; pass a
/// stream to make the output reproducible against a reference recording.
pub fn synthesize(
    tokens: &TokenSequence,
    options: &Options,
    noise: Option<&[f32]>,
) -> Result<Utterance, Error> {
    let count = tokens.ids.len();
    if count == 0 {
        return Err(Error::EmptyTokens);
    }
    if tokens.stress.len() != count {
        return Err(Error::StressLength {
            tokens: count,
            stress: tokens.stress.len(),
        });
    }
    if count > model::MAX_TOKENS {
        return Err(Error::TooManyTokens {
            tokens: count,
            maximum: model::MAX_TOKENS,
        });
    }
    for (position, id) in tokens.ids.iter().enumerate() {
        if *id as usize >= text::symbols::SYMBOLS.len() {
            return Err(Error::UnknownToken { position, id: *id });
        }
    }
    // The embedding has one row per stress level, so a larger value would read
    // past it.
    for (position, value) in tokens.stress.iter().enumerate() {
        if *value > 2 {
            return Err(Error::UnknownStress {
                position,
                value: *value,
            });
        }
    }
    if options.speaker >= weights::manifest::SPEAKERS.len() {
        return Err(Error::UnknownSpeaker {
            index: options.speaker,
            voices: weights::manifest::SPEAKERS.len(),
        });
    }
    if !options.speed.is_finite() || !(0.25..=4.0).contains(&options.speed) {
        return Err(Error::InvalidSpeed(options.speed));
    }
    if !(0.0..=3.0).contains(&options.pitch_range) {
        return Err(Error::InvalidPitchRange(options.pitch_range));
    }
    if !options.pitch_shift.is_finite() {
        return Err(Error::InvalidPitchShift(options.pitch_shift));
    }
    if !options.pitch_jitter.is_finite() || options.pitch_jitter < 0.0 {
        return Err(Error::InvalidPitchJitter(options.pitch_jitter));
    }

    let model = Model::new();
    let encoded = model.encode(tokens, options.speaker);
    let logits = model.duration_logits(&encoded, count);
    let durations = model.predict_durations(&logits, &tokens.ids, options.speed);
    let (frames, rows) = model.expand(&encoded, &durations, options.speaker);
    if rows == 0 {
        return Err(Error::NoFrames);
    }
    if rows > model::MAX_FRAMES {
        return Err(Error::TooManyFrames {
            frames: rows,
            maximum: model::MAX_FRAMES,
        });
    }
    let (prosody_hidden, mut prosody) = model.predict_prosody(frames, rows);
    model.force_vowel_voicing(&mut prosody, &durations, &tokens.ids);
    model.widen_pitch(&mut prosody, options.pitch_range);
    let condition = model.hard_prosody(&prosody);
    let acoustic = model.decode(&prosody_hidden, &condition, rows);

    let mut log_pitch: Vec<f32> = prosody
        .chunks_exact(3)
        .map(|frame| frame[0] + options.pitch_shift)
        .collect();
    if options.pitch_jitter > 0.0 {
        for (value, wobble) in
            log_pitch
                .iter_mut()
                .zip(pitch_wobble(rows, options.pitch_jitter, options.seed))
        {
            *value += wobble;
        }
    }
    let f0 = model.frequency(&log_pitch);

    let samples = rows * weights::manifest::HOP;
    let generated;
    let noise = match noise {
        Some(stream) => {
            if stream.len() != samples {
                return Err(Error::NoiseLength {
                    expected: samples,
                    got: stream.len(),
                });
            }
            stream
        }
        None => {
            generated = rng::Rng::new(options.seed).normal_vec(samples);
            &generated
        }
    };
    let wave = model::source_filter::synthesize(&acoustic, rows, &f0, noise);
    debug_assert_eq!(wave.len(), samples);
    debug_assert_eq!(acoustic.len(), rows * CHANNELS);
    Ok(Utterance {
        samples: wave,
        frames: rows,
        durations,
        prosody,
    })
}

/// Text straight to audio: phonemize, then [`synthesize`].
///
/// One call of the model: the text has to fit `MAX_TOKENS` and its frames
/// `MAX_FRAMES`, and the samples may peak above 1.0. For text of any length
/// and audio that fits 16-bit samples, use [`synthesize_passage`].
///
/// `noise` is the noise source, one sample per output sample; pass `None` to
/// draw it from the library's own generator, seeded by `Options::seed`.
pub fn synthesize_text(
    text: &str,
    options: &Options,
    noise: Option<&[f32]>,
) -> Result<Utterance, Error> {
    let tokens = phonemize(text).map_err(Error::Text)?;
    synthesize(
        &TokenSequence {
            ids: tokens.ids,
            stress: tokens.stress,
        },
        options,
        noise,
    )
}

/// The loudest sample [`synthesize_passage`] leaves when it is given this
/// bound: above it, 16-bit samples would clip.
pub const PEAK: f32 = 0.99;

/// Text of any length to audio: sentence by sentence, joined.
///
/// A text that ends without a mark gets a full stop, because before a mark the
/// voice lengthens its last syllable and lets the sound fall. A sentence too
/// long for one call of the model is cut after commas, then between words. A
/// sentence with nothing to pronounce (another script, a face, signs only) is
/// skipped; when no sentence could be read, `Error::Text` says so.
///
/// `peak`: `Some(bound)` scales the whole waveform down when it would clip,
/// `None` returns the model's output as it is.
pub fn synthesize_passage(
    text: &str,
    options: &Options,
    peak: Option<f32>,
) -> Result<Utterance, Error> {
    let limit = model::MAX_TOKENS - 12;
    let mut waves: Vec<Utterance> = Vec::new();
    for sentence in text::sentences::split(&text::sentences::finished(text)) {
        read_piece(&sentence, limit, options, &mut waves)?;
    }
    if waves.is_empty() {
        return Err(Error::Text(text::phonemize::TextError::NothingToPronounce));
    }
    let mut samples: Vec<f32> = Vec::new();
    let mut durations: Vec<i32> = Vec::new();
    let mut prosody: Vec<f32> = Vec::new();
    let mut frames = 0;
    for wave in waves {
        samples.extend_from_slice(&wave.samples);
        durations.extend_from_slice(&wave.durations);
        prosody.extend_from_slice(&wave.prosody);
        frames += wave.frames;
    }
    debug_assert_eq!(samples.len(), frames * weights::manifest::HOP);
    if let Some(bound) = peak {
        wav::limit_peak(&mut samples, bound);
    }
    Ok(Utterance {
        samples,
        frames,
        durations,
        prosody,
    })
}

/// Synthesize one sentence, cutting it until it fits. A sentence with nothing
/// to pronounce adds nothing.
fn read_piece(
    piece: &str,
    limit: usize,
    options: &Options,
    waves: &mut Vec<Utterance>,
) -> Result<(), Error> {
    let Ok(tokens) = phonemize(piece) else {
        return Ok(());
    };
    if tokens.ids.len() <= limit {
        // A different seed per piece, so the noise does not repeat between
        // sentences.
        let seeded = Options {
            seed: options.seed.wrapping_add(waves.len() as u64),
            ..*options
        };
        match synthesize(
            &TokenSequence {
                ids: tokens.ids,
                stress: tokens.stress,
            },
            &seeded,
            None,
        ) {
            Ok(wave) => {
                waves.push(wave);
                return Ok(());
            }
            // Fits the token limit but not the frame limit: cut it.
            Err(Error::TooManyFrames { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    let parts = text::sentences::shorter(piece);
    if parts.is_empty() {
        let short: String = piece.chars().take(40).collect();
        return Err(Error::OneWordTooLong(short));
    }
    for part in parts {
        read_piece(&part, limit, options, waves)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello() -> TokenSequence {
        // "<bos> h ə l oʊ <eos>" ids from the reference tokenizer.
        TokenSequence {
            ids: vec![1, 31, 43, 35, 62, 2],
            stress: vec![0, 0, 1, 0, 2, 0],
        }
    }

    #[test]
    fn rejects_bad_input() {
        let defaults = Options::default();
        assert!(matches!(
            synthesize(
                &TokenSequence {
                    ids: vec![],
                    stress: vec![]
                },
                &defaults,
                None
            ),
            Err(Error::EmptyTokens)
        ));
        let mut tokens = hello();
        tokens.stress.pop();
        assert!(matches!(
            synthesize(&tokens, &defaults, None),
            Err(Error::StressLength { .. })
        ));
        let tokens = TokenSequence {
            ids: vec![1, 76],
            stress: vec![0, 0],
        };
        assert!(matches!(
            synthesize(&tokens, &defaults, None),
            Err(Error::UnknownToken { .. })
        ));
        let options = Options {
            speaker: 2,
            ..Options::default()
        };
        assert!(matches!(
            synthesize(&hello(), &options, None),
            Err(Error::UnknownSpeaker { .. })
        ));
        let options = Options {
            speed: 0.1,
            ..Options::default()
        };
        assert!(matches!(
            synthesize(&hello(), &options, None),
            Err(Error::InvalidSpeed(_))
        ));
    }

    #[test]
    fn output_length_is_frames_times_hop() {
        let utterance = synthesize(&hello(), &Options::default(), None).unwrap();
        assert!(utterance.frames > 0);
        assert_eq!(
            utterance.samples.len(),
            utterance.frames * weights::manifest::HOP
        );
        assert!(utterance.samples.iter().all(|v| v.is_finite()));
        assert!(utterance.samples.iter().any(|v| v.abs() > 0.01));
    }

    #[test]
    fn an_injected_stream_is_used() {
        let options = Options::default();
        let length = synthesize(&hello(), &options, None).unwrap().samples.len();
        let silent = vec![0.0f32; length];
        let alternating: Vec<f32> = (0..length)
            .map(|index| if index % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let quiet = synthesize(&hello(), &options, Some(&silent)).unwrap();
        let noisy = synthesize(&hello(), &options, Some(&alternating)).unwrap();
        assert_eq!(quiet.durations, noisy.durations);
        // Same tokens and same prosody: only the injected stream differs, so the
        // samples must differ too.
        assert_ne!(quiet.samples, noisy.samples);
        assert!(quiet.samples.iter().any(|v| v.abs() > 0.01));
        assert!(synthesize(&hello(), &options, Some(&silent[..10])).is_err());
    }

    #[test]
    fn repeated_runs_are_bit_identical() {
        // The kernels split work over threads; the split must not change the
        // result, or two runs of the same text would differ.
        let options = Options::default();
        let first = synthesize(&hello(), &options, None).unwrap();
        for _ in 0..3 {
            let again = synthesize(&hello(), &options, None).unwrap();
            assert_eq!(first.durations, again.durations);
            assert_eq!(first.samples.len(), again.samples.len());
            assert_eq!(first.samples, again.samples);
        }
    }

    #[test]
    fn text_reaches_audio() {
        // The whole front end and the whole model: text in, a waveform out.
        let utterance = synthesize_text("Hello, world!", &Options::default(), None).unwrap();
        assert!(utterance.frames > 0);
        assert_eq!(
            utterance.samples.len(),
            utterance.frames * weights::manifest::HOP
        );
        assert!(utterance.samples.iter().all(|value| value.is_finite()));
        assert!(utterance.samples.iter().any(|value| value.abs() > 0.01));
        // Nothing but punctuation has nothing to say.
        assert!(matches!(
            synthesize_text("...!", &Options::default(), None),
            Err(Error::Text(_))
        ));
    }
}
