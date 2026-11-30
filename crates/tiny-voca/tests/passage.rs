//! Text of any length, the teaching of pronunciations, and the build
//! fingerprint: the parts of the front end a host drives.

use tiny_voca::{synthesize_passage, synthesize_text, text, Error, Options, PEAK};

fn long_text() -> String {
    "The quick brown fox jumps over the lazy dog. ".repeat(20)
}

#[test]
fn a_long_text_is_read_in_one_passage() {
    let text = long_text();
    // One call of the model cannot take it.
    assert!(matches!(
        synthesize_text(&text, &Options::default(), None),
        Err(Error::TooManyTokens { .. })
    ));
    let utterance = synthesize_passage(&text, &Options::default(), Some(PEAK)).unwrap();
    assert!(utterance.frames > 0);
    assert_eq!(
        utterance.samples.len(),
        utterance.frames * tiny_voca::weights::manifest::HOP
    );
    assert_eq!(utterance.prosody.len(), utterance.frames * 3);
    assert!(!utterance.durations.is_empty());
    assert!(utterance.samples.iter().all(|value| value.is_finite()));
    let loudest = utterance
        .samples
        .iter()
        .fold(0.0f32, |loudest, value| loudest.max(value.abs()));
    assert!(loudest <= PEAK + 1e-6, "peak {loudest} is above {PEAK}");
    assert!(loudest > 0.1, "the passage is silent");
}

#[test]
fn a_sentence_too_long_for_one_call_is_cut_between_words() {
    // 128 words is more than MAX_TOKENS would take in one call, and there is
    // no comma to cut at.
    let sentence = vec!["cat"; 128].join(" ");
    let utterance = synthesize_passage(&sentence, &Options::default(), None).unwrap();
    assert!(utterance.frames > 0);
    assert!(utterance.samples.iter().any(|value| value.abs() > 0.01));
}

#[test]
fn a_text_with_nothing_to_pronounce_says_so() {
    assert!(matches!(
        synthesize_passage("...!", &Options::default(), None),
        Err(Error::Text(_))
    ));
}

#[test]
fn the_build_fingerprint_names_the_version_and_the_tables() {
    let first = text::identity();
    let second = text::identity();
    assert_eq!(first, second);
    assert_eq!(first.version, text::VERSION);
    assert_ne!(first.tables, 0);
    assert_ne!(first.weights, 0);
    // Different data must give a different fingerprint.
    assert_ne!(first.tables, first.weights);
}
