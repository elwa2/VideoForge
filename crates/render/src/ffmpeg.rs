//! تشغيل ffmpeg: اكتشاف البرنامج، بناء الأوامر، وتنفيذ الرندر.
//!
//! لا نبني ffmpeg ولا نضمّنه: نستخدم `VIDEOFORGE_FFMPEG` أو نسخة بجانب الـ exe أو
//! `ffmpeg` من PATH. الأوامر مبنية في دالة نقية حتى تُختبر بلا ffmpeg حقيقي.

use crate::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

/// متغيّر البيئة الذي يحدّد مسار ffmpeg صراحةً.
pub const ENV_FFMPEG: &str = "VIDEOFORGE_FFMPEG";

/// أقصى زمن لعملية الرندر (10 دقائق).
const RENDER_TIMEOUT: Duration = Duration::from_secs(600);

/// ffmpeg جاهز للاستخدام.
#[derive(Debug, Clone)]
pub struct Ffmpeg {
    program: PathBuf,
}

/// طلب رندر واحد.
#[derive(Debug, Clone)]
pub struct RenderRequest {
    /// مجلد الإطارات.
    pub frames_dir: PathBuf,
    /// الصوت (اختياري: فيديو بلا صوت مسموح).
    pub audio: Option<PathBuf>,
    /// مسار MP4 الناتج.
    pub output: PathBuf,
    /// معدّل الإطارات.
    pub fps: u32,
    /// جودة x264.
    pub crf: u8,
}

impl Ffmpeg {
    /// مسار البرنامج المستخدم.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// البحث عن ffmpeg: متغيّر البيئة، بجانب الـ exe، ثم PATH.
    pub async fn locate() -> Option<Self> {
        let mut candidates = Vec::new();
        if let Ok(explicit) = std::env::var(ENV_FFMPEG) {
            let explicit = explicit.trim();
            if !explicit.is_empty() {
                candidates.push(PathBuf::from(explicit));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("ffmpeg.exe"));
                candidates.push(dir.join("ffmpeg"));
                candidates.push(dir.join("resources").join("ffmpeg.exe"));
            }
        }
        candidates.push(PathBuf::from("ffmpeg"));

        for program in candidates {
            let candidate = Ffmpeg { program };
            if candidate.version().await.is_ok() {
                return Some(candidate);
            }
        }
        None
    }

    /// نسخة ffmpeg (أول سطر من `-version`).
    pub async fn version(&self) -> Result<String, Error> {
        let output = Command::new(&self.program)
            .arg("-version")
            .output()
            .await
            .map_err(|error| Error::Ffmpeg(format!("تعذّر تشغيل ffmpeg: {error}")))?;
        if !output.status.success() {
            return Err(Error::Ffmpeg("ffmpeg لم يعمل".to_string()));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let first = text.lines().next().unwrap_or_default().trim();
        if first.is_empty() {
            return Err(Error::Ffmpeg("ffmpeg بلا إصدار".to_string()));
        }
        Ok(first.to_string())
    }

    /// تنفيذ الرندر. يحاول `libx264` ثم يعيد بالمُرمِّز `mpeg4` إن لم يكن متاحاً.
    pub async fn render(&self, request: &RenderRequest) -> Result<(), Error> {
        let pattern = crate::frames::frame_pattern(&request.frames_dir);
        let args = render_args(
            &pattern.to_string_lossy(),
            request.audio.as_deref(),
            &request.output,
            request.fps,
            request.crf,
            true,
        );

        let first = self.run(&args).await?;
        if first.is_ok() {
            return self.finish(request);
        }

        if first.stderr.contains("libx264") || first.stderr.contains("Unknown encoder") {
            let fallback = render_args(
                &pattern.to_string_lossy(),
                request.audio.as_deref(),
                &request.output,
                request.fps,
                request.crf,
                false,
            );
            let second = self.run(&fallback).await?;
            if second.is_ok() {
                return self.finish(request);
            }
            return Err(Error::Ffmpeg(tail(&second.stderr)));
        }

        Err(Error::Ffmpeg(tail(&first.stderr)))
    }

    async fn run(&self, args: &[String]) -> Result<CommandOutput, Error> {
        let future = Command::new(&self.program).args(args).output();
        let output = tokio::time::timeout(RENDER_TIMEOUT, future)
            .await
            .map_err(|_| Error::Ffmpeg("انتهت مهلة الرندر".to_string()))?
            .map_err(|error| Error::Ffmpeg(format!("تعذّر تشغيل ffmpeg: {error}")))?;
        Ok(CommandOutput {
            ok: output.status.success(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    fn finish(&self, request: &RenderRequest) -> Result<(), Error> {
        let size = std::fs::metadata(&request.output)
            .map(|meta| meta.len())
            .unwrap_or_default();
        if size == 0 {
            return Err(Error::Ffmpeg("ffmpeg لم ينتج ملفاً".to_string()));
        }
        Ok(())
    }
}

struct CommandOutput {
    ok: bool,
    stderr: String,
}

impl CommandOutput {
    fn is_ok(&self) -> bool {
        self.ok
    }
}

/// آخر أسطر stderr لتقرير خطأ مفيد.
fn tail(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let start = lines.len().saturating_sub(4);
    let message = lines[start..].join(" | ");
    if message.is_empty() {
        "ffmpeg فشل بلا رسالة".to_string()
    } else {
        message
    }
}

/// بناء أوامر ffmpeg (دالة نقية للاختبار).
pub fn render_args(
    pattern: &str,
    audio: Option<&Path>,
    output: &Path,
    fps: u32,
    crf: u8,
    x264: bool,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-framerate".into(),
        fps.to_string(),
        "-start_number".into(),
        "0".into(),
        "-i".into(),
        pattern.to_string(),
    ];

    if let Some(audio) = audio {
        args.push("-i".into());
        args.push(audio.to_string_lossy().into_owned());
    }

    if x264 {
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            crf.to_string(),
        ]);
    } else {
        args.extend(["-c:v".into(), "mpeg4".into(), "-q:v".into(), "3".into()]);
    }

    args.extend(["-pix_fmt".into(), "yuv420p".into()]);

    if audio.is_some() {
        args.extend([
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            "-shortest".into(),
        ]);
    }

    args.extend([
        "-movflags".into(),
        "+faststart".into(),
        output.to_string_lossy().into_owned(),
    ]);
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_video_and_audio_command() {
        let args = render_args(
            "C:/media/render/frames/frame-%05d.png",
            Some(Path::new("C:/media/voice.wav")),
            Path::new("C:/media/render/video.mp4"),
            30,
            20,
            true,
        );
        let joined = args.join(" ");
        assert!(joined.contains("-framerate 30 -start_number 0"));
        assert!(joined.contains("frame-%05d.png"));
        assert!(joined.contains("-i C:/media/voice.wav"));
        assert!(joined.contains("-c:v libx264"));
        assert!(joined.contains("-crf 20"));
        assert!(joined.contains("-c:a aac"));
        assert!(joined.contains("-shortest"));
        assert!(joined.contains("+faststart"));
        assert!(joined.ends_with("video.mp4"));
    }

    #[test]
    fn silent_video_has_no_audio_flags() {
        let args = render_args("p.png", None, Path::new("o.mp4"), 24, 18, false);
        let joined = args.join(" ");
        assert!(!joined.contains("-c:a"));
        assert!(!joined.contains("-shortest"));
        assert!(joined.contains("-c:v mpeg4"));
        assert!(joined.contains("-framerate 24"));
    }

    #[test]
    fn tail_keeps_last_lines() {
        assert_eq!(tail(""), "ffmpeg فشل بلا رسالة");
        let message = tail("a\nb\nc\nd\ne\n");
        assert!(message.starts_with('b'));
        assert!(message.ends_with('e'));
    }
}
