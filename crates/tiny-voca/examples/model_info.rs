//! Print what is linked into the library: architecture constants, tensor count
//! and the size of the embedded weight blob.
//!
//! The number this prints for the blob is the payload the linker carries, which
//! is what matters when the weights are embedded at compile time.

use tiny_voca::weights::manifest;

fn main() {
    println!("checkpoint format: {}", manifest::CHECKPOINT_FORMAT);
    println!("tensors: {}", manifest::TENSOR_COUNT);
    println!("parameters: {}", manifest::PARAM_COUNT);
    // Touch the sample slice so the blob stays in the binary: a static that
    // nothing references is dropped by the linker.
    let samples = tiny_voca::weights::samples();
    let mut checksum: u64 = 0;
    for value in samples {
        checksum = checksum.wrapping_add(u64::from(value.to_bits()));
    }
    println!(
        "loaded samples: {} (checksum {checksum:016x})",
        samples.len()
    );
    println!(
        "blob: {} bytes ({:.2} MiB)",
        manifest::BLOB_LEN,
        manifest::BLOB_LEN as f64 / (1024.0 * 1024.0)
    );
    println!(
        "channels: {}, heads: {}, feedforward: {}, kernel: {}",
        manifest::CHANNELS,
        manifest::HEADS,
        manifest::FEEDFORWARD,
        manifest::KERNEL
    );
    println!(
        "layers: encoder {}, prosody {}, acoustic {}",
        manifest::ENCODER_LAYERS,
        manifest::PROSODY_LAYERS,
        manifest::ACOUSTIC_LAYERS
    );
    println!(
        "source filter: fft {}/{}, hop {}/{}, cepstra {} + {} and {}",
        manifest::SYNTH_FFT,
        manifest::NOISE_FFT,
        manifest::SYNTH_HOP,
        manifest::NOISE_HOP,
        manifest::CEP_CAUSAL,
        manifest::CEP_ANTI,
        manifest::NOISE_CEP
    );
    println!(
        "audio: {} Hz, hop {}, harmonic limit {}",
        manifest::SAMPLE_RATE,
        manifest::HOP,
        manifest::HARMONIC_LIMIT
    );
    println!("voices: {}", manifest::SPEAKERS.join(", "));
}
