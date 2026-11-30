//! Waveform-head and framing properties that hold without any reference dump.

use tiny_voca::dsp;
use tiny_voca::model::{self, source_filter};
use tiny_voca::weights::manifest as cfg;

#[test]
fn pulse_train_is_stable_across_the_pitch_range() {
    // Every pitch the model can emit must produce finite samples: the closed
    // form divides by sin(theta/2), which goes through zero. One call reads one
    // pitch per hop, so a block has to be one pitch per frame.
    for start in (0..2000).step_by(64) {
        let pitches: Vec<f32> = (start..(start + 64).min(2000))
            .map(|index| 50.0 + index as f32 * (600.0 - 50.0) / 1999.0)
            .collect();
        let rows = pitches.len();
        let samples = source_filter::pulse_train(&pitches, rows * cfg::HOP);
        assert!(
            samples.iter().all(|value| value.is_finite()),
            "a pitch in the block starting at {start} produced a non-finite sample"
        );
        assert!(
            samples.iter().any(|value| value.abs() > 0.1),
            "the block starting at {start} is silent"
        );
    }
}

#[test]
fn frame_counts_agree_with_the_reference_formula() {
    for rows in [1usize, 2, 17, 182, 502] {
        let samples = rows * cfg::HOP;
        assert_eq!(
            dsp::frame_count(samples + cfg::SYNTH_FFT / 2, cfg::SYNTH_HOP),
            2 * rows + 3
        );
        assert_eq!(
            dsp::frame_count(samples + cfg::NOISE_FFT / 2, cfg::NOISE_HOP),
            4 * rows + 3
        );
        assert_eq!(model::MAX_FRAMES, 3000);
    }
}
