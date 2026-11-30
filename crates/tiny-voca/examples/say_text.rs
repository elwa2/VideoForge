//! Synthesize text of any length and write a 16-bit wav.
//!
//!     cargo run --release --example say_text -- "Hello, world!" tmp/hello.wav
//!
//! The noise stream is drawn from the library's own generator, so two runs of
//! the same text give the same file.

use std::path::PathBuf;
use std::time::Instant;

use tiny_voca::{Options, PEAK, synthesize_passage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let text = arguments
        .next()
        .unwrap_or_else(|| "Hello, world!".to_string());
    let output = PathBuf::from(
        arguments
            .next()
            .unwrap_or_else(|| "tmp/say.wav".to_string()),
    );

    let tokens_at = Instant::now();
    let tokens = tiny_voca::phonemize(&text)?;
    let tokens_time = tokens_at.elapsed();

    let spoken_at = Instant::now();
    let utterance = synthesize_passage(&text, &Options::default(), Some(PEAK))?;
    let spoken_time = spoken_at.elapsed();

    let samples = &utterance.samples;
    let peak = samples
        .iter()
        .fold(0.0f32, |loudest, value| loudest.max(value.abs()));
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    tiny_voca::wav::write_pcm16(&output, 24_000, samples)?;

    let seconds = samples.len() as f64 / 24_000.0;
    println!("{text:?}");
    println!("{} tokens: {}", tokens.ids.len(), tokens.symbols.join(" "));
    println!(
        "{}: {} frames, {:.2} s, peak {:.4}",
        output.display(),
        utterance.frames,
        seconds,
        peak
    );
    println!(
        "phonemes {:.1} ms, audio {:.1} ms ({:.1}x real time)",
        tokens_time.as_secs_f64() * 1000.0,
        spoken_time.as_secs_f64() * 1000.0,
        seconds / spoken_time.as_secs_f64()
    );
    Ok(())
}
