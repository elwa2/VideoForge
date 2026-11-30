//! A small deterministic generator, used only where the reference draws random
//! numbers (the noise source and the pitch wobble).
//!
//! Output is not bit-identical to torch's generator and is not meant to be: the
//! noise stream is an input the caller can supply instead. What matters is the
//! distribution.

/// xorshift64* with Box–Muller normal samples.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
    spare: Option<f32>,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Any non-zero state works; mix the seed so close seeds diverge.
        let state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d;
        Rng {
            state: if state == 0 { 1 } else { state },
            spare: None,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Uniform in `(0, 1)`.
    fn uniform(&mut self) -> f64 {
        // 53 bits of mantissa, shifted off zero.
        let value = self.next_u64() >> 11;
        (value as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Standard normal sample.
    pub fn normal(&mut self) -> f32 {
        if let Some(value) = self.spare.take() {
            return value;
        }
        let u1 = self.uniform();
        let u2 = self.uniform();
        let radius = (-2.0 * u1.ln()).sqrt();
        let angle = std::f64::consts::TAU * u2;
        self.spare = Some((radius * angle.sin()) as f32);
        (radius * angle.cos()) as f32
    }

    /// `count` consecutive normal samples.
    pub fn normal_vec(&mut self, count: usize) -> Vec<f32> {
        (0..count).map(|_| self.normal()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_samples_have_unit_scale_and_zero_mean() {
        let mut rng = Rng::new(7);
        let values = rng.normal_vec(200_000);
        let mean = values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|v| {
                let d = f64::from(*v) - mean;
                d * d
            })
            .sum::<f64>()
            / values.len() as f64;
        assert!(mean.abs() < 0.01, "mean {mean}");
        assert!((variance - 1.0).abs() < 0.02, "variance {variance}");
    }

    #[test]
    fn same_seed_gives_the_same_stream() {
        let a = Rng::new(11).normal_vec(8);
        let b = Rng::new(11).normal_vec(8);
        assert_eq!(a, b);
        let c = Rng::new(12).normal_vec(8);
        assert_ne!(a, c);
    }
}
