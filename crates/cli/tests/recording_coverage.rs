//! Release CLI regressions for mixed and partially resolved carrier bands.
#![cfg(test)]
use serde_json::Value;
use std::{f64::consts::TAU, fs, path::Path, process::Command};

const RATE: u32 = 48_000;

#[expect(
    clippy::cast_possible_truncation,
    reason = "fixture uses WAV float32 samples"
)]
fn wav(path: &Path, seconds: u32, signal: impl Fn(f64) -> f64) {
    let bytes = 4 * RATE * seconds;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(b"\x03\0\x01\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((4 * RATE).to_le_bytes());
    wav.extend(b"\x04\0\x20\0data");
    wav.extend(bytes.to_le_bytes());
    for i in 0..RATE * seconds {
        wav.extend((signal(f64::from(i) / f64::from(RATE)) as f32).to_le_bytes());
    }
    fs::write(path, wav).unwrap();
}

fn analyze(path: &Path, format: &str) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_auditorylab"))
        .args(["analyze", "--format", format])
        .arg(path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    output.stdout
}

fn json(path: &Path, format: &str) -> Value {
    serde_json::from_slice(&analyze(path, format)).unwrap()
}

fn am(t: f64) -> f64 {
    0.3 * (1.0 + 0.2 * (TAU * 40.0 * t).sin()) * (TAU * 1000.0 * t).sin()
}

fn has_40_hz(analysis: &Value, band: &str) -> bool {
    analysis["pulsing"].as_array().unwrap().iter().any(|p| {
        p["envelope_band"] == band
            && p["cause"]["kind"] == "modulation"
            && (p["hz"].as_f64().unwrap() - 40.0).abs() < 0.1
    })
}

#[test]
fn distant_am_survives_both_ambiguous_carrier_edges() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("mix.wav");
    let split_carrier = 275.0 * f64::from(RATE) / 131_072.0;
    for (carrier, amplitude, narrowed_whole, narrowed_above) in [
        (23_999.25, 0.003, false, false),
        (23_999.25, 0.01, true, true),
        (23_999.25, 0.03, true, true),
        (split_carrier, 0.0003, false, false),
        (split_carrier, 0.0005, false, false),
        (split_carrier, 0.001, false, false),
        (split_carrier, 0.003, false, false),
    ] {
        wav(&path, 4, |t| am(t) + amplitude * (TAU * carrier * t).sin());
        let ordinary = json(&path, "json");
        let mut extended = json(&path, "json-with-coverage");
        let a = &mut extended["recording"]["analysis"];
        for band in ["whole", "above100"] {
            assert!(has_40_hz(a, band), "{carrier}/{amplitude}/{band}");
        }
        let coverage = a
            .as_object_mut()
            .unwrap()
            .remove("envelope_coverage")
            .unwrap();
        assert_eq!(
            coverage[0]["narrowed"].as_u64().unwrap() > 0,
            narrowed_whole
        );
        assert_eq!(
            coverage[2]["narrowed"].as_u64().unwrap() > 0,
            narrowed_above
        );
        assert_eq!(coverage[0]["unresolved"], 0);
        assert_eq!(coverage[2]["unresolved"], 0);
        assert_eq!(extended, ordinary, "opt-in adds only coverage data");
    }
}

#[test]
fn coverage_distinguishes_partial_and_unresolved_measurements() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("part.wav");
    for carrier in [23_999.9, 100.0] {
        wav(&path, 50, |t| {
            let fade = (23.0 - t).clamp(0.0, 1.0);
            fade * am(t) + (1.0 - fade) * 0.1 * (TAU * carrier * t).sin()
        });
        let value = json(&path, "json-with-coverage");
        let a = &value["recording"]["analysis"];
        assert!(has_40_hz(a, "above100"), "{carrier}: {a}");
        let coverage = &a["envelope_coverage"][2];
        assert_eq!(coverage["envelope_band"], "above100");
        let windows = coverage["windows"].as_u64().unwrap();
        let unresolved = coverage["unresolved"].as_u64().unwrap();
        assert!(
            unresolved > 0 && unresolved < windows,
            "{carrier}: {coverage}"
        );
    }
    wav(&path, 4, |t| 0.4 * (TAU * 23_999.25 * t).sin());
    let text = String::from_utf8(analyze(&path, "text")).unwrap();
    assert!(text.contains("in the measurable portions"), "{text}");
    assert!(text.contains("whole band coverage:"), "{text}");
    let value = json(&path, "json-with-coverage");
    let a = &value["recording"]["analysis"];
    assert_eq!(a["pulsing"], serde_json::json!([]));
    let whole = &a["envelope_coverage"][0];
    assert_eq!(whole["unresolved"], whole["windows"]);
}

#[test]
fn complete_means_the_job_finished_with_either_coverage_outcome() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("steady.wav");
    for (carrier, unresolved) in [(1_000.0, false), (23_999.25, true)] {
        wav(&path, 4, |t| 0.4 * (TAU * carrier * t).sin());
        let ordinary = json(&path, "json");
        let mut extended = json(&path, "json-with-coverage");
        assert_eq!(ordinary["complete"], true);
        let analysis = &mut extended["recording"]["analysis"];
        assert_eq!(analysis["pulsing"], serde_json::json!([]));
        let coverage = analysis
            .as_object_mut()
            .unwrap()
            .remove("envelope_coverage")
            .unwrap();
        for index in [0, 2] {
            let row = &coverage[index];
            let windows = row["windows"].as_u64().unwrap();
            assert!(windows > 0);
            assert_eq!(row["unresolved"], if unresolved { windows } else { 0 });
            assert_eq!(row["narrowed"], 0);
        }
        assert_eq!(extended, ordinary);
    }
}
