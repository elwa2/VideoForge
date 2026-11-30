//! Source-filter waveform head: a band-limited pulse train and a noise source,
//! each shaped by a time-varying filter predicted from the acoustic features.
//!
//! The filter is a complex cepstrum turned into a frequency response once per
//! sub-frame; the pulse train carries the periodicity. Phase is computed in
//! `f64`, as in the reference: an `f32` phase drifts audibly over a sentence.

use crate::dsp::{Fft, filter_shaped, hann_periodic};
use crate::model::CHANNELS;
use crate::ops;
use crate::weights::{self, manifest as cfg};

/// Harmonic sub-frames per acoustic frame (`hop / synth_hop`).
const HARMONIC_STEPS: usize = cfg::HOP / cfg::SYNTH_HOP;
/// Noise sub-frames per acoustic frame (`hop / noise_hop`).
const NOISE_STEPS: usize = cfg::HOP / cfg::NOISE_HOP;
/// Channels of the harmonic head: 80 causal + 16 anticausal cepstra + 2 gains.
const HARMONIC_OUTPUTS: usize = cfg::CEP_CAUSAL + cfg::CEP_ANTI + HARMONIC_STEPS;
/// Channels of the noise head: 32 cepstra + 4 gains.
const NOISE_OUTPUTS: usize = cfg::NOISE_CEP + NOISE_STEPS;

fn weights_of(name: &str) -> &'static [f32] {
    weights::expect(name).data
}

/// Sub-frame index -> source index, repeating an utterance's last sub-frame.
///
/// Three extra sub-frames cover the half window of zeros appended to the source.
fn subframe_sources(rows: usize, steps: usize) -> Vec<usize> {
    assert!(rows > 0 && steps > 0, "a sub-frame needs a frame to repeat");
    let count = steps * rows + 3;
    let last = steps * rows - 1;
    (0..count).map(|index| index.min(last)).collect()
}

/// Cepstral lifter: `1 / (1 + k / 4)`, with coefficient 0 doubled when it is a
/// log gain and needs range.
fn lifter(size: usize, first: usize) -> Vec<f32> {
    let mut scale: Vec<f32> = (0..size)
        .map(|index| 1.0 / (1.0 + (first + index) as f32 / 4.0))
        .collect();
    if first == 0 {
        scale[0] = 2.0;
    }
    scale
}

/// A one-sided complex frequency response, one row per sub-frame.
pub struct Response {
    pub frames: usize,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
}

/// `exp(rfft(cepstrum))` as a one-sided complex response.
pub fn cepstrum_response(
    causal: &[f32],
    anticausal: Option<&[f32]>,
    rows: usize,
    fft: usize,
    plan: &Fft,
) -> Response {
    let bins = fft / 2 + 1;
    let causal_width = causal.len() / rows;
    let mut response = Response {
        frames: rows,
        re: vec![0.0f64; rows * bins],
        im: vec![0.0f64; rows * bins],
    };
    let parts = crate::cpu::threads().min(rows);
    if parts > 1 && rows.saturating_mul(bins) >= 16_384 {
        let per_chunk = rows.div_ceil(parts);
        let chunk = per_chunk * bins;
        let mut items = Vec::new();
        {
            let Response { re, im, .. } = &mut response;
            for (index, (re_chunk, im_chunk)) in
                re.chunks_mut(chunk).zip(im.chunks_mut(chunk)).enumerate()
            {
                items.push((index, re_chunk, im_chunk));
            }
        }
        crate::cpu::pool().parallel_items(items, &|(index, re_chunk, im_chunk)| {
            let mut buffer = vec![0.0f32; fft];
            let mut row_re = vec![0.0f64; bins];
            let mut row_im = vec![0.0f64; bins];
            let mut scratch = plan.scratch();
            let local_rows = re_chunk.len() / bins;
            for local in 0..local_rows {
                let row = index * per_chunk + local;
                fill_cepstrum_row(&mut buffer, causal, anticausal, row, rows, causal_width);
                plan.real_forward_into(&buffer, &mut row_re, &mut row_im, &mut scratch);
                let re_target = &mut re_chunk[local * bins..(local + 1) * bins];
                let im_target = &mut im_chunk[local * bins..(local + 1) * bins];
                for bin in 0..bins {
                    let gain = row_re[bin].clamp(-14.0, 6.0).exp();
                    re_target[bin] = gain * row_im[bin].cos();
                    im_target[bin] = gain * row_im[bin].sin();
                }
            }
        });
        return response;
    }

    let mut buffer = vec![0.0f32; fft];
    let mut row_re = vec![0.0f64; bins];
    let mut row_im = vec![0.0f64; bins];
    let mut scratch = plan.scratch();
    for row in 0..rows {
        fill_cepstrum_row(&mut buffer, causal, anticausal, row, rows, causal_width);
        plan.real_forward_into(&buffer, &mut row_re, &mut row_im, &mut scratch);
        for bin in 0..bins {
            let gain = row_re[bin].clamp(-14.0, 6.0).exp();
            response.re[row * bins + bin] = gain * row_im[bin].cos();
            response.im[row * bins + bin] = gain * row_im[bin].sin();
        }
    }
    response
}

/// One row of the cepstrum buffer: causal head, anticausal tail reversed.
fn fill_cepstrum_row(
    buffer: &mut [f32],
    causal: &[f32],
    anticausal: Option<&[f32]>,
    row: usize,
    rows: usize,
    causal_width: usize,
) {
    buffer.iter_mut().for_each(|value| *value = 0.0);
    buffer[..causal_width].copy_from_slice(&causal[row * causal_width..(row + 1) * causal_width]);
    if let Some(anticausal) = anticausal {
        let width = anticausal.len() / rows;
        let slice = &anticausal[row * width..(row + 1) * width];
        let fft = buffer.len();
        for (index, value) in slice.iter().rev().enumerate() {
            buffer[fft - width + index] = *value;
        }
    }
}

/// The harmonic head: `rows x 98` (80 causal, 16 anticausal, 2 gains).
pub fn harmonic_head(acoustic: &[f32], rows: usize) -> Vec<f32> {
    let mut head = vec![0.0f32; rows * HARMONIC_OUTPUTS];
    ops::linear(
        acoustic,
        rows,
        CHANNELS,
        weights_of("vocoder.harmonic.weight"),
        weights_of("vocoder.harmonic.bias"),
        HARMONIC_OUTPUTS,
        &mut head,
    );
    head
}

/// The noise head: `rows x 36` (32 cepstra, 4 gains).
pub fn noise_head(acoustic: &[f32], rows: usize) -> Vec<f32> {
    let mut head = vec![0.0f32; rows * NOISE_OUTPUTS];
    ops::linear(
        acoustic,
        rows,
        CHANNELS,
        weights_of("vocoder.noise.weight"),
        weights_of("vocoder.noise.bias"),
        NOISE_OUTPUTS,
        &mut head,
    );
    head
}

/// Sub-frame interpolated causal and anticausal harmonic cepstra.
///
/// Each sub-frame averages its own frame and the next, applies the lifter, and
/// adds the per-sub-frame gain to the causal coefficient 0. Returns
/// `(causal, anticausal)`, `frames x 80` and `frames x 16`.
pub fn harmonic_cepstra(head: &[f32], rows: usize) -> (Vec<f32>, Vec<f32>) {
    assert_eq!(head.len(), rows * HARMONIC_OUTPUTS);
    let causal_lifter = lifter(cfg::CEP_CAUSAL, 0);
    let anti_lifter = lifter(cfg::CEP_ANTI, 1);
    let split = cfg::CEP_CAUSAL + cfg::CEP_ANTI;
    let frames = HARMONIC_STEPS * rows + 3;
    let sources = subframe_sources(rows, HARMONIC_STEPS);
    let mut causal = vec![0.0f32; frames * cfg::CEP_CAUSAL];
    let mut anticausal = vec![0.0f32; frames * cfg::CEP_ANTI];
    for (subframe, source) in sources.iter().enumerate() {
        let here = source / HARMONIC_STEPS;
        let following = ((source + 1) / HARMONIC_STEPS).min(rows - 1);
        for c in 0..cfg::CEP_CAUSAL {
            let value =
                0.5 * (head[here * HARMONIC_OUTPUTS + c] + head[following * HARMONIC_OUTPUTS + c]);
            causal[subframe * cfg::CEP_CAUSAL + c] = value * causal_lifter[c];
        }
        for c in 0..cfg::CEP_ANTI {
            let value = 0.5
                * (head[here * HARMONIC_OUTPUTS + cfg::CEP_CAUSAL + c]
                    + head[following * HARMONIC_OUTPUTS + cfg::CEP_CAUSAL + c]);
            anticausal[subframe * cfg::CEP_ANTI + c] = value * anti_lifter[c];
        }
        // The gain channels are flattened over frames, so index `source` picks
        // frame `source / steps` and channel `source % steps`.
        let gain =
            head[(source / HARMONIC_STEPS) * HARMONIC_OUTPUTS + split + source % HARMONIC_STEPS];
        causal[subframe * cfg::CEP_CAUSAL] += gain;
    }
    (causal, anticausal)
}

/// Sub-frame noise cepstra, `NOISE_STEPS * rows + 3` frames of 32.
///
/// Each sub-frame takes the envelope of its frame at the envelope's own time
/// and only the gain per sub-frame; the shape is not re-interpolated.
pub fn noise_cepstra(head: &[f32], rows: usize) -> Vec<f32> {
    assert_eq!(head.len(), rows * NOISE_OUTPUTS);
    let noise_lifter = lifter(cfg::NOISE_CEP, 0);
    let frames = NOISE_STEPS * rows + 3;
    let sources = subframe_sources(rows, NOISE_STEPS);
    let mut shape = vec![0.0f32; frames * cfg::NOISE_CEP];
    for (subframe, source) in sources.iter().enumerate() {
        let frame = source / NOISE_STEPS;
        for c in 0..cfg::NOISE_CEP {
            shape[subframe * cfg::NOISE_CEP + c] =
                head[frame * NOISE_OUTPUTS + c] * noise_lifter[c];
        }
        let gain = head[frame * NOISE_OUTPUTS + cfg::NOISE_CEP + source % NOISE_STEPS];
        shape[subframe * cfg::NOISE_CEP] += gain;
    }
    shape
}

/// The harmonic branch's response for one utterance.
pub fn harmonic_response(acoustic: &[f32], rows: usize) -> Response {
    let head = harmonic_head(acoustic, rows);
    let (causal, anticausal) = harmonic_cepstra(&head, rows);
    cepstrum_response(
        &causal,
        Some(&anticausal),
        HARMONIC_STEPS * rows + 3,
        cfg::SYNTH_FFT,
        &Fft::new(cfg::SYNTH_FFT),
    )
}

/// The noise branch's response for one utterance.
pub fn noise_response(acoustic: &[f32], rows: usize) -> Response {
    let head = noise_head(acoustic, rows);
    let shape = noise_cepstra(&head, rows);
    cepstrum_response(
        &shape,
        None,
        NOISE_STEPS * rows + 3,
        cfg::NOISE_FFT,
        &Fft::new(cfg::NOISE_FFT),
    )
}

/// Shape one source through a response: pad, transform, multiply, transform
/// back, truncate to the source length.
pub fn shape(
    source: &[f32],
    response: &Response,
    fft: usize,
    hop: usize,
    window: &[f32],
    plan: &Fft,
) -> Vec<f32> {
    filter_shaped(
        source,
        &response.re,
        &response.im,
        response.frames,
        fft,
        hop,
        window,
        plan,
    )
}

/// Band-limited pulse train, one sample per output sample. Its power is
/// whatever the closed form yields at the given pitch, not exactly 1.0.
///
/// The sum of all harmonics below `harmonic_limit * sample_rate` has the closed
/// form `sin((K + 1/2) x) / (2 sin(x/2)) - 1/2`; the partial top harmonic fades
/// in and out so the signal stays continuous while the pitch glides.
pub fn pulse_train(f0: &[f32], samples: usize) -> Vec<f32> {
    assert!(!f0.is_empty(), "a pitch per frame is needed");
    assert!(
        samples <= f0.len() * cfg::HOP,
        "{samples} samples is more than the {} frames of pitch cover",
        f0.len()
    );
    let hop = cfg::HOP;
    let mut knots: Vec<f64> = f0
        .iter()
        .map(|value| (f64::from(*value)).max(1.0).ln())
        .collect();
    let last = *knots.last().expect("at least one frame");
    knots.push(last);
    let sample_rate = cfg::SAMPLE_RATE as f64;
    let limit = cfg::HARMONIC_LIMIT * sample_rate;
    let mut out = vec![0.0f32; samples];
    let mut cumulative = 0.0f64;
    for (index, target) in out.iter_mut().enumerate() {
        let position = index as f64 / hop as f64;
        let low = position.floor() as usize;
        let weight = position - low as f64;
        let frequency = (knots[low] * (1.0 - weight) + knots[low + 1] * weight).exp();
        cumulative += frequency / sample_rate;
        let theta = (std::f64::consts::TAU * cumulative).rem_euclid(std::f64::consts::TAU);
        let harmonics = (limit / frequency).max(1.0);
        let whole = harmonics.floor();
        let denominator = 2.0 * (theta / 2.0).sin();
        let core = if denominator.abs() < 1e-7 {
            whole
        } else {
            ((whole + 0.5) * theta).sin() / denominator - 0.5
        };
        let wave = core + (harmonics - whole) * ((whole + 1.0) * theta).cos();
        *target = (wave * (2.0 / harmonics).sqrt()) as f32;
    }
    out
}

/// Filter the pulse train and the noise, then add them.
///
/// `acoustic` is `rows x 192`, `f0` is one value per frame, and `noise` is
/// exactly `rows * hop` samples (the caller supplies it; nothing here draws
/// random numbers).
pub fn synthesize(acoustic: &[f32], rows: usize, f0: &[f32], noise: &[f32]) -> Vec<f32> {
    assert_eq!(
        acoustic.len(),
        rows * CHANNELS,
        "one acoustic row per frame"
    );
    assert_eq!(f0.len(), rows, "one pitch value per frame");
    assert_eq!(
        noise.len(),
        rows * cfg::HOP,
        "one noise sample per output sample"
    );
    let samples = rows * cfg::HOP;

    let harmonic = harmonic_response(acoustic, rows);
    let noise_filter = noise_response(acoustic, rows);

    let pulses = pulse_train(f0, samples);
    let harmonic_wave = shape(
        &pulses,
        &harmonic,
        cfg::SYNTH_FFT,
        cfg::SYNTH_HOP,
        &hann_periodic(cfg::SYNTH_FFT),
        &Fft::new(cfg::SYNTH_FFT),
    );
    let noise_wave = shape(
        noise,
        &noise_filter,
        cfg::NOISE_FFT,
        cfg::NOISE_HOP,
        &hann_periodic(cfg::NOISE_FFT),
        &Fft::new(cfg::NOISE_FFT),
    );

    harmonic_wave
        .iter()
        .zip(&noise_wave)
        .map(|(harmonic, noise)| harmonic + noise)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_train_matches_the_reference() {
        // Four 200 Hz frames, compared with tiny_voca.model.pulse_train.
        let f0 = vec![200.0f32; 4];
        let samples = 4 * cfg::HOP;
        let pulses = pulse_train(&f0, samples);
        assert_eq!(pulses.len(), samples);
        let expected = [
            0.486_928, -0.667_243, 0.465_759, -0.635_945, 0.424_870, -0.586_164,
        ];
        for (index, value) in expected.iter().enumerate() {
            assert!(
                (pulses[index] - value).abs() < 5e-6,
                "sample {index}: {} vs {value}",
                pulses[index]
            );
        }
        // The reference's own power at this pitch, not an ideal 1.0: the
        // partial top harmonic removes some of it.
        let power = pulses.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / samples as f64;
        assert!((power - 0.936_816).abs() < 1e-4, "power {power}");
        assert!(pulses.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn subframes_repeat_the_last_index() {
        assert_eq!(subframe_sources(2, 2), vec![0, 1, 2, 3, 3, 3, 3]);
        assert_eq!(subframe_sources(1, 4), vec![0, 1, 2, 3, 3, 3, 3]);
    }

    #[test]
    fn lifter_matches_the_reference_formula() {
        let causal = lifter(cfg::CEP_CAUSAL, 0);
        assert_eq!(causal[0], 2.0);
        assert!((causal[1] - 1.0 / 1.25).abs() < 1e-7);
        let anti = lifter(cfg::CEP_ANTI, 1);
        assert!((anti[0] - 1.0 / 1.25).abs() < 1e-7);
    }
}
