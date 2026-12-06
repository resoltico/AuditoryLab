//! Analytic amplitude envelopes on bounded, overlapping FFT windows.
use super::{
    Complex, EnvelopeBand, MINIMUM_RELATIVE_SPECTRAL_POWER, RealFftPlanner, Welch, usize_f64,
};
use realfft::ComplexToReal;
use std::sync::Arc;

pub(super) struct AnalyticEnvelope {
    inverse: Arc<dyn ComplexToReal<f64>>,
    bins: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    quadrature: Vec<f64>,
    low: Vec<f64>,
    low_quadrature: Vec<f64>,
}
impl AnalyticEnvelope {
    pub(super) fn new(n: usize) -> Self {
        let inverse = RealFftPlanner::new().plan_fft_inverse(n);
        Self {
            bins: inverse.make_input_vec(),
            scratch: inverse.make_scratch_vec(),
            quadrature: inverse.make_output_vec(),
            low: inverse.make_output_vec(),
            low_quadrature: inverse.make_output_vec(),
            inverse,
        }
    }
    pub(super) fn measure(&mut self, audio: &mut Welch, envelopes: &mut [Welch]) {
        let n = audio.window.len();
        // The tone spectrum already apodizes the same ordered samples with a
        // periodic Hann window. Reuse it to avoid a discontinuous FFT boundary.
        let reference = spectral_power(&audio.output, EnvelopeBand::Whole, audio.resolution());
        // Remove the Hann-weighted DC estimate before envelope analysis. The
        // periodic Hann's only nonzero DFT coefficients are N/2 at DC and −N/4
        // at ±1. Level/PSD statistics already retain the original DC energy.
        let dc = 2.0 * audio.output[0].re / usize_f64(n);
        audio.output[0] = Complex::new(0.0, 0.0);
        audio.output[1].re += dc * usize_f64(n) / 4.0;
        let total = spectral_power(&audio.output, EnvelopeBand::Whole, audio.resolution());
        if total <= reference * MINIMUM_RELATIVE_SPECTRAL_POWER || reference == 0.0 {
            return;
        }
        let low_energy = spectral_power(&audio.output, EnvelopeBand::Below100, audio.resolution());
        self.transform(&audio.output, audio.resolution(), true, false);
        inverse(
            &self.inverse,
            &mut self.bins,
            &mut self.quadrature,
            &mut self.scratch,
        );
        self.transform(&audio.output, audio.resolution(), false, true);
        inverse(
            &self.inverse,
            &mut self.bins,
            &mut self.low,
            &mut self.scratch,
        );
        self.transform(&audio.output, audio.resolution(), true, true);
        inverse(
            &self.inverse,
            &mut self.bins,
            &mut self.low_quadrature,
            &mut self.scratch,
        );
        let energy = [total, low_energy, (total - low_energy).max(0.0)];
        for ((index, envelope), band) in envelopes.iter_mut().enumerate().zip(EnvelopeBand::ALL) {
            // Do not interpret filter leakage or numerical noise as a separate band.
            if energy[index] <= reference * MINIMUM_RELATIVE_SPECTRAL_POWER {
                continue;
            }
            // Keep the central 75% of each FFT window. The filter uses a
            // 3 ms halo on either side of each retained envelope sample.
            decimate(
                audio.rate_integer(),
                n / 8..n - n / 8,
                |i| {
                    let scale = usize_f64(n) * audio.window[i];
                    let x = audio.buffer[(i + audio.position) % n] - dc;
                    let q = self.quadrature[i] / scale;
                    let low = self.low[i] / scale;
                    let low_q = self.low_quadrature[i] / scale;
                    match band {
                        EnvelopeBand::Whole => x.hypot(q),
                        EnvelopeBand::Below100 => low.hypot(low_q),
                        EnvelopeBand::Above100 => (x - low).hypot(q - low_q),
                    }
                },
                |amplitude| {
                    envelope.push(amplitude);
                },
            );
            envelope.close_segment();
        }
    }
    fn transform(&mut self, source: &[Complex<f64>], resolution: f64, hilbert: bool, low: bool) {
        let last = source.len() - 1;
        for (bin, (target, value)) in self.bins.iter_mut().zip(source).enumerate() {
            *target = if (low && !EnvelopeBand::Below100.includes(usize_f64(bin) * resolution))
                || (hilbert && (bin == 0 || bin == last))
            {
                Complex::new(0.0, 0.0)
            } else if hilbert {
                Complex::new(value.im, -value.re)
            } else {
                *value
            };
        }
    }
}
pub(super) const ENVELOPE_RATE: usize = 1000;

// Sample the envelope at exact millisecond centers with a quintic B-spline
// low-pass kernel (six convolved 1 ms boxes). Each source sample contributes
// to just six output centers. Normalizing each center preserves the DC gain
// even when the number of source samples per millisecond varies.
fn decimate(
    rate: usize,
    retained: std::ops::Range<usize>,
    mut amplitude: impl FnMut(usize) -> f64,
    mut emit: impl FnMut(f64),
) {
    // When the FFT margin cannot hold a 3 ms halo, the entire retained
    // duration is under 18 ms and no rate through 100 Hz can be resolved.
    if retained.start * ENVELOPE_RATE / 3 < rate {
        return;
    }
    let centers = retained.len() * ENVELOPE_RATE / rate;
    let mut tick = retained.start * ENVELOPE_RATE - 2 * rate;
    let mut frame = tick.div_ceil(ENVELOPE_RATE);
    let mut weighted = [0.0; 6];
    let mut weights = [0.0; 6];
    let period = usize_f64(rate);
    for interval in 0..centers + 5 {
        let next = tick + rate;
        while frame * ENVELOPE_RATE < next {
            let phase = usize_f64(frame * ENVELOPE_RATE - tick) / period;
            let sample = amplitude(frame);
            for (i, weight) in quintic_weights(phase).into_iter().enumerate() {
                weighted[i] += weight * sample;
                weights[i] += weight;
            }
            frame += 1;
        }
        // Starting two intervals before the retained window supplies the
        // complete support of the first center, 1 ms into that window.
        if interval >= 5 {
            emit(weighted[0] / weights[0]);
        }
        weighted.rotate_left(1);
        weights.rotate_left(1);
        weighted[5] = 0.0;
        weights[5] = 0.0;
        tick = next;
    }
}

// Truncated-power form of the centered quintic B-spline. The common
// normalization factor of 5! cancels in decimate's normalization.
fn quintic_weights(phase: f64) -> [f64; 6] {
    let complement = 1.0 - phase;
    let left = complement.powi(5);
    let right = phase.powi(5);
    let next_left = (1.0 + complement).powi(5);
    let next_right = (1.0 + phase).powi(5);
    [
        left,
        next_left - 6.0 * left,
        (2.0 + complement).powi(5) - 6.0 * next_left + 15.0 * left,
        (2.0 + phase).powi(5) - 6.0 * next_right + 15.0 * right,
        next_right - 6.0 * right,
        right,
    ]
}

// Unnormalized one-sided Parseval power; common normalization cancels in ratios.
fn spectral_power(spectrum: &[Complex<f64>], band: EnvelopeBand, resolution: f64) -> f64 {
    let last = spectrum.len() - 1;
    spectrum
        .iter()
        .enumerate()
        .filter(|(bin, _)| band.includes(usize_f64(*bin) * resolution))
        .map(|(bin, value)| value.norm_sqr() * if bin == 0 || bin == last { 1.0 } else { 2.0 })
        .sum()
}
fn inverse(
    plan: &Arc<dyn ComplexToReal<f64>>,
    bins: &mut [Complex<f64>],
    output: &mut [f64],
    scratch: &mut [Complex<f64>],
) {
    if plan.process_with_scratch(bins, output, scratch).is_err() {
        unreachable!("inverse FFT buffers created by their plan");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measurement::accumulate::MIN_ENVELOPE_RELATIVE_POWER;

    // Measure the production filter with both phases of a unit-amplitude
    // complex tone. This captures the gain at every fractional output phase.
    fn power(rate: usize, hz: f64, centers: usize) -> Vec<f64> {
        let start = rate / 100;
        let range = start..start + (rate * centers).div_ceil(1000);
        let radians_per_sample = std::f64::consts::TAU * hz / usize_f64(rate);
        let mut real = Vec::new();
        let mut imaginary = Vec::new();
        decimate(
            rate,
            range.clone(),
            |frame| (radians_per_sample * usize_f64(frame)).cos(),
            |value| real.push(value),
        );
        decimate(
            rate,
            range,
            |frame| (radians_per_sample * usize_f64(frame)).sin(),
            |value| imaginary.push(value),
        );
        assert_eq!(real.len(), centers);
        assert_eq!(imaginary.len(), centers);
        real.into_iter()
            .zip(imaginary)
            .map(|(real, imaginary)| real * real + imaginary * imaginary)
            .collect()
    }

    #[test]
    fn envelope_decimation_rejects_fold_bands_below_the_detection_floor() {
        for (rate, frequencies, centers) in [
            (1800, [900.0, 900.0, 900.0], 5),
            (2329, [900.0, 1000.0, 1100.0], 1000),
            (8000, [900.0, 2100.0, 3900.0], 1),
            (44_100, [1100.0, 1900.0, 22_050.0], 10),
            (48_000, [900.0, 2900.0, 23_940.0], 1),
            (96_000, [900.0, 9960.0, 48_000.0], 1),
            (768_000, [900.0, 10_100.0, 384_000.0], 1),
        ] {
            for hz in frequencies {
                for gain in power(rate, hz, centers) {
                    assert!(gain < MIN_ENVELOPE_RELATIVE_POWER, "{rate}/{hz}: {gain}");
                }
            }
        }
    }

    #[test]
    fn envelope_decimation_preserves_dc_and_keeps_passband_loss_within_one_db() {
        for (rate, centers) in [(1000, 1), (1001, 1000), (44_100, 10), (768_000, 1)] {
            assert!(
                power(rate, 0.0, centers)
                    .iter()
                    .all(|gain| (gain - 1.0).abs() < f64::EPSILON)
            );
            for hz in [5.0, 40.0, 100.0] {
                for gain in power(rate, hz, centers) {
                    assert!(gain >= 10_f64.powf(-0.1), "{rate}/{hz}: {gain}");
                }
            }
        }
    }
}
