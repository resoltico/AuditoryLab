//! Analytic amplitude envelopes on bounded, overlapping FFT windows.
use super::{
    Complex, EnvelopeBand, MINIMUM_RELATIVE_SPECTRAL_POWER, MeasurementError, Welch, usize_f64,
};
use rustfft::{Fft, FftPlanner};
use std::{f64::consts::TAU, ops::Range};

pub(super) const ENVELOPE_RATE: usize = 1000;

// Keep the interpolated magnitude grid at least 32 times the analytic
// bandwidth; the old source grid could fold even the third beat harmonic.
const MAGNITUDE_SAMPLES_PER_BANDWIDTH: usize = 32;
// Bound the optional B-spline coefficient cache to 768 KiB. The
// reduced clock makes recurrent integer and fractional phases reusable.
const MAX_CACHED_WEIGHTS: usize = 16_384;
// Leave a wide margin to the 0.1% envelope amplitude scale implied by
// the detection floor. The full band is used if the measured level is too
// low to bound the omitted contribution by this fraction.
const MAX_RELATIVE_TAIL_AMPLITUDE: f64 = 0.00003;
const EDGE_TAIL_SEARCH_RELATIVE_POWER: f64 = 1e-12;
const NYQUIST_EDGE_BINS: usize = 9;
const UNRESOLVED_NYQUIST_BINS: usize = 3;
const MIN_NYQUIST_EDGE_POWER: f64 = 0.0001;
const NYQUIST_BACKGROUND_BINS: usize = 64;
const MIN_NYQUIST_EDGE_PROMINENCE: f64 = 16.0;
const UNRESOLVED_DOMINANT_NYQUIST_BINS: usize = 4;
// Overlapping lobes can distribute material boundary energy across bins
// without making any one bin dominate. Use the share of the concentrated
// edge neighborhood in addition to the peak tests.
const MIN_NYQUIST_OVERLAP_POWER_SHARE: f64 = 0.045;
// A nearby component can have material power even when the strongest
// edge bin is farther in. Do not treat weak sidebands or the skirt of
// the edge neighborhood's dominant peak as a separate restriction.
const MIN_CLOSE_NYQUIST_POWER_RATIO: f64 = 0.125;

// A material lobe can be cut at the 100 Hz split or meet its signed
// image at Nyquist. Search inward for a quiet cut, with a bounded loss
// of frequency coverage. Three bins cover the Hann lobe and grid offset.
const CUT_GUARD_BINS: usize = 3;
const MAX_INWARD_BINS: usize = 32;
const MAX_CUT_POWER_FRACTION: f64 = 1e-6;
// Broadly distributed energy near the split is ordinary band content.
// Look for a concentration on either side as well as material power
// on both sides before assuming a lobe may have been cut.
const MIN_SPLIT_CONCENTRATION: f64 = 0.125;
// A centered Hann lobe has the exact stencil [-0.5, 1, -0.5].
// The tolerance is for numerical or source quantization residue.
const CENTERED_LOBE_RESIDUAL_POWER: f64 = 1e-8;

#[derive(Clone, Copy)]
pub(super) enum WindowCoverage {
    Full,
    Narrowed,
    Unresolved,
}

#[derive(Clone, Copy)]
enum Side {
    Low,
    High,
}

pub(super) struct AnalyticEnvelope {
    planner: FftPlanner<f32>,
    samples: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    coefficients: Vec<Complex<f32>>,
    centers: Vec<[f64; 2]>,
    weights: Vec<[f64; 6]>,
    edge_taper: Vec<f64>,
}

impl AnalyticEnvelope {
    pub(super) fn new() -> Self {
        Self {
            planner: FftPlanner::new(),
            samples: Vec::new(),
            scratch: Vec::new(),
            coefficients: Vec::new(),
            centers: Vec::new(),
            weights: Vec::new(),
            edge_taper: Vec::new(),
        }
    }

    pub(super) fn measure(
        &mut self,
        audio: &mut Welch,
        envelopes: &mut [Welch],
        cancel: &impl Fn() -> bool,
    ) -> Result<[WindowCoverage; 3], MeasurementError> {
        check_cancel(cancel)?;
        let mut coverage = [WindowCoverage::Full; 3];
        // Reuse the periodic Hann spectrum. Removing its weighted DC estimate
        // changes only DC and the first bin. Level and PSD retain the DC energy.
        let mut reference = spectral_power(&audio.output, EnvelopeBand::Whole, audio.resolution());
        if reference == 0.0 {
            return Ok(coverage);
        }
        remove_hann_dc(&mut audio.output);
        let resolution = audio.resolution();
        let end = audio.output.len();
        let low_end = (1..end)
            .find(|bin| !EnvelopeBand::Below100.includes(usize_f64(*bin) * resolution))
            .unwrap_or(end);
        let hann = EnvelopeSpectrum::new(&audio.output, reference, resolution, low_end);
        if hann.total <= hann.floor {
            return Ok(coverage);
        }

        let (edge, unresolved_edge) = nyquist_policy(&audio.output, hann.total);
        let mut spectrum = hann;
        let mut kaiser = false;
        let mut previous = None;
        // The lower split has no interaction with the source Nyquist image.
        // Qualify and reconstruct it from Hann before changing the spectrum.
        let order = if edge { [1, 0, 2] } else { [0, 1, 2] };
        for index in order {
            let band = EnvelopeBand::ALL[index];
            if edge && band == EnvelopeBand::Whole {
                check_cancel(cancel)?;
                reference = self.measure_edge_spectrum(audio);
                spectrum = EnvelopeSpectrum::new(&audio.output, reference, resolution, low_end);
                kaiser = true;
                previous = None;
            } else if kaiser && spectrum.kaiser_crosses_split(&audio.output, low_end) {
                // A Kaiser lobe can cross 100 Hz even when the Hann support
                // is contained. Restore and use the same spectrum for the
                // split decision, the cut, and the reconstructed envelope.
                check_cancel(cancel)?;
                audio.fill_window_input(0.0);
                audio.transform_input();
                remove_hann_dc(&mut audio.output);
                spectrum = hann;
                kaiser = false;
                previous = None;
            }

            let (nominal, power, opposite_power, split) = match band {
                EnvelopeBand::Whole => (1..end, spectrum.total, 0.0, None),
                EnvelopeBand::Below100 => {
                    (1..low_end, spectrum.low, spectrum.high, Some(Side::High))
                }
                EnvelopeBand::Above100 => {
                    (low_end..end, spectrum.high, spectrum.low, Some(Side::Low))
                }
            };
            if power <= spectrum.floor || nominal.is_empty() {
                continue;
            }
            let Some(retained) = resolved_band(
                &audio.output,
                nominal.clone(),
                power,
                spectrum.floor,
                unresolved_edge && band != EnvelopeBand::Below100,
                split.filter(|_| !kaiser),
                opposite_power,
            ) else {
                coverage[index] = WindowCoverage::Unresolved;
                continue;
            };
            let narrowed = retained != nominal;
            previous = Some(self.measure_band(
                audio,
                &mut envelopes[index],
                retained,
                kaiser,
                previous.as_ref(),
                cancel,
            )?);
            if self.centers.is_empty() {
                coverage[index] = WindowCoverage::Unresolved;
            } else if narrowed {
                coverage[index] = WindowCoverage::Narrowed;
            }
        }
        Ok(coverage)
    }

    fn measure_edge_spectrum(&mut self, audio: &mut Welch) -> f64 {
        let n = audio.window.len();
        if self.edge_taper.len() != n {
            let peak = kaiser_edge(0.5);
            self.edge_taper = (0..n)
                .map(|i| kaiser_edge(usize_f64(i) / usize_f64(n)) / peak)
                .collect();
        }
        let samples = audio.buffer[audio.position..]
            .iter()
            .chain(&audio.buffer[..audio.position]);
        let (weighted_sum, power) = samples.clone().zip(&self.edge_taper).fold(
            (0.0, 0.0),
            |(sum, power), (sample, taper)| {
                let weighted = sample * taper;
                (sum + weighted, power + weighted * weighted)
            },
        );
        let dc = weighted_sum / self.edge_taper.iter().sum::<f64>();
        for ((target, sample), taper) in audio.input.iter_mut().zip(samples).zip(&self.edge_taper) {
            *target = (sample - dc) * taper;
        }
        audio.transform_input();
        audio.output[0] = Complex::default();
        power * usize_f64(n)
    }

    fn measure_band(
        &mut self,
        audio: &Welch,
        envelope: &mut Welch,
        band: Range<usize>,
        edge: bool,
        previous: Option<&Range<usize>>,
        cancel: &impl Fn() -> bool,
    ) -> Result<Range<usize>, MeasurementError> {
        let (compact, discarded) = compact_band(&audio.output, band.clone());
        if previous != Some(&compact) {
            self.interpolate_band(audio, compact.clone(), edge, cancel)?;
        }
        let mut used = compact.clone();
        if discarded > 0.0 && compact != band {
            let n = audio.window.len();
            let left_halo = (n / 8).saturating_sub((3 * audio.rate_integer()).div_ceil(1000));
            let taper = if edge {
                self.edge_taper[left_halo]
            } else {
                audio.window[left_halo]
            };
            // Parseval bounds the omitted complex signal's RMS. The
            // magnitude map is 1-Lipschitz. Allow a factor of two for
            // restricting the average to the center and normalizing the FIR.
            let maximum_error = (4.0 * discarded.sqrt() / usize_f64(n)) / taper;
            let mean = self
                .centers
                .iter()
                .map(|[weighted, weight]| weighted / weight)
                .sum::<f64>()
                / usize_f64(self.centers.len());
            if !maximum_error.is_finite()
                || mean.is_nan()
                || maximum_error > MAX_RELATIVE_TAIL_AMPLITUDE * mean
            {
                self.interpolate_band(audio, band.clone(), edge, cancel)?;
                used = band;
            }
        }
        check_cancel(cancel)?;
        for &[weighted, weight] in &self.centers {
            envelope.push(weighted / weight);
        }
        envelope.close_segment();
        Ok(used)
    }

    fn interpolate_band(
        &mut self,
        audio: &Welch,
        band: Range<usize>,
        edge: bool,
        cancel: &impl Fn() -> bool,
    ) -> Result<(), MeasurementError> {
        check_cancel(cancel)?;
        let n = audio.window.len();
        let len = band.len().next_power_of_two();
        let rate = audio.rate_integer();
        let minimum_grid = (2 * ENVELOPE_RATE * n).div_ceil(rate);
        let quantum = len.max(8);
        let interpolated_len = (band.len() * MAGNITUDE_SAMPLES_PER_BANDWIDTH)
            .max(minimum_grid)
            .div_ceil(quantum)
            * quantum;
        self.centers.clear();
        let phases = interpolated_len / len;
        let Some(grid) = EnvelopeGrid::new(
            rate * interpolated_len,
            ENVELOPE_RATE * n,
            interpolated_len / 8..interpolated_len - interpolated_len / 8,
            phases,
        ) else {
            return Ok(());
        };
        self.weights.clear();
        if grid.millisecond <= MAX_CACHED_WEIGHTS {
            self.weights.extend(
                (0..grid.millisecond)
                    .map(|tick| quintic_weights(usize_f64(tick) / usize_f64(grid.millisecond))),
            );
        }
        self.centers.resize(grid.centers, [0.0; 2]);
        let inverse = self.planner.plan_fft_inverse(len);
        self.samples.resize(len, Complex::default());
        let inplace_scratch = inverse.get_inplace_scratch_len();
        let outofplace_scratch = len + inverse.get_outofplace_scratch_len();
        // Reuse scratch as the output when doing so fits the existing budget.
        // This lets the envelope read the inverse without a copy back.
        let out_of_place = outofplace_scratch <= inplace_scratch;
        self.scratch
            .resize(inplace_scratch.min(outofplace_scratch), Complex::default());
        let stride = n / len;
        let source = &audio.output[band.clone()];
        // The inverse uses a unit-scale band, so both very quiet and
        // full-range decoded samples use the same f32 headroom.
        let peak = peak_power(source).sqrt();
        self.coefficients.clear();
        self.coefficients
            .extend(source.iter().map(|value| narrow(value / peak)));
        if band.end == n / 2 + 1 {
            // DC was removed. Nyquist has no negative-frequency counterpart to double.
            self.coefficients[band.len() - 1] *= 0.5;
        }
        let scale = 0.5 * usize_f64(n) / peak;
        // A frequency shift shared by every component only rotates the
        // analytic signal. Pack the band at bin zero before the inverse.
        // Shift its sampling phase in frequency and process one residue class
        // at a time, as in one large zero-padded inverse without the large buffer.
        for phase in 0..phases {
            check_cancel(cancel)?;
            let angle = TAU * usize_f64(phase) / usize_f64(interpolated_len);
            let step = Complex::from_polar(1.0, angle);
            let samples = &mut self.samples[..band.len()];
            if phase == 0 {
                samples.copy_from_slice(&self.coefficients);
            } else {
                rotate_bins(&self.coefficients, samples, step);
            }
            self.samples[band.len()..].fill(Complex::default());
            let output = inverse_output(
                inverse.as_ref(),
                &mut self.samples,
                &mut self.scratch,
                out_of_place,
            );
            let offset = phase * n;
            let fraction = usize_f64(offset % interpolated_len) / usize_f64(interpolated_len);
            let base = offset / interpolated_len;
            grid.accumulate_phase(
                phase,
                |index| {
                    let i = index * stride;
                    let taper = if edge {
                        let j = i + base;
                        self.edge_taper[j]
                            + fraction * (self.edge_taper[j + 1] - self.edge_taper[j])
                    } else {
                        let cos = 1.0 - 2.0 * audio.window[i];
                        let sin = 2.0 * audio.window[(i + n / 4) & (n - 1)] - 1.0;
                        (1.0 - (cos * step.re - sin * step.im)) * 0.5
                    };
                    // The inverse is unnormalized, and interior analytic
                    // bins have twice the real spectrum's amplitude.
                    // The normalized coefficients bound the inverse
                    // and its squared magnitude within f32 range.
                    f64::from(output[index].norm_sqr().sqrt()) / (scale * taper)
                },
                &self.weights,
                &mut self.centers,
            );
        }
        Ok(())
    }
}

fn check_cancel(cancel: &impl Fn() -> bool) -> Result<(), MeasurementError> {
    if cancel() {
        Err(MeasurementError::Cancelled)
    } else {
        Ok(())
    }
}

fn inverse_output<'a>(
    inverse: &dyn Fft<f32>,
    samples: &'a mut [Complex<f32>],
    workspace: &'a mut [Complex<f32>],
    out_of_place: bool,
) -> &'a [Complex<f32>] {
    if out_of_place {
        let (output, scratch) = workspace.split_at_mut(samples.len());
        inverse.process_outofplace_with_scratch(samples, output, scratch);
        output
    } else {
        inverse.process_with_scratch(samples, workspace);
        samples
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "inverse FFT uses bounded f32 coefficients"
)]
fn narrow(value: Complex<f64>) -> Complex<f32> {
    Complex::new(value.re as f32, value.im as f32)
}

// Reset the short f32 recurrences from a double-precision phase to keep
// their rounding error from accumulating across a full spectrum.
fn rotate_bins(source: &[Complex<f32>], target: &mut [Complex<f32>], step: Complex<f64>) {
    const BLOCK: usize = 32;
    let square = step * step;
    let fourth = square * square;
    let increment = narrow(fourth);
    let stride = fourth.powu(8);
    let mut origin = Complex::new(1.0, 0.0);
    for (from, to) in source.chunks(BLOCK).zip(target.chunks_mut(BLOCK)) {
        let mut phases = [
            origin,
            origin * step,
            origin * square,
            origin * square * step,
        ]
        .map(narrow);
        let (source, source_tail) = from.as_chunks::<4>();
        let (target, target_tail) = to.as_chunks_mut::<4>();
        for (from, to) in source.iter().zip(target) {
            for ((target, coefficient), phase) in to.iter_mut().zip(from).zip(&mut phases) {
                *target = *coefficient * *phase;
                *phase *= increment;
            }
        }
        for ((target, coefficient), phase) in target_tail.iter_mut().zip(source_tail).zip(phases) {
            *target = *coefficient * phase;
        }
        origin *= stride;
    }
}

fn remove_hann_dc(output: &mut [Complex<f64>]) {
    let dc = output[0].re;
    output[0] = Complex::default();
    output[1].re += dc / 2.0;
}

#[derive(Clone, Copy)]
struct EnvelopeSpectrum {
    total: f64,
    low: f64,
    high: f64,
    floor: f64,
}

impl EnvelopeSpectrum {
    fn new(output: &[Complex<f64>], reference: f64, resolution: f64, split: usize) -> Self {
        let total = spectral_power(output, EnvelopeBand::Whole, resolution);
        let low = range_power(output, 1..split);
        Self {
            total,
            low,
            high: (total - low).max(0.0),
            floor: reference * MINIMUM_RELATIVE_SPECTRAL_POWER,
        }
    }

    fn kaiser_crosses_split(self, output: &[Complex<f64>], split: usize) -> bool {
        if self.high <= self.floor {
            return false;
        }
        let low = range_power(output, boundary_bins(&(1..split), Side::High));
        let high = range_power(output, boundary_bins(&(split..output.len()), Side::Low));
        crosses_split(high, low, self.high, self.low)
    }
}

fn resolved_band(
    spectrum: &[Complex<f64>],
    nominal: Range<usize>,
    mut power: f64,
    floor: f64,
    unresolved_edge: bool,
    split_side: Option<Side>,
    opposite_power: f64,
) -> Option<Range<usize>> {
    let mut retained = nominal.clone();
    if unresolved_edge {
        (retained, power) = quiet_cut(spectrum, retained, power, floor, Side::High)?;
    }
    if let Some(side) = split_side
        && split_crossing(spectrum, &retained, side, power, opposite_power)
    {
        (retained, power) = quiet_cut(spectrum, retained, power, floor, side)?;
    }
    // A cut must still be quiet relative to the final power after both ends are resolved.
    let limit = power * MAX_CUT_POWER_FRACTION;
    if (retained.start != nominal.start && cut_power(spectrum, retained.start) > limit)
        || (retained.end != nominal.end && cut_power(spectrum, retained.end) > limit)
    {
        return None;
    }
    Some(retained)
}

// A broadband window can have a large bin at the band edge without a
// concentrated carrier there. Compare against the nearby background
// before applying the signed-image guard or changing the taper.
fn nyquist_policy(spectrum: &[Complex<f64>], total: f64) -> (bool, bool) {
    let end = spectrum.len();
    let edge_start = end - NYQUIST_EDGE_BINS;
    let strongest = peak_power(&spectrum[edge_start..]);
    let background = &spectrum[edge_start - NYQUIST_BACKGROUND_BINS..edge_start];
    let mean = background.iter().map(Complex::norm_sqr).sum::<f64>() / usize_f64(background.len());
    let material = total * MIN_NYQUIST_EDGE_POWER;
    if strongest < material || strongest < mean * MIN_NYQUIST_EDGE_PROMINENCE {
        return (false, false);
    }

    let closest = peak_power(&spectrum[end - 1 - UNRESOLVED_NYQUIST_BINS..]);
    // A peak one bin farther out can overlap and partly cancel a
    // closer component. Count the extra bin only for dominant power.
    let dominant_close =
        peak_power(&spectrum[end - 1 - UNRESOLVED_DOMINANT_NYQUIST_BINS..]) == strongest;
    let near = end - 1 - UNRESOLVED_NYQUIST_BINS..end;
    let overlap_power = range_power(spectrum, near);
    let unresolved = dominant_close
        || overlap_power
            >= range_power(spectrum, edge_start..end) * MIN_NYQUIST_OVERLAP_POWER_SHARE
        || (closest >= material && closest >= strongest * MIN_CLOSE_NYQUIST_POWER_RATIO);
    (!unresolved, unresolved)
}

fn peak_power(bins: &[Complex<f64>]) -> f64 {
    bins.iter().map(Complex::norm_sqr).fold(0.0, f64::max)
}

fn split_crossing(
    spectrum: &[Complex<f64>],
    band: &Range<usize>,
    side: Side,
    power: f64,
    opposite_power: f64,
) -> bool {
    let own_near = split_boundary_power(spectrum, band, side);
    if own_near <= power * MAX_CUT_POWER_FRACTION {
        return false;
    }
    let (other, side) = match side {
        Side::Low => (1..band.start, Side::High),
        Side::High => (band.end..spectrum.len(), Side::Low),
    };
    let other_near = split_boundary_power(spectrum, &other, side);
    crosses_split(own_near, other_near, power, opposite_power)
}

fn crosses_split(own_near: f64, other_near: f64, power: f64, opposite_power: f64) -> bool {
    own_near > power * MAX_CUT_POWER_FRACTION
        && other_near > power * MAX_CUT_POWER_FRACTION
        && (own_near >= power * MIN_SPLIT_CONCENTRATION
            || other_near >= opposite_power * MIN_SPLIT_CONCENTRATION)
}

fn split_boundary_power(spectrum: &[Complex<f64>], band: &Range<usize>, side: Side) -> f64 {
    boundary_bins(band, side)
        .filter(|&bin| {
            !(bin.saturating_sub(1)..=bin + 1).any(|peak| {
                if peak <= band.start || peak + 1 >= band.end {
                    return false;
                }
                let half = spectrum[peak] * 0.5;
                let limit = spectrum[peak].norm_sqr() * CENTERED_LOBE_RESIDUAL_POWER;
                (spectrum[peak - 1] + half).norm_sqr() <= limit
                    && (spectrum[peak + 1] + half).norm_sqr() <= limit
            })
        })
        .map(|bin| range_power(spectrum, bin..bin + 1))
        .sum()
}

fn range_power(spectrum: &[Complex<f64>], bins: Range<usize>) -> f64 {
    let last = spectrum.len() - 1;
    bins.map(|bin| spectrum[bin].norm_sqr() * if bin == 0 || bin == last { 1.0 } else { 2.0 })
        .sum()
}

fn boundary_bins(bins: &Range<usize>, side: Side) -> Range<usize> {
    match side {
        Side::Low => bins.start..(bins.start + CUT_GUARD_BINS).min(bins.end),
        Side::High => bins.end.saturating_sub(CUT_GUARD_BINS).max(bins.start)..bins.end,
    }
}

fn cut_power(spectrum: &[Complex<f64>], cut: usize) -> f64 {
    range_power(
        spectrum,
        cut.saturating_sub(CUT_GUARD_BINS)..(cut + CUT_GUARD_BINS).min(spectrum.len()),
    )
}

fn quiet_cut(
    spectrum: &[Complex<f64>],
    mut bins: Range<usize>,
    mut power: f64,
    floor: f64,
    side: Side,
) -> Option<(Range<usize>, f64)> {
    for _ in 0..MAX_INWARD_BINS {
        if bins.is_empty() {
            break;
        }
        let (removed, cut) = match side {
            Side::Low => {
                let old = bins.start;
                bins.start += 1;
                (old, bins.start)
            }
            Side::High => {
                bins.end -= 1;
                (bins.end, bins.end)
            }
        };
        power -= range_power(spectrum, removed..removed + 1);
        if power <= floor {
            break;
        }
        if cut_power(spectrum, cut) <= power * MAX_CUT_POWER_FRACTION {
            return Some((bins, power));
        }
    }
    None
}

// Periodic Kaiser taper numerator with beta 8, evaluated by the I0 series.
fn kaiser_edge(fraction: f64) -> f64 {
    let x = 2.0 * fraction - 1.0;
    let argument = 16.0 * (1.0 - x * x);
    let mut term = 1.0;
    let mut sum = term;
    for order in 1..=20 {
        term *= argument / f64::from(order * order);
        sum += term;
    }
    sum
}

// Drop only contiguous edge tails with bounded aggregate power.
// Keep every bin between the two retained edges.
fn compact_band(source: &[Complex<f64>], mut band: Range<usize>) -> (Range<usize>, f64) {
    let peak = source[band.clone()]
        .iter()
        .map(Complex::norm_sqr)
        .fold(0.0, f64::max);
    let budget = peak * EDGE_TAIL_SEARCH_RELATIVE_POWER;
    let mut discarded = 0.0;
    while band.len() > 1 {
        let left = source[band.start].norm_sqr();
        let right = source[band.end - 1].norm_sqr();
        if discarded + left.min(right) > budget {
            break;
        }
        if left <= right {
            discarded += left;
            band.start += 1;
        } else {
            discarded += right;
            band.end -= 1;
        }
    }
    (band, discarded)
}

/// Exact clock shared by the interleaved phases of a band. Each phase adds
/// raw sums and weights so that DC is normalized on the complete grid.
struct EnvelopeGrid {
    millisecond: usize,
    ticks_per_sample: usize,
    start: usize,
    phases: usize,
    centers: usize,
}

impl EnvelopeGrid {
    fn new(
        millisecond: usize,
        ticks_per_sample: usize,
        retained: Range<usize>,
        phases: usize,
    ) -> Option<Self> {
        let common = gcd(millisecond, ticks_per_sample);
        let millisecond = millisecond / common;
        let ticks_per_sample = ticks_per_sample / common;
        // Without a 3 ms halo at the FFT margin the retained interval
        // is under 18 ms, which cannot resolve a rate through 100 Hz.
        if retained.start * ticks_per_sample / 3 < millisecond {
            return None;
        }
        Some(Self {
            millisecond,
            ticks_per_sample,
            start: retained.start * ticks_per_sample - 2 * millisecond,
            phases,
            centers: retained.len() * ticks_per_sample / millisecond,
        })
    }

    // The quintic kernel is six convolved 1 ms boxes. Each sample
    // contributes to exactly those six output centers within its support.
    fn accumulate_phase(
        &self,
        phase: usize,
        mut amplitude: impl FnMut(usize) -> f64,
        cached_weights: &[[f64; 6]],
        centers: &mut [[f64; 2]],
    ) {
        let mut start = self.start;
        let spacing = self.ticks_per_sample * self.phases;
        let offset = self.ticks_per_sample * phase;
        let mut index = start.saturating_sub(offset).div_ceil(spacing);
        let mut tick = offset + index * spacing;
        let mut weighted = [0.0; 6];
        let mut weights = [0.0; 6];
        let millisecond = usize_f64(self.millisecond);
        for interval in 0..self.centers + 5 {
            let next = start + self.millisecond;
            while tick < next {
                let position = tick - start;
                let kernel = cached_weights
                    .get(position)
                    .copied()
                    .unwrap_or_else(|| quintic_weights(usize_f64(position) / millisecond));
                let sample = amplitude(index);
                for (i, weight) in kernel.into_iter().enumerate() {
                    weighted[i] += weight * sample;
                    weights[i] += weight;
                }
                index += 1;
                tick += spacing;
            }
            // The first complete support is centered one millisecond into
            // the retained interval, after the two-millisecond pre-roll.
            if interval >= 5 {
                centers[interval - 5][0] += weighted[0];
                centers[interval - 5][1] += weights[0];
            }
            weighted.rotate_left(1);
            weights.rotate_left(1);
            weighted[5] = 0.0;
            weights[5] = 0.0;
            start = next;
        }
    }
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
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
        let grid = EnvelopeGrid::new(rate, ENVELOPE_RATE, range, 1).unwrap();
        assert_eq!(grid.centers, centers);
        let mut real = vec![[0.0; 2]; centers];
        let mut imaginary = real.clone();
        grid.accumulate_phase(
            0,
            |frame| (radians_per_sample * usize_f64(frame)).cos(),
            &[],
            &mut real,
        );
        grid.accumulate_phase(
            0,
            |frame| (radians_per_sample * usize_f64(frame)).sin(),
            &[],
            &mut imaginary,
        );
        real.into_iter()
            .zip(imaginary)
            .map(|([real, rw], [imaginary, iw])| (real / rw).powi(2) + (imaginary / iw).powi(2))
            .collect()
    }

    #[test]
    fn inverse_output_matches_the_inplace_fallback() {
        let mut planner = FftPlanner::new();
        for len in [32, 64, 256, 4096, 65_536, 524_288] {
            let inverse = planner.plan_fft_inverse(len);
            let mut spectrum = vec![Complex::default(); len];
            spectrum[1] = Complex::new(0.75, -0.5);
            spectrum[len / 2 - 3] = Complex::new(0.25, 0.125);
            let mut inplace_input = spectrum.clone();
            let mut inplace_scratch = vec![Complex::default(); inverse.get_inplace_scratch_len()];
            let mut outofplace_scratch =
                vec![Complex::default(); len + inverse.get_outofplace_scratch_len()];

            let expected = inverse_output(
                inverse.as_ref(),
                &mut inplace_input,
                &mut inplace_scratch,
                false,
            );
            let actual = inverse_output(
                inverse.as_ref(),
                &mut spectrum,
                &mut outofplace_scratch,
                true,
            );
            let maximum_delta = actual
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - b).norm())
                .fold(0.0, f32::max);
            assert!(maximum_delta < 2.0e-6, "{len}: {maximum_delta}");
            // Independently check the time-zero inverse against the bin sum.
            assert!((actual[0] - Complex::new(1.0, -0.375)).norm() < 2.0e-6);
        }
    }

    #[test]
    fn inverse_band_preserves_extreme_amplitudes() {
        let n = 8192;
        let bin = 83;
        let mut audio = super::Welch::new(n, 48_000.0, false);
        let mut envelope = super::AnalyticEnvelope::new();
        for amplitude in [1.0e-37, 1.0, 1.0e36] {
            // Periodic Hann coefficients for a bin-centered cosine.
            // Squaring the unscaled inverse would underflow or overflow f32.
            let carrier = amplitude * usize_f64(n) * 0.25;
            for (index, coefficient) in [(bin - 1, -0.5), (bin, 1.0), (bin + 1, -0.5)] {
                audio.output[index].re = carrier * coefficient;
            }
            envelope
                .interpolate_band(&audio, bin - 1..bin + 2, false, &|| false)
                .unwrap();
            let max_error = envelope
                .centers
                .iter()
                .map(|[weighted, weight]| (weighted / weight / amplitude - 1.0).abs())
                .reduce(f64::max)
                .expect("interpolation produces envelope samples");
            assert!(max_error < 0.00001, "{amplitude}: {max_error}");
        }
    }

    #[test]
    fn rational_millisecond_cache_preserves_accumulated_samples() {
        let grid = EnvelopeGrid::new(44_100, 1000, 441..1323, 3).unwrap();
        assert_eq!((grid.millisecond, grid.ticks_per_sample), (441, 10));
        let kernel: Vec<_> = (0..grid.millisecond)
            .map(|tick| quintic_weights(usize_f64(tick) / usize_f64(grid.millisecond)))
            .collect();
        let mut cached = vec![[0.0; 2]; grid.centers];
        let mut calculated = cached.clone();
        let sample = |i| (usize_f64(i) * 0.19).sin();
        for phase in 0..3 {
            grid.accumulate_phase(phase, sample, &kernel, &mut cached);
            grid.accumulate_phase(phase, sample, &[], &mut calculated);
        }
        assert_eq!(cached, calculated);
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
