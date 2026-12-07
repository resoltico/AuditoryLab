//! Pure digital sample measurements and findings; no device, file or job access.
use crate::rhythm::Band;

/// Shortest supported sample measurement, in whole seconds.
pub const MIN_MEASUREMENT_SECONDS: u32 = 2;
/// Relative spectral noise floor for peak search and carrier admission to envelope analysis.
/// Peaks are compared to the strongest bin and carrier bands to the original window power.
pub const MINIMUM_RELATIVE_SPECTRAL_POWER: f64 = 1e-8;
/// Nominal search range for tone peaks, in hertz.
pub const TONE_PEAK_RANGE_HZ: [f64; 2] = [0.0, 2000.0];
/// Logarithmic display range for the power spectrum, in hertz.
pub const SPECTRUM_CHART_RANGE_HZ: [f64; 2] = [20.0, TONE_PEAK_RANGE_HZ[1]];
/// Lowest power spectral density reported by the spectrum chart.
pub const SPECTRUM_PSD_FLOOR: f64 = -160.0;

/// Window actually measured, in the decoded sample timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisWindow {
    /// Inclusive relative start in seconds.
    pub start_seconds: f64,
    /// Exclusive relative end in seconds.
    pub end_seconds: f64,
}
/// A detected local spectral maximum in one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Tone {
    /// Zero-based channel index.
    pub channel: usize,
    /// Measured frequency in hertz.
    pub hz: f64,
    /// Integrated peak power in dB relative to digital full scale.
    pub dbfs: f64,
    /// Power in dB relative to the strongest detected peak.
    pub relative_db: f64,
}
/// A pair of channel-exclusive pitches consistent with a binaural difference.
#[derive(Debug, Clone, PartialEq)]
pub struct EarDifference {
    /// Left-channel pitch in hertz.
    pub left_hz: f64,
    /// Right-channel pitch in hertz.
    pub right_hz: f64,
    /// Absolute pitch difference in hertz.
    pub difference_hz: f64,
    /// Research band containing the measured frequency, when any.
    pub band: Option<Band>,
}
/// Evidence for an envelope rate; a frequency match does not establish intent.
#[derive(Debug, Clone, PartialEq)]
pub enum PulsingCause {
    /// Pattern consistent with beating between detected pitches.
    Beating {
        /// First beating pitch in hertz.
        first_hz: f64,
        /// Second beating pitch in hertz.
        second_hz: f64,
        /// Positive harmonic index relative to the pitch difference.
        harmonic: u32,
    },
    /// Pattern consistent with amplitude modulation.
    Modulation,
}
/// Frequency range whose analytic amplitude envelope was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeBand {
    /// Full source frequency range.
    Whole,
    /// Frequencies at or below 100 Hz.
    Below100,
    /// Frequencies above 100 Hz.
    Above100,
}
impl EnvelopeBand {
    /// Measurement and presentation order for every envelope band.
    pub const ALL: [Self; 3] = [Self::Whole, Self::Below100, Self::Above100];
    pub(super) fn includes(self, hz: f64) -> bool {
        match self {
            Self::Whole => true,
            Self::Below100 => hz <= 100.0,
            Self::Above100 => hz > 100.0,
        }
    }
}
/// A significant analytic-envelope rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Pulsing {
    /// Zero-based channel index.
    pub channel: usize,
    /// Frequency region used for the analytic envelope.
    pub envelope_band: EnvelopeBand,
    /// Measured frequency in hertz.
    pub hz: f64,
    /// Research band containing the measured frequency, when any.
    pub band: Option<Band>,
    /// Spectral pattern attribution; does not establish authored intent.
    pub cause: PulsingCause,
}
/// Cumulative fraction of measured PSD energy below a threshold.
#[derive(Debug, Clone, PartialEq)]
pub struct EnergyShare {
    /// Zero-based channel index.
    pub channel: usize,
    /// Exclusive upper energy threshold in hertz.
    pub below_hz: f64,
    /// None when the channel’s measured power spectral density sums to zero.
    pub fraction: Option<f64>,
}
/// Channel levels and stereo relationships; undefined values remain absent.
#[derive(Debug, Clone, PartialEq)]
pub struct Stereo {
    /// Per-channel peak levels; silence is absent.
    pub peak_dbfs: Vec<Option<f64>>,
    /// Per-channel root-mean-square levels; silence is absent.
    pub rms_dbfs: Vec<Option<f64>>,
    /// Stereo correlation; absent for mono or zero variance.
    pub correlation: Option<f64>,
    /// Stereo side-to-mid power ratio in dB when defined.
    pub side_to_mid_db: Option<f64>,
}
/// A chart point; PSD is power per Hz in digital full-scale units.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumPoint {
    /// Measured frequency in hertz.
    pub hz: f64,
    /// Power spectral density in dB full scale per hertz.
    pub dbfs_per_hz: f64,
}
/// Interpretive limits carried in machine reports independently of human wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementLimit {
    /// Samples do not establish device or acoustic output.
    DigitalSamplesOnly,
    /// Quiet channel-exclusive pairs may escape detection.
    QuietPairsMayBeMissed,
    /// Spectral patterns cannot identify creator intent.
    PatternAttributionNotIntent,
    /// Peaks below the relative reporting floor are omitted.
    PeaksBelowRelativeFloorOmitted,
}
/// Coverage of one channel and carrier band, counted in source FFT windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnvelopeCoverage {
    /// Source FFT windows considered, including known silent windows.
    pub windows: u64,
    /// Windows analyzed after excluding an unresolved carrier region.
    pub narrowed: u64,
    /// Windows without a defensible estimate for this band.
    pub unresolved: u64,
}

/// Complete measurements of one captured window, with their interpretation limits.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleFacts {
    /// Actual measured frames, including the prefix exactly once.
    pub frames: u64,
    /// Source frames excluded at each analytic-envelope FFT edge.
    pub envelope_edge_frames: u64,
    /// Decoded source frames per second, independent of synthesis admission.
    pub sample_rate: u32,
    /// Number of channels, one or two.
    pub channels: usize,
    /// Actual measured extent relative to the first selected frame.
    pub window: AnalysisWindow,
    /// Outer envelope interval after FFT edge exclusion.
    pub envelope_window: AnalysisWindow,
    /// Tone spectral bin spacing in hertz.
    pub resolution_hz: f64,
    /// Envelope spectral bin spacing in hertz.
    pub envelope_resolution_hz: f64,
    /// Rates below this frequency are unresolved, not absent.
    pub minimum_resolved_envelope_hz: f64,
    /// Minimum envelope peak power relative to squared mean amplitude.
    pub minimum_envelope_relative_power: f64,
    /// Detected channel-local spectral maxima.
    pub tones: Vec<Tone>,
    /// Detected channel-exclusive pitch differences.
    pub ear_differences: Vec<EarDifference>,
    /// True only for stereo with detected peaks matching in both directions.
    pub coincident_tones: bool,
    /// Detected analytic-envelope rates.
    pub pulsing: Vec<Pulsing>,
    /// Per-channel coverage in [`EnvelopeBand::ALL`] order.
    pub envelope_coverage: Vec<[EnvelopeCoverage; 3]>,
    /// Energy shares at documented threshold frequencies.
    pub low_energy: Vec<EnergyShare>,
    /// Measured channel levels and relationships.
    pub stereo: Stereo,
    /// Per-channel chart points of power spectral density.
    pub spectrum: Vec<Vec<SpectrumPoint>>,
    /// Limits of interpretation applying to these findings.
    pub limits: Vec<MeasurementLimit>,
}

/// Immutable completed sample findings, constructed only by measurement completion.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleAnalysis(SampleFacts);

/// Controlled completed findings for consumer integration tests only.
#[cfg(feature = "test-support")]
pub mod test_support {
    use super::{EnergyShare, SampleAnalysis};

    /// Replace energy shares to exercise exact zero and undefined consumer states
    /// without relying on numerical FFT leakage to manufacture a literal zero.
    pub fn with_energy_shares(
        mut samples: SampleAnalysis,
        shares: Vec<EnergyShare>,
    ) -> SampleAnalysis {
        assert!(shares.iter().all(|share| {
            share.channel < samples.channels
                && share.below_hz.is_finite()
                && share.below_hz > 0.0
                && share
                    .fraction
                    .is_none_or(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        }));
        samples.0.low_energy = shares;
        samples
    }
}
impl std::ops::Deref for SampleAnalysis {
    type Target = SampleFacts;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

mod accumulate;
pub use accumulate::{MIN_ENVELOPE_RELATIVE_POWER, Measurement};

/// Refusal or incomplete pure-sample measurement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeasurementError {
    /// Unsupported mono/stereo channel layout.
    UnsupportedChannels {
        /// Rejected channel count.
        channels: usize,
    },
    /// Fewer than two seconds or invalid source rate.
    TooShort,
    /// Channel mismatch, nonfinite sample, or excess frames.
    InvalidFrame,
    /// Cooperative cancellation.
    Cancelled,
    /// Owned work budget exceeded before allocation or processing.
    BudgetExceeded,
}

impl EnvelopeBand {
    /// Stable semantic key; chart captions and wire shape are separate owners.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Below100 => "below100",
            Self::Above100 => "above100",
        }
    }
}
impl MeasurementLimit {
    /// Stable semantic key for the interpretation limit.
    pub const fn key(self) -> &'static str {
        match self {
            Self::DigitalSamplesOnly => "digital_samples_only",
            Self::QuietPairsMayBeMissed => "quiet_pairs_may_be_missed",
            Self::PatternAttributionNotIntent => "pattern_attribution_not_intent",
            Self::PeaksBelowRelativeFloorOmitted => "peaks_below_relative_floor_omitted",
        }
    }
}

crate::diagnostic_codes! {
    pub(crate) const CODES;
    MeasurementError {
        codes {
            Self::UnsupportedChannels { .. } => "measurement.unsupported_channels",
            Self::TooShort => "measurement.too_short",
            Self::InvalidFrame => "measurement.invalid_frame",
            Self::Cancelled => "measurement.cancelled",
            Self::BudgetExceeded => "measurement.budget_exceeded",
        }
        delegates {}
        params(this) {
            match this {
                Self::UnsupportedChannels { channels } => crate::diagnostic_params! {"channels" => *channels},
                _ => crate::diagnostic::Params::new(),
            }
        }
    }
}

impl std::fmt::Display for MeasurementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::diagnostic::Code::code(self))
    }
}
impl std::error::Error for MeasurementError {}
