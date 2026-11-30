//! Short-time Fourier transform with torch's centring, padding and
//! window-normalised overlap-add.
//!
//! `torch.stft(..., center=True, pad_mode="constant")` pads `fft/2` zeros on
//! both sides and returns `1 + len / hop` frames; `torch.istft(...,
//! center=True, length=...)` overlap-adds, divides by the sum of squared
//! windows, and cuts from `fft/2`. Both are reproduced here exactly, because a
//! mismatch in any of the three shows up as a periodic click at frame
//! boundaries.

use super::fft::Fft;

/// A one-sided complex spectrum, `frames x bins`, both parts stored separately.
pub struct Spectrum {
    pub frames: usize,
    pub bins: usize,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
}

impl Spectrum {
    pub fn zeros(frames: usize, bins: usize) -> Spectrum {
        Spectrum {
            frames,
            bins,
            re: vec![0.0; frames * bins],
            im: vec![0.0; frames * bins],
        }
    }

    pub fn frame_re(&self, frame: usize) -> &[f64] {
        &self.re[frame * self.bins..(frame + 1) * self.bins]
    }

    pub fn frame_im(&self, frame: usize) -> &[f64] {
        &self.im[frame * self.bins..(frame + 1) * self.bins]
    }
}

/// Periodic Hann window, `w[k] = 0.5 - 0.5 cos(2 pi k / n)`.
///
/// `torch.hann_window(n)` is periodic by default; the symmetric window differs
/// by up to 4.7e-3 at 512 samples, which is enough to hear.
pub fn hann_periodic(size: usize) -> Vec<f32> {
    (0..size)
        .map(|k| {
            let angle = std::f64::consts::TAU * k as f64 / size as f64;
            (0.5 - 0.5 * angle.cos()) as f32
        })
        .collect()
}

/// Number of frames `torch.stft(center=True)` produces for `length` samples.
pub fn frame_count(length: usize, hop: usize) -> usize {
    1 + length / hop
}

/// Fill one windowed, zero-padded frame of the signal.
fn fill_frame(
    signal: &[f32],
    index: usize,
    hop: usize,
    fft: usize,
    window: &[f32],
    frame: &mut [f32],
) {
    let start = index as isize * hop as isize - (fft / 2) as isize;
    for (offset, value) in frame.iter_mut().enumerate() {
        let position = start + offset as isize;
        *value = if position >= 0 && (position as usize) < signal.len() {
            signal[position as usize]
        } else {
            0.0
        } * window[offset];
    }
}

/// STFT of a real signal, zero padding `fft/2` on both sides.
///
/// Frames are independent, so they are spread over the worker pool.
pub fn stft(signal: &[f32], fft: usize, hop: usize, window: &[f32], plan: &Fft) -> Spectrum {
    assert_eq!(plan.len(), fft);
    assert_eq!(window.len(), fft);
    let frames = frame_count(signal.len(), hop);
    let bins = fft / 2 + 1;
    let mut spectrum = Spectrum::zeros(frames, bins);
    let parts = crate::cpu::threads().min(frames);
    if parts > 1 && frames.saturating_mul(fft) >= 65_536 {
        let per_chunk = frames.div_ceil(parts);
        let chunk = per_chunk * bins;
        let mut items = Vec::new();
        {
            let Spectrum { re, im, .. } = &mut spectrum;
            for (index, (re_chunk, im_chunk)) in
                re.chunks_mut(chunk).zip(im.chunks_mut(chunk)).enumerate()
            {
                items.push((index, re_chunk, im_chunk));
            }
        }
        crate::cpu::pool().parallel_items(items, &|(index, re_chunk, im_chunk)| {
            let mut frame = vec![0.0f32; fft];
            let mut scratch = plan.scratch();
            let local_frames = re_chunk.len() / bins;
            for local in 0..local_frames {
                let position = index * per_chunk + local;
                fill_frame(signal, position, hop, fft, window, &mut frame);
                plan.real_forward_into(
                    &frame,
                    &mut re_chunk[local * bins..(local + 1) * bins],
                    &mut im_chunk[local * bins..(local + 1) * bins],
                    &mut scratch,
                );
            }
        });
    } else {
        let mut frame = vec![0.0f32; fft];
        let mut scratch = plan.scratch();
        for index in 0..frames {
            fill_frame(signal, index, hop, fft, window, &mut frame);
            plan.real_forward_into(
                &frame,
                &mut spectrum.re[index * bins..(index + 1) * bins],
                &mut spectrum.im[index * bins..(index + 1) * bins],
                &mut scratch,
            );
        }
    }
    spectrum
}

/// Inverse STFT with torch's window-normalised overlap-add.
///
/// `length` is the number of samples requested from the centre; positions past
/// the last complete frame are zero-padded, as torch does.
pub fn istft(
    spectrum: &Spectrum,
    fft: usize,
    hop: usize,
    window: &[f32],
    plan: &Fft,
    length: usize,
) -> Vec<f32> {
    assert_eq!(plan.len(), fft);
    assert_eq!(window.len(), fft);
    assert!(
        hop < fft,
        "a hop of a whole window leaves positions with no window"
    );
    let frames = spectrum.frames;
    assert!(frames > 0, "a spectrum needs at least one frame");
    let expected = fft + hop * (frames - 1);

    // The transforms are independent per frame; only the overlap-add is not.
    let mut restored = vec![0.0f32; frames * fft];
    let parts = crate::cpu::threads().min(frames);
    if parts > 1 && frames.saturating_mul(fft) >= 65_536 {
        let per_chunk = frames.div_ceil(parts);
        crate::cpu::pool().chunks_mut(per_chunk * fft, &mut restored, &|index, slice| {
            let mut scratch = plan.scratch();
            let local_frames = slice.len() / fft;
            for local in 0..local_frames {
                let frame = index * per_chunk + local;
                plan.real_inverse_into(
                    spectrum.frame_re(frame),
                    spectrum.frame_im(frame),
                    &mut slice[local * fft..(local + 1) * fft],
                    &mut scratch,
                );
                for (value, window) in slice[local * fft..(local + 1) * fft].iter_mut().zip(window)
                {
                    *value *= window;
                }
            }
        });
    } else {
        let mut scratch = plan.scratch();
        let mut frame = vec![0.0f32; fft];
        for index in 0..frames {
            plan.real_inverse_into(
                spectrum.frame_re(index),
                spectrum.frame_im(index),
                &mut frame,
                &mut scratch,
            );
            for (k, value) in frame.iter().enumerate() {
                restored[index * fft + k] = *value * window[k];
            }
        }
    }

    let mut buffer = vec![0.0f64; expected];
    let mut envelope = vec![0.0f64; expected];
    for index in 0..frames {
        let offset = index * hop;
        for k in 0..fft {
            let w = window[k];
            // `restored` already carries one factor of the window.
            buffer[offset + k] += f64::from(restored[index * fft + k]);
            envelope[offset + k] += f64::from(w) * f64::from(w);
        }
    }
    let start = fft / 2;
    let mut output = vec![0.0f32; length];
    for (index, value) in output.iter_mut().enumerate() {
        let position = start + index;
        if position < expected {
            *value = (buffer[position] / envelope[position]) as f32;
        }
    }
    output
}

/// `_shape`: pad half a window of zeros, filter, truncate to the source length.
///
/// Eight parameters because the caller supplies the response, the framing and
/// the plan: they have no common owner here, and a struct for them would have
/// exactly these fields.
#[allow(clippy::too_many_arguments)]
pub fn filter_shaped(
    source: &[f32],
    response_re: &[f64],
    response_im: &[f64],
    response_frames: usize,
    fft: usize,
    hop: usize,
    window: &[f32],
    plan: &Fft,
) -> Vec<f32> {
    let bins = fft / 2 + 1;
    assert_eq!(response_frames * bins, response_re.len());
    assert_eq!(
        response_re.len(),
        response_im.len(),
        "the real and imaginary parts of one response"
    );
    let mut padded = Vec::with_capacity(source.len() + fft / 2);
    padded.extend_from_slice(source);
    padded.resize(source.len() + fft / 2, 0.0);
    let spectrum = stft(&padded, fft, hop, window, plan);
    assert_eq!(
        spectrum.frames, response_frames,
        "filter frames do not match the source"
    );
    let mut filtered = Spectrum::zeros(spectrum.frames, bins);
    for frame in 0..spectrum.frames {
        let re = spectrum.frame_re(frame);
        let im = spectrum.frame_im(frame);
        let target_re = &mut filtered.re[frame * bins..(frame + 1) * bins];
        let target_im = &mut filtered.im[frame * bins..(frame + 1) * bins];
        for bin in 0..bins {
            let index = frame * bins + bin;
            target_re[bin] = re[bin] * response_re[index] - im[bin] * response_im[index];
            target_im[bin] = re[bin] * response_im[index] + im[bin] * response_re[index];
        }
    }
    let shaped = istft(&filtered, fft, hop, window, plan, padded.len());
    shaped[..source.len()].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_count_matches_torch() {
        // Measured from torch.stft with center=True.
        assert_eq!(frame_count(1280, 128), 11);
        assert_eq!(frame_count(12000, 128), 94);
        assert_eq!(frame_count(24037, 128), 188);
        assert_eq!(frame_count(12000, 64), 188);
        assert_eq!(frame_count(24037, 64), 376);
    }

    #[test]
    fn hann_is_periodic() {
        let window = hann_periodic(512);
        assert_eq!(window[0], 0.0);
        assert!((window[511] - 3.764_033_3e-5).abs() < 1e-7);
        assert!((window[256] - 1.0).abs() < 1e-7);
        // Symmetric would put w[511] at 0; periodic does not.
        assert!(window[511] > 1e-5);
    }

    #[test]
    fn stft_istft_round_trip() {
        let fft = 512;
        let hop = 128;
        let plan = Fft::new(fft);
        let window = hann_periodic(fft);
        let signal: Vec<f32> = (0..1280).map(|i| ((i as f32) * 0.017).sin()).collect();
        let spectrum = stft(&signal, fft, hop, &window, &plan);
        assert_eq!(spectrum.frames, 11);
        let restored = istft(&spectrum, fft, hop, &window, &plan, signal.len());
        let mut max = 0.0f32;
        for (a, b) in restored.iter().zip(&signal) {
            max = max.max((a - b).abs());
        }
        assert!(max < 1e-5, "round trip error {max}");
    }

    #[test]
    fn unit_filter_is_the_identity() {
        let fft = 256;
        let hop = 64;
        let plan = Fft::new(fft);
        let window = hann_periodic(fft);
        let signal: Vec<f32> = (0..1000).map(|i| ((i as f32) * 0.041).cos()).collect();
        let frames = frame_count(signal.len() + fft / 2, hop);
        let bins = fft / 2 + 1;
        let mut re = vec![0.0f64; frames * bins];
        let im = vec![0.0f64; frames * bins];
        for value in re.iter_mut() {
            *value = 1.0;
        }
        let shaped = filter_shaped(&signal, &re, &im, frames, fft, hop, &window, &plan);
        let mut max = 0.0f32;
        for (a, b) in shaped.iter().zip(&signal) {
            max = max.max((a - b).abs());
        }
        assert!(max < 1e-5, "unit filter error {max}");
    }
}
