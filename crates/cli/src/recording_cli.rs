//! Recording measurements for `auditorylab analyze`.
use super::{CliError, library_cli::print_json, output, prose};
use auditorylab_app::recording::{AnalysisOptions, RecordingError};
use auditorylab_presentation::{Explain, report::Report};
use std::path::Path;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum RecordingFormat {
    Text,
    Json,
    JsonWithCoverage,
}
impl RecordingFormat {
    pub(super) fn json(self) -> bool {
        matches!(self, Self::Json | Self::JsonWithCoverage)
    }
}

pub(super) fn analyze(
    path: &Path,
    format: RecordingFormat,
    seconds: u32,
    start: u32,
) -> Result<(), CliError> {
    let cancel = auditorylab_app::job::Cancel::default();
    let request = cancel.clone();
    super::on_interrupt(move || request.request())?;
    let progress = auditorylab_app::job::Progress::default();
    let recording = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            auditorylab_app::services::analyze_recording(
                path,
                AnalysisOptions {
                    start_seconds: start,
                    seconds: Some(seconds),
                },
                &cancel,
                &progress,
            )
        });
        let started = std::time::Instant::now();
        let mut last = None;
        let mut last_phase = None;
        while !worker.is_finished() {
            let phase = progress.phase();
            if last_phase != Some(phase) {
                use std::io::Write;
                let _ = writeln!(
                    std::io::stderr().lock(),
                    "{}",
                    auditorylab_presentation::recording::progress_phase(phase)
                );
                last_phase = Some(phase);
            }
            let percent = progress
                .frames()
                .saturating_mul(100)
                .checked_div(progress.total())
                .map(|p| p.min(100));
            if percent != last && started.elapsed().as_millis() >= 250 {
                if let Some(percent) = percent {
                    eprintln!("Analyzing: {percent}%");
                }
                last = percent;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        worker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })?;
    match format {
        RecordingFormat::Json => print_json(&Report::analyzed_recording(&recording))?,
        RecordingFormat::JsonWithCoverage => {
            print_json(&Report::analyzed_recording_with_coverage(&recording))?;
        }
        RecordingFormat::Text => output(
            format!(
                "{}\n",
                prose(&auditorylab_presentation::recording::analysis_description(
                    &recording
                ))
            )
            .as_bytes(),
        )?,
    }
    Ok(())
}

pub(super) fn duration_help() -> String {
    format!(
        "Measure at most this many whole seconds ({min}–{max})",
        min = AnalysisOptions::MIN_SECONDS,
        max = AnalysisOptions::MAX_SECONDS,
    )
}

pub(super) fn start_help() -> String {
    format!(
        "Absolute starting second in the recording ({min}–{max})",
        min = AnalysisOptions::MIN_START_SECONDS,
        max = AnalysisOptions::MAX_START_SECONDS,
    )
}

// Clap applies defaults to omitted options. An explicitly supplied value is required.
fn parse_seconds(
    text: &str,
    parse: impl FnOnce(&str) -> Result<u32, RecordingError>,
) -> Result<u32, String> {
    if text.is_empty() {
        return Err(RecordingError::InvalidWindow.explain());
    }
    parse(text).map_err(|error| error.explain())
}

pub(super) fn parse_duration(text: &str) -> Result<u32, String> {
    parse_seconds(text, |text| {
        AnalysisOptions::from_text("", text).map(AnalysisOptions::effective_seconds)
    })
}

pub(super) fn parse_start(text: &str) -> Result<u32, String> {
    parse_seconds(text, |text| {
        AnalysisOptions::from_text(text, "").map(|options| options.start_seconds)
    })
}
