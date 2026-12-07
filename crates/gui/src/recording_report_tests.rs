//! Completed metadata is projected from retained app findings, never current edit fields.
use super::*;

fn silence_file(path: &std::path::Path, rate: u32) {
    pcm_file(path, rate, |_| [0]);
}

pub(super) fn pcm_file<const CHANNELS: usize>(
    path: &std::path::Path,
    rate: u32,
    samples: impl Fn(u32) -> [i16; CHANNELS],
) {
    use std::io::{BufWriter, Write};
    let channels = u16::try_from(CHANNELS).unwrap();
    let frames = rate * 6;
    let bytes = frames * 2 * u32::from(channels);
    let mut file = BufWriter::new(std::fs::File::create(path).unwrap());
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + bytes).to_le_bytes()).unwrap();
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0").unwrap();
    file.write_all(&channels.to_le_bytes()).unwrap();
    file.write_all(&rate.to_le_bytes()).unwrap();
    file.write_all(&(rate * 2 * u32::from(channels)).to_le_bytes())
        .unwrap();
    file.write_all(&(channels * 2).to_le_bytes()).unwrap();
    file.write_all(b"\x10\0data").unwrap();
    file.write_all(&bytes.to_le_bytes()).unwrap();
    for frame in 0..frames {
        for sample in samples(frame) {
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
    }
    file.flush().unwrap();
}
pub(super) fn open(h: &Harness, path: &std::path::Path) {
    h.ui().invoke_open_recording();
    let [Request::Path(prompt, PathPurpose::OpenRecording, None)] = h.take()[..] else {
        panic!("actual production open request")
    };
    h.adapter
        .respond(prompt, PromptAnswer::Path(Some(path.into())));
    h.wait_for_files();
    h.settle();
}
#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "fixture uses WAV PCM16 samples"
)]
fn recording_pulsing_announces_actual_unresolved_windows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("near-nyquist.wav");
    pcm_file(&path, 8_000, |frame| {
        let t = f64::from(frame) / 8_000.0;
        [(8_000.0 * (std::f64::consts::TAU * 3_999.5 * t).sin()) as i16]
    });
    let h = Harness::new();
    let ui = h.ui();
    ui.invoke_tab_changed(3);
    h.settle();
    open(&h, &path);
    ui.invoke_analyze_recording("".into(), "".into());
    h.wait_for_files();
    h.settle();
    let text = ui.get_recording_findings().pulsing;
    assert!(text.contains("in the measurable portions"), "{text}");
    assert!(text.contains("Mono · whole band coverage:"), "{text}");
    assert!(text.contains("2 unresolved"), "{text}");
    let item = reveal_scrolled_control(&h, text.as_str(), "Recording content");
    assert_eq!(
        item.accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(text.as_str()),
    );
}

#[test]
fn recording_wording_legend_and_window_hint_follow_analysis() {
    use auditorylab_app::core::measurement::{SPECTRUM_CHART_RANGE_HZ, SPECTRUM_PSD_FLOOR};
    use auditorylab_app::recording::AnalysisOptions;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("silent.wav");
    silence_file(&path, 4_000);
    let h = Harness::new();
    let ui = h.ui();
    ui.invoke_tab_changed(3);
    h.settle();
    let reader = labelled(ui, "Recording content");
    let mut guidance = Vec::new();
    reader.visit_descendants(|item| {
        if item.is_visible()
            && let Some(label) = item.accessible_string_property(AccessibleStringProperty::Label)
            && label.starts_with("No recording is open.")
        {
            guidance.push(label);
        }
        ControlFlow::<()>::Continue(())
    });
    assert_eq!(
        guidance.as_slice(),
        ["No recording is open. Choose Open recording to select an audio file."],
    );
    open(&h, &path);
    let options = AnalysisOptions::default();
    let hint = format!(
        "Start and at-most length in whole seconds (blank: {} and {})",
        options.start_seconds,
        options.effective_seconds(),
    );
    let item = labelled(ui, &hint);
    assert_eq!(
        item.accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(hint.as_str())
    );
    let terms = ui.global::<crate::generated::Terms>();
    assert_eq!(
        terms.get_caption_analysis_start_default(),
        options.start_seconds.to_string()
    );
    assert_eq!(
        terms.get_caption_analysis_length_default(),
        options.effective_seconds().to_string()
    );

    ui.invoke_analyze_recording("0".into(), "2".into());
    h.wait_for_files();
    h.settle();
    let [low, high] = SPECTRUM_CHART_RANGE_HZ;
    let title = format!("Spectrum · {low}–{high} Hz (log scale) · mono trace in blue");
    assert!(ui.get_recording_findings().right_trace.is_empty());
    assert_eq!(spectrum_paths(&h).len(), 1);
    let spectrum = reveal_scrolled_control(&h, &title, "Recording content");
    assert_eq!(
        spectrum
            .accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(title.as_str())
    );
    assert_eq!(terms.get_caption_spectrum_low(), format!("{low:.0} Hz"));
    assert_eq!(
        terms.get_caption_spectrum_center(),
        format!("{:.0} Hz", (low * high).sqrt())
    );
    assert_eq!(terms.get_caption_spectrum_high(), format!("{high:.0} Hz"));
    assert_eq!(
        terms.get_caption_spectrum_density(),
        format!("PSD · 0 dBFS/Hz at top · {SPECTRUM_PSD_FLOOR:.0} dBFS/Hz at bottom")
    );

    let stereo = dir.path().join("stereo.wav");
    pcm_file(&stereo, 4_000, |_| [0, 0]);
    open(&h, &stereo);
    ui.invoke_analyze_recording("0".into(), "2".into());
    h.wait_for_files();
    h.settle();
    assert!(!ui.get_recording_findings().right_trace.is_empty());
    let title =
        format!("Spectrum · {low}–{high} Hz (log scale) · left solid blue, right dashed orange");
    let spectrum = reveal_scrolled_control(&h, &title, "Recording content");
    assert_eq!(
        spectrum
            .accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(title.as_str())
    );
}

fn spectrum_paths(h: &Harness) -> Vec<ItemRc> {
    use slint::private_unstable_api::re_exports::Path;

    let mut paths = Vec::new();
    labelled(h.ui(), "Recording content").visit_descendants(|item| {
        if item.downcast::<Path>().is_some() {
            paths.push(item.clone());
        }
        ControlFlow::<()>::Continue(())
    });
    paths
}

pub(super) fn coincident_spectrum(h: &Harness, path: &std::path::Path) -> Vec<ItemRc> {
    use slint::private_unstable_api::re_exports::ColorScheme;

    let ui = h.ui();
    WindowInner::from_pub(ui.window())
        .context()
        .set_color_scheme(ColorScheme::Light);
    ui.set_monitor_open(false);
    ui.invoke_tab_changed(3);
    ui.set_ui_size(13.0);
    ui.window().set_size(slint::PhysicalSize::new(1280, 1150));
    // The same impulse well inside the window supplies coincident, nearly flat spectra.
    pcm_file(
        path,
        8_000,
        |frame| if frame == 4000 { [8_000; 2] } else { [0; 2] },
    );
    open(h, path);
    ui.invoke_analyze_recording("0".into(), "2".into());
    h.wait_for_files();
    h.settle();
    let findings = ui.get_recording_findings();
    assert_ne!(findings.left_trace, "");
    assert_eq!(findings.left_trace, findings.right_trace);
    let density = ui
        .global::<crate::generated::Terms>()
        .get_caption_spectrum_density();
    reveal_scrolled_control(h, &density, "Recording content");

    spectrum_paths(h)
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The fully visible chart rectangle has non-negative pixel coordinates"
)]
fn coincident_stereo_spectrum_retains_both_strokes_in_monochrome() {
    let directory = tempfile::tempdir().unwrap();
    let h = Harness::new();
    let ui = h.ui();
    let paths = coincident_spectrum(&h, &directory.path().join("coincident.wav"));
    assert_eq!(paths.len(), 2);
    let chart = &paths[0];
    let origin = chart.map_to_native_window(chart.geometry().origin);
    let size = chart.geometry().size;
    let scale = ui.window().scale_factor();
    let x = (origin.x * scale).ceil() as usize;
    let y = (origin.y * scale).ceil() as usize;
    let width = (size.width * scale).floor() as usize;
    let height = (size.height * scale).floor() as usize;
    let pixels = ui.window().take_snapshot().unwrap();
    let stride = usize::try_from(pixels.width()).unwrap();
    assert!(x + width <= stride);
    assert!(y + height <= usize::try_from(pixels.height()).unwrap());
    // Ignore path endpoints. The center of every column should retain the left stroke.
    let thickness = (x + 16..x + width - 16)
        .map(|column| {
            (y..y + height)
                .filter(|row| {
                    let pixel = pixels.as_slice()[row * stride + column];
                    // Map both colors to the same ink on the light chart background.
                    u16::from(pixel.r) + u16::from(pixel.g) + u16::from(pixel.b) < 3 * 190
                })
                .count()
        })
        .collect::<Vec<_>>();
    let thin = *thickness.iter().min().unwrap();
    let thick = *thickness.iter().max().unwrap();
    assert!(
        thin > 0,
        "the solid trace should survive in the right trace's gaps"
    );
    assert!(
        thick >= thin + 2
            && thickness
                .windows(2)
                .filter(|pair| pair[0] != pair[1])
                .count()
                > 8,
        "coincident paths need repeated narrow and wide strokes in monochrome, got {thin}..={thick} pixels"
    );
}

#[test]
fn nonzero_facts_survive_cancel_and_clear_for_a_different_recording() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&base).unwrap();
    let dir = tempfile::tempdir_in(base).unwrap();
    let first = dir.path().join("first.wav");
    let second = dir.path().join("second.wav");
    silence_file(&first, 1000);
    silence_file(&second, 2000);
    let h = Harness::new();
    h.ui().invoke_tab_changed(3);
    open(&h, &first);
    h.ui().invoke_analyze_recording("3".into(), "2".into());
    h.wait_for_files();
    h.settle();
    let completed = h.ui().get_recording_findings();
    assert!(completed.facts.contains("Analyzed: 3.0–5.0 s"));
    assert!(completed.facts.contains("Envelope window: 3.1–4.9 s"));
    assert_eq!(completed.facts.matches("Analyzed:").count(), 1);
    assert!(!completed.limits.contains("Window 0."));
    let item = reveal_scrolled_control(&h, completed.facts.as_str(), "Recording content");
    assert_eq!(
        item.accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(completed.facts.as_str())
    );
    h.ui().invoke_analyze_recording("0".into(), "4".into());
    assert!(
        h.adapter
            .inspect(|workspace| workspace.analyzing_recording())
    );
    assert_eq!(h.ui().get_recording_findings().facts, completed.facts);
    h.ui().invoke_cancel_recording_analysis();
    h.wait_for_files();
    h.settle();
    assert_eq!(h.ui().get_recording_findings(), completed);
    assert_eq!(
        h.adapter.inspect(|workspace| workspace
            .recording_analysis()
            .unwrap()
            .analysis
            .window
            .start_seconds),
        3.0
    );
    open(&h, &second);
    assert!(!h.ui().get_has_recording_analysis());
    assert_eq!(h.ui().get_recording().name, "second.wav");
    h.ui().invoke_analyze_recording("0".into(), "2".into());
    h.wait_for_files();
    h.settle();
    let current = h.ui().get_recording_findings();
    assert!(current.facts.contains("2000 Hz"));
    assert!(current.facts.contains("Analyzed: 0.0–2.0 s"));
    assert!(!current.facts.contains("Analyzed: 3.0–5.0 s"));
}
