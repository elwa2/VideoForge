//! Wall-clock benchmark: one dumped case, repeated, median reported.
//!
//!     cargo run --release --example bench -- <case directory>
//!     cargo run --release --example bench -- <case directory> 9
//!
//! The noise stream is injected from the fixture, so every run does exactly the
//! same arithmetic and the timings are comparable with the reference.

use std::path::PathBuf;
use std::time::Instant;

use tiny_voca::{Options, TokenSequence, synthesize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let Some(case_directory) = arguments.next().map(PathBuf::from) else {
        eprintln!("usage: bench <case directory> [runs] [--threads N] [--stages|--gemm]");
        return Ok(());
    };
    let mut rest: Vec<String> = arguments.collect();
    let runs = match rest.first().and_then(|value| value.parse().ok()) {
        Some(runs) => {
            rest.remove(0);
            runs
        }
        None => 5,
    }
    .max(1);
    let mut mode: Option<String> = None;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--threads" => {
                index += 1;
                let count: usize = rest
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .expect("--threads needs a number");
                tiny_voca::cpu::set_threads(count);
            }
            other => mode = Some(other.to_string()),
        }
        index += 1;
    }

    let text = std::fs::read_to_string(case_directory.join("case.txt"))?;
    let mut speaker = 0usize;
    let mut speed = 1.0f32;
    let mut pitch_shift = 0.0f32;
    let mut pitch_range = 1.0f32;
    let mut ids: Vec<u32> = Vec::new();
    let mut stress: Vec<u8> = Vec::new();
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
    let noise_bytes = std::fs::read(case_directory.join("l12_noise.bin"))?;
    let noise: Vec<f32> = noise_bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();

    let tokens = TokenSequence { ids, stress };
    let options = Options {
        speaker,
        speed,
        pitch_shift,
        pitch_range,
        pitch_jitter: 0.0,
        seed: 0,
    };

    // One warm-up run: first-touch page faults are not what we are measuring.
    let warm = synthesize(&tokens, &options, Some(&noise))?;
    let audio_seconds = warm.samples.len() as f64 / 24_000.0;

    let mut timings = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let utterance = synthesize(&tokens, &options, Some(&noise))?;
        timings.push(start.elapsed().as_secs_f64());
        std::hint::black_box(&utterance);
    }
    timings.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = timings[timings.len() / 2];
    let best = timings[0];

    println!("case:       {}", case_directory.display());
    println!("frames:     {}", warm.frames);
    println!("audio:      {audio_seconds:.3} s");
    println!("threads:    {}", tiny_voca::cpu::threads());
    println!("avx2+fma:   {}", tiny_voca::cpu::features().avx2_fma);
    println!("runs:       {runs} (+1 warm-up)");
    println!(
        "median:     {median:.4} s   ({:.1}x realtime)",
        audio_seconds / median
    );
    println!(
        "best:       {best:.4} s   ({:.1}x realtime)",
        audio_seconds / best
    );
    println!("all:        {timings:?}");

    let mode = mode;
    match mode.as_deref() {
        Some("--stages") => stage_timings(&tokens, &options, &noise, warm.frames),
        Some("--gemm") => gemm_micro(warm.frames),
        _ => {}
    }
    Ok(())
}

/// Median of nine runs of `body`, in seconds, after one warm-up run.
fn median_of(mut body: impl FnMut()) -> f64 {
    body();
    let mut times = Vec::with_capacity(9);
    for _ in 0..9 {
        let start = Instant::now();
        body();
        times.push(start.elapsed().as_secs_f64());
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    times[times.len() / 2]
}

/// Time the pieces of one transformer block at the decode shape, so each can be
/// judged on its own instead of through the chain.
fn gemm_micro(rows: usize) {
    use tiny_voca::ops;
    use tiny_voca::weights::{self, manifest as cfg};

    let width = cfg::CHANNELS;
    let wide = cfg::FEEDFORWARD;
    let head_width = width / cfg::HEADS;
    let mut x = vec![0.0f32; rows * width];
    for (index, value) in x.iter_mut().enumerate() {
        *value = ((index % 17) as f32 - 8.0) * 0.01;
    }
    let weight = weights::expect("acoustic_stack.blocks.0.expand.weight");
    let bias = weights::expect("acoustic_stack.blocks.0.expand.bias");
    let norm_weight = weights::expect("acoustic_stack.blocks.0.norm1.weight");
    let norm_bias = weights::expect("acoustic_stack.blocks.0.norm1.bias");
    let depth_weight = weights::expect("acoustic_stack.blocks.0.depthwise.weight");
    let depth_bias = weights::expect("acoustic_stack.blocks.0.depthwise.bias");
    let mut out = vec![0.0f32; rows * wide];
    let mut narrow = vec![0.0f32; rows * width];
    let mut values = vec![0.0f32; rows * wide];
    for (index, value) in values.iter_mut().enumerate() {
        *value = ((index % 23) as f32 - 11.0) * 0.4;
    }
    let macs = rows * width * wide;

    println!();
    let seconds = median_of(|| {
        ops::linear_scalar(&x, rows, width, weight.data, bias.data, wide, &mut out);
        std::hint::black_box(&out);
    });
    println!(
        "  {:<22} {:8.4} ms  ({:.1} GMAC/s)",
        "linear scalar",
        seconds * 1e3,
        macs as f64 / seconds / 1e9
    );

    let seconds = median_of(|| {
        ops::linear(&x, rows, width, weight.data, bias.data, wide, &mut out);
        std::hint::black_box(&out);
    });
    println!(
        "  {:<22} {:8.4} ms  ({:.1} GMAC/s)",
        "linear dispatch",
        seconds * 1e3,
        macs as f64 / seconds / 1e9
    );

    let seconds = median_of(|| {
        ops::gelu_in_place(&mut values);
        std::hint::black_box(&values);
    });
    println!(
        "  {:<22} {:8.4} ms  ({:.1} ns/value)",
        "gelu",
        seconds * 1e3,
        seconds * 1e9 / values.len() as f64
    );

    let seconds = median_of(|| {
        ops::layer_norm(
            &x,
            rows,
            width,
            norm_weight.data,
            norm_bias.data,
            &mut narrow,
        );
        std::hint::black_box(&narrow);
    });
    println!("  {:<22} {:8.4} ms", "layer_norm", seconds * 1e3);

    let seconds = median_of(|| {
        ops::depthwise_conv1d(
            &x,
            rows,
            width,
            depth_weight.data,
            depth_bias.data,
            cfg::KERNEL,
            cfg::KERNEL / 2,
            &mut narrow,
        );
        std::hint::black_box(&narrow);
    });
    println!("  {:<22} {:8.4} ms", "depthwise conv", seconds * 1e3);

    // Attention's inner loop: heads x rows x rows dots of `head_width` values.
    let query = vec![0.5f32; rows * head_width];
    let key = vec![0.25f32; rows * head_width];
    let mut scores = vec![0.0f32; rows];
    let dot_count = cfg::HEADS * rows * rows;
    let seconds = median_of(|| {
        for _head in 0..cfg::HEADS {
            for t in 0..rows {
                let q = &query[t * head_width..(t + 1) * head_width];
                for (s, score) in scores.iter_mut().enumerate() {
                    *score = ops::dot(q, &key[s * head_width..(s + 1) * head_width]);
                }
            }
        }
        std::hint::black_box(&scores);
    });
    println!(
        "  {:<22} {:8.4} ms  ({dot_count} dots of {head_width})",
        "attention qk",
        seconds * 1e3
    );
}

/// Median wall clock per stage, over five runs. Each row calls only that stage,
/// so the numbers do not add up to the total (the inputs are recomputed).
fn stage_timings(tokens: &TokenSequence, options: &Options, noise: &[f32], frames: usize) {
    use tiny_voca::dsp::{self, Fft, hann_periodic};
    use tiny_voca::model::{Model, source_filter};
    use tiny_voca::weights::manifest as cfg;

    let model = Model::new();
    let mut rows = Vec::new();
    let mut measure = |label: &'static str, mut body: Box<dyn FnMut() + '_>| {
        body();
        let mut times = Vec::with_capacity(5);
        for _ in 0..5 {
            let start = Instant::now();
            body();
            times.push(start.elapsed().as_secs_f64());
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows.push((label, times[2]));
    };

    measure(
        "encode (4 blocks)",
        Box::new(|| {
            std::hint::black_box(model.encode(tokens, options.speaker));
        }),
    );
    let encoded = model.encode(tokens, options.speaker);
    let logits = model.duration_logits(&encoded, tokens.ids.len());
    let durations = model.predict_durations(&logits, &tokens.ids, options.speed);
    let (frame_states, frame_count) = model.expand(&encoded, &durations, options.speaker);
    measure(
        "prosody stack (2)",
        Box::new(|| {
            std::hint::black_box(model.predict_prosody(frame_states.clone(), frame_count));
        }),
    );
    let (prosody_hidden, prosody) = model.predict_prosody(frame_states, frame_count);
    let condition = model.hard_prosody(&prosody);
    measure(
        "decode (5 blocks)",
        Box::new(|| {
            std::hint::black_box(model.decode(&prosody_hidden, &condition, frame_count));
        }),
    );
    let acoustic = model.decode(&prosody_hidden, &condition, frame_count);
    measure(
        "vocoder heads + cepstra",
        Box::new(|| {
            std::hint::black_box(source_filter::harmonic_response(&acoustic, frame_count));
            std::hint::black_box(source_filter::noise_response(&acoustic, frame_count));
        }),
    );
    let samples = frame_count * cfg::HOP;
    let f0 = vec![150.0f32; frame_count];
    measure(
        "pulse train",
        Box::new(|| {
            std::hint::black_box(source_filter::pulse_train(&f0, samples));
        }),
    );
    let pulses = source_filter::pulse_train(&f0, samples);
    let harmonic = source_filter::harmonic_response(&acoustic, frame_count);
    measure(
        "harmonic shaping",
        Box::new(|| {
            std::hint::black_box(source_filter::shape(
                &pulses,
                &harmonic,
                cfg::SYNTH_FFT,
                cfg::SYNTH_HOP,
                &hann_periodic(cfg::SYNTH_FFT),
                &Fft::new(cfg::SYNTH_FFT),
            ));
        }),
    );
    let noise_filter = source_filter::noise_response(&acoustic, frame_count);
    measure(
        "noise shaping",
        Box::new(|| {
            std::hint::black_box(source_filter::shape(
                noise,
                &noise_filter,
                cfg::NOISE_FFT,
                cfg::NOISE_HOP,
                &hann_periodic(cfg::NOISE_FFT),
                &Fft::new(cfg::NOISE_FFT),
            ));
        }),
    );
    measure(
        "stft only (harmonic)",
        Box::new(|| {
            let mut padded = pulses.clone();
            padded.resize(pulses.len() + cfg::SYNTH_FFT / 2, 0.0);
            std::hint::black_box(dsp::stft(
                &padded,
                cfg::SYNTH_FFT,
                cfg::SYNTH_HOP,
                &hann_periodic(cfg::SYNTH_FFT),
                &Fft::new(cfg::SYNTH_FFT),
            ));
        }),
    );

    println!();
    println!("stage timings (median of 5):");
    let total: f64 = rows.iter().map(|(_, seconds)| *seconds).sum();
    for (label, seconds) in &rows {
        println!(
            "  {label:<26} {seconds:8.4} s   {:5.1}%",
            100.0 * seconds / total
        );
    }
    println!("  {:<26} {:8.4} s", "sum", total);
    println!("  frames {frames}");
}
