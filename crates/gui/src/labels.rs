//! Presentation wording and desktop control labels.
use auditorylab_app::vocabulary::Operation;
pub(crate) const fn transport_labels() -> [&'static str; 3] {
    [
        auditorylab_presentation::workspace::operation_label(Operation::PlaySelectedSound),
        auditorylab_presentation::workspace::operation_label(Operation::PlayLive),
        auditorylab_presentation::workspace::operation_label(Operation::Stop),
    ]
}

/// Bind wording owned by the application and shared presentation.
pub(crate) fn initialize_presentation(terms: &crate::generated::Terms<'_>) {
    use auditorylab_app::{learning::Topic, recording::AnalysisOptions};
    use auditorylab_presentation as text;
    let spectrum = text::recording::spectrum_labels();
    let [low, center, high] = spectrum.ticks;
    terms.set_caption_axis_negative_one(format!("{}1", text::numbers::MINUS_SIGN).into());
    terms.set_caption_start_here(text::learning::heading(Topic::Overview).into());
    terms.set_caption_build_a_sound(text::learning::BUILD_A_SOUND.into());
    terms.set_caption_build_a_sound_description(text::learning::BUILD_A_SOUND_DESCRIPTION.into());
    terms.set_caption_first_component_guidance(text::learning::FIRST_COMPONENT_GUIDANCE.into());
    terms.set_caption_band_spectra_description(text::learning::BAND_SPECTRA_DESCRIPTION.into());
    terms.set_caption_band_spectra_caption(text::learning::BAND_SPECTRA_CAPTION.into());
    terms.set_caption_band_trace_caption(text::learning::band_trace_caption().into());
    terms.set_caption_band_contexts(text::learning::BAND_CONTEXTS.into());
    terms.set_caption_onboarding_notice_title(text::errors::ONBOARDING_NOTICE_TITLE.into());
    terms.set_caption_onboarding_notice_summary(text::errors::ONBOARDING_NOTICE_SUMMARY.into());
    terms.set_caption_recording(text::recording::RECORDING.into());
    terms.set_caption_analysis_summary(text::recording::SUMMARY.into());
    terms.set_caption_analysis_tones(text::recording::TONES.into());
    terms.set_caption_analysis_ears(text::recording::EARS.into());
    terms.set_caption_analysis_pulsing(text::recording::PULSING.into());
    terms.set_caption_analysis_low_tones(text::recording::LOW_TONES.into());
    terms.set_caption_analysis_stereo(text::recording::STEREO.into());
    terms.set_caption_analysis_limits(text::recording::LIMITS.into());
    terms.set_caption_analysis_window_hint(text::recording::window_hint().into());
    terms.set_caption_analysis_start_default(
        AnalysisOptions::DEFAULT_START_SECONDS.to_string().into(),
    );
    terms.set_caption_analysis_length_default(AnalysisOptions::DEFAULT_SECONDS.to_string().into());
    terms.set_caption_cancel_analysis(text::recording::CANCEL_ANALYSIS.into());
    terms.set_caption_spectrum_title(spectrum.title.into());
    terms.set_caption_spectrum_low(low.into());
    terms.set_caption_spectrum_center(center.into());
    terms.set_caption_spectrum_high(high.into());
    terms.set_caption_spectrum_density(spectrum.density.into());
}
