//! Explicit SIMD helpers for real-time audio mixing and energy/peak analysis.
//! Dispatches to AVX2 on x86_64 and NEON on aarch64 at runtime, with an exact scalar fallback.

/// Computes the mean squared energy (`sum(s*s) / len`) of `samples`.
/// Returns `0.0` for empty slices.
#[inline]
pub fn energy_rms_sq(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            return unsafe { energy_rms_sq_avx2(samples) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        return unsafe { energy_rms_sq_neon(samples) };
    }
    #[allow(unreachable_code)]
    energy_rms_sq_scalar(samples)
}

#[inline]
fn energy_rms_sq_scalar(samples: &[f32]) -> f32 {
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s * s;
    }
    sum / samples.len() as f32
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn energy_rms_sq_avx2(samples: &[f32]) -> f32 {
    use std::arch::x86_64::*;
    let len = samples.len();
    let mut i = 0usize;
    let mut acc = _mm256_setzero_ps();
    unsafe {
        while i + 8 <= len {
            let v = _mm256_loadu_ps(samples.as_ptr().add(i));
            acc = _mm256_add_ps(acc, _mm256_mul_ps(v, v));
            i += 8;
        }
        let mut lanes = [0.0f32; 8];
        _mm256_storeu_ps(lanes.as_mut_ptr(), acc);
        let mut sum: f32 = lanes.iter().sum();
        while i < len {
            let s = *samples.get_unchecked(i);
            sum += s * s;
            i += 1;
        }
        sum / len as f32
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn energy_rms_sq_neon(samples: &[f32]) -> f32 {
    use std::arch::aarch64::*;
    let len = samples.len();
    let mut i = 0usize;
    let mut acc = vdupq_n_f32(0.0);
    unsafe {
        while i + 4 <= len {
            let v = vld1q_f32(samples.as_ptr().add(i));
            acc = vmlaq_f32(acc, v, v);
            i += 4;
        }
        let mut sum = vaddvq_f32(acc);
        while i < len {
            let s = *samples.get_unchecked(i);
            sum += s * s;
            i += 1;
        }
        sum / len as f32
    }
}

/// Multiplies every sample in `samples` by `gain` in-place and returns the absolute peak sample.
#[inline]
pub fn apply_gain_and_peak(samples: &mut [f32], gain: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            return unsafe { apply_gain_and_peak_avx2(samples, gain) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        return unsafe { apply_gain_and_peak_neon(samples, gain) };
    }
    #[allow(unreachable_code)]
    apply_gain_and_peak_scalar(samples, gain)
}

#[inline]
fn apply_gain_and_peak_scalar(samples: &mut [f32], gain: f32) -> f32 {
    let mut peak = 0.0f32;
    for s in samples.iter_mut() {
        let v = *s * gain;
        *s = v;
        let a = v.abs();
        if a > peak {
            peak = a;
        }
    }
    peak
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn apply_gain_and_peak_avx2(samples: &mut [f32], gain: f32) -> f32 {
    use std::arch::x86_64::*;
    let len = samples.len();
    let mut i = 0usize;
    let g = _mm256_set1_ps(gain);
    let abs_mask = _mm256_castsi256_ps(_mm256_set1_epi32(0x7FFF_FFFF));
    let mut max_v = _mm256_setzero_ps();
    unsafe {
        while i + 8 <= len {
            let ptr = samples.as_mut_ptr().add(i);
            let v = _mm256_mul_ps(_mm256_loadu_ps(ptr), g);
            _mm256_storeu_ps(ptr, v);
            max_v = _mm256_max_ps(max_v, _mm256_and_ps(v, abs_mask));
            i += 8;
        }
        let mut lanes = [0.0f32; 8];
        _mm256_storeu_ps(lanes.as_mut_ptr(), max_v);
        let mut peak = lanes.into_iter().fold(0.0f32, f32::max);
        while i < len {
            let v = *samples.get_unchecked(i) * gain;
            *samples.get_unchecked_mut(i) = v;
            let a = v.abs();
            if a > peak {
                peak = a;
            }
            i += 1;
        }
        peak
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn apply_gain_and_peak_neon(samples: &mut [f32], gain: f32) -> f32 {
    use std::arch::aarch64::*;
    let len = samples.len();
    let mut i = 0usize;
    let g = vdupq_n_f32(gain);
    let mut max_v = vdupq_n_f32(0.0);
    unsafe {
        while i + 4 <= len {
            let ptr = samples.as_mut_ptr().add(i);
            let v = vmulq_f32(vld1q_f32(ptr), g);
            vst1q_f32(ptr, v);
            max_v = vmaxq_f32(max_v, vabsq_f32(v));
            i += 4;
        }
        let mut peak = vmaxvq_f32(max_v);
        while i < len {
            let v = *samples.get_unchecked(i) * gain;
            *samples.get_unchecked_mut(i) = v;
            let a = v.abs();
            if a > peak {
                peak = a;
            }
            i += 1;
        }
        peak
    }
}

/// Adds separate planar left/right buffers into an interleaved stereo destination (`[L0, R0, L1, R1, ...]`).
#[inline]
pub fn mix_add_stereo(dst_interleaved: &mut [f32], src_l: &[f32], src_r: &[f32]) {
    let frames = (dst_interleaved.len() / 2)
        .min(src_l.len())
        .min(src_r.len());
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            unsafe { mix_add_stereo_avx2(dst_interleaved, src_l, src_r, frames) };
            return;
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        unsafe { mix_add_stereo_neon(dst_interleaved, src_l, src_r, frames) };
        return;
    }
    #[allow(unreachable_code)]
    mix_add_stereo_scalar(dst_interleaved, src_l, src_r, frames);
}

#[inline]
fn mix_add_stereo_scalar(dst_interleaved: &mut [f32], src_l: &[f32], src_r: &[f32], frames: usize) {
    for i in 0..frames {
        dst_interleaved[i * 2] += src_l[i];
        dst_interleaved[i * 2 + 1] += src_r[i];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mix_add_stereo_avx2(
    dst_interleaved: &mut [f32],
    src_l: &[f32],
    src_r: &[f32],
    frames: usize,
) {
    use std::arch::x86_64::*;
    let mut i = 0usize;
    unsafe {
        while i + 4 <= frames {
            let l = _mm_loadu_ps(src_l.as_ptr().add(i));
            let r = _mm_loadu_ps(src_r.as_ptr().add(i));
            let lr_lo = _mm_unpacklo_ps(l, r);
            let lr_hi = _mm_unpackhi_ps(l, r);
            let lr = _mm256_insertf128_ps::<1>(_mm256_castps128_ps256(lr_lo), lr_hi);
            let dst_ptr = dst_interleaved.as_mut_ptr().add(i * 2);
            let d = _mm256_loadu_ps(dst_ptr);
            _mm256_storeu_ps(dst_ptr, _mm256_add_ps(d, lr));
            i += 4;
        }
    }
    while i < frames {
        dst_interleaved[i * 2] += src_l[i];
        dst_interleaved[i * 2 + 1] += src_r[i];
        i += 1;
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn mix_add_stereo_neon(
    dst_interleaved: &mut [f32],
    src_l: &[f32],
    src_r: &[f32],
    frames: usize,
) {
    use std::arch::aarch64::*;
    let mut i = 0usize;
    unsafe {
        while i + 4 <= frames {
            let l = vld1q_f32(src_l.as_ptr().add(i));
            let r = vld1q_f32(src_r.as_ptr().add(i));
            let dst_ptr = dst_interleaved.as_mut_ptr().add(i * 2);
            let mut d = vld2q_f32(dst_ptr);
            d.0 = vaddq_f32(d.0, l);
            d.1 = vaddq_f32(d.1, r);
            vst2q_f32(dst_ptr, d);
            i += 4;
        }
    }
    while i < frames {
        dst_interleaved[i * 2] += src_l[i];
        dst_interleaved[i * 2 + 1] += src_r[i];
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_rms_sq_matches_scalar() {
        let data: Vec<f32> = (0..131).map(|i| ((i as f32) * 0.13).sin() * 0.7).collect();
        let got = energy_rms_sq(&data);
        let expected = energy_rms_sq_scalar(&data);
        assert!((got - expected).abs() < 1e-5, "got={got} expected={expected}");
        assert_eq!(energy_rms_sq(&[]), 0.0);
    }

    #[test]
    fn apply_gain_and_peak_matches_scalar() {
        let base: Vec<f32> = (0..99).map(|i| ((i as f32) * 0.21).cos()).collect();
        let mut a = base.clone();
        let mut b = base;
        let peak_a = apply_gain_and_peak(&mut a, 0.45);
        let peak_b = apply_gain_and_peak_scalar(&mut b, 0.45);
        assert!((peak_a - peak_b).abs() < 1e-5);
        for (x, y) in a.iter().zip(b.iter()) {
            assert!((x - y).abs() < 1e-5);
        }
    }

    #[test]
    fn mix_add_stereo_matches_scalar() {
        let src_l: Vec<f32> = (0..75).map(|i| (i as f32) * 0.01).collect();
        let src_r: Vec<f32> = (0..75).map(|i| -((i as f32) * 0.02)).collect();
        let mut a = vec![0.25f32; 150];
        let mut b = a.clone();
        mix_add_stereo(&mut a, &src_l, &src_r);
        mix_add_stereo_scalar(&mut b, &src_l, &src_r, 75);
        for (x, y) in a.iter().zip(b.iter()) {
            assert!((x - y).abs() < 1e-5);
        }
    }
}
