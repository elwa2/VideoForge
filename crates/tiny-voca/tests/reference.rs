//! Level-by-level comparison against tensors dumped from the reference
//! implementation.
//!
//! Every level of the chain is compared, not just the waveform: a vocoder
//! mistake leaves periodic clicks at frame boundaries that barely move the
//! overall correlation, so the waveform alone is a weak gate.
//!
//! The dumps are not part of the repository, so this file builds only with the
//! `reference-fixtures` feature: `cargo test --features reference-fixtures`.

#![cfg(feature = "reference-fixtures")]

use std::path::{Path, PathBuf};

use tiny_voca::dsp::{self, Fft, hann_periodic};
use tiny_voca::model::{Model, TokenSequence, source_filter};
use tiny_voca::weights::manifest as cfg;

const CASE_NAMES: [&str; 5] = ["hello", "question", "pangram", "fast_high", "wide_pitch"];

struct Case {
    name: String,
    speaker: usize,
    speed: f32,
    pitch_shift: f32,
    pitch_range: f32,
    ids: Vec<u32>,
    stress: Vec<u8>,
    directory: PathBuf,
}

impl Case {
    fn load(name: &str) -> Option<Case> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures")
            .join(name);
        let text = std::fs::read_to_string(directory.join("case.txt")).ok()?;
        let mut case = Case {
            name: name.to_string(),
            speaker: 0,
            speed: 1.0,
            pitch_shift: 0.0,
            pitch_range: 1.0,
            ids: Vec::new(),
            stress: Vec::new(),
            directory,
        };
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap_or("");
            match key {
                "speaker" => case.speaker = parts.next().unwrap().parse().unwrap(),
                "speed" => case.speed = parts.next().unwrap().parse().unwrap(),
                "pitch_shift" => case.pitch_shift = parts.next().unwrap().parse().unwrap(),
                "pitch_range" => case.pitch_range = parts.next().unwrap().parse().unwrap(),
                "ids" => case.ids = parts.map(|v| v.parse().unwrap()).collect(),
                "stress" => case.stress = parts.map(|v| v.parse().unwrap()).collect(),
                _ => {}
            }
        }
        Some(case)
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.directory.join(name))
            .unwrap_or_else(|error| panic!("{}: {name}: {error}", self.name))
    }

    fn floats(&self, name: &str) -> Vec<f32> {
        let bytes = self.bytes(&format!("{name}.bin"));
        bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect()
    }

    fn integers(&self, name: &str) -> Vec<i32> {
        let bytes = self.bytes(&format!("{name}.bin"));
        bytes
            .chunks_exact(4)
            .map(|chunk| i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect()
    }

    fn tokens(&self) -> TokenSequence {
        TokenSequence {
            ids: self.ids.clone(),
            stress: self.stress.clone(),
        }
    }
}

/// Every intermediate of one case, computed once and shared by the checks.
struct Stages {
    embedded: Vec<f32>,
    encoded: Vec<f32>,
    duration_logits: Vec<f32>,
    durations: Vec<i32>,
    frames: Vec<f32>,
    rows: usize,
    prosody_hidden: Vec<f32>,
    prosody: Vec<f32>,
    voiced: Vec<f32>,
    widened: Vec<f32>,
    condition: Vec<f32>,
    acoustic: Vec<f32>,
    f0: Vec<f32>,
    pulses: Vec<f32>,
    harmonic_wave: Vec<f32>,
    noise_wave: Vec<f32>,
    wave: Vec<f32>,
}

fn stages(case: &Case) -> Stages {
    let model = Model::new();
    let tokens = case.tokens();
    let embedded = model.embed_tokens(&tokens, case.speaker);
    let encoded = model.encode(&tokens, case.speaker);
    let duration_logits = model.duration_logits(&encoded, tokens.ids.len());
    let durations = model.predict_durations(&duration_logits, &tokens.ids, case.speed);
    let (frames, rows) = model.expand(&encoded, &durations, case.speaker);
    let (prosody_hidden, prosody) = model.predict_prosody(frames.clone(), rows);

    let mut voiced = prosody.clone();
    model.force_vowel_voicing(&mut voiced, &durations, &tokens.ids);
    let mut widened = voiced.clone();
    model.widen_pitch(&mut widened, case.pitch_range);
    let condition = model.hard_prosody(&widened);
    let acoustic = model.decode(&prosody_hidden, &condition, rows);

    let log_pitch: Vec<f32> = widened
        .chunks_exact(3)
        .map(|frame| frame[0] + case.pitch_shift)
        .collect();
    let f0 = model.frequency(&log_pitch);
    let samples = rows * cfg::HOP;
    let pulses = source_filter::pulse_train(&f0, samples);

    let harmonic = source_filter::harmonic_response(&acoustic, rows);
    let harmonic_wave = source_filter::shape(
        &pulses,
        &harmonic,
        cfg::SYNTH_FFT,
        cfg::SYNTH_HOP,
        &hann_periodic(cfg::SYNTH_FFT),
        &Fft::new(cfg::SYNTH_FFT),
    );
    let noise = case.floats("l12_noise");
    let noise_filter = source_filter::noise_response(&acoustic, rows);
    let noise_wave = source_filter::shape(
        &noise,
        &noise_filter,
        cfg::NOISE_FFT,
        cfg::NOISE_HOP,
        &hann_periodic(cfg::NOISE_FFT),
        &Fft::new(cfg::NOISE_FFT),
    );
    let wave = tiny_voca::synthesize(
        &tokens,
        &tiny_voca::Options {
            speaker: case.speaker,
            speed: case.speed,
            pitch_shift: case.pitch_shift,
            pitch_range: case.pitch_range,
            pitch_jitter: 0.0,
            seed: 0,
        },
        Some(&noise),
    )
    .expect("synthesis failed")
    .samples;

    Stages {
        embedded,
        encoded,
        duration_logits,
        durations,
        frames,
        rows,
        prosody_hidden,
        prosody,
        voiced,
        widened,
        condition,
        acoustic,
        f0,
        pulses,
        harmonic_wave,
        noise_wave,
        wave,
    }
}

struct Comparator {
    case: String,
    failures: Vec<String>,
}

impl Comparator {
    fn new(case: &str) -> Comparator {
        println!("== {case} ==");
        Comparator {
            case: case.to_string(),
            failures: Vec::new(),
        }
    }

    fn floats(&mut self, label: &str, expected: &[f32], actual: &[f32], tolerance: f64) {
        if expected.len() != actual.len() {
            let message = format!(
                "{} {label}: length {} vs {}",
                self.case,
                expected.len(),
                actual.len()
            );
            println!("  {label:<28} {message}");
            self.failures.push(message);
            return;
        }
        let (max_abs, relative) = metrics(expected, actual);
        println!("  {label:<28} max|d| {max_abs:.3e}  rel {relative:.3e}  (tol {tolerance:.0e})");
        if relative > tolerance {
            self.failures.push(format!(
                "{} {label}: rel {relative:.3e} > {tolerance:.0e} (max|d| {max_abs:.3e})",
                self.case
            ));
        }
    }

    /// Gate on "the same signal" rather than "the same samples", for results
    /// whose sample-wise error is a phase offset by construction.
    fn same_signal(&mut self, label: &str, expected: &[f32], actual: &[f32]) {
        let (max_abs, relative) = metrics(expected, actual);
        let correlation = correlation(expected, actual);
        let rms = rms_ratio(expected, actual);
        println!(
            "  {label:<28} corr {correlation:.8}  rms ratio {rms:.6}  \
             (max|d| {max_abs:.3e}, rel {relative:.3e})"
        );
        if !(correlation >= 0.9999) {
            self.failures.push(format!(
                "{} {label}: correlation {correlation:.8} < 0.9999",
                self.case
            ));
        }
        if !((rms - 1.0).abs() <= 1e-3) {
            self.failures.push(format!(
                "{} {label}: rms ratio {rms:.6} is not 1",
                self.case
            ));
        }
    }

    fn integers(&mut self, label: &str, expected: &[i32], actual: &[i32]) {
        if expected.len() != actual.len() {
            self.failures.push(format!(
                "{} {label}: {} values vs {} produced",
                self.case,
                expected.len(),
                actual.len()
            ));
            return;
        }
        let mismatches: Vec<usize> = expected
            .iter()
            .zip(actual)
            .enumerate()
            .filter(|(_, (wanted, got))| wanted != got)
            .map(|(index, _)| index)
            .collect();
        println!(
            "  {label:<28} {} values, {} mismatches",
            expected.len(),
            mismatches.len()
        );
        if !mismatches.is_empty() {
            let first = mismatches[0];
            self.failures.push(format!(
                "{} {label}: {} mismatches, first at {first}: {} vs {}",
                self.case,
                mismatches.len(),
                expected[first],
                actual[first]
            ));
        }
    }

    fn finish(self) -> Vec<String> {
        self.failures
    }
}

/// `torch.stft` returns `[batch, bins, frames]`; everywhere in the port a
/// spectrum is frame-major. Turn a dumped spectrum into the port's layout.
fn to_frames_major(values: &[f32], frames: usize, bins: usize) -> Vec<f32> {
    assert_eq!(values.len(), frames * bins);
    let mut out = vec![0.0f32; values.len()];
    for bin in 0..bins {
        for frame in 0..frames {
            out[frame * bins + bin] = values[bin * frames + frame];
        }
    }
    out
}

/// Largest absolute difference and that difference relative to the reference's
/// own peak.
fn metrics(expected: &[f32], actual: &[f32]) -> (f64, f64) {
    assert_eq!(expected.len(), actual.len(), "both sides of a level");
    let mut max_abs = 0.0f64;
    let mut scale = 0.0f64;
    for (wanted, got) in expected.iter().zip(actual) {
        let difference = (f64::from(*got) - f64::from(*wanted)).abs();
        // A NaN on either side would otherwise be invisible to `max`: report an
        // infinite difference so the level fails.
        if !difference.is_finite() {
            return (f64::INFINITY, f64::INFINITY);
        }
        if difference > max_abs {
            max_abs = difference;
        }
        let magnitude = f64::from(*wanted).abs();
        if magnitude > scale {
            scale = magnitude;
        }
    }
    let relative = if scale > 0.0 {
        max_abs / scale
    } else {
        max_abs
    };
    (max_abs, relative)
}

/// Normalised correlation, i.e. "same signal" rather than "same numbers".
fn correlation(left: &[f32], right: &[f32]) -> f64 {
    assert_eq!(left.len(), right.len());
    let mut dot = 0.0f64;
    let mut left_power = 0.0f64;
    let mut right_power = 0.0f64;
    for (a, b) in left.iter().zip(right) {
        let a = f64::from(*a);
        let b = f64::from(*b);
        dot += a * b;
        left_power += a * a;
        right_power += b * b;
    }
    dot / (left_power * right_power).sqrt()
}

/// Ratio of the two signals' root-mean-square levels.
fn rms_ratio(expected: &[f32], actual: &[f32]) -> f64 {
    let mut expected_power = 0.0f64;
    let mut actual_power = 0.0f64;
    for (a, b) in expected.iter().zip(actual) {
        expected_power += f64::from(*a).powi(2);
        actual_power += f64::from(*b).powi(2);
    }
    (actual_power / expected_power).sqrt()
}

#[test]
fn every_level_matches_the_reference() {
    let mut found = 0;
    let mut failures = Vec::new();
    for name in CASE_NAMES {
        let Some(case) = Case::load(name) else {
            continue;
        };
        found += 1;
        let stages = stages(&case);
        let mut report = Comparator::new(name);

        report.floats("l1_embed", &case.floats("l1_embed"), &stages.embedded, 1e-9);
        report.floats(
            "l2_encoded",
            &case.floats("l2_encoded"),
            &stages.encoded,
            1e-5,
        );
        report.floats(
            "l3_duration_logits",
            &case.floats("l3_duration_logits"),
            &stages.duration_logits,
            1e-5,
        );
        let durations = case.integers("l4_durations");
        // The reference stores the per-token counts with batch shape [1, N].
        report.integers("l4_durations", &durations, &stages.durations);
        report.floats("l5_frames", &case.floats("l5_frames"), &stages.frames, 1e-5);
        report.floats(
            "l6_prosody_hidden",
            &case.floats("l6_prosody_hidden"),
            &stages.prosody_hidden,
            1e-5,
        );
        report.floats(
            "l6_prosody",
            &case.floats("l6_prosody"),
            &stages.prosody,
            1e-5,
        );
        report.floats(
            "l7_prosody_voiced",
            &case.floats("l7_prosody_voiced"),
            &stages.voiced,
            1e-5,
        );
        report.floats(
            "l8_prosody_widened",
            &case.floats("l8_prosody_widened"),
            &stages.widened,
            1e-5,
        );
        report.floats(
            "l8_condition",
            &case.floats("l8_condition"),
            &stages.condition,
            1e-5,
        );
        report.floats(
            "l9_acoustic",
            &case.floats("l9_acoustic"),
            &stages.acoustic,
            1e-4,
        );
        report.floats("l10_f0", &case.floats("l10_f0"), &stages.f0, 1e-5);
        let held = case.floats("l10_f0_held");
        report.floats("l10_f0_held", &held, &stages.f0, 1e-5);
        let reference_pulses = case.floats("l10_pulses");
        // Pulse phase integrates frequency, so a 1e-7 relative error in f0 grows
        // into a visible phase drift over a sentence. The generator is gated
        // against the reference pitch track (precise), and the chain is reported
        // at the scale that drift actually reaches.
        report.floats(
            "l10_pulses(ref f0)",
            &reference_pulses,
            &source_filter::pulse_train(&held, stages.rows * cfg::HOP),
            1e-6,
        );
        // Phase integrates frequency, so the chain's pulses drift once f0 moves
        // by a few units in the last place. What must hold is that they are the
        // same signal, not the same numbers.
        report.same_signal("l10_pulses(chain)", &reference_pulses, &stages.pulses);

        let harmonic_head = source_filter::harmonic_head(&stages.acoustic, stages.rows);
        report.floats(
            "l11_harmonic_head",
            &case.floats("l11_harmonic_head"),
            &harmonic_head,
            1e-4,
        );
        let (causal, anticausal) = source_filter::harmonic_cepstra(&harmonic_head, stages.rows);
        report.floats("l11_causal", &case.floats("l11_causal"), &causal, 1e-4);
        report.floats("l11_anti", &case.floats("l11_anti"), &anticausal, 1e-4);
        let harmonic = source_filter::harmonic_response(&stages.acoustic, stages.rows);
        report.floats(
            "l11_harmonic_response_re",
            &case.floats("l11_harmonic_response_re"),
            &harmonic.re.iter().map(|v| *v as f32).collect::<Vec<f32>>(),
            1e-4,
        );
        report.floats(
            "l11_harmonic_response_im",
            &case.floats("l11_harmonic_response_im"),
            &harmonic.im.iter().map(|v| *v as f32).collect::<Vec<f32>>(),
            1e-4,
        );

        let noise_head = source_filter::noise_head(&stages.acoustic, stages.rows);
        report.floats(
            "l11_noise_head",
            &case.floats("l11_noise_head"),
            &noise_head,
            1e-4,
        );
        let noise_shape = source_filter::noise_cepstra(&noise_head, stages.rows);
        report.floats(
            "l11_noise_shape",
            &case.floats("l11_noise_shape"),
            &noise_shape,
            1e-4,
        );
        let noise_filter = source_filter::noise_response(&stages.acoustic, stages.rows);
        report.floats(
            "l11_noise_response_re",
            &case.floats("l11_noise_response_re"),
            &noise_filter
                .re
                .iter()
                .map(|v| *v as f32)
                .collect::<Vec<f32>>(),
            1e-4,
        );

        // Source transforms, so an error can be attributed to the FFT or to the
        // response instead of only to their product.
        let mut padded = reference_pulses.clone();
        padded.resize(reference_pulses.len() + cfg::SYNTH_FFT / 2, 0.0);
        let harmonic_stft = dsp::stft(
            &padded,
            cfg::SYNTH_FFT,
            cfg::SYNTH_HOP,
            &hann_periodic(cfg::SYNTH_FFT),
            &Fft::new(cfg::SYNTH_FFT),
        );
        report.floats(
            "l12_harmonic_stft_re",
            &to_frames_major(
                &case.floats("l12_harmonic_source_stft_re"),
                harmonic_stft.frames,
                harmonic_stft.bins,
            ),
            &harmonic_stft
                .re
                .iter()
                .map(|v| *v as f32)
                .collect::<Vec<f32>>(),
            1e-5,
        );
        report.floats(
            "l12_harmonic_stft_im",
            &to_frames_major(
                &case.floats("l12_harmonic_source_stft_im"),
                harmonic_stft.frames,
                harmonic_stft.bins,
            ),
            &harmonic_stft
                .im
                .iter()
                .map(|v| *v as f32)
                .collect::<Vec<f32>>(),
            1e-5,
        );

        // The shaper alone: reference source and reference response, so only the
        // padding, the window, the overlap-add and the window normalisation are
        // under test.
        let frames = 2 * stages.rows + 3;
        let reference_response = source_filter::Response {
            frames,
            re: case
                .floats("l11_harmonic_response_re")
                .iter()
                .map(|value| f64::from(*value))
                .collect(),
            im: case
                .floats("l11_harmonic_response_im")
                .iter()
                .map(|value| f64::from(*value))
                .collect(),
        };
        let reference_shaped = source_filter::shape(
            &reference_pulses,
            &reference_response,
            cfg::SYNTH_FFT,
            cfg::SYNTH_HOP,
            &hann_periodic(cfg::SYNTH_FFT),
            &Fft::new(cfg::SYNTH_FFT),
        );
        report.floats(
            "l12_harmonic_shaped(pure)",
            &case.floats("l12_harmonic_shaped"),
            &reference_shaped,
            1e-5,
        );
        report.same_signal(
            "l12_harmonic_shaped(chain)",
            &case.floats("l12_harmonic_shaped"),
            &stages.harmonic_wave,
        );
        report.floats(
            "l12_noise_shaped",
            &case.floats("l12_noise_shaped"),
            &stages.noise_wave,
            1e-4,
        );

        let expected_wave = case.floats("l13_wave");
        // The chain's waveform error is a phase offset, not a defect: the pitch
        // differs by 3e-7 relative and the phase is its integral, so the
        // sample-wise difference grows with the length of the utterance while
        // the signal stays the same. Level is gated by the frame magnitudes
        // below, which would move if the vocoder were wrong.
        report.same_signal("l13_wave", &expected_wave, &stages.wave);

        // Frame-wise spectrum of the waveform: periodic clicks at the 256-sample
        // frame boundary show up here while barely touching the correlation.
        let reference = dsp::stft(
            &expected_wave,
            cfg::SYNTH_FFT,
            cfg::SYNTH_HOP,
            &hann_periodic(cfg::SYNTH_FFT),
            &Fft::new(cfg::SYNTH_FFT),
        );
        let produced = dsp::stft(
            &stages.wave,
            cfg::SYNTH_FFT,
            cfg::SYNTH_HOP,
            &hann_periodic(cfg::SYNTH_FFT),
            &Fft::new(cfg::SYNTH_FFT),
        );
        let mut reference_magnitude = Vec::with_capacity(reference.re.len());
        let mut produced_magnitude = Vec::with_capacity(produced.re.len());
        for index in 0..reference.re.len() {
            reference_magnitude.push(reference.re[index].hypot(reference.im[index]) as f32);
            produced_magnitude.push(produced.re[index].hypot(produced.im[index]) as f32);
        }
        report.floats(
            "l13_frame_magnitude",
            &reference_magnitude,
            &produced_magnitude,
            1e-3,
        );

        failures.extend(report.finish());
    }
    assert!(
        found == CASE_NAMES.len(),
        "{} of {} cases under dev/fixtures are missing",
        CASE_NAMES.len() - found,
        CASE_NAMES.len()
    );
    assert!(
        failures.is_empty(),
        "{} level(s) missed their tolerance:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}
