//! The acoustic model: token embeddings, encoder, duration predictor, frame
//! transformer, prosody head and acoustic transformer.
//!
//! This is a single unpadded utterance, so every mask is all-true and the mask
//! multiplications in the reference are not reproduced. Shapes follow the
//! reference: sequences are `rows x channels`, row-major.

pub mod source_filter;

use crate::ops;
use crate::text::symbols;
use crate::weights::{self, manifest as cfg};

/// Number of channels of the transformer stacks.
pub const CHANNELS: usize = cfg::CHANNELS;

/// Largest token sequence the encoder accepts.
pub const MAX_TOKENS: usize = cfg::MAX_TOKENS;

/// Largest number of acoustic frames one utterance may produce.
pub const MAX_FRAMES: usize = cfg::MAX_FRAMES;

/// Largest log-duration the predictor applies before `expm1`.
fn max_log_frames() -> f32 {
    (401.0f64).ln() as f32
}

/// Weights are embedded, so there is nothing to build.
#[derive(Clone, Copy, Debug, Default)]
pub struct Model;

/// Per-utterance options.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Index into `manifest::SPEAKERS`.
    pub speaker: usize,
    /// Duration scale; 1.0 is the predicted length.
    pub speed: f32,
    /// Added to log F0, in natural log units (0.058 is about one semitone).
    pub pitch_shift: f32,
    /// Scales pitch movement around the utterance mean; 1.0 leaves it alone.
    pub pitch_range: f32,
    /// Random pitch movement in semitones, oscillator only.
    pub pitch_jitter: f32,
    /// Seed for the generator behind the pitch wobble and the noise stream the
    /// caller does not supply.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            speaker: 0,
            speed: 1.0,
            pitch_shift: 0.0,
            pitch_range: 1.0,
            pitch_jitter: 0.0,
            seed: 0,
        }
    }
}

fn weights_of(name: &str) -> &'static [f32] {
    weights::expect(name).data
}

/// Rotary tables for one sequence length.
struct Rope {
    pairs: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Rope {
    fn new(rows: usize, width: usize) -> Rope {
        let pairs = width / 2;
        let mut cos = vec![0.0f32; rows * pairs];
        let mut sin = vec![0.0f32; rows * pairs];
        for t in 0..rows {
            for j in 0..pairs {
                // torch: inverse = 1 / 10000 ** (arange(0, width, 2) / width)
                let exponent = (2 * j) as f32 / width as f32;
                let inverse = 1.0f32 / 10_000f32.powf(exponent);
                let angle = t as f32 * inverse;
                cos[t * pairs + j] = angle.cos();
                sin[t * pairs + j] = angle.sin();
            }
        }
        Rope { pairs, cos, sin }
    }

    /// rot on pairs `(2j, 2j+1)` of one row.
    fn apply_row(&self, values: &mut [f32], t: usize) {
        debug_assert_eq!(values.len(), 2 * self.pairs);
        for j in 0..self.pairs {
            let a = values[2 * j];
            let b = values[2 * j + 1];
            let c = self.cos[t * self.pairs + j];
            let s = self.sin[t * self.pairs + j];
            values[2 * j] = a * c - b * s;
            values[2 * j + 1] = a * s + b * c;
        }
    }
}

/// A token sequence with its stress feature.
#[derive(Clone, Debug)]
pub struct TokenSequence {
    pub ids: Vec<u32>,
    pub stress: Vec<u8>,
}

impl Model {
    pub fn new() -> Model {
        Model
    }

    /// Token, stress and voice embeddings, before the encoder stack.
    pub fn embed_tokens(&self, tokens: &TokenSequence, speaker: usize) -> Vec<f32> {
        let rows = tokens.ids.len();
        let token_weights = weights_of("tokens.weight");
        let stress_weights = weights_of("stress.weight");
        let voice_weights = weights_of("voices.weight");
        assert_eq!(tokens.stress.len(), rows, "one stress level per token");
        assert!(
            speaker * CHANNELS < voice_weights.len(),
            "speaker {speaker} has no row"
        );
        let mut x = vec![0.0f32; rows * CHANNELS];
        for t in 0..rows {
            let id = tokens.ids[t] as usize;
            let stress = tokens.stress[t] as usize;
            assert!(
                id * CHANNELS < token_weights.len(),
                "token id {id} has no row"
            );
            assert!(
                stress * CHANNELS < stress_weights.len(),
                "stress {stress} has no row"
            );
            for c in 0..CHANNELS {
                x[t * CHANNELS + c] = token_weights[id * CHANNELS + c]
                    + stress_weights[stress * CHANNELS + c]
                    + voice_weights[speaker * CHANNELS + c];
            }
        }
        x
    }

    /// Token, stress and voice embeddings, then the encoder stack.
    pub fn encode(&self, tokens: &TokenSequence, speaker: usize) -> Vec<f32> {
        let rows = tokens.ids.len();
        let x = self.embed_tokens(tokens, speaker);
        self.stack(x, rows, "encoder", cfg::ENCODER_LAYERS)
    }

    fn stack(&self, mut x: Vec<f32>, rows: usize, prefix: &str, layers: usize) -> Vec<f32> {
        let rope = Rope::new(rows, CHANNELS / cfg::HEADS);
        for layer in 0..layers {
            self.block(&mut x, rows, &format!("{prefix}.blocks.{layer}"), &rope);
        }
        let mut out = vec![0.0f32; rows * CHANNELS];
        ops::layer_norm(
            &x,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.norm.weight")),
            weights_of(&format!("{prefix}.norm.bias")),
            &mut out,
        );
        out
    }

    fn block(&self, x: &mut [f32], rows: usize, prefix: &str, rope: &Rope) {
        let mut normalized = vec![0.0f32; rows * CHANNELS];
        ops::layer_norm(
            x,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.norm1.weight")),
            weights_of(&format!("{prefix}.norm1.bias")),
            &mut normalized,
        );
        let attention = self.attention(&normalized, rows, prefix, rope);
        for (value, delta) in x.iter_mut().zip(&attention) {
            *value += delta;
        }

        ops::layer_norm(
            x,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.norm2.weight")),
            weights_of(&format!("{prefix}.norm2.bias")),
            &mut normalized,
        );
        let mut convolved = vec![0.0f32; rows * CHANNELS];
        ops::depthwise_conv1d(
            &normalized,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.depthwise.weight")),
            weights_of(&format!("{prefix}.depthwise.bias")),
            cfg::KERNEL,
            cfg::KERNEL / 2,
            &mut convolved,
        );
        let mut expanded = vec![0.0f32; rows * cfg::FEEDFORWARD];
        ops::linear(
            &convolved,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.expand.weight")),
            weights_of(&format!("{prefix}.expand.bias")),
            cfg::FEEDFORWARD,
            &mut expanded,
        );
        ops::gelu_in_place(&mut expanded);
        let mut projected = vec![0.0f32; rows * CHANNELS];
        ops::linear(
            &expanded,
            rows,
            cfg::FEEDFORWARD,
            weights_of(&format!("{prefix}.project.weight")),
            weights_of(&format!("{prefix}.project.bias")),
            CHANNELS,
            &mut projected,
        );
        for (value, delta) in x.iter_mut().zip(&projected) {
            *value += delta;
        }
    }

    fn attention(&self, x: &[f32], rows: usize, prefix: &str, rope: &Rope) -> Vec<f32> {
        let heads = cfg::HEADS;
        let head_width = CHANNELS / heads;
        let stride = 3 * CHANNELS;
        let mut qkv = vec![0.0f32; rows * stride];
        ops::linear(
            x,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.attention.qkv.weight")),
            weights_of(&format!("{prefix}.attention.qkv.bias")),
            stride,
            &mut qkv,
        );

        // The rotation is applied in place on the query and key thirds of every
        // row, so the attention loop can read the projections directly.
        for t in 0..rows {
            for head in 0..heads {
                let query = t * stride + head * head_width;
                rope.apply_row(&mut qkv[query..query + head_width], t);
                let key = query + CHANNELS;
                rope.apply_row(&mut qkv[key..key + head_width], t);
            }
        }

        let scale = 1.0 / (head_width as f32).sqrt();
        let mut merged = vec![0.0f32; rows * CHANNELS];
        let parts = crate::cpu::threads().min(rows);
        let per_chunk = rows.div_ceil(parts.max(1));
        let body = |index: usize, chunk: &mut [f32]| {
            let local_rows = chunk.len() / CHANNELS;
            let start = index * per_chunk;
            let mut scores = vec![0.0f32; rows];
            for local in 0..local_rows {
                let t = start + local;
                let target = &mut chunk[local * CHANNELS..(local + 1) * CHANNELS];
                for head in 0..heads {
                    let base = head * head_width;
                    let query = &qkv[t * stride + base..][..head_width];
                    for (s, score) in scores.iter_mut().enumerate() {
                        *score =
                            ops::dot(query, &qkv[s * stride + CHANNELS + base..][..head_width])
                                * scale;
                    }
                    ops::softmax(&mut scores);
                    for (s, weight) in scores.iter().enumerate() {
                        if *weight == 0.0 {
                            continue;
                        }
                        let value = &qkv[s * stride + 2 * CHANNELS + base..][..head_width];
                        let slot = &mut target[base..][..head_width];
                        for (out, source) in slot.iter_mut().zip(value) {
                            *out += weight * source;
                        }
                    }
                }
            }
        };
        if parts > 1 {
            crate::cpu::pool().chunks_mut(per_chunk * CHANNELS, &mut merged, &body);
        } else {
            body(0, &mut merged);
        }

        let mut out = vec![0.0f32; rows * CHANNELS];
        ops::linear(
            &merged,
            rows,
            CHANNELS,
            weights_of(&format!("{prefix}.attention.out.weight")),
            weights_of(&format!("{prefix}.attention.out.bias")),
            CHANNELS,
            &mut out,
        );
        out
    }

    /// Two convolutions and two layer norms; outputs `rows x 2`.
    pub fn duration_logits(&self, encoded: &[f32], rows: usize) -> Vec<f32> {
        let width = cfg::PREDICTOR_CHANNELS;
        let mut convolved = vec![0.0f32; rows * width];
        ops::conv1d(
            encoded,
            rows,
            CHANNELS,
            weights_of("duration.conv1.weight"),
            weights_of("duration.conv1.bias"),
            width,
            3,
            1,
            &mut convolved,
        );
        ops::gelu_in_place(&mut convolved);
        let mut normalized = vec![0.0f32; rows * width];
        ops::layer_norm(
            &convolved,
            rows,
            width,
            weights_of("duration.norm1.weight"),
            weights_of("duration.norm1.bias"),
            &mut normalized,
        );
        let mut second = vec![0.0f32; rows * width];
        ops::conv1d(
            &normalized,
            rows,
            width,
            weights_of("duration.conv2.weight"),
            weights_of("duration.conv2.bias"),
            width,
            3,
            1,
            &mut second,
        );
        ops::gelu_in_place(&mut second);
        ops::layer_norm(
            &second,
            rows,
            width,
            weights_of("duration.norm2.weight"),
            weights_of("duration.norm2.bias"),
            &mut normalized,
        );
        let mut out = vec![0.0f32; rows * 2];
        ops::linear(
            &normalized,
            rows,
            width,
            weights_of("duration.out.weight"),
            weights_of("duration.out.bias"),
            2,
            &mut out,
        );
        out
    }

    /// Integer frame counts per token.
    ///
    /// `torch.round` rounds ties to even, unlike `f32::round`; a one-frame
    /// difference is an audible length change. A speed that is not a positive
    /// number is taken as 1.0: the entry point rejects those before they get
    /// here, and the alternative is an infinite or negative count.
    pub fn predict_durations(&self, logits: &[f32], ids: &[u32], speed: f32) -> Vec<i32> {
        assert_eq!(logits.len(), 2 * ids.len(), "two logits per token");
        let max_log = max_log_frames();
        let speed = if speed.is_finite() && speed > 0.0 {
            speed
        } else {
            1.0
        };
        ids.iter()
            .enumerate()
            .map(|(t, id)| {
                let value = logits[2 * t].clamp(0.0, max_log);
                let frames = (value.exp_m1() / speed).round_ties_even().max(1.0);
                let present = symbols::is_phone(*id) || logits[2 * t + 1] > 0.0;
                if present { frames as i32 } else { 0 }
            })
            .collect()
    }

    /// Repeat token states by duration and add each frame's position inside its
    /// token. Returns `(frames, rows)`: the expanded matrix and its row count.
    ///
    /// Nothing is allocated for a sequence longer than the frame limit; the
    /// caller reports it, and a negative duration expands to nothing.
    pub fn expand(&self, encoded: &[f32], durations: &[i32], speaker: usize) -> (Vec<f32>, usize) {
        let tokens = durations.len();
        if tokens == 0 {
            return (Vec::new(), 0);
        }
        let mut ends: Vec<i64> = Vec::with_capacity(tokens);
        let mut total = 0i64;
        for duration in durations {
            total += i64::from((*duration).max(0));
            ends.push(total);
        }
        let rows = usize::try_from(total).unwrap_or(usize::MAX);
        if rows > cfg::MAX_FRAMES {
            return (Vec::new(), rows);
        }
        let position_weight = weights_of("frame_position.weight");
        let position_bias = weights_of("frame_position.bias");
        let voice = weights_of("frame_voices.weight");
        let mut out = vec![0.0f32; rows * CHANNELS];
        let mut features = [0.0f32; 3];
        for frame in 0..rows {
            let at = frame as i64;
            let owner = ends.partition_point(|end| *end <= at).min(tokens - 1);
            let owned = durations[owner].max(1) as f32;
            let offset = (frame as i64 - (ends[owner] - i64::from(durations[owner]))) as f32;
            let relative = (offset + 0.5) / owned;
            features[0] = relative;
            features[1] = 1.0 - relative;
            features[2] = owned.ln_1p() / 4.0;
            for c in 0..CHANNELS {
                let mut position = position_bias[c];
                for (i, feature) in features.iter().enumerate() {
                    position += position_weight[c * 3 + i] * feature;
                }
                out[frame * CHANNELS + c] =
                    encoded[owner * CHANNELS + c] + position + voice[speaker * CHANNELS + c];
            }
        }
        (out, rows)
    }

    /// Two frame-level blocks and the three-value prosody head.
    pub fn predict_prosody(&self, frames: Vec<f32>, rows: usize) -> (Vec<f32>, Vec<f32>) {
        let hidden = self.stack(frames, rows, "prosody_stack", cfg::PROSODY_LAYERS);
        let mut logits = vec![0.0f32; rows * 3];
        ops::linear(
            &hidden,
            rows,
            CHANNELS,
            weights_of("prosody_head.weight"),
            weights_of("prosody_head.bias"),
            3,
            &mut logits,
        );
        (hidden, logits)
    }

    /// Keep vowel frames voiced: the predictor drops whole vowels otherwise.
    pub fn force_vowel_voicing(&self, prosody: &mut [f32], durations: &[i32], ids: &[u32]) {
        let tokens = durations.len();
        assert_eq!(ids.len(), tokens, "one token id per duration");
        let mut ends = Vec::with_capacity(tokens);
        let mut total = 0i32;
        for duration in durations {
            // The same rule `expand` uses: a negative duration takes no frames.
            total += (*duration).max(0);
            ends.push(total);
        }
        let rows = prosody.len() / 3;
        for frame in 0..rows {
            let owner = ends
                .partition_point(|end| *end <= frame as i32)
                .min(tokens - 1);
            if symbols::is_vowel(ids[owner]) {
                let voicing = &mut prosody[frame * 3 + 1];
                *voicing = voicing.max(2.0);
            }
        }
    }

    /// Scale pitch movement around the utterance's voiced mean.
    pub fn widen_pitch(&self, prosody: &mut [f32], range: f32) {
        if range == 1.0 {
            return;
        }
        let rows = prosody.len() / 3;
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for frame in 0..rows {
            if prosody[frame * 3 + 1] > 0.0 {
                sum += prosody[frame * 3];
                count += 1.0;
            }
        }
        let mean = sum / count.max(1.0);
        for frame in 0..rows {
            let pitch = &mut prosody[frame * 3];
            *pitch = mean + (*pitch - mean) * range;
        }
    }

    /// What the acoustic stack is conditioned on.
    pub fn hard_prosody(&self, prosody: &[f32]) -> Vec<f32> {
        prosody
            .chunks_exact(3)
            .flat_map(|frame| {
                [
                    frame[0].clamp(-2.0, 1.5),
                    if frame[1] > 0.0 { 1.0 } else { 0.0 },
                    frame[2].clamp(-4.5, 3.0),
                ]
            })
            .collect()
    }

    /// Five frame-level blocks conditioned on the prosody values.
    pub fn decode(&self, prosody_hidden: &[f32], condition: &[f32], rows: usize) -> Vec<f32> {
        assert_eq!(
            prosody_hidden.len(),
            rows * CHANNELS,
            "one hidden row per frame"
        );
        assert_eq!(condition.len(), rows * 3, "three prosody values per frame");
        let mut combined = vec![0.0f32; rows * CHANNELS];
        ops::linear(
            condition,
            rows,
            3,
            weights_of("prosody_projection.weight"),
            weights_of("prosody_projection.bias"),
            CHANNELS,
            &mut combined,
        );
        for (value, hidden) in combined.iter_mut().zip(prosody_hidden) {
            *value += hidden;
        }
        self.stack(combined, rows, "acoustic_stack", cfg::ACOUSTIC_LAYERS)
    }

    /// Hz per frame from log F0 values: soft, clamped, with no shift applied —
    /// the caller adds `Options::pitch_shift` to the log values before this.
    pub fn frequency(&self, log_pitch: &[f32]) -> Vec<f32> {
        log_pitch
            .iter()
            .map(|value| {
                ((cfg::PITCH_REFERENCE_HZ as f32) * value.exp())
                    .clamp(cfg::F0_MIN as f32, cfg::F0_MAX as f32)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_clamped_to_one_frame() {
        let model = Model::new();
        let ids = [17u32, 17];
        // A zero log-duration asks for zero frames; every phone stays audible.
        let logits = [0.0f32, 0.0, 3.0f32.ln_1p(), 0.0];
        let durations = model.predict_durations(&logits, &ids, 1.0);
        assert_eq!(durations, vec![1, 3]);
    }

    #[test]
    fn pause_tokens_vanish_without_a_presence_logit() {
        let model = Model::new();
        let ids = [3u32, 17, 5]; // <sp>, a phone, a comma
        let mut logits = vec![0.0f32; 6];
        for t in 0..3 {
            logits[2 * t] = 3.0f32.ln_1p();
        }
        let durations = model.predict_durations(&logits, &ids, 1.0);
        assert_eq!(durations, vec![0, 3, 0]);
        logits[2 * 2 + 1] = 0.5;
        let durations = model.predict_durations(&logits, &ids, 1.0);
        assert_eq!(durations, vec![0, 3, 3]);
    }
}
