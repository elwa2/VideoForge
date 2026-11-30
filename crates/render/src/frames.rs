//! إطارات الرندر: تخطيط الأزمنة، أسماء الملفات، وفكّ PNG القادم من الـ sandbox.
//!
//! الإطار يُرسم في إطار معزول ويصل كـ data URL من الغلاف الموثوق؛ الـ Rust لا
//! يثق به: يتحقق من التوقيع والأبعاد والحجم قبل كتابته على القرص.

use crate::{Error, FRAME_HEIGHT, FRAME_WIDTH};
use base64::Engine as _;
use std::path::{Path, PathBuf};

/// أقصى حجم لإطار واحد بعد فك base64 (8MB).
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// أقصى عدد إطارات لفيديو واحد (10 دقائق عند 60 إطاراً).
pub const MAX_FRAMES: usize = 36_000;

/// معدّلات الإطارات المسموحة.
pub const FPS_OPTIONS: [u32; 3] = [24, 30, 60];

/// معدّل الإطارات الافتراضي.
pub const DEFAULT_FPS: u32 = 30;

/// جودة x264 الافتراضية (أصغر = أفضل).
pub const DEFAULT_CRF: u8 = 20;

/// أقصى جودة/أدنى جودة مسموحتان.
pub const MIN_CRF: u8 = 16;
/// أدنى جودة مسموحة.
pub const MAX_CRF: u8 = 30;

/// اسم ملف الإطار (يبدأ من صفر لأن ffmpeg يقرأ بـ `-start_number 0`).
pub fn frame_name(index: usize) -> String {
    format!("frame-{index:05}.png")
}

/// نمط الأسماء الذي يفهمه ffmpeg.
pub fn frame_pattern(dir: &Path) -> PathBuf {
    dir.join("frame-%05d.png")
}

/// عدد الإطارات اللازم لمدة معينة.
pub fn frame_count(fps: u32, duration_sec: f64) -> usize {
    if fps == 0 || !duration_sec.is_finite() || duration_sec <= 0.0 {
        return 1;
    }
    let count = (duration_sec * f64::from(fps)).ceil() as usize;
    count.clamp(1, MAX_FRAMES)
}

/// زمن الإطار رقم `index`.
pub fn frame_time(index: usize, fps: u32) -> f64 {
    if fps == 0 {
        return 0.0;
    }
    index as f64 / f64::from(fps)
}

/// أبعاد PNG من ترويسته (IHDR)، أو `None` إن لم يكن PNG صالحاً.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || !bytes[12..].starts_with(b"IHDR") {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height))
}

/// فكّ data URL إلى بايتات PNG مع التحقق من الحدود.
fn decode_png(data_url: &str) -> Result<Vec<u8>, Error> {
    let payload = match data_url.find(',') {
        Some(index) => &data_url[index + 1..],
        None => data_url,
    };
    if payload.is_empty() {
        return Err(Error::Frame("الإطار فارغ".to_string()));
    }
    if payload.len() > MAX_FRAME_BYTES * 4 / 3 + 8 {
        return Err(Error::Frame("الإطار أكبر من الحد المسموح".to_string()));
    }
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|error| Error::Frame(format!("base64 غير صالح: {error}")))
}

/// التحقق من إطار وصل من الـ sandbox وإرجاع بايتاته.
pub fn validate_frame(data_url: &str, expected: (u32, u32)) -> Result<Vec<u8>, Error> {
    let bytes = decode_png(data_url)?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(Error::Frame("الإطار أكبر من الحد المسموح".to_string()));
    }
    match png_size(&bytes) {
        Some(size) if size == expected => Ok(bytes),
        Some((width, height)) => Err(Error::Frame(format!(
            "أبعاد الإطار {width}×{height} لا تطابق {expected:?}"
        ))),
        None => Err(Error::Frame("الملف ليس PNG صالحاً".to_string())),
    }
}

/// التحقق من صورة مصغّرة (نفس فحص الإطار).
pub fn validate_thumbnail(data_url: &str) -> Result<Vec<u8>, Error> {
    validate_frame(data_url, (FRAME_WIDTH, FRAME_HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// أبسط PNG صالح: ترويسة + IHDR فقط، يكفي لفحص الأبعاد.
    fn fake_png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes
    }

    fn data_url(bytes: &[u8]) -> String {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        format!("data:image/png;base64,{encoded}")
    }

    #[test]
    fn plans_frames_for_a_short_video() {
        assert_eq!(frame_count(30, 19.0), 570);
        assert_eq!(frame_count(24, 1.0), 24);
        assert_eq!(frame_count(30, 0.0), 1);
        assert_eq!(frame_count(0, 5.0), 1);
        assert_eq!(frame_count(30, 10_000.0), MAX_FRAMES);
        assert!((frame_time(90, 30) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn names_frames_for_ffmpeg() {
        assert_eq!(frame_name(0), "frame-00000.png");
        assert_eq!(frame_name(12_345), "frame-12345.png");
        assert!(frame_pattern(Path::new("x")).ends_with("frame-%05d.png"));
    }

    #[test]
    fn accepts_only_real_png_with_expected_size() {
        let png = fake_png(720, 1280);
        assert_eq!(png_size(&png), Some((720, 1280)));
        assert!(validate_frame(&data_url(&png), (720, 1280)).is_ok());
        assert!(validate_frame(&data_url(&png), (1080, 1920)).is_err());
    }

    #[test]
    fn rejects_garbage_frames() {
        assert!(validate_frame("data:image/png;base64,", (720, 1280)).is_err());
        assert!(validate_frame("data:image/png;base64,bm90IGEgcG5n", (720, 1280)).is_err());
        assert!(validate_frame("data:image/json;base64,e30=", (720, 1280)).is_err());
        assert_eq!(png_size(b"short"), None);
        assert!(validate_thumbnail(&data_url(&fake_png(720, 1280))).is_ok());
    }

    #[test]
    fn rejects_absurdly_large_payloads() {
        let huge = format!("data:image/png;base64,{}", "A".repeat(MAX_FRAME_BYTES * 2));
        assert!(validate_frame(&huge, (720, 1280)).is_err());
    }
}
