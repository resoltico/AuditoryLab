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
fn recording_wording_legend_and_window_hint_follow_analysis() {
    use auditorylab_app::core::measurement::{SPECTRUM_CHART_RANGE_HZ, SPECTRUM_PSD_FLOOR};
    use auditorylab_app::recording::AnalysisOptions;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("silent.wav");
    silence_file(&path, 4_000);
    let h = Harness::new();
    let ui = h.ui();
    ui.invoke_tab_changed(3);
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
    let title = format!("Spectrum · {low}–{high} Hz (log scale) · left blue, right orange");
    let spectrum = reveal_scrolled_control(&h, &title, "Recording content");
    assert_eq!(
        spectrum
            .accessible_string_property(AccessibleStringProperty::Label)
            .as_deref(),
        Some(title.as_str())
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
