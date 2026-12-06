use super::*;

#[test]
fn fft_prefix_query_has_literal_power_edges_and_cap() {
    assert_eq!(Measurement::prefix_frames(0), None);
    for (frames, expected) in [
        (1, 1),
        (1023, 512),
        (1024, 1024),
        (1999, 1024),
        (2000, 1024),
        (2047, 1024),
        (2048, 2048),
        (2049, 2048),
        (96_000, 65_536),
        (1_048_575, 524_288),
        (1_048_576, 1_048_576),
        (1_048_577, 1_048_576),
        (1_536_000, 1_048_576),
        (u64::MAX, 1_048_576),
    ] {
        assert_eq!(
            Measurement::prefix_frames(frames),
            Some(expected),
            "{frames}"
        );
    }
}
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals intentionally quantized to decoder f32 samples"
)]
fn measure(signal: impl Fn(f64) -> [f64; 2]) -> SampleAnalysis {
    let rate = 8000;
    let mut measurement = Measurement::new(rate, 2, u64::from(rate) * 10).unwrap();
    for frame in 0..rate * 10 {
        let samples = signal(f64::from(frame) / f64::from(rate));
        measurement.push(&samples.map(|x| x as f32)).unwrap();
    }
    measurement.finish(&|| false).unwrap()
}
fn sine(hz: f64, t: f64) -> f64 {
    (std::f64::consts::TAU * hz * t).sin() * 0.1
}
fn has_rate(a: &SampleAnalysis, hz: f64, modulation: bool) -> bool {
    a.pulsing.iter().any(|p| {
        p.envelope_band == EnvelopeBand::Whole
            && (p.hz - hz).abs() < a.envelope_resolution_hz
            && matches!(p.cause, PulsingCause::Modulation) == modulation
    })
}
#[test]
fn binaural_and_monaural_pairs_have_distinct_evidence() {
    let binaural = measure(|t| [sine(200.0, t), sine(210.0, t)]);
    assert_eq!(binaural.ear_differences.len(), 1, "{binaural:#?}");
    assert!((binaural.ear_differences[0].difference_hz - 10.0).abs() < binaural.resolution_hz);
    assert_eq!(binaural.ear_differences[0].band, Some(Band::Alpha));
    assert!(!binaural.coincident_tones);
    assert!(!has_rate(&binaural, 10.0, false));
    let monaural = measure(|t| [sine(200.0, t) + sine(210.0, t); 2]);
    assert_eq!(monaural.ear_differences, Vec::new());
    assert!(monaural.coincident_tones);
    assert!(has_rate(&monaural, 10.0, false), "{:?}", monaural.pulsing);
}
#[test]
fn amplitude_modulation_is_not_a_carrier_or_two_tone_beating() {
    let am =
        measure(|t| [sine(1000.0, t) * (1.0 + 0.8 * (std::f64::consts::TAU * 40.0 * t).cos()); 2]);
    assert!(has_rate(&am, 40.0, true), "{:?}", am.pulsing);
    assert!(!has_rate(&am, 40.0, false));
    let plain = measure(|t| [sine(1000.0, t); 2]);
    assert!(
        plain
            .pulsing
            .iter()
            .find(|p| p.envelope_band == EnvelopeBand::Whole)
            .is_none(),
        "{:?}",
        plain.pulsing
    );
}
// Out-of-range steady-tone differences must not fold into the reportable rates.
#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals intentionally quantized to decoder f32 samples"
)]
fn steady_tone_pairs_do_not_alias_into_pulsing() {
    let mut failures = Vec::new();
    for rate in [8_000, 44_100, 48_000, 96_000] {
        for (low, high) in [
            (40.0, 1000.0),
            (25.0, 1000.0),
            (1000.0, 1960.0),
            (40.0, 2000.0),
            (1000.0, 3040.0),
            (13.0, 3000.0),
            (1000.0, 2100.0),
            (1000.0, 1900.0),
        ] {
            let frames = rate * 3;
            // Unequal amplitudes keep high harmonics of the 900 Hz envelope
            // below the floor at the source rate, before it is decimated.
            let high_gain = if high == 1900.0 { 0.5 } else { 1.0 };
            let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
            for frame in 0..frames {
                let t = f64::from(frame) / f64::from(rate);
                measurement
                    .push(&[(sine(low, t) + high_gain * sine(high, t)) as f32])
                    .unwrap();
            }
            let pulsing = &measurement.finish(&|| false).unwrap().pulsing;
            if !pulsing.is_empty() {
                failures.push(format!("{rate} Hz, {low} + {high} Hz: {pulsing:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn forty_hertz_beat_remains_reportable() {
    let beat = measure(|t| [sine(1000.0, t) + sine(1040.0, t); 2]);
    assert!(has_rate(&beat, 40.0, false), "{:?}", beat.pulsing);
}

#[test]
fn low_carrier_is_not_its_rectification_rhythm_and_levels_are_calibrated() {
    let plain = measure(|t| [sine(40.0, t); 2]);
    assert!((plain.tones[0].hz - 40.0).abs() < plain.resolution_hz);
    assert!(
        (plain.tones[0].dbfs + 23.0103).abs() < 0.5,
        "{:?}",
        plain.tones
    );
    assert!(plain.low_energy[0].fraction.unwrap() >= 0.99);
    assert!(!has_rate(&plain, 80.0, true));
    assert!(
        !plain
            .pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Whole),
        "{:?}",
        plain.pulsing
    );
    assert!(!has_rate(&plain, 80.0, false));
    assert!((plain.stereo.correlation.unwrap() - 1.0).abs() < 1e-8);
}
#[test]
fn silence_cancellation_and_invalid_frames_are_explicit() {
    let silence = measure(|_| [0.0; 2]);
    assert_eq!(silence.tones, Vec::new());
    assert_eq!(silence.pulsing, Vec::new());
    assert!(!silence.coincident_tones);
    assert_eq!(silence.low_energy[0].fraction, None);
    assert_eq!(silence.stereo.correlation, None);
    let mut m = Measurement::new(1000, 1, 2000).unwrap();
    assert!(m.push(&[f32::NAN]).is_err());
    assert!(m.push(&[0.0, 0.0]).is_err());
    for _ in 0..2000 {
        m.push(&[0.0]).unwrap();
    }

    assert!(matches!(
        m.finish(&|| true),
        Err(MeasurementError::Cancelled)
    ));
}

#[test]
fn low_tone_pair_sums_and_beat_harmonics_are_not_independent_modulation() {
    let a = measure(|t| [sine(40.0, t) + sine(43.0, t); 2]);
    assert!(has_rate(&a, 3.0, false));
    assert!(
        !a.pulsing
            .iter()
            .any(|p| (p.hz - 83.0).abs() < 2.0 * a.resolution_hz)
    );
    assert!(
        !a.pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Whole && p.cause == PulsingCause::Modulation),
        "{:?}",
        a.pulsing
    );
}

#[test]
fn tiny_envelope_variations_do_not_cross_the_reported_contrast_floor() {
    let a = measure(|t| {
        [sine(1000.0, t) * (1.0 + 0.0001 * (std::f64::consts::TAU * 40.0 * t).cos()); 2]
    });
    assert!(!has_rate(&a, 40.0, true));
    assert_eq!(a.minimum_envelope_relative_power, 1e-6);
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test oracle quantized to decoder f32 samples"
)]
fn mono_and_fractional_millisecond_rates_preserve_the_modulation_rate() {
    for rate in [44_100, 48_000, 768_000] {
        let frames = u64::from(rate) * 3;
        let mut measurement = Measurement::new(rate, 1, frames).unwrap();
        for frame in 0..rate * 3 {
            let t = f64::from(frame) / f64::from(rate);
            let sample = sine(1000.0, t) * (1.0 + 0.8 * (std::f64::consts::TAU * 40.0 * t).cos());
            measurement.push(&[sample as f32]).unwrap();
        }
        let a = measurement.finish(&|| false).unwrap();
        assert!(has_rate(&a, 40.0, true), "{rate}: {:?}", a.pulsing);
        assert_eq!(a.stereo.correlation, None);
        assert_eq!(a.ear_differences, Vec::new());
        assert!(a.envelope_window.start_seconds > a.window.start_seconds);
        assert!(a.envelope_window.end_seconds < a.window.end_seconds);
        let mut plain = Measurement::new(rate, 1, frames).unwrap();
        for frame in 0..rate * 3 {
            plain
                .push(&[sine(40.0, f64::from(frame) / f64::from(rate)) as f32])
                .unwrap();
        }
        let plain = plain.finish(&|| false).unwrap();
        assert!(
            !plain
                .pulsing
                .iter()
                .any(|p| p.envelope_band == EnvelopeBand::Whole),
            "{rate}: a plain low carrier is not modulation: {:?}",
            plain.pulsing
        );
    }
}

#[test]
fn strong_modulation_is_not_attributed_to_an_unrelated_weak_beat_harmonic() {
    // The modulated carrier lies above the tone table's 2 kHz ceiling. Its
    // 30 Hz envelope must not become a supposed third harmonic of the weak 10 Hz pair.
    let a = measure(|t| {
        [sine(3000.0, t) * (1.0 + 0.8 * (std::f64::consts::TAU * 30.0 * t).cos())
            + 0.1 * (sine(200.0, t) + sine(210.0, t)); 2]
    });
    assert!(
        has_rate(&a, 10.0, false),
        "the weak beat is observed before harmonic attribution"
    );
    assert!(
        has_rate(&a, 30.0, true),
        "strong AM must retain its modulation attribution"
    );
}

#[test]
fn dc_offsets_are_level_energy_but_do_not_modulate_a_steady_tone() {
    let a = measure(|t| [0.1 + sine(40.0, t); 2]);
    assert!(
        !a.pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Whole),
        "a DC offset does not create amplitude modulation"
    );
    assert!(a.low_energy[0].fraction.unwrap() > 0.99);
    assert!((a.stereo.rms_dbfs[0].unwrap() - 10.0 * 0.015_f64.log10()).abs() < 0.01);
}
#[test]
fn beating_attribution_respects_the_measured_band() {
    let a = measure(|t| {
        [sine(3000.0, t) * (1.0 + 0.8 * (std::f64::consts::TAU * 3.0 * t).cos())
            + 0.4 * (sine(40.0, t) + sine(43.0, t)); 2]
    });
    assert!(
        a.pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Above100
                && (p.hz - 3.0).abs() < a.envelope_resolution_hz
                && p.cause == PulsingCause::Modulation),
        "low tones cannot explain the high-band envelope"
    );
    assert!(
        a.pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Below100
                && (p.hz - 3.0).abs() < a.envelope_resolution_hz
                && matches!(p.cause, PulsingCause::Beating { harmonic: 1, .. }))
    );
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "independent test samples quantized to f32"
)]
fn boundary_signal(hz: f64, modulation: bool) -> SampleAnalysis {
    let mut m = Measurement::new(8000, 1, 160_000).unwrap();
    for frame in 0..160_000 {
        let t = f64::from(frame) / 8000.0;
        let sample = if modulation {
            sine(1000.0, t) * (1.0 + 0.8 * (std::f64::consts::TAU * hz * t).cos())
        } else {
            sine(hz, t)
        };
        m.push(&[sample as f32]).unwrap();
    }
    m.finish(&|| false).unwrap()
}
#[test]
fn envelope_range_includes_both_interpolated_boundaries() {
    for hz in [0.5, 0.51, 99.99, 100.0] {
        let a = boundary_signal(hz, true);
        assert!(
            a.pulsing
                .iter()
                .any(|p| p.envelope_band == EnvelopeBand::Whole && (p.hz - hz).abs() < 0.003),
            "{hz}: {:?}",
            a.pulsing
        );
        assert!(a.pulsing.iter().all(|p| (0.5..=100.0).contains(&p.hz)));
    }
}
#[test]
fn envelope_range_rejects_nearby_outside_rates() {
    for hz in [0.49, 100.01] {
        let a = boundary_signal(hz, true);
        assert!(
            !a.pulsing
                .iter()
                .any(|p| p.envelope_band == EnvelopeBand::Whole && (p.hz - hz).abs() < 0.02),
            "{hz}: {:?}",
            a.pulsing
        );
    }
}
#[test]
fn tone_ceiling_is_checked_after_interpolation() {
    for hz in [1999.99, 2000.0] {
        let a = boundary_signal(hz, false);
        assert!(
            a.tones.iter().any(|t| (t.hz - hz).abs() < 0.002),
            "{hz}: {:?}",
            a.tones
        );
    }
    let a = boundary_signal(2000.01, false);
    assert!(!a.tones.iter().any(|t| t.hz > 1999.9), "{:?}", a.tones);
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test samples quantized to decoder precision"
)]
fn short_envelopes_keep_unresolved_trends_out_of_periodic_findings() {
    for rate in [8000, 48000] {
        for seconds in [2, 4] {
            for hz in [0.2, 0.5, 40.0] {
                for phase in [0.0, 0.7, 1.9] {
                    let frames = rate * seconds;
                    let mut m = Measurement::new(rate, 1, u64::from(frames)).unwrap();
                    for n in 0..frames {
                        let t = f64::from(n) / f64::from(rate);
                        let x = sine(1000.0, t)
                            * (1.0 + 0.8 * (std::f64::consts::TAU * hz * t + phase).cos());
                        m.push(&[x as f32]).unwrap();
                    }
                    let a = m.finish(&|| false).unwrap();
                    assert!(a.minimum_resolved_envelope_hz > 0.5);
                    if hz < 1.0 {
                        assert!(
                            a.pulsing.is_empty(),
                            "{rate}/{seconds}/{hz}/{phase}: {:?}",
                            a.pulsing
                        );
                    } else {
                        assert!(a.pulsing.iter().any(|p| (p.hz - 40.0).abs() < 0.05));
                    }
                }
            }
        }
    }
}

#[test]
fn incomplete_fft_prefix_and_work_budget_cannot_publish_findings() {
    assert!(matches!(
        Measurement::new(1000, 1, (1 << 32) + 1),
        Err(MeasurementError::BudgetExceeded)
    ));
    let mut measurement = Measurement::new(1000, 1, 600_000).unwrap();
    for _ in 0..2000 {
        measurement.push(&[0.0]).unwrap();
    }
    assert!(matches!(
        measurement.finish(&|| false),
        Err(MeasurementError::TooShort)
    ));
    let mut measurement = Measurement::new(1000, 1, 2000).unwrap();
    for _ in 0..2000 {
        measurement.push(&[0.0]).unwrap();
    }
    assert!(matches!(
        measurement.push(&[0.0]),
        Err(MeasurementError::InvalidFrame)
    ));
    assert_eq!(
        measurement.finish(&|| false).unwrap().window.end_seconds,
        2.0
    );
}

#[test]
fn minimum_actual_frames_is_checked_after_fft_prefix_fills() {
    let mut measurement = Measurement::new(1000, 1, 2000).unwrap();
    for _ in 0..1999 {
        measurement.push(&[0.0]).unwrap();
    }
    assert!(matches!(
        measurement.finish(&|| false),
        Err(MeasurementError::TooShort)
    ));
}

#[test]
fn constructor_boundaries_reject_layout_minimum_and_excess_work() {
    for channels in [0, 3] {
        assert!(matches!(
            Measurement::new(1000, channels, 2000),
            Err(MeasurementError::UnsupportedChannels { .. })
        ));
    }
    assert!(matches!(
        Measurement::new(999, 1, 2000),
        Err(MeasurementError::TooShort)
    ));
    assert!(matches!(
        Measurement::new(1000, 1, 1999),
        Err(MeasurementError::TooShort)
    ));
    assert!(matches!(
        Measurement::new(1000, 1, (1 << 32) + 1),
        Err(MeasurementError::BudgetExceeded)
    ));
    assert!(Measurement::new(1 << 31, 1, 1 << 32).is_ok());
}

#[test]
fn cancellation_during_final_numerical_work_refuses_publication() {
    let mut measurement = Measurement::new(1000, 1, 2000).unwrap();
    for _ in 0..2000 {
        measurement.push(&[0.0]).unwrap();
    }
    let calls = std::cell::Cell::new(0);
    let result = measurement.finish(&|| {
        let next = calls.get() + 1;
        calls.set(next);
        next >= 5
    });
    assert!(matches!(result, Err(MeasurementError::Cancelled)));
    assert_eq!(calls.get(), 5);
}

#[test]
fn spectral_floor_excludes_weak_peaks_and_keeps_stronger_candidates() {
    for (power, kept) in [(0.81e-8, false), (1e-8, false), (1.21e-8, true)] {
        let mut spectrum = Welch::new(1024, 1024.0, false);
        spectrum.psd[60] = power;
        spectrum.psd[200] = 1.0;
        assert_eq!(
            spectrum
                .peaks(0.0, 300.0, 12.0)
                .iter()
                .any(|peak| (peak.hz - 60.0).abs() < 0.01),
            kept,
            "weak bin power {power}"
        );
    }
}

#[test]
fn spectral_floor_excludes_weak_carrier_bands_and_post_dc_residue() {
    let n = 1024;
    for (has_dc, weak, kept) in [
        (false, 0.00009, false),
        (false, 0.00011, true),
        (true, 0.00008, false),
        (true, 0.00009, true),
    ] {
        let mut audio = Welch::new(n, 1024.0, false);
        audio.buffer.resize(n, 0.0);
        // Feed hand-specified Fourier bins to exercise carrier admission without
        // confounding spectral leakage from the test waveform.
        if has_dc {
            audio.output[0].re = 1.0;
            audio.output[1].re = -0.5;
            audio.output[200].re = weak;
        } else {
            audio.output[60].re = weak;
            audio.output[200].re = 1.0;
        }
        let mut bands = EnvelopeBand::ALL.map(|_| Welch::new(64, 1000.0, true));
        AnalyticEnvelope::new(n).measure(&mut audio, &mut bands);
        let admitted = bands.map(|band| band.windows > 0);
        let expected = if has_dc {
            [kept, false, kept]
        } else {
            [true, kept, true]
        };
        assert_eq!(
            admitted, expected,
            "DC present {has_dc}, weak spectral bin {weak}"
        );
    }
}
