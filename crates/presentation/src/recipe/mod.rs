//! Shared descriptions of authored content and its research context.
use auditorylab_core::Component;
use auditorylab_core::ComponentForm;
use auditorylab_core::Modulation;
use auditorylab_core::Recipe;
use auditorylab_core::provenance::{BibliographySource, EvidenceScope, HttpLocator};
use std::fmt::Write as _;

/// A concise derived research view. Full records retain their explicit scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Research {
    /// Declared population/role context.
    pub studied_for: Option<String>,
    /// Findings with limitations.
    pub summary: Option<String>,
    /// What the study measured.
    pub measured: Option<String>,
    /// Primary source citation.
    pub citation: Option<String>,
    /// Explicit source URL, never fetched automatically.
    pub source_url: Option<String>,
    /// Primary methods locator.
    pub study: Option<String>,
    /// Disclosed adaptations.
    pub adaptation: Option<String>,
}
/// Plain-language purpose of a study condition: its declared detail, otherwise
/// its population and role. Lists and details use this one rule.
#[must_use]
pub fn studied_for(
    detail: Option<&str>,
    population: auditorylab_core::provenance::Population,
    role: auditorylab_core::provenance::ConditionRole,
) -> String {
    detail.map_or_else(
        || format!("{} study · {}", population.label(), role.label()),
        str::to_owned,
    )
}
/// The evidence record and source the research view describes: the first current
/// reference condition whose source is declared.
pub(crate) fn research_record(
    recipe: &Recipe,
) -> Option<(
    usize,
    &auditorylab_core::provenance::Evidence,
    &auditorylab_core::provenance::BibliographySource,
)> {
    recipe
        .evidence()
        .iter()
        .enumerate()
        .filter(|(_, e)| e.scope == EvidenceScope::ReferenceCondition)
        .find_map(|(index, e)| {
            recipe
                .sources()
                .iter()
                .find(|s| s.key == e.source)
                .map(|s| (index, e, s))
        })
}
/// Validated locator for the current reference condition.
#[must_use]
pub fn primary_locator(recipe: &Recipe) -> Option<HttpLocator> {
    research_record(recipe)?.2.locator()
}

fn further_sources<'a>(
    recipe: &'a Recipe,
    primary_key: Option<&'a str>,
) -> impl Iterator<Item = &'a BibliographySource> {
    recipe
        .sources()
        .iter()
        .filter(move |source| Some(source.key.as_str()) != primary_key)
}

/// One bibliography entry as shown in Recipe Details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    /// Name of the action for this source when a locator is available.
    pub action_label: String,
    /// Authored citation.
    pub text: String,
    /// Validated source address.
    pub locator: Option<HttpLocator>,
}

/// Sources in Details reading order, with the primary citation first when present.
pub fn citations(recipe: &Recipe) -> Vec<Citation> {
    let primary = research_record(recipe).map(|(_, _, source)| source);
    primary
        .into_iter()
        .chain(further_sources(
            recipe,
            primary.map(|source| source.key.as_str()),
        ))
        .map(|source| Citation {
            action_label: format!("Open source: {}", source.label),
            text: source.citation.clone(),
            locator: source.locator(),
        })
        .collect()
}
fn measures(evidence: &auditorylab_core::provenance::Evidence) -> Option<String> {
    (!evidence.measures.is_empty()).then(|| {
        evidence
            .measures
            .iter()
            .map(|measure| measure.label())
            .collect::<Vec<_>>()
            .join(", ")
    })
}
fn describe_research(
    e: &auditorylab_core::provenance::Evidence,
    s: &auditorylab_core::provenance::BibliographySource,
) -> Research {
    Research {
        studied_for: Some(studied_for(
            e.population_detail.as_deref(),
            e.population,
            e.condition_role,
        )),
        summary: Some(format!("{} {}", e.summary, e.limitations)),
        measured: measures(e),
        citation: Some(s.citation.clone()),
        source_url: s.locator().map(|locator| locator.as_str().to_owned()),
        study: Some(e.methods_locator.clone()),
        adaptation: Some(e.adaptation.clone()),
    }
}

/// Primary reference condition, independently of the recipe's optional description.
pub(crate) fn research(recipe: &Recipe) -> Option<Research> {
    research_record(recipe).map(|(_, evidence, source)| describe_research(evidence, source))
}

pub(crate) fn ancestor_research_note(recipe: &Recipe) -> Option<&'static str> {
    recipe
        .evidence()
        .iter()
        .any(|e| e.scope == EvidenceScope::Ancestor)
        .then_some(auditorylab_core::vocabulary::ANCESTOR_RESEARCH_NOTE)
}

/// Evidence records and sources the research view does not describe, such as
/// ancestor findings, each rendered once with its scope and study key.
fn further_evidence(recipe: &Recipe, primary: Option<(usize, &str)>) -> String {
    let mut text = String::new();
    for (index, e) in recipe.evidence().iter().enumerate() {
        if primary.is_some_and(|(used, _)| used == index) {
            continue;
        }
        let _ = write!(
            text,
            "Further evidence ({}, {}):\nStudied for: {}\nSummary: {} {}\nStudy: {}\n\
            Adaptation: {}\n",
            e.scope.label(),
            e.source,
            studied_for(
                e.population_detail.as_deref(),
                e.population,
                e.condition_role
            ),
            e.summary,
            e.limitations,
            e.methods_locator,
            e.adaptation
        );
        if let Some(measured) = measures(e) {
            let _ = writeln!(text, "Measured: {measured}");
        }
    }
    let primary_source = primary.map(|(_, source)| source);
    for source in further_sources(recipe, primary_source) {
        let name = if source.label.trim().is_empty() {
            &source.key
        } else {
            &source.label
        };
        let _ = writeln!(text, "Further source ({name}): {}", source.citation);
        if let Some(link) = source.locator() {
            let _ = writeln!(text, "Link: {}", link.as_str());
        }
    }
    text
}

/// Describe one authored component without compiling it at a sample rate.
#[must_use]
pub fn component(component: &Component) -> String {
    let form = component.form;
    let mut text = if let Some(pair) = form.pair() {
        format!(
            "{}, first {} Hz, beat offset {} Hz, second {} Hz, peaks {} / {} dBFS",
            form.pair_kind()
                .unwrap_or_else(|| unreachable!("pair source"))
                .phrase(),
            pair.first_hz,
            pair.offset_hz,
            pair.first_hz.get() + pair.offset_hz.get(),
            pair.first_peak_dbfs,
            pair.second_peak_dbfs
        )
    } else {
        voice(form)
    };
    if let Some(modulation) = form.modulation {
        let _ = write!(
            text,
            ", {}",
            match modulation {
                Modulation::Sinusoidal { rate_hz, depth } => format!(
                    "sinusoidal AM {rate_hz} Hz, depth {}%",
                    crate::compact_number(depth.get() * 100.0)
                ),
                Modulation::Pulsed { pulse } => format!(
                    "shared pulsed modulation {}",
                    crate::sound::pulse_spec(pulse)
                ),
            }
        );
    }
    text
}
fn voice(form: ComponentForm) -> String {
    let carrier = match form.source {
        auditorylab_core::SoundSource::Tone { frequency_hz, .. } => {
            format!("tone {frequency_hz} Hz")
        }
        auditorylab_core::SoundSource::PulseTrain { pulse, .. } => {
            format!("pulse train {}", crate::sound::pulse_spec(pulse))
        }
        _ => unreachable!("primitive source"),
    };
    format!(
        "{carrier}, peak {} dBFS, {}",
        form.get(auditorylab_core::ParameterId::PeakLevel)
            .unwrap_or_else(|| unreachable!("primitive level")),
        form.route()
            .unwrap_or_else(|| unreachable!("primitive route"))
            .phrase()
    )
}

mod render;
pub use render::*;

#[cfg(test)]
mod tests;
