//! Minimal RIFF/WAVE writer for the examples.
//!
//! 16-bit PCM, mono. The reference saves float samples; 16-bit is what plays
//! everywhere and it is enough to judge the audio by ear.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

/// Clamp a sample into [-1, 1] and convert to 16-bit.
fn to_i16(value: f32) -> i16 {
    let clamped = value.clamp(-1.0, 1.0);
    // 32767 rather than 32768 keeps the endpoints symmetric.
    (clamped * 32767.0).round() as i16
}

/// Write a mono 16-bit PCM wav to `path`.
pub fn write_pcm16(path: &Path, sample_rate: u32, samples: &[f32]) -> io::Result<()> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut writer = BufWriter::new(File::create(path)?);
    writer.write_all(b"RIFF")?;
    writer.write_all(&(36 + data_bytes).to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?; // fmt chunk size
    writer.write_all(&1u16.to_le_bytes())?; // PCM
    writer.write_all(&1u16.to_le_bytes())?; // mono
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&(sample_rate * 2).to_le_bytes())?; // byte rate
    writer.write_all(&2u16.to_le_bytes())?; // block align
    writer.write_all(&16u16.to_le_bytes())?; // bits per sample
    writer.write_all(b"data")?;
    writer.write_all(&data_bytes.to_le_bytes())?;
    for sample in samples {
        writer.write_all(&to_i16(*sample).to_le_bytes())?;
    }
    writer.flush()
}

/// Scale the whole signal down when its peak is above `peak`; quieter audio is
/// returned unchanged, so the example does not alter a signal that already fits.
pub fn limit_peak(samples: &mut [f32], peak: f32) {
    let loudest = samples
        .iter()
        .fold(0.0f32, |loudest, value| loudest.max(value.abs()));
    if loudest > peak && loudest > 0.0 {
        let scale = peak / loudest;
        for value in samples.iter_mut() {
            *value *= scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_limiting_only_scales_when_needed() {
        let mut quiet = [0.1f32, -0.2, 0.3];
        limit_peak(&mut quiet, 0.99);
        assert_eq!(quiet, [0.1, -0.2, 0.3]);

        let mut loud = [0.5f32, -1.0, 0.25];
        limit_peak(&mut loud, 0.5);
        assert!((loud[1] + 0.5).abs() < 1e-7);
        assert!((loud[0] - 0.25).abs() < 1e-7);
    }

    #[test]
    fn samples_convert_with_saturation() {
        assert_eq!(to_i16(0.0), 0);
        assert_eq!(to_i16(1.0), 32767);
        assert_eq!(to_i16(-1.0), -32767);
        assert_eq!(to_i16(2.0), 32767);
        assert_eq!(to_i16(-3.0), -32767);
    }

    #[test]
    fn header_describes_the_payload() {
        let path = std::env::temp_dir().join("tiny_voca_wav_test.wav");
        let samples = [0.0f32, 0.5, -0.5, 1.0];
        write_pcm16(&path, 24000, &samples).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]),
            (samples.len() * 2) as u32
        );
        assert_eq!(bytes.len(), 44 + samples.len() * 2);
        let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        assert_eq!(rate, 24000);
        let _ = std::fs::remove_file(&path);
    }
}
