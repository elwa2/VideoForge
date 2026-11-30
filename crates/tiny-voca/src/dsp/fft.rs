//! Radix-2 complex FFT in `f64`.
//!
//! torch computes its transforms in `f32`; doing the transform in `f64` and
//! rounding the result to `f32` keeps the error below torch's own, which is
//! what the level-by-level comparison wants.

/// A precomputed plan for one transform size.
pub struct Fft {
    n: usize,
    reversed: Vec<u32>,
    cos: Vec<f64>,
    sin: Vec<f64>,
}

impl Fft {
    /// Build a plan. `n` must be a power of two.
    pub fn new(n: usize) -> Fft {
        assert!(n.is_power_of_two(), "fft size must be a power of two");
        let bits = n.trailing_zeros();
        let reversed = (0..n as u32)
            .map(|value| {
                if bits == 0 {
                    0
                } else {
                    value.reverse_bits() >> (32 - bits)
                }
            })
            .collect();
        let half = n / 2;
        let cos = (0..half)
            .map(|k| (std::f64::consts::TAU * k as f64 / n as f64).cos())
            .collect();
        let sin = (0..half)
            .map(|k| -(std::f64::consts::TAU * k as f64 / n as f64).sin())
            .collect();
        Fft {
            n,
            reversed,
            cos,
            sin,
        }
    }

    /// The transform size.
    ///
    /// A plan is never empty: `new` rejects a size that is not a power of two,
    /// and zero is not one.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.n
    }

    /// In-place forward transform, `X[k] = sum_n x[n] exp(-2 pi i k n / N)`.
    pub fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        let n = self.n;
        assert_eq!(re.len(), n);
        assert_eq!(im.len(), n);
        for (i, &reversed) in self.reversed.iter().enumerate().take(n) {
            let j = reversed as usize;
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut length = 2;
        while length <= n {
            let half = length / 2;
            let step = n / length;
            for start in (0..n).step_by(length) {
                for j in 0..half {
                    let twiddle = j * step;
                    let (cr, ci) = (self.cos[twiddle], self.sin[twiddle]);
                    let a = start + j;
                    let b = a + half;
                    let tr = re[b] * cr - im[b] * ci;
                    let ti = re[b] * ci + im[b] * cr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            length *= 2;
        }
    }

    /// In-place inverse transform, including the `1/N` factor.
    pub fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        for value in im.iter_mut() {
            *value = -*value;
        }
        self.forward(re, im);
        let scale = 1.0 / self.n as f64;
        for value in re.iter_mut() {
            *value *= scale;
        }
        for value in im.iter_mut() {
            *value = -*value * scale;
        }
    }

    /// Spectrum of a real signal: bins `0..=N/2`, into caller-owned buffers.
    pub fn real_forward(&self, input: &[f32], re: &mut [f64], im: &mut [f64]) {
        let mut scratch = self.scratch();
        self.real_forward_into(input, re, im, &mut scratch);
    }

    /// Reusable working buffers, so a worker looping over frames allocates once.
    pub fn scratch(&self) -> Scratch {
        Scratch {
            re: vec![0.0; self.n],
            im: vec![0.0; self.n],
        }
    }

    /// [`Fft::real_forward`] with a caller-provided scratch buffer.
    pub fn real_forward_into(
        &self,
        input: &[f32],
        re: &mut [f64],
        im: &mut [f64],
        scratch: &mut Scratch,
    ) {
        let n = self.n;
        assert_eq!(input.len(), n);
        assert_eq!(re.len(), n / 2 + 1);
        assert_eq!(im.len(), n / 2 + 1);
        for (target, value) in scratch.re.iter_mut().zip(input) {
            *target = f64::from(*value);
        }
        scratch.im.iter_mut().for_each(|value| *value = 0.0);
        self.forward(&mut scratch.re, &mut scratch.im);
        re.copy_from_slice(&scratch.re[..n / 2 + 1]);
        im.copy_from_slice(&scratch.im[..n / 2 + 1]);
    }

    /// Real signal from one-sided bins, `N` samples.
    pub fn real_inverse(&self, re: &[f64], im: &[f64], output: &mut [f32]) {
        let mut scratch = self.scratch();
        self.real_inverse_into(re, im, output, &mut scratch);
    }

    /// [`Fft::real_inverse`] with a caller-provided scratch buffer.
    pub fn real_inverse_into(
        &self,
        re: &[f64],
        im: &[f64],
        output: &mut [f32],
        scratch: &mut Scratch,
    ) {
        let n = self.n;
        assert_eq!(re.len(), n / 2 + 1);
        assert_eq!(im.len(), n / 2 + 1);
        assert_eq!(output.len(), n);
        scratch.re.iter_mut().for_each(|value| *value = 0.0);
        scratch.im.iter_mut().for_each(|value| *value = 0.0);
        scratch.re[..=n / 2].copy_from_slice(&re[..=n / 2]);
        scratch.im[..=n / 2].copy_from_slice(&im[..=n / 2]);
        for k in 1..n / 2 {
            scratch.re[n - k] = re[k];
            scratch.im[n - k] = -im[k];
        }
        self.inverse(&mut scratch.re, &mut scratch.im);
        for (target, value) in output.iter_mut().zip(&scratch.re) {
            *target = *value as f32;
        }
    }
}

/// Working buffers for repeated transforms of one size.
pub struct Scratch {
    re: Vec<f64>,
    im: Vec<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_and_inverse_round_trip() {
        let plan = Fft::new(64);
        let mut re: Vec<f64> = (0..64).map(|i| (i as f64 * 0.37).sin()).collect();
        let original = re.clone();
        let mut im = vec![0.0f64; 64];
        plan.forward(&mut re, &mut im);
        plan.inverse(&mut re, &mut im);
        for (a, b) in re.iter().zip(&original) {
            assert!((a - b).abs() < 1e-12, "{a} vs {b}");
            assert!(im.iter().all(|v| v.abs() < 1e-12));
        }
    }

    #[test]
    fn real_transform_matches_a_direct_dft() {
        let n = 32;
        let plan = Fft::new(n);
        let input: Vec<f32> = (0..n).map(|i| (i as f32 * 0.31).cos()).collect();
        let mut re = vec![0.0f64; n / 2 + 1];
        let mut im = vec![0.0f64; n / 2 + 1];
        plan.real_forward(&input, &mut re, &mut im);
        for k in 0..=n / 2 {
            let mut direct_re = 0.0f64;
            let mut direct_im = 0.0f64;
            for (i, value) in input.iter().enumerate() {
                let angle = -std::f64::consts::TAU * k as f64 * i as f64 / n as f64;
                direct_re += f64::from(*value) * angle.cos();
                direct_im += f64::from(*value) * angle.sin();
            }
            assert!((re[k] - direct_re).abs() < 1e-10, "bin {k} real");
            assert!((im[k] - direct_im).abs() < 1e-10, "bin {k} imag");
        }
    }

    #[test]
    fn a_single_point_transform_is_the_value_itself() {
        let plan = Fft::new(1);
        let mut re = vec![3.5f64];
        let mut im = vec![0.0f64];
        plan.forward(&mut re, &mut im);
        assert_eq!(re, vec![3.5]);
        assert_eq!(im, vec![0.0]);
        plan.inverse(&mut re, &mut im);
        assert!((re[0] - 3.5).abs() < 1e-12);
    }

    #[test]
    fn real_round_trip_returns_the_input() {
        let plan = Fft::new(64);
        let input: Vec<f32> = (0..64).map(|i| ((i * 7) % 11) as f32 * 0.1 - 0.5).collect();
        let mut re = vec![0.0f64; 33];
        let mut im = vec![0.0f64; 33];
        plan.real_forward(&input, &mut re, &mut im);
        let mut output = vec![0.0f32; 64];
        plan.real_inverse(&re, &im, &mut output);
        for (a, b) in output.iter().zip(&input) {
            assert!((a - b).abs() < 1e-6, "{a} vs {b}");
        }
    }
}
