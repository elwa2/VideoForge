//! Synthesize one dumped fixture case and write a 16-bit wav.
//!
//!     cargo run --release --example say_tokens -- <case directory> tmp/hello.wav
//!
//! `case.txt` holds the token ids and the options, `l12_noise.bin` the noise
//! stream, which is injected so this is the same input the reference saw and
//! the two files can be compared by listening. A case directory is not part of
//! this repository.

use std::path::PathBuf;

use tiny_voca::{Options, TokenSequence, synthesize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let Some(case_directory) = arguments.next().map(PathBuf::from) else {
        eprintln!("usage: say_tokens <case directory> [output.wav]");
        return Ok(());
    };
    let output = PathBuf::from(
        arguments
            .next()
            .unwrap_or_else(|| "tmp/say.wav".to_string()),
    );

    let text = std::fs::read_to_string(case_directory.join("case.txt"))?;
    let mut speaker = 0usize;
    let mut speed = 1.0f32;
    let mut pitch_shift = 0.0f32;
    let mut pitch_range = 1.0f32;
    let mut ids = Vec::new();
    let mut stress = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next().unwrap_or("") {
            "speaker" => speaker = parts.next().unwrap().parse()?,
            "speed" => speed = parts.next().unwrap().parse()?,
            "pitch_shift" => pitch_shift = parts.next().unwrap().parse()?,
            "pitch_range" => pitch_range = parts.next().unwrap().parse()?,
            "ids" => ids = parts.map(|value| value.parse()).collect::<Result<_, _>>()?,
            "stress" => stress = parts.map(|value| value.parse()).collect::<Result<_, _>>()?,
            _ => {}
        }
    }

    let noise = read_f32(&case_directory.join("l12_noise.bin"))?;
    let options = Options {
        speaker,
        speed,
        pitch_shift,
        pitch_range,
        pitch_jitter: 0.0,
        seed: 0,
    };
    let utterance = synthesize(&TokenSequence { ids, stress }, &options, Some(&noise))?;

    let mut samples = utterance.samples.clone();
    let peak = samples
        .iter()
        .fold(0.0f32, |loudest, value| loudest.max(value.abs()));
    tiny_voca::wav::limit_peak(&mut samples, 0.99);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    tiny_voca::wav::write_pcm16(&output, 24_000, &samples)?;

    let rms =
        (samples.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
    println!(
        "{}: {} frames, {} samples, {:.2} s, peak {:.4}, rms {:.4}",
        output.display(),
        utterance.frames,
        samples.len(),
        samples.len() as f64 / 24_000.0,
        peak,
        rms
    );
    println!("durations: {:?}", utterance.durations);
    Ok(())
}

fn read_f32(path: &std::path::Path) -> std::io::Result<Vec<f32>> {
    let bytes = std::fs::read(path)?;
    Ok(bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect())
}
