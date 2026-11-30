//! Model weights, embedded at compile time.
//!
//! `weights.bin` is a flat little-endian `f32` blob and `manifest.rs` records
//! every tensor's name, offset and shape. Tensors are stored in name order, so
//! lookups never depend on the checkpoint's iteration order: adding a tensor
//! shifts the offsets in the manifest, not the tensors that are already there.
//!
//! The bundle is produced from the reference checkpoint. Both files are
//! committed because a git dependency only carries what is committed.

pub mod manifest;

use manifest::{BLOB_LEN, TENSORS, TensorSpec};

/// A byte buffer aligned so that it can be reinterpreted as `f32` without a copy.
///
/// `include_bytes!` has no alignment guarantee; a misaligned `f32` slice is
/// undefined behaviour in Rust.
#[repr(C, align(64))]
pub struct Aligned<const N: usize>(pub [u8; N]);

static BLOB: Aligned<BLOB_LEN> = Aligned(*include_bytes!("weights.bin"));

const _: () = assert!(BLOB_LEN % 4 == 0, "blob must hold whole f32 values");

// Integer relations between the architecture constants. A change that breaks
// one of these stops the build rather than a test run. They live here rather
// than in `manifest.rs` because that file is generated.
const _: () = assert!(manifest::CHANNELS % manifest::HEADS == 0);
const _: () = assert!((manifest::CHANNELS / manifest::HEADS) % 2 == 0);
const _: () = assert!(manifest::SYNTH_FFT == 4 * manifest::SYNTH_HOP);
const _: () = assert!(manifest::NOISE_FFT == 4 * manifest::NOISE_HOP);
const _: () = assert!(manifest::HOP % manifest::SYNTH_HOP == 0);
const _: () = assert!(manifest::HOP % manifest::NOISE_HOP == 0);
const _: () = assert!(manifest::CEP_CAUSAL + manifest::CEP_ANTI < manifest::SYNTH_FFT / 2);
const _: () = assert!(manifest::NOISE_CEP < manifest::NOISE_FFT / 2);
const _: () = assert!(manifest::KERNEL % 2 == 1);

// The float constants, checked at compile time too: a comparison, not an
// approximation, so it costs nothing at run time.
const _: () = assert!(manifest::HARMONIC_LIMIT > 0.0 && manifest::HARMONIC_LIMIT < 0.5);
const _: () = assert!(manifest::F0_MIN < manifest::F0_MAX);
const _: () = assert!(
    manifest::PITCH_REFERENCE_HZ > manifest::F0_MIN
        && manifest::PITCH_REFERENCE_HZ < manifest::F0_MAX
);
const _: () = assert!(
    manifest::HARMONIC_LIMIT * (manifest::SAMPLE_RATE as f64)
        < (manifest::SAMPLE_RATE as f64) / 2.0
);
const _: () = assert!(
    cfg!(target_endian = "little"),
    "weights.bin is little-endian"
);

/// The whole blob as samples.
pub fn samples() -> &'static [f32] {
    // SAFETY: `BLOB` is 64-byte aligned, hence aligned for `f32`, and the
    // compile-time assertion above makes `BLOB_LEN` a whole number of `f32`.
    unsafe { std::slice::from_raw_parts(BLOB.0.as_ptr().cast::<f32>(), BLOB_LEN / 4) }
}

/// One tensor of the model: a strided-free slice plus its shape.
///
/// Shapes follow the PyTorch layout, so a linear layer's weight is
/// `[out_features, in_features]` and its bias is `[out_features]`.
#[derive(Clone, Copy, Debug)]
pub struct Tensor {
    pub name: &'static str,
    pub shape: &'static [usize],
    pub data: &'static [f32],
}

impl Tensor {
    /// Number of values, the product of the shape.
    pub fn numel(&self) -> usize {
        self.shape.iter().product()
    }
}

/// The manifest entry for `name`, if the checkpoint has such a tensor.
pub fn spec(name: &str) -> Option<&'static TensorSpec> {
    TENSORS.iter().find(|entry| entry.name == name)
}

/// The tensor called `name`.
pub fn tensor(name: &str) -> Option<Tensor> {
    let entry = spec(name)?;
    let numel = entry.shape.iter().product::<usize>();
    Some(Tensor {
        name: entry.name,
        shape: entry.shape,
        data: &samples()[entry.offset..entry.offset + numel],
    })
}

/// The tensor called `name`; panics when the checkpoint lacks it.
///
/// The name is a compile-time constant at every call site, so a missing tensor
/// means the manifest and the code disagree; the caller sees a panic.
pub fn expect(name: &str) -> Tensor {
    match tensor(name) {
        Some(tensor) => tensor,
        None => panic!("the checkpoint has no tensor called {name:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::manifest::*;
    use super::*;

    fn fnv1a64(data: &[u8]) -> u64 {
        let mut value: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in data {
            value ^= u64::from(*byte);
            value = value.wrapping_mul(0x0000_0100_0000_01b3);
        }
        value
    }

    #[test]
    fn blob_holds_every_parameter() {
        assert_eq!(PARAM_COUNT, 4_537_291);
        assert_eq!(BLOB_LEN, 18_149_164);
        assert_eq!(BLOB_LEN, 4 * PARAM_COUNT);
        assert_eq!(samples().len(), PARAM_COUNT);
        assert_eq!(TENSORS.len(), TENSOR_COUNT);
    }

    #[test]
    fn blob_is_aligned_for_f32() {
        assert_eq!(samples().as_ptr() as usize % 64, 0);
    }

    #[test]
    fn offsets_are_contiguous_and_cover_the_blob() {
        let mut offset = 0;
        for entry in TENSORS {
            assert_eq!(entry.offset, offset, "{} is out of place", entry.name);
            assert!(!entry.shape.is_empty(), "{} has an empty shape", entry.name);
            assert!(
                entry.shape.iter().all(|dim| *dim > 0),
                "{} has a zero dimension",
                entry.name
            );
            offset += entry.shape.iter().product::<usize>();
        }
        assert_eq!(offset, PARAM_COUNT);
    }

    #[test]
    fn names_are_sorted_and_unique() {
        for pair in TENSORS.windows(2) {
            assert!(
                pair[0].name < pair[1].name,
                "{} is not before {}",
                pair[0].name,
                pair[1].name
            );
        }
    }

    #[test]
    fn every_tensor_matches_its_manifest_hash() {
        for entry in TENSORS {
            let count: usize = entry.shape.iter().product();
            let values = &samples()[entry.offset..entry.offset + count];
            let mut bytes = Vec::with_capacity(4 * count);
            for value in values {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            assert_eq!(
                fnv1a64(&bytes),
                entry.fnv1a64,
                "{} does not match the checkpoint",
                entry.name
            );
        }
    }

    #[test]
    fn lookup_slices_follow_the_manifest() {
        let tensor = expect("tokens.weight");
        assert_eq!(tensor.shape, &[VOCAB_SIZE, CHANNELS]);
        assert_eq!(tensor.numel(), VOCAB_SIZE * CHANNELS);
        let entry = spec("tokens.weight").unwrap();
        let direct = &samples()[entry.offset..entry.offset + tensor.numel()];
        assert_eq!(tensor.data.as_ptr(), direct.as_ptr());
        assert_eq!(tensor.data.len(), direct.len());
        assert!(super::tensor("no such tensor").is_none());
    }

    #[test]
    fn architecture_constants_match_the_checkpoint() {
        assert_eq!(expect("tokens.weight").shape, &[VOCAB_SIZE, CHANNELS]);
        assert_eq!(expect("stress.weight").shape, &[3, CHANNELS]);
        assert_eq!(expect("voices.weight").shape, &[SPEAKERS.len(), CHANNELS]);
        assert_eq!(
            expect("frame_voices.weight").shape,
            &[SPEAKERS.len(), CHANNELS]
        );
        assert_eq!(expect("frame_position.weight").shape, &[CHANNELS, 3]);
        assert_eq!(expect("prosody_head.weight").shape, &[3, CHANNELS]);
        assert_eq!(
            expect("duration.out.weight").shape,
            &[2, PREDICTOR_CHANNELS]
        );
        assert_eq!(
            expect("vocoder.harmonic.weight").shape,
            &[CEP_CAUSAL + CEP_ANTI + HOP / SYNTH_HOP, CHANNELS]
        );
        assert_eq!(
            expect("vocoder.noise.weight").shape,
            &[NOISE_CEP + HOP / NOISE_HOP, CHANNELS]
        );

        for layer in 0..ENCODER_LAYERS {
            expect(&format!("encoder.blocks.{layer}.attention.qkv.weight"));
        }
        assert!(
            tensor(&format!(
                "encoder.blocks.{ENCODER_LAYERS}.attention.qkv.weight"
            ))
            .is_none()
        );
        for layer in 0..PROSODY_LAYERS {
            expect(&format!("prosody_stack.blocks.{layer}.depthwise.weight"));
        }
        for layer in 0..ACOUSTIC_LAYERS {
            expect(&format!("acoustic_stack.blocks.{layer}.expand.weight"));
        }
        assert!(
            tensor(&format!(
                "acoustic_stack.blocks.{ACOUSTIC_LAYERS}.expand.weight"
            ))
            .is_none()
        );
    }
}
