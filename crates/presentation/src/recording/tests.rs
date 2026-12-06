use super::*;
use crate::Explain;
use auditorylab_app::recording::{Analysis, RecordingError};
use auditorylab_core::measurement::{EarDifference, Measurement, SampleAnalysis};

fn silence(channels: usize) -> SampleAnalysis {
    let mut measurement = Measurement::new(1000, channels, 2000).unwrap();
    for _ in 0..2000 {
        measurement.push(&vec![0.0; channels]).unwrap();
    }
    measurement.finish(&|| false).unwrap()
}

#[test]
fn stereo_and_level_describe_only_applicable_measurements() {
    let mono = findings(&silence(1), None).stereo;
    assert_eq!(mono, "Mono · peak undefined · RMS undefined");
    assert!(!mono.contains("correlation") && !mono.contains("side/mid"));

    let mut identical = Measurement::new(1000, 2, 2000).unwrap();
    for frame in 0..2000 {
        let sample = if frame % 2 == 0 { 0.5 } else { -0.5 };
        identical.push(&[sample; 2]).unwrap();
    }
    let text = findings(&identical.finish(&|| false).unwrap(), None).stereo;
    assert_eq!(
        text,
        "Left · peak -6.02 dBFS · RMS -6.02 dBFS\nRight · peak -6.02 dBFS · RMS -6.02 dBFS\nChannel correlation: 1.00 · side/mid: undefined"
    );
}

#[test]
fn absolute_completed_facts_are_unique_and_limits_do_not_restate_coordinates() {
    for (start, source, analyzed, envelope, duration) in [
        (
            0,
            Some(6000),
            "Analyzed: 0.0–2.0 s",
            "Envelope window: 0.1–1.9 s",
            "source duration 6.0 s",
        ),
        (
            3000,
            Some(6000),
            "Analyzed: 3.0–5.0 s",
            "Envelope window: 3.1–4.9 s",
            "source duration 6.0 s",
        ),
        (
            4000,
            Some(6000),
            "Analyzed: 4.0–6.0 s",
            "Envelope window: 4.1–5.9 s",
            "source duration 6.0 s",
        ),
        (
            3000,
            None,
            "Analyzed: 3.0–5.0 s",
            "Envelope window: 3.1–4.9 s",
            "source duration unknown",
        ),
    ] {
        let analysis = Analysis::complete("PCM".into(), false, source, start, silence(1)).unwrap();
        let before = analysis.clone();
        let f = recording_findings(&analysis, None);
        assert!(f.facts.contains(analyzed), "{}", f.facts);
        assert!(f.facts.contains(envelope), "{}", f.facts);
        assert!(f.facts.contains(duration));
        assert_eq!(f.facts.matches("Analyzed:").count(), 1);
        assert_eq!(f.facts.matches("Envelope window:").count(), 1);
        assert_eq!(f.facts.matches("Tone resolution:").count(), 1);
        assert!(!f.facts.contains("relative"));
        assert!(!f.limits.contains("Window "));
        assert!(!f.limits.contains("resolution"));
        for caveat in [
            "Envelope rates below",
            "device output and hearing are not measured",
            "not creator intent",
            "later corruption may not be found",
            "not measured brain activity",
            "Lossless decoded samples",
        ] {
            assert!(f.limits.contains(caveat), "{}", f.limits);
        }
        let context = auditorylab_app::recording::InterpretationContext::from(
            auditorylab_app::device_check::DeviceCheck::default().assessment(),
        );
        assert_eq!(contextual_findings(&analysis, context).facts, f.facts);
        assert_eq!(analysis, before);
    }
    let relative = findings(&silence(1), None);
    assert!(relative.facts.starts_with("Sample-relative coordinates\n"));
    assert!(relative.facts.contains("Analyzed: 0.0–2.0 s"));
}

#[test]
fn candidate_overview_preserves_distinct_empty_states_and_never_lists_representatives() {
    let samples = silence(2);
    let mut facts = (*samples).clone();
    assert!(ear_overview(&facts).starts_with("No channel-exclusive tone pair"));
    facts.coincident_tones = true;
    assert!(ear_overview(&facts).starts_with("No left/right tone difference found"));
    facts.channels = 1;
    assert_eq!(
        ear_overview(&facts),
        "Mono recording; no left/right comparison is available."
    );
    facts.channels = 2;
    facts.coincident_tones = false;
    // Hand-specified unsorted comparisons; equal differences are still distinct pairs.
    let pairs = [
        (330.0, 335.0),
        (200.0, 205.0),
        (350.0, 355.0),
        (210.0, 215.0),
        (340.0, 345.0),
        (220.0, 225.0),
        (320.0, 325.0),
        (230.0, 235.0),
        (310.0, 315.0),
        (240.0, 245.0),
        (300.0, 305.0),
        (250.0, 255.0),
        (290.0, 295.0),
        (260.0, 265.0),
        (280.0, 285.0),
        (270.0, 275.0),
    ];
    facts.ear_differences = pairs
        .into_iter()
        .map(|(left_hz, right_hz)| EarDifference {
            left_hz,
            right_hz,
            difference_hz: 5.0,
            band: Some(auditorylab_core::rhythm::Band::Theta),
        })
        .collect();
    assert_eq!(
        ear_overview(&facts),
        "16 left-versus-right tone comparison candidates met the detection thresholds. See Left versus right for the complete list."
    );
    let details = ear_findings(&facts);
    assert_eq!(details.lines().count(), 16);
    let expected = [
        ("330.00", "335.00"),
        ("200.00", "205.00"),
        ("350.00", "355.00"),
        ("210.00", "215.00"),
        ("340.00", "345.00"),
        ("220.00", "225.00"),
        ("320.00", "325.00"),
        ("230.00", "235.00"),
        ("310.00", "315.00"),
        ("240.00", "245.00"),
        ("300.00", "305.00"),
        ("250.00", "255.00"),
        ("290.00", "295.00"),
        ("260.00", "265.00"),
        ("280.00", "285.00"),
        ("270.00", "275.00"),
    ];
    for (line, (left, right)) in details.lines().zip(expected) {
        assert_eq!(
            line,
            format!("Left {left} Hz · right {right} Hz · difference 5.00 Hz (Theta)")
        );
    }
    assert!(!ear_overview(&facts).contains("330.00"));
    facts.ear_differences.truncate(1);
    assert_eq!(
        ear_overview(&facts),
        "1 left-versus-right tone comparison candidate met the detection thresholds. See Left versus right for the complete list."
    );
    let small = ear_overview(&facts).len();
    facts.ear_differences = facts
        .ear_differences
        .iter()
        .cycle()
        .take(1600)
        .cloned()
        .collect();
    assert!(ear_overview(&facts).len() < small + 10);
}

#[test]
fn analysis_window_owner_drives_refusal_message() {
    let min = AnalysisOptions::MIN_SECONDS;
    let max = AnalysisOptions::MAX_SECONDS;
    let start = AnalysisOptions::MIN_START_SECONDS;
    let end = AnalysisOptions::MAX_START_SECONDS;
    let message = AnalysisOptions::from_text("", &(min - 1).to_string())
        .unwrap_err()
        .explain();
    assert_eq!(
        message,
        format!(
            "Analysis needs unsigned whole seconds (start {start}–{end}, duration {min}–{max})."
        )
    );
    assert_eq!(RecordingError::InvalidWindow.explain(), message);
}

#[test]
fn spectrum_limits_use_core_thresholds_and_print_channel_counts_in_english() {
    for (channels, count) in [(1, "1 channel"), (2, "2 channels")] {
        let analyzed = silence(channels);
        let text = findings(&analyzed, None);
        assert!(
            text.facts
                .lines()
                .any(|line| line == format!("1000 Hz · {count}"))
        );
        let peak_db = 10.0 * MINIMUM_RELATIVE_SPECTRAL_POWER.log10();
        let envelope_db = 10.0 * analyzed.minimum_envelope_relative_power.log10();
        assert!(
            text.limits
                .contains(&format!("Peaks at or below {peak_db:.0} dB"))
        );
        assert!(
            text.limits
                .contains(&format!("Envelope peaks below {envelope_db:.0} dB"))
        );
        assert!(!text.limits.contains('\u{2212}'));
        assert_ne!(analyzed.spectrum[0], []);
        assert!(
            analyzed
                .spectrum
                .iter()
                .flatten()
                .all(|point| { (point.dbfs_per_hz - SPECTRUM_PSD_FLOOR).abs() < f64::EPSILON })
        );
    }
}

#[test]
fn recording_wording_distinguishes_undefined_energy_from_measured_zero() {
    use auditorylab_core::measurement::{EnergyShare, test_support::with_energy_shares};

    let mut measurement = Measurement::new(1024, 1, 2048).unwrap();
    // A first-frame sample contributes to the peak but the Hann endpoint
    // gives it no weight in this two-second spectrum.
    measurement.push(&[0.5]).unwrap();
    for _ in 1..2048 {
        measurement.push(&[0.0]).unwrap();
    }
    let samples = measurement.finish(&|| false).unwrap();
    assert!(samples.stereo.peak_dbfs[0].is_some());
    let undefined = findings(&samples, Some(60.0));
    assert!(
        undefined.summary.lines().any(|line| {
            line == "The energy share below 50 Hz in Mono is undefined because the measured spectrum has no power."
        }),
        "{}",
        undefined.summary
    );
    assert_eq!(
        undefined.low_tones.interpretation,
        "The energy share in Mono below the lowest tone you reported hearing (60 Hz) is undefined because the measured spectrum has no power."
    );
    assert_eq!(
        undefined.low_tones.rows[0].label,
        "Mono · below 50 Hz: undefined (no measured spectral power)"
    );

    let measured = with_energy_shares(
        samples,
        [50.0, 60.0]
            .into_iter()
            .map(|below_hz| EnergyShare {
                channel: 0,
                below_hz,
                fraction: Some(0.0),
            })
            .collect(),
    );
    let zero = findings(&measured, Some(60.0));
    assert!(
        zero.summary
            .lines()
            .any(|line| line == "0.0% of the energy in Mono is below 50 Hz.")
    );
    assert_eq!(
        zero.low_tones.interpretation,
        "0.0% of this recording's energy in Mono is below the lowest tone you reported hearing (60 Hz)."
    );
    assert_eq!(zero.low_tones.rows[0].label, "Mono · below 50 Hz: 0.0%");
}
