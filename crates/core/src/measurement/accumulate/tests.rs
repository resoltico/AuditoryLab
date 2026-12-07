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
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals intentionally quantized to decoder f32 samples"
)]
fn forming_analytic_magnitude_does_not_alias_steady_tone_differences() {
    // At 8 kHz the ninth 900 Hz harmonic used to fold to 100 Hz.
    // The standard-rate cases folded the third harmonic to 39 Hz.
    for (rate, high, gain, phase) in [
        (8_000, 1900.0, 1.0, 0.0),
        (16_000, 1900.0, 1.0, 0.0),
        (44_100, 15_713.0, 1.0, 0.0),
        (48_000, 16_987.0, 1.0, 0.7),
        (48_000, 16_987.0, 0.5, 0.0),
        (88_200, 16_987.0, 1.0, 0.0),
        (96_000, 32_987.0, 1.0, 0.0),
    ] {
        let frames = rate * 3;
        let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
        for frame in 0..frames {
            let time = f64::from(frame) / f64::from(rate);
            let pair = sine(1000.0, time)
                + 0.1 * gain * (std::f64::consts::TAU * high * time + phase).sin();
            measurement.push(&[pair as f32]).unwrap();
        }
        let findings = measurement.finish(&|| false).unwrap();
        assert!(
            findings.pulsing.is_empty(),
            "{rate} Hz, 1000 + {high} Hz: {:?}",
            findings.pulsing
        );
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "fixture models decoder f32 samples"
)]
fn amplitude_interpolation_rejects_high_order_folds() {
    // At 16 samples per bandwidth period the 17th harmonic of the
    // rectified carrier difference folds to 38.0859375 Hz.
    let rate = 48_000;
    let frames = 131_072_u32;
    let bin_hz = f64::from(rate) / f64::from(frames);
    let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
    for frame in 0..frames {
        let t = f64::from(frame) / f64::from(rate);
        let sample = 2.0 * (sine(2731.0 * bin_hz, t) + sine(10_435.0 * bin_hz, t));
        measurement.push(&[sample as f32]).unwrap();
    }
    let findings = measurement.finish(&|| false).unwrap();
    assert!(findings.pulsing.is_empty(), "{:?}", findings.pulsing);
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals intentionally quantized to decoder f32 samples"
)]
fn real_am_remains_visible_with_or_without_a_steady_tone_pair() {
    for (rate, high, hz, depth) in [
        (48_000, 0.0, 40.0, 0.002),
        (44_100, 0.0, 100.0, 0.002),
        (48_000, 16_987.0, 39.0, 0.05),
    ] {
        let frames = rate * 3;
        let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
        for frame in 0..frames {
            let time = f64::from(frame) / f64::from(rate);
            let signal = (sine(1000.0, time) + sine(high, time))
                * (1.0 + depth * (std::f64::consts::TAU * hz * time).cos());
            measurement.push(&[signal as f32]).unwrap();
        }
        let findings = measurement.finish(&|| false).unwrap();
        assert!(has_rate(&findings, hz, true), "{:?}", findings.pulsing);
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signal is decoded as f32"
)]
fn nyquist_edge_taper_excludes_false_modulation_and_preserves_a_real_rate() {
    for rate in [48_000, 96_000] {
        for (gap, seconds, depth) in [
            (0.65, 4, 0.0),
            (0.75, 4, 0.0),
            (0.85, 4, 0.0),
            (1.0, 4, 0.0),
            (1.15, 4, 0.0),
            (1.25, 4, 0.0),
            (1.5, 4, 0.0),
            (10.0, 4, 0.0),
            (0.75, 8, 0.0),
            (0.85, 8, 0.0),
            (1.0, 8, 0.0),
            (2.0, 4, 0.002),
            (2.0, 4, 0.4),
        ] {
            for phase in [0.0, 0.7, 1.5] {
                let carrier = f64::from(rate) / 2.0 - gap;
                let frames = rate * seconds;
                let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
                for frame in 0..frames {
                    let time = f64::from(frame) / f64::from(rate);
                    let angle = std::f64::consts::TAU * carrier * time + phase;
                    let sample = 0.4
                        * angle.sin()
                        * (1.0 + depth * (std::f64::consts::TAU * 1.4 * time).cos());
                    measurement.push(&[sample as f32]).unwrap();
                }
                let findings = measurement.finish(&|| false).unwrap();
                if depth == 0.0 {
                    assert!(
                        findings.pulsing.is_empty(),
                        "{rate}/{gap}/{seconds}/{phase}: {:?}",
                        findings.pulsing
                    );
                } else {
                    assert!(
                        has_rate(&findings, 1.4, true),
                        "{rate}/{phase}/{depth}: {:?}",
                        findings.pulsing
                    );
                }
            }
        }
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "test signal is decoded as f32"
)]
fn unresolved_nyquist_window_still_contributes_low_band_modulation() {
    let rate = 48_000;
    let frames = rate * 4;
    let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
    for frame in 0..frames {
        let t = f64::from(frame) / f64::from(rate);
        let low = sine(55.0, t) * (1.0 + 0.4 * (std::f64::consts::TAU * 7.0 * t).cos());
        let near_nyquist = 4.0 * sine(23_999.25, t);
        measurement.push(&[(low + near_nyquist) as f32]).unwrap();
    }
    let findings = measurement.finish(&|| false).unwrap();
    assert!(
        findings
            .pulsing
            .iter()
            .any(|p| p.envelope_band == EnvelopeBand::Below100
                && (p.hz - 7.0).abs() < findings.envelope_resolution_hz)
    );
    assert!(has_rate(&findings, 7.0, true), "{:?}", findings.pulsing);
    assert!(findings.envelope_coverage[0][0].narrowed > 0);
    assert!(findings.envelope_coverage[0][2].unresolved > 0);
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals model the decoder's f32 output"
)]
fn split_band_signal(rate: u32, seconds: u32, signal: impl Fn(f64) -> [f64; 2]) -> SampleAnalysis {
    let frames = rate * seconds;
    let mut measurement = Measurement::new(rate, 2, u64::from(frames)).unwrap();
    for frame in 0..frames {
        let t = f64::from(frame) / f64::from(rate);
        measurement.push(&signal(t).map(|x| x as f32)).unwrap();
    }
    measurement.finish(&|| false).unwrap()
}

#[test]
fn the_stronger_nyquist_tone_does_not_hide_unresolved_edge_energy() {
    for rate in [48_000, 96_000] {
        let near_carrier = f64::from(rate) / 2.0 - 1.5;
        let signal = |carrier: f64, t: f64| 4.0 * sine(carrier, t) + 1.5 * sine(carrier + 0.75, t);
        let short = split_band_signal(rate, 4, |t| [signal(near_carrier, t), signal(3000.0, t)]);
        assert!(short.pulsing.is_empty(), "{rate}: {:?}", short.pulsing);
        for index in [0, 2] {
            let near = short.envelope_coverage[0][index];
            assert_eq!(near.unresolved, near.windows);
            assert_eq!(short.envelope_coverage[1][index].unresolved, 0);
        }

        let long = split_band_signal(rate, 8, |t| [signal(near_carrier, t), signal(3000.0, t)]);
        for channel in [0, 1] {
            for band in [EnvelopeBand::Whole, EnvelopeBand::Above100] {
                for hz in [0.75, 1.5] {
                    assert!(
                        long.pulsing.iter().any(|p| p.channel == channel
                            && p.envelope_band == band
                            && (p.hz - hz).abs() < 0.03),
                        "{rate}/{channel}/{band:?}/{hz}: {:?}",
                        long.pulsing
                    );
                }
            }
        }
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "fixture models decoder f32 samples"
)]
fn short_broadband_at_nyquist_retains_real_am() {
    for rate in [8_000, 16_000] {
        for seed in 9987..=9990_u32 {
            let frames = 2 * rate;
            let mut measure = Measurement::new(rate, 2, u64::from(frames)).unwrap();
            let mut noise = [seed, seed ^ 0x9e37_79b9];
            for frame in 0..frames {
                let t = f64::from(frame) / f64::from(rate);
                let am = 1.0 + 0.35 * (std::f64::consts::TAU * 40.0 * t).sin();
                let samples = noise.each_mut().map(|seed| {
                    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (am * (0.56 * f64::from(*seed) / f64::from(u32::MAX) - 0.28)) as f32
                });
                measure.push(&samples).unwrap();
            }
            let a = measure.finish(&|| false).unwrap();
            for channel in [0, 1] {
                for (band, index) in [(EnvelopeBand::Whole, 0), (EnvelopeBand::Above100, 2)] {
                    let coverage = a.envelope_coverage[channel][index];
                    assert!(
                        coverage.windows > 0 && coverage.unresolved == 0 && coverage.narrowed == 0
                    );
                    assert!(
                        a.pulsing.iter().any(|p| p.channel == channel
                            && p.envelope_band == band
                            && (p.hz - 40.0).abs() < 1.0),
                        "{rate}/{seed}/{channel}/{band:?}: {:?}",
                        a.pulsing
                    );
                }
            }
        }
    }
}

#[test]
fn the_quiet_nyquist_shoulder_does_not_make_a_retained_window_reliable() {
    for rate in [48_000, 96_000] {
        let near_carrier = f64::from(rate) / 2.0 - 1.6;
        let signal = |carrier: f64, t: f64| {
            4.0 * sine(carrier, t)
                + 0.06 * (std::f64::consts::TAU * (carrier + 0.55) * t + 0.7).sin()
        };
        let short = split_band_signal(rate, 4, |t| [signal(near_carrier, t), signal(3000.0, t)]);
        assert!(short.pulsing.is_empty(), "{rate}: {:?}", short.pulsing);
        for index in [0, 2] {
            let edge = short.envelope_coverage[0][index];
            assert_eq!(edge.unresolved, edge.windows);
            assert_eq!(short.envelope_coverage[1][index].unresolved, 0);
        }
        let long = split_band_signal(rate, 8, |t| [signal(near_carrier, t), signal(3000.0, t)]);
        for channel in [0, 1] {
            assert!(
                long.pulsing.iter().any(|p| p.channel == channel
                    && p.envelope_band == EnvelopeBand::Whole
                    && (p.hz - 0.55).abs() < 0.03),
                "{rate}/{channel}: {:?}",
                long.pulsing
            );
        }
    }
}

#[test]
fn distributed_nyquist_overlap_does_not_create_short_window_rates() {
    for rate in [48_000, 96_000] {
        let edge = f64::from(rate) / 2.0 - 1.65;
        for difference in [0.45, 0.60] {
            let pair = |carrier, t| {
                4.0 * sine(carrier, t)
                    + 0.12 * (std::f64::consts::TAU * (carrier + difference) * t + 0.7).sin()
            };
            let signal = |t| [pair(edge, t), pair(3000.0, t)];
            let short = split_band_signal(rate, 4, signal);
            assert!(
                short.pulsing.is_empty(),
                "{rate}/{difference}: {:?}",
                short.pulsing
            );
            for index in [0, 2] {
                assert_eq!(short.envelope_coverage[0][index].unresolved, 2);
                assert_eq!(short.envelope_coverage[1][index].unresolved, 0);
            }

            let long = split_band_signal(rate, 8, signal);
            for channel in [0, 1] {
                for (band, index) in [(EnvelopeBand::Whole, 0), (EnvelopeBand::Above100, 2)] {
                    let mut rates = long
                        .pulsing
                        .iter()
                        .filter(|p| p.channel == channel && p.envelope_band == band);
                    assert_eq!(long.envelope_coverage[channel][index].unresolved, 0);
                    if difference < 0.5 {
                        assert_eq!(rates.count(), 0, "{rate}/{channel}/{band:?}");
                    } else {
                        assert!(
                            rates.any(|p| (p.hz - difference).abs() < 0.03),
                            "{rate}/{channel}/{band:?}: {:?}",
                            long.pulsing
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn split_preserves_am_whose_hann_lobes_are_contained() {
    // All nonzero bins of the periodic Hann lobes, including those
    // of the AM sidebands, stay on the carrier's side of the split.
    let resolution = 48_000.0 / 131_072.0;
    let hz = 8.0 * resolution;
    let lower = |t| sine(262.0 * resolution, t);
    let upper = |t| sine(283.0 * resolution, t);
    let findings = split_band_signal(48_000, 4, |t| {
        let am = 1.0 + 0.02 * (std::f64::consts::TAU * hz * t).sin();
        [am * lower(t), am * upper(t)]
    });
    let assert_am = |analysis: &SampleAnalysis, channel, band| {
        assert!(
            analysis.pulsing.iter().any(|p| p.channel == channel
                && p.envelope_band == band
                && p.cause == PulsingCause::Modulation
                && (p.hz - hz).abs() < 0.03),
            "{:?}",
            analysis.pulsing
        );
    };
    assert_am(&findings, 0, EnvelopeBand::Below100);
    assert_am(&findings, 1, EnvelopeBand::Above100);

    let together = split_band_signal(48_000, 4, |t| {
        let am = 1.0 + 0.02 * (std::f64::consts::TAU * hz * t).sin();
        [am * (lower(t) + upper(t)); 2]
    });
    assert_am(&together, 0, EnvelopeBand::Below100);
    assert_am(&together, 0, EnvelopeBand::Above100);
    assert!(
        together.envelope_coverage[0]
            .iter()
            .all(|c| c.narrowed == 0 && c.unresolved == 0)
    );
}

#[test]
fn a_nyquist_companion_preserves_am_near_the_carrier_split() {
    for rate in [48_000, 96_000] {
        let resolution = 48_000.0 / 131_072.0;
        let hz = 8.0 * resolution;
        let near_edge = f64::from(rate) / 2.0 - hz;
        for companion in [0.0, 15_000.0, near_edge] {
            let findings = split_band_signal(rate, 4, |t| {
                let am = 1.0 + 0.2 * (std::f64::consts::TAU * hz * t).sin();
                let companion = 0.3 * sine(companion, t);
                [262.0, 283.0].map(|bin| 4.0 * am * sine(bin * resolution, t) + companion)
            });
            for (channel, split, index) in [
                (0, EnvelopeBand::Below100, 1),
                (1, EnvelopeBand::Above100, 2),
            ] {
                let coverage = findings.envelope_coverage[channel][index];
                assert_eq!(
                    (coverage.narrowed, coverage.unresolved),
                    (0, 0),
                    "{rate}/{companion}/{split:?}: {coverage:?}"
                );
                for band in [EnvelopeBand::Whole, split] {
                    let rates: Vec<_> = findings
                        .pulsing
                        .iter()
                        .filter(|p| p.channel == channel && p.envelope_band == band)
                        .collect();
                    assert!(
                        rates.len() == 1
                            && rates[0].cause == PulsingCause::Modulation
                            && (rates[0].hz - hz).abs() < 0.03,
                        "{rate}/{companion}/{split:?}/{band:?}: {rates:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn steady_carrier_split_and_nyquist_pairs_do_not_create_pulsing() {
    for rate in [48_000, 96_000] {
        for gap in [0.75, 1.0, 8.0 * 48_000.0 / 131_072.0] {
            let companion = f64::from(rate) / 2.0 - gap;
            let findings = split_band_signal(rate, 4, |t| {
                [99.5, 101.0].map(|hz| 4.0 * sine(hz, t) + 0.3 * sine(companion, t))
            });
            assert!(
                findings.pulsing.is_empty(),
                "{rate}/{gap}: {:?}",
                findings.pulsing
            );
        }
    }
}

#[test]
fn cancellation_during_an_inverse_prevents_partial_findings() {
    let rate = 8_000;
    let frames = 2 * rate;
    let prefix = Measurement::prefix_frames(u64::from(frames)).unwrap();
    let mut measurement = Measurement::new(rate, 1, u64::from(frames)).unwrap();
    for frame in 0..prefix - 1 {
        measurement
            .push(&[[0.0, 0.25, 0.0, -0.25][frame % 4]])
            .unwrap();
    }
    let polls = std::cell::Cell::new(0);
    // Only the fourth poll cancels. The inverse loop must stop immediately
    // and latch cancellation even after the callback returns false again.
    let cancel = || {
        polls.set(polls.get() + 1);
        polls.get() == 4
    };
    assert!(matches!(
        measurement.push_cancellable(&[0.5], &cancel),
        Err(MeasurementError::Cancelled)
    ));
    assert_eq!(polls.get(), 4);
    assert_eq!(measurement.envelope_coverage[0][0].windows, 0);
    assert!(matches!(
        measurement.push(&[0.5]),
        Err(MeasurementError::Cancelled)
    ));
    assert!(matches!(
        measurement.finish(&|| false),
        Err(MeasurementError::Cancelled)
    ));
}

#[test]
fn steady_tones_near_the_carrier_split_do_not_create_pulsing() {
    let mut failures = Vec::new();
    for (rate, seconds) in [(44_100, 4), (48_000, 4), (96_000, 4), (48_000, 8)] {
        for hz in [
            97.5, 98.0, 98.5, 99.0, 99.25, 99.5, 99.75, 100.0, 100.25, 100.5, 101.0, 101.5, 102.0,
            102.5,
        ] {
            let findings = split_band_signal(rate, seconds, |t| {
                let angle = std::f64::consts::TAU * hz * t;
                [0.4 * angle.sin(), 0.4 * (angle + 0.7).sin()]
            });
            if !findings.pulsing.is_empty() {
                failures.push(format!("{rate}/{seconds}/{hz}: {:?}", findings.pulsing));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn resolved_am_stays_in_both_carrier_bands() {
    for rate in [44_100, 48_000, 96_000] {
        for depth in [0.002, 0.2] {
            let findings = split_band_signal(rate, 4, |t| {
                let am = 1.0 + depth * (std::f64::consts::TAU * 3.0 * t).cos();
                [am * sine(90.0, t), am * sine(110.0, t)]
            });
            for (channel, band) in [(0, EnvelopeBand::Below100), (1, EnvelopeBand::Above100)] {
                for expected in [EnvelopeBand::Whole, band] {
                    assert!(
                        findings.pulsing.iter().any(|p| p.channel == channel
                            && p.envelope_band == expected
                            && p.cause == PulsingCause::Modulation
                            && (p.hz - 3.0).abs() < 0.05),
                        "{rate}/{depth}/{expected:?}: {:?}",
                        findings.pulsing
                    );
                }
            }
        }
    }
}

#[test]
fn a_near_split_carrier_does_not_exclude_am_in_the_other_band() {
    // At 48 kHz the four-second example uses 131072-point windows.
    // These bin-centered carriers are inside the guard, but each Hann
    // main lobe's occupied bins stay on its own side of the split.
    let resolution = 48_000.0 / 131_072.0;
    let findings = split_band_signal(48_000, 4, |t| {
        let am = 1.0 + 0.2 * (std::f64::consts::TAU * 3.0 * t).cos();
        [
            4.0 * sine(272.0 * resolution, t) + am * sine(120.0, t),
            4.0 * sine(275.0 * resolution, t) + am * sine(80.0, t),
        ]
    });
    for (channel, clean, unresolved) in [
        (0, EnvelopeBand::Above100, EnvelopeBand::Below100),
        (1, EnvelopeBand::Below100, EnvelopeBand::Above100),
    ] {
        assert!(
            findings.pulsing.iter().any(|p| p.channel == channel
                && p.envelope_band == clean
                && p.cause == PulsingCause::Modulation
                && (p.hz - 3.0).abs() < 0.05),
            "{:?}",
            findings.pulsing
        );
        assert!(
            findings
                .pulsing
                .iter()
                .all(|p| p.channel != channel || p.envelope_band != unresolved)
        );
    }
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
        AnalyticEnvelope::new()
            .measure(&mut audio, &mut bands, &|| false)
            .unwrap();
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
