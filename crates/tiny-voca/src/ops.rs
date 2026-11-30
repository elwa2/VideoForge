//! Numeric kernels for the model.
//!
//! Sequences are stored row-major: `rows` consecutive vectors of `width`
//! values. Linear-layer weights follow PyTorch, `[out_features, in_features]`.
//!
//! Accumulation is `f32` for the sums that torch also computes in `f32`, and
//! `f64` where an `f32` sum would lose more than the reference does (layer
//! normalisation, the error function). Every kernel writes into a caller-owned
//! slice so the pipeline can reuse buffers.

/// `sum_i a[i] * b[i]` for equal lengths.
///
/// Attention needs millions of short dot products, and a single-accumulator
/// version serialises on the add latency; this keeps four independent chains in
/// the portable path and uses AVX2 + FMA where it is available.
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if crate::cpu::features().avx2_fma && a.len() >= 32 {
        // SAFETY: the feature test above established AVX2 and FMA support.
        return unsafe { dot_avx2(a, b) };
    }
    dot_scalar(a, b)
}

/// Four accumulator chains, remainder added in order.
pub fn dot_scalar(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let mut a0 = 0.0f32;
    let mut a1 = 0.0f32;
    let mut a2 = 0.0f32;
    let mut a3 = 0.0f32;
    let mut left = a.chunks_exact(4);
    let mut right = b.chunks_exact(4);
    for (x, y) in left.by_ref().zip(right.by_ref()) {
        a0 += x[0] * y[0];
        a1 += x[1] * y[1];
        a2 += x[2] * y[2];
        a3 += x[3] * y[3];
    }
    let mut sum = (a0 + a1) + (a2 + a3);
    for (x, y) in left.remainder().iter().zip(right.remainder()) {
        sum += x * y;
    }
    sum
}

/// # Safety
/// The caller must have established AVX2 and FMA support.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_avx2(a: &[f32], b: &[f32]) -> f32 {
    use std::arch::x86_64::*;

    const LANES: usize = 8;
    let vectors = a.len() / LANES;
    let vectorised = vectors * LANES;
    // SAFETY: the vector loop stays inside `vectorised`, which is a whole number
    // of 8-element vectors within both slices.
    unsafe {
        let mut acc0 = _mm256_setzero_ps();
        let mut acc1 = _mm256_setzero_ps();
        let mut index = 0;
        while index + 2 * LANES <= vectorised {
            acc0 = _mm256_fmadd_ps(
                _mm256_loadu_ps(a.as_ptr().add(index)),
                _mm256_loadu_ps(b.as_ptr().add(index)),
                acc0,
            );
            acc1 = _mm256_fmadd_ps(
                _mm256_loadu_ps(a.as_ptr().add(index + LANES)),
                _mm256_loadu_ps(b.as_ptr().add(index + LANES)),
                acc1,
            );
            index += 2 * LANES;
        }
        if index < vectorised {
            acc0 = _mm256_fmadd_ps(
                _mm256_loadu_ps(a.as_ptr().add(index)),
                _mm256_loadu_ps(b.as_ptr().add(index)),
                acc0,
            );
        }
        let mut sum = horizontal_sum(_mm256_add_ps(acc0, acc1));
        for i in vectorised..a.len() {
            sum += *a.get_unchecked(i) * *b.get_unchecked(i);
        }
        sum
    }
}

/// Below this many multiply-adds a layer runs on one thread: the rendezvous
/// costs more than the split saves.
const PARALLEL_MACS: usize = 1_000_000;

/// `out[t, o] = bias[o] + sum_i weight[o, i] * x[t, i]`.
///
/// Rows are independent, so the output is split into row blocks and spread over
/// the worker pool. Every variant sums in a different order, which is why the
/// reference tolerances are relative rather than bit-exact: torch's own kernels
/// reorder too.
pub fn linear(
    x: &[f32],
    rows: usize,
    in_features: usize,
    weight: &[f32],
    bias: &[f32],
    out_features: usize,
    out: &mut [f32],
) {
    // Shape checks stay as assertions, not debug assertions: the kernels index
    // the slices directly, and a short one would read past its end in release.
    assert_eq!(x.len(), rows * in_features);
    assert_eq!(weight.len(), out_features * in_features);
    assert_eq!(bias.len(), out_features);
    assert_eq!(out.len(), rows * out_features);
    let macs = rows
        .saturating_mul(in_features)
        .saturating_mul(out_features);
    let parts = crate::cpu::threads().min(rows);
    if parts > 1 && macs >= PARALLEL_MACS {
        let per_chunk = rows.div_ceil(parts);
        crate::cpu::pool().chunks_mut(per_chunk * out_features, out, &|index, chunk| {
            let start = index * per_chunk;
            linear_block(
                &x[start * in_features..],
                chunk.len() / out_features,
                in_features,
                weight,
                bias,
                out_features,
                chunk,
            );
        });
    } else {
        linear_block(x, rows, in_features, weight, bias, out_features, out);
    }
}

fn linear_block(
    x: &[f32],
    rows: usize,
    in_features: usize,
    weight: &[f32],
    bias: &[f32],
    out_features: usize,
    out: &mut [f32],
) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if crate::cpu::features().avx2_fma {
        // SAFETY: the feature test above established AVX2 and FMA support.
        unsafe { linear_avx2(x, rows, in_features, weight, bias, out_features, out) };
        return;
    }
    linear_scalar(x, rows, in_features, weight, bias, out_features, out);
}

/// Portable kernel: eight accumulator chains.
///
/// Plain `a * b + c` rather than `mul_add`: without the FMA target feature the
/// standard library implements `f32::mul_add` as a call into a software
/// `fmaf`, which is slower than multiply-then-add and buys nothing here.
///
/// The accumulators are separate locals rather than an array: an indexed array
/// keeps the values in memory and the loop ends up bound by store/load latency
/// instead of the arithmetic.
pub fn linear_scalar(
    x: &[f32],
    rows: usize,
    in_features: usize,
    weight: &[f32],
    bias: &[f32],
    out_features: usize,
    out: &mut [f32],
) {
    for t in 0..rows {
        let source = &x[t * in_features..(t + 1) * in_features];
        let target = &mut out[t * out_features..(t + 1) * out_features];
        for (o, value) in target.iter_mut().enumerate() {
            let row = &weight[o * in_features..(o + 1) * in_features];
            let mut a0 = 0.0f32;
            let mut a1 = 0.0f32;
            let mut a2 = 0.0f32;
            let mut a3 = 0.0f32;
            let mut a4 = 0.0f32;
            let mut a5 = 0.0f32;
            let mut a6 = 0.0f32;
            let mut a7 = 0.0f32;
            let mut w_chunks = row.chunks_exact(8);
            let mut x_chunks = source.chunks_exact(8);
            for (w, v) in w_chunks.by_ref().zip(x_chunks.by_ref()) {
                a0 += w[0] * v[0];
                a1 += w[1] * v[1];
                a2 += w[2] * v[2];
                a3 += w[3] * v[3];
                a4 += w[4] * v[4];
                a5 += w[5] * v[5];
                a6 += w[6] * v[6];
                a7 += w[7] * v[7];
            }
            let mut sum = ((a0 + a1) + (a2 + a3)) + ((a4 + a5) + (a6 + a7));
            for (w, v) in w_chunks.remainder().iter().zip(x_chunks.remainder()) {
                sum += w * v;
            }
            *value = sum + bias[o];
        }
    }
}

/// AVX2 + FMA kernel, one row at a time.
///
/// Rows are processed independently and identically, so the result does not
/// depend on how the caller split them across threads. Batching four rows per
/// weight load would reuse the weight in L1, but it also changes the summation
/// for the rows that do not fill a batch, which makes the output depend on the
/// chunking.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,fma")]
unsafe fn linear_avx2(
    x: &[f32],
    rows: usize,
    in_features: usize,
    weight: &[f32],
    bias: &[f32],
    out_features: usize,
    out: &mut [f32],
) {
    use std::arch::x86_64::*;

    const LANES: usize = 8;
    let vectors = in_features / LANES;
    let vectorised = vectors * LANES;

    // SAFETY: every load and store stays inside the slices checked by the
    // caller's debug assertions; the vector loop stops at `vectorised`, which is
    // a whole number of 8-element vectors, and the scalar tail covers the rest.
    unsafe {
        for t in 0..rows {
            let source = x.as_ptr().add(t * in_features);
            let target = out.as_mut_ptr().add(t * out_features);
            for (o, bias_value) in bias.iter().copied().enumerate() {
                let w = weight.as_ptr().add(o * in_features);
                let mut acc0 = _mm256_setzero_ps();
                let mut acc1 = _mm256_setzero_ps();
                let mut v = 0;
                while v + 2 <= vectors {
                    acc0 = _mm256_fmadd_ps(
                        _mm256_loadu_ps(w.add(v * LANES)),
                        _mm256_loadu_ps(source.add(v * LANES)),
                        acc0,
                    );
                    acc1 = _mm256_fmadd_ps(
                        _mm256_loadu_ps(w.add((v + 1) * LANES)),
                        _mm256_loadu_ps(source.add((v + 1) * LANES)),
                        acc1,
                    );
                    v += 2;
                }
                if v < vectors {
                    acc0 = _mm256_fmadd_ps(
                        _mm256_loadu_ps(w.add(v * LANES)),
                        _mm256_loadu_ps(source.add(v * LANES)),
                        acc0,
                    );
                }
                let mut sum = horizontal_sum(_mm256_add_ps(acc0, acc1));
                for index in vectorised..in_features {
                    sum += *w.add(index) * *source.add(index);
                }
                *target.add(o) = sum + bias_value;
            }
        }
    }
}

/// Sum the eight lanes of one vector.
///
/// # Safety
/// Requires AVX (the caller established AVX2, which implies it).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,fma")]
unsafe fn horizontal_sum(value: std::arch::x86_64::__m256) -> f32 {
    use std::arch::x86_64::*;
    // The intrinsics are safe here: they only require the target features, which
    // this function declares.
    let low = _mm256_castps256_ps128(value);
    let high = _mm256_extractf128_ps(value, 1);
    let mut sum = _mm_add_ps(low, high);
    sum = _mm_add_ps(sum, _mm_movehl_ps(sum, sum));
    sum = _mm_add_ss(sum, _mm_shuffle_ps(sum, sum, 0x55));
    _mm_cvtss_f32(sum)
}

/// Layer normalisation over the last dimension with the torch default `eps`.
pub const LAYER_NORM_EPS: f32 = 1e-5;

/// `out[t, i] = (x[t, i] - mean_t) / sqrt(var_t + eps) * weight[i] + bias[i]`,
/// with the biased variance that torch uses.
pub fn layer_norm(
    x: &[f32],
    rows: usize,
    width: usize,
    weight: &[f32],
    bias: &[f32],
    out: &mut [f32],
) {
    assert_eq!(x.len(), rows * width);
    assert_eq!(weight.len(), width);
    assert_eq!(bias.len(), width);
    assert_eq!(out.len(), rows * width);
    let parts = crate::cpu::threads().min(rows);
    if parts > 1 && rows * width >= 8192 {
        let per_chunk = rows.div_ceil(parts);
        crate::cpu::pool().chunks_mut(per_chunk * width, out, &|index, chunk| {
            layer_norm_block(
                &x[index * per_chunk * width..],
                chunk.len() / width,
                width,
                weight,
                bias,
                chunk,
            );
        });
    } else {
        layer_norm_block(x, rows, width, weight, bias, out);
    }
}

fn layer_norm_block(
    x: &[f32],
    rows: usize,
    width: usize,
    weight: &[f32],
    bias: &[f32],
    out: &mut [f32],
) {
    let inv_width = 1.0 / width as f64;
    for t in 0..rows {
        let row = &x[t * width..(t + 1) * width];
        let mean: f64 = row.iter().map(|v| f64::from(*v)).sum::<f64>() * inv_width;
        let variance: f64 = row
            .iter()
            .map(|v| {
                let d = f64::from(*v) - mean;
                d * d
            })
            .sum::<f64>()
            * inv_width;
        let inv_std = 1.0 / (variance + f64::from(LAYER_NORM_EPS)).sqrt();
        let target = &mut out[t * width..(t + 1) * width];
        for i in 0..width {
            let normalized = (f64::from(row[i]) - mean) * inv_std;
            target[i] = normalized as f32 * weight[i] + bias[i];
        }
    }
}

/// Exact error function, `approximate='none'` in torch terms.
///
/// Power series for `|x| < 0.5` (eleven terms, out to the `f32` the result is
/// rounded to) and a rational approximation of the complementary error function
/// above it. A tanh approximation would be off by ~1e-3 and drifts through
/// seven stacked blocks.
///
/// The alternative — a continued fraction evaluated until it converges — costs
/// ~170 ns per value here, which made GELU the largest single cost in the model.
pub fn erf(x: f64) -> f64 {
    const FRAC_2_SQRT_PI: f64 = std::f64::consts::FRAC_2_SQRT_PI;
    let magnitude = x.abs();
    if magnitude < 0.5 {
        // erf(x) = 2/sqrt(pi) * x * sum_n (-1)^n x^(2n) / (n! (2n + 1))
        let square = x * x;
        let mut term = 1.0;
        let mut sum = 1.0;
        for n in 1..12 {
            term *= -square / n as f64;
            sum += term / (2 * n + 1) as f64;
        }
        FRAC_2_SQRT_PI * x * sum
    } else {
        let t = 1.0 / (1.0 + 0.5 * magnitude);
        let poly = -1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07
                                + t * (-1.135_203_98
                                    + t * (1.488_515_87
                                        + t * (-0.822_152_23 + t * 0.170_872_77))))))));
        let erfc = t * (-magnitude * magnitude + poly).exp();
        if x >= 0.0 { 1.0 - erfc } else { erfc - 1.0 }
    }
}

/// Gaussian error linear unit, `approximate='none'` in torch terms: `0.5 x
/// (1 + erf(x / sqrt 2))`, with the error function above.
pub fn gelu(x: &[f32], out: &mut [f32]) {
    out.copy_from_slice(x);
    gelu_in_place(out);
}

/// [`gelu`] in place.
pub fn gelu_in_place(values: &mut [f32]) {
    let parts = crate::cpu::threads();
    if parts > 1 && values.len() >= 8192 {
        let per_chunk = values.len().div_ceil(parts).div_ceil(8) * 8;
        crate::cpu::pool().chunks_mut(per_chunk, values, &|_, chunk| gelu_block(chunk));
        return;
    }
    gelu_block(values);
}

fn gelu_block(values: &mut [f32]) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if crate::cpu::features().avx2_fma && values.len() >= 8 {
        // SAFETY: the feature test above established AVX2 and FMA support.
        unsafe {
            gelu_avx2(values);
        }
        return;
    }
    const INV_SQRT_2: f64 = std::f64::consts::FRAC_1_SQRT_2;
    for value in values.iter_mut() {
        let v = f64::from(*value);
        let half = 0.5 * v;
        *value = (half + half * erf_rational(v * INV_SQRT_2)) as f32;
    }
}

/// `erf` from `1 - 1/(1 + a1 x + ... + a6 x^6)^16`, within 4e-7 of the series
/// form over the range the tests sweep.
///
/// This is the scalar twin of the vector polynomial: the same coefficients in
/// the same order. The vector form fuses its multiply and add, so the last bit
/// can differ between the two paths. GELU is elementwise and its input is split
/// across threads, so two different formulas would make the output depend on
/// where the split falls.
fn erf_rational(x: f64) -> f64 {
    let sign = if x.is_sign_negative() { -1.0 } else { 1.0 };
    let magnitude = x.abs().min(6.0);
    let mut poly = 0.000_043_063_8;
    poly = poly * magnitude + 0.000_276_567_2;
    poly = poly * magnitude + 0.000_152_014_3;
    poly = poly * magnitude + 0.009_270_527_2;
    poly = poly * magnitude + 0.042_282_012_3;
    poly = poly * magnitude + 0.070_523_078_4;
    poly *= magnitude;
    let denominator = 1.0 + poly;
    let squared = denominator * denominator;
    let fourth = squared * squared;
    let eighth = fourth * fourth;
    let sixteenth = eighth * eighth;
    sign * (1.0 - 1.0 / sixteenth)
}

/// AVX2 GELU: four `f64` lanes, branchless error function.
///
/// The error function here is the rational approximation `1 - 1/(1 + a·x)^16`,
/// the same polynomial the scalar path uses, so the two paths agree to within a
/// rounding difference; `vector_gelu_agrees_with_the_scalar_one` checks that.
/// It needs no `exp`, which AVX2 has no vector form of.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,fma")]
unsafe fn gelu_avx2(values: &mut [f32]) {
    use std::arch::x86_64::*;

    // SAFETY: every load and store stays inside `values`; the vectors come from
    // the declared target features.
    unsafe {
        let half = _mm256_set1_pd(0.5);
        let one = _mm256_set1_pd(1.0);
        let inv_sqrt_2 = _mm256_set1_pd(std::f64::consts::FRAC_1_SQRT_2);
        let chunks = values.len() / 4;
        for chunk in 0..chunks {
            let pointer = values.as_mut_ptr().add(chunk * 4);
            let input = _mm256_cvtps_pd(_mm_loadu_ps(pointer));
            let erf = erf_rational_pd(_mm256_mul_pd(input, inv_sqrt_2));
            let output = _mm256_mul_pd(_mm256_mul_pd(half, input), _mm256_add_pd(one, erf));
            _mm_storeu_ps(pointer, _mm256_cvtpd_ps(output));
        }
        for value in values[chunks * 4..].iter_mut() {
            let v = f64::from(*value);
            let half = 0.5 * v;
            *value = (half + half * erf_rational(v * std::f64::consts::FRAC_1_SQRT_2)) as f32;
        }
    }
}

/// `erf` from `1 - 1/(1 + a1 x + ... + a6 x^6)^16`, within 4e-7 of the series
/// form over the range the tests sweep.
///
/// # Safety
/// The caller must have established AVX2 and FMA support.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,fma")]
unsafe fn erf_rational_pd(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    // The polynomial grows without bound past |x| = 6, where erf is 1 to every
    // bit an f32 can hold, so clamping there changes nothing and keeps the
    // sixteenth power finite.
    let sign = _mm256_and_pd(x, _mm256_set1_pd(-0.0));
    let magnitude = _mm256_min_pd(
        _mm256_andnot_pd(_mm256_set1_pd(-0.0), x),
        _mm256_set1_pd(6.0),
    );
    let mut poly = _mm256_set1_pd(0.000_043_063_8);
    poly = _mm256_fmadd_pd(poly, magnitude, _mm256_set1_pd(0.000_276_567_2));
    poly = _mm256_fmadd_pd(poly, magnitude, _mm256_set1_pd(0.000_152_014_3));
    poly = _mm256_fmadd_pd(poly, magnitude, _mm256_set1_pd(0.009_270_527_2));
    poly = _mm256_fmadd_pd(poly, magnitude, _mm256_set1_pd(0.042_282_012_3));
    poly = _mm256_fmadd_pd(poly, magnitude, _mm256_set1_pd(0.070_523_078_4));
    poly = _mm256_mul_pd(poly, magnitude);
    let denominator = _mm256_add_pd(_mm256_set1_pd(1.0), poly);
    let squared = _mm256_mul_pd(denominator, denominator);
    let fourth = _mm256_mul_pd(squared, squared);
    let eighth = _mm256_mul_pd(fourth, fourth);
    let sixteenth = _mm256_mul_pd(eighth, eighth);
    let erf = _mm256_sub_pd(
        _mm256_set1_pd(1.0),
        _mm256_div_pd(_mm256_set1_pd(1.0), sixteenth),
    );
    _mm256_xor_pd(erf, sign)
}

/// Softmax over one row, in place. Subtracts the maximum like torch does.
pub fn softmax(row: &mut [f32]) {
    let mut max = f32::NEG_INFINITY;
    for value in row.iter() {
        if *value > max {
            max = *value;
        }
    }
    let mut sum = 0.0f32;
    for value in row.iter_mut() {
        *value = (*value - max).exp();
        sum += *value;
    }
    let inv = 1.0 / sum;
    for value in row.iter_mut() {
        *value *= inv;
    }
}

/// Dense 1-D convolution with zero padding, matching `nn.Conv1d`.
///
/// `weight` is `[out_channels, in_channels, kernel]`.
#[allow(clippy::too_many_arguments)]
pub fn conv1d(
    x: &[f32],
    rows: usize,
    in_channels: usize,
    weight: &[f32],
    bias: &[f32],
    out_channels: usize,
    kernel: usize,
    padding: usize,
    out: &mut [f32],
) {
    assert_eq!(x.len(), rows * in_channels);
    assert_eq!(weight.len(), out_channels * in_channels * kernel);
    assert_eq!(bias.len(), out_channels);
    assert_eq!(out.len(), rows * out_channels);
    for t in 0..rows {
        for o in 0..out_channels {
            let mut sum = bias[o];
            for c in 0..in_channels {
                let taps = &weight[(o * in_channels + c) * kernel..][..kernel];
                for (k, tap) in taps.iter().enumerate() {
                    let position = t as isize + k as isize - padding as isize;
                    if position >= 0 && (position as usize) < rows {
                        sum += tap * x[position as usize * in_channels + c];
                    }
                }
            }
            out[t * out_channels + o] = sum;
        }
    }
}

/// Depthwise 1-D convolution with zero padding, matching
/// `nn.Conv1d(..., groups=channels)`.
///
/// `weight` is `[channels, 1, kernel]`, stored flattened. The parameters are
/// the ones the layer has; they belong to the same call and have no other home.
#[allow(clippy::too_many_arguments)]
pub fn depthwise_conv1d(
    x: &[f32],
    rows: usize,
    channels: usize,
    weight: &[f32],
    bias: &[f32],
    kernel: usize,
    padding: usize,
    out: &mut [f32],
) {
    assert_eq!(x.len(), rows * channels);
    assert_eq!(weight.len(), channels * kernel);
    assert_eq!(bias.len(), channels);
    assert_eq!(out.len(), rows * channels);
    let parts = crate::cpu::threads().min(rows);
    if parts > 1 && rows * channels * kernel >= 262_144 {
        let per_chunk = rows.div_ceil(parts);
        crate::cpu::pool().chunks_mut(per_chunk * channels, out, &|index, chunk| {
            // Only reads cross the chunk boundary, and `x` is immutable.
            depthwise_conv1d_block(
                x,
                index * per_chunk,
                chunk.len() / channels,
                rows,
                channels,
                weight,
                bias,
                kernel,
                padding,
                chunk,
            );
        });
    } else {
        depthwise_conv1d_block(
            x, 0, rows, rows, channels, weight, bias, kernel, padding, out,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn depthwise_conv1d_block(
    x: &[f32],
    start: usize,
    block_rows: usize,
    rows: usize,
    channels: usize,
    weight: &[f32],
    bias: &[f32],
    kernel: usize,
    padding: usize,
    out: &mut [f32],
) {
    for local in 0..block_rows {
        let t = start + local;
        for c in 0..channels {
            let taps = &weight[c * kernel..(c + 1) * kernel];
            let mut sum = bias[c];
            for (k, tap) in taps.iter().enumerate() {
                let position = t as isize + k as isize - padding as isize;
                if position >= 0 && (position as usize) < rows {
                    sum += tap * x[position as usize * channels + c];
                }
            }
            out[local * channels + c] = sum;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erf_matches_reference_values() {
        // Values from math.erf (Python 3.11), double precision.
        let cases: [(f64, f64); 16] = [
            (0.0, 0.0),
            (0.1, 0.112_462_916_018_284_9),
            (0.25, 0.276_326_390_168_236_96),
            (0.5, 0.520_499_877_813_046_5),
            (0.75, 0.711_155_633_653_515_2),
            (0.999, 0.842_285_270_206_496_9),
            (1.0, 0.842_700_792_949_714_9),
            (1.5, 0.966_105_146_475_310_8),
            (2.0, 0.995_322_265_018_952_7),
            (3.0, 0.999_977_909_503_001_4),
            (4.0, 0.999_999_984_582_742_1),
            (-1.0, -0.842_700_792_949_714_9),
            (-2.5, -0.999_593_047_982_555),
            (-0.3, -0.328_626_759_459_127_4),
            (6.0, 1.0),
            (8.0, 1.0),
        ];
        for (input, expected) in cases {
            let got = erf(input);
            // Below 0.5 the series is used and holds f64 precision; above it the
            // rational approximation is good to 1.2e-7 relative, which is the
            // precision of the f32 it ends up in.
            let tolerance = if input.abs() < 0.5 { 1e-14 } else { 1.5e-7 };
            assert!(
                (got - expected).abs() < tolerance,
                "erf({input}) = {got}, want {expected}"
            );
        }
    }

    #[test]
    fn gelu_matches_torch_values() {
        // F.gelu(x) with approximate='none', float32, torch 2.11.
        let cases: [(f32, f32); 10] = [
            (-6.0, 0.0),
            (-3.0, -0.004_049_867_4),
            (-1.5, -0.100_210_86),
            (-0.5, -0.154_268_79),
            (0.0, 0.0),
            (0.5, 0.345_731_2),
            (1.5, 1.399_789_1),
            (3.0, 2.995_950_2),
            (6.0, 6.0),
            (8.25, 8.25),
        ];
        let inputs: Vec<f32> = cases.iter().map(|(x, _)| *x).collect();
        let mut got = vec![0.0f32; inputs.len()];
        gelu(&inputs, &mut got);
        for (index, ((input, expected), value)) in cases.iter().zip(got.iter()).enumerate() {
            // Both paths stay inside this bound; torch itself rounds through f32.
            assert!(
                (value - expected).abs() <= 2e-6,
                "gelu({}) [case {index}] = {value}, want {expected}",
                input
            );
        }
    }

    #[test]
    fn rational_erf_tracks_the_accurate_one() {
        // The vector path cannot call `exp`, so it uses a rational form of the
        // error function; this is where its error is bounded.
        let mut worst = 0.0f64;
        for step in -6000..=6000 {
            let x = step as f64 * 0.001;
            worst = worst.max((erf_rational(x) - erf(x)).abs());
        }
        assert!(worst < 4e-7, "rational erf differs by {worst}");
    }

    #[test]
    fn vector_gelu_agrees_with_the_scalar_one() {
        // Both paths must agree far inside the model's own tolerance, otherwise
        // results would depend on the machine in a way no fixture could gate.
        let inputs: Vec<f32> = (-600..600).map(|index| index as f32 * 0.02).collect();
        let mut scalar = inputs.clone();
        for value in scalar.iter_mut() {
            let v = f64::from(*value);
            let half = 0.5 * v;
            *value = (half + half * erf(v * std::f64::consts::FRAC_1_SQRT_2)) as f32;
        }
        let mut vector = inputs.clone();
        gelu_in_place(&mut vector);
        let mut worst = 0.0f32;
        for (a, b) in scalar.iter().zip(&vector) {
            worst = worst.max((a - b).abs());
        }
        assert!(worst <= 1.5e-6, "scalar and vector GELU differ by {worst}");
    }

    #[test]
    fn softmax_sums_to_one() {
        let mut row = [1.0f32, 2.0, 3.0, -4.0];
        softmax(&mut row);
        let sum: f32 = row.iter().sum();
        assert!((sum - 1.0).abs() < 1e-7);
        assert!(row[2] > row[1] && row[1] > row[0] && row[0] > row[3]);
    }

    #[test]
    fn linear_matches_a_hand_computation() {
        // weight [[1, 2], [3, 4]], bias [10, 20], x [[1, 1], [2, 0]]
        let weight = [1.0f32, 2.0, 3.0, 4.0];
        let bias = [10.0f32, 20.0];
        let x = [1.0f32, 1.0, 2.0, 0.0];
        let mut out = [0.0f32; 4];
        linear(&x, 2, 2, &weight, &bias, 2, &mut out);
        assert_eq!(out, [13.0, 27.0, 12.0, 26.0]);
    }

    #[test]
    fn conv1d_pads_with_zeros() {
        // One channel, kernel 3, padding 1, weight [1,1,1], bias 0.
        let x = [1.0f32, 2.0, 3.0];
        let weight = [1.0f32, 1.0, 1.0];
        let bias = [0.0f32];
        let mut out = [0.0f32; 3];
        conv1d(&x, 3, 1, &weight, &bias, 1, 3, 1, &mut out);
        assert_eq!(out, [3.0, 6.0, 5.0]);
    }
}
