//! tiny-voca (إنجليزي): توليد WAV محلياً بدون شبكة.
//!
//! يلفّ crate `tiny-voca` (منفذ Rust خالص) ويُعيد WAV (PCM16, 24 kHz) كبايتات.

use crate::Error;
use std::time::{SystemTime, UNIX_EPOCH};

/// أسماء الأصوات المتاحة.
pub const VOICES: &[&str] = &["F2", "M2"];

/// تحويل اسم صوت (F2/M2/أنثى/ذكر/Adam) إلى فهرس صوت.
///
/// الافتراضي M2 (صوت ذكري) لأن القنوات الإنجليزية تطلب صوتاً ذكرياً في الغالب.
pub fn speaker_index(voice: &str) -> usize {
    let lower = voice.trim().to_lowercase();
    if lower.contains("female") || lower == "f2" || lower.contains("أنثى") {
        0
    } else {
        1
    }
}

/// توليد WAV (bytes) من النص. `voice` يقبل F2/M2 أو male/female.
pub fn synthesize_to_bytes(text: &str, voice: &str, speed: f32) -> Result<Vec<u8>, Error> {
    let options = tiny_voca::Options {
        speaker: speaker_index(voice),
        speed: speed.clamp(0.25, 4.0),
        ..tiny_voca::Options::default()
    };

    let utterance = tiny_voca::synthesize_passage(text, &options, Some(tiny_voca::PEAK))
        .map_err(|error| Error::Synthesis(error.to_string()))?;

    // tiny-voca يكتب WAV إلى مسار فقط؛ نكتب لملف مؤقت ثم نقرأ البايتات.
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let tmp = std::env::temp_dir().join(format!("videoforge-tinyvoca-{stamp}.wav"));

    tiny_voca::wav::write_pcm16(
        &tmp,
        tiny_voca::weights::manifest::SAMPLE_RATE as u32,
        &utterance.samples,
    )
    .map_err(Error::Io)?;

    let bytes = std::fs::read(&tmp).map_err(Error::Io)?;
    let _ = std::fs::remove_file(&tmp);
    Ok(bytes)
}
