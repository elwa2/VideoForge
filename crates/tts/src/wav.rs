//! قراءة مدة ملف WAV من ترويسته (بدون أي مكتبة فك ترميز).
//!
//! نطلب WAV من مزوّد الصوت ونقبل WAV مرفوعاً من المستخدم، لأن مدة الصوت هي
//! الأساس الذي تُوزَّع عليه توقيتات الكلمات. الصيغ المضغوطة تحتاج ffmpeg (مرحلة
//! الرندر) وتُرفض هنا برسالة واضحة.

use crate::Error;

/// أقصى حجم مقبول لملف صوت (بايت).
pub const MAX_AUDIO_BYTES: usize = 40 * 1024 * 1024;

/// فحص أن الملف WAV سليم وإرجاع مدته بالثواني.
pub fn duration_secs(bytes: &[u8]) -> Result<f64, Error> {
    if bytes.len() > MAX_AUDIO_BYTES {
        return Err(Error::InvalidAudio("الملف أكبر من 40 ميجابايت".to_string()));
    }
    if bytes.len() < 44 {
        return Err(Error::InvalidAudio("الملف أقصر من ترويسة WAV".to_string()));
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(Error::InvalidAudio(
            "الملف ليس WAV (RIFF/WAVE). استخدم WAV أو انتظر دعم ffmpeg".to_string(),
        ));
    }

    let mut position = 12usize;
    let mut byte_rate: Option<u32> = None;
    let mut data_len: Option<usize> = None;

    while position + 8 <= bytes.len() {
        let id = &bytes[position..position + 4];
        let size = le_u32(&bytes[position + 4..position + 8]) as usize;
        let body = position + 8;
        if body + size > bytes.len() {
            // آخر مقطع قد يكون مبتوراً؛ نأخذ المتاح منه فقط للـ data.
            if id == b"data" {
                data_len = Some(bytes.len() - body);
            }
            break;
        }

        if id == b"fmt " && size >= 16 {
            let channels = le_u16(&bytes[body + 2..body + 4]) as u32;
            let sample_rate = le_u32(&bytes[body + 4..body + 8]);
            let rate = le_u32(&bytes[body + 8..body + 12]);
            let bits = le_u16(&bytes[body + 14..body + 16]) as u32;
            let computed = if rate > 0 {
                rate
            } else {
                sample_rate * channels * bits / 8
            };
            if computed > 0 {
                byte_rate = Some(computed);
            }
        } else if id == b"data" {
            data_len = Some(size);
        }

        // المقاطع الفردية تُحشى بايتاً.
        position = body + size + (size % 2);
    }

    let (Some(byte_rate), Some(data_len)) = (byte_rate, data_len) else {
        return Err(Error::InvalidAudio(
            "ترويسة WAV ناقصة (fmt أو data)".to_string(),
        ));
    };
    if data_len == 0 {
        return Err(Error::InvalidAudio("ملف الصوت فارغ".to_string()));
    }

    let duration = data_len as f64 / f64::from(byte_rate);
    if !duration.is_finite() || duration <= 0.0 {
        return Err(Error::InvalidAudio("مدة الصوت غير صالحة".to_string()));
    }
    Ok(duration)
}

fn le_u32(bytes: &[u8]) -> u32 {
    let mut buffer = [0u8; 4];
    buffer.copy_from_slice(&bytes[..4]);
    u32::from_le_bytes(buffer)
}

fn le_u16(bytes: &[u8]) -> u16 {
    let mut buffer = [0u8; 2];
    buffer.copy_from_slice(&bytes[..2]);
    u16::from_le_bytes(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WAV أحادي 16-bit بمعدل 16000 وثانية واحدة من البيانات.
    fn wav(seconds: usize) -> Vec<u8> {
        let sample_rate: u32 = 16_000;
        let byte_rate: u32 = sample_rate * 2;
        let data_len = byte_rate as usize * seconds;
        let mut bytes = Vec::with_capacity(44 + data_len);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
        bytes.extend_from_slice(&16u16.to_le_bytes()); // bits
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(data_len as u32).to_le_bytes());
        bytes.resize(bytes.len() + data_len, 0);
        bytes
    }

    #[test]
    fn reads_one_second() {
        let duration = duration_secs(&wav(1)).expect("duration");
        assert!((duration - 1.0).abs() < 0.001);
    }

    #[test]
    fn reads_three_seconds() {
        let duration = duration_secs(&wav(3)).expect("duration");
        assert!((duration - 3.0).abs() < 0.001);
    }

    #[test]
    fn rejects_non_wav() {
        assert!(matches!(
            duration_secs(b"ID3this is an mp3 file with extra padding bytes .........."),
            Err(Error::InvalidAudio(_))
        ));
        assert!(duration_secs(b"short").is_err());
        assert!(duration_secs(&[]).is_err());
    }

    #[test]
    fn rejects_empty_data_chunk() {
        let mut bytes = wav(1);
        // نُصفّر طول البيانات.
        let len = bytes.len();
        bytes[len - 16000 * 2 - 4..len - 16000 * 2].copy_from_slice(&0u32.to_le_bytes());
        assert!(duration_secs(&bytes).is_err());
    }
}
