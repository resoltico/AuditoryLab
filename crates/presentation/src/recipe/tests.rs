use super::*;

use auditorylab_core::catalog;
use std::collections::BTreeMap;

#[test]
fn doi_resolver_keeps_reserved_identifier_characters_in_the_path() {
    let recipe = Recipe::parse(include_str!(
        "../../../core/tests/fixtures/recipes/ioannou-2015-binaural-40-hz.toml"
    ))
    .unwrap();
    let mut builder = recipe.into_builder();
    let source = &mut builder.content.sources[0];
    source.doi = Some("10.1000/res#test?with\\slash%25".into());
    source.url = None;
    let recipe = builder.build().unwrap();
    let expected = "https://doi.org/10.1000/res%23test%3Fwith%5Cslash%25";
    assert_eq!(
        recipe.sources()[0].doi.as_deref(),
        Some("10.1000/res#test?with\\slash%25")
    );
    assert_eq!(
        citations(&recipe)[0].locator.as_ref().unwrap().as_str(),
        expected
    );
    assert_eq!(
        research(&recipe).unwrap().source_url.as_deref(),
        Some(expected)
    );
}

#[test]
fn display_about_uses_population_and_condition_labels_for_every_declaration() {
    let source = auditorylab_core::catalog::ENTRIES
        .iter()
        .find_map(|entry| {
            let recipe = Recipe::parse(&entry.text()).unwrap();
            recipe
                .evidence()
                .iter()
                .any(|e| e.scope == auditorylab_core::provenance::EvidenceScope::ReferenceCondition)
                .then_some(recipe)
        })
        .unwrap();
    for population in auditorylab_core::provenance::Population::ALL {
        for role in auditorylab_core::provenance::ConditionRole::ALL {
            let mut builder = source.clone().into_builder();
            let evidence = builder
                .content
                .evidence
                .iter_mut()
                .find(|e| {
                    e.scope == auditorylab_core::provenance::EvidenceScope::ReferenceCondition
                })
                .unwrap();
            evidence.population = population;
            evidence.population_detail = None;
            evidence.condition_role = role;
            let text = research(&builder.build().unwrap())
                .unwrap()
                .studied_for
                .unwrap();
            assert_eq!(
                text,
                format!("{} study · {}", population.label(), role.label())
            );
            assert!(!text.contains("OtherAnimal") && !text.contains("NotApplicable"));
        }
    }
}

fn printable_about_value(value: &str) -> bool {
    value
        .chars()
        .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

#[test]
fn descriptive_text_supports_unicode_quotes_and_multiline() {
    assert!(printable_about_value("Rīga \"quoted\"\nline\ttab"));
    assert!(!printable_about_value("escape\u{1b}"));
}

#[test]
fn every_entry_states_all_about_text_and_one_source_has_one_citation() {
    let mut citations = BTreeMap::new();
    for entry in catalog::ENTRIES {
        let recipe = Recipe::parse(&entry.text()).unwrap();
        let field = |name: &str, value: &Option<String>| {
            value
                .clone()
                .unwrap_or_else(|| panic!("{}: no {name}", entry.id))
        };
        let research = research(&recipe).unwrap();
        let citation = field("citation", &research.citation);
        let source_url = field("source_url", &research.source_url);
        for (name, value) in [
            ("title", recipe.description().unwrap().title.clone()),
            ("studied_for", field("studied_for", &research.studied_for)),
            ("summary", field("summary", &research.summary)),
            ("citation", citation.clone()),
            ("source_url", source_url.clone()),
            ("study", field("study", &research.study)),
            ("adaptation", field("adaptation", &research.adaptation)),
        ] {
            assert!(!value.trim().is_empty(), "{}: empty {name}", entry.id);
            // Human text permits Unicode and TOML escaping; control bytes remain invalid.
            assert!(printable_about_value(&value), "{}: {name}", entry.id);
        }
        assert!(
            source_url.starts_with("https://doi.org/10."),
            "{}",
            entry.id
        );
        let year = entry
            .id
            .split('-')
            .find(|part| part.len() == 4 && part.bytes().all(|b| b.is_ascii_digit()))
            .unwrap();
        assert!(citation.contains(&format!("({year})")), "{}", entry.id);
        let first = citations
            .entry(source_url.clone())
            .or_insert_with(|| citation.clone());
        assert_eq!(*first, citation, "{}", entry.id);
    }
}

#[test]
fn authored_descriptions_are_used_by_snapshot_details_and_invalid_reports() {
    use auditorylab_app::document::recipe::Origin;
    use auditorylab_app::document::recipe::RecipeSnapshot;
    use auditorylab_core::ComponentId;
    use auditorylab_core::DocumentIdentity;
    use auditorylab_core::SampleRate;

    for (form, expected) in authored_description_cases() {
        let c = Component {
            id: ComponentId::new(7).unwrap(),
            form,
        };
        assert_eq!(component(&c), expected);
        let mut candidate = Recipe::builder(DocumentIdentity {
            id: "00000000-0000-4000-8000-000000000001".parse().unwrap(),
            created_at: None,
            modified_at: None,
        });
        candidate.content.sound = {
            let fixture = auditorylab_app::core::test_support::FiniteFixture::new(
                finite(2.0),
                finite(0.1),
                vec![c],
            )
            .unwrap_or_else(|error| panic!("invalid sound fixture: {error}"));
            candidate.content.timing = fixture.timing;
            fixture.sound
        };
        let recipe = candidate.build().unwrap();
        let snapshot = RecipeSnapshot::new(Origin::Stream("test".into()), recipe);
        assert!(crate::snapshot_details_at(&(snapshot), SampleRate::DEFAULT).contains(expected));
        if snapshot.at(SampleRate::DEFAULT).is_err() {
            assert!(crate::snapshot_description(&(snapshot)).contains(expected));
        }
    }
}

#[test]
fn notes_only_copies_keep_notes_once_and_generate_neutral_attribution() {
    use auditorylab_app::document::editing::Draft;
    use auditorylab_app::document::recipe::Origin;
    use auditorylab_app::document::recipe::RecipeSnapshot;
    use auditorylab_core::DocumentIdentity;
    use auditorylab_core::provenance::Description;
    for (notes, attribution) in [
        (None, "Independent copy of the source recipe."),
        (Some(""), "Independent copy of the source recipe."),
        (Some("  "), "Independent copy of the source recipe."),
        (Some("Parent notes."), "Parent notes."),
    ] {
        let mut candidate = Recipe::builder(DocumentIdentity {
            id: "00000000-0000-4000-8000-000000000001".parse().unwrap(),
            created_at: None,
            modified_at: None,
        });
        candidate.content.description = Some(Description {
            title: "Parent".into(),
            notes: notes.map(str::to_owned),
        });
        let recipe = candidate.build().unwrap();
        let snapshot = RecipeSnapshot::new(Origin::Stream("test".into()), recipe);
        let mut draft = Draft::from_snapshot(&snapshot).unwrap();
        let copy = draft.recipe().unwrap();
        assert_eq!(copy.lineage().last().unwrap().note, attribution);
        assert_eq!(
            copy.lineage().last().unwrap().document_id,
            Some(snapshot.recipe().document().id)
        );
        let copy = RecipeSnapshot::new(Origin::Stream("test".into()), copy);
        let display = snapshot_description(&copy);
        assert!(display.contains("Based on: Parent"));
        assert!(!display.contains("Research findings"));
        assert_eq!(
            display.matches("Parent notes.").count(),
            usize::from(notes == Some("Parent notes."))
        );
        if notes == Some("Parent notes.") {
            draft.set_summary("Edited notes.".into());
            let edited =
                RecipeSnapshot::new(Origin::Stream("test".into()), draft.recipe().unwrap());
            let display = snapshot_description(&edited);
            assert!(display.contains("Sound notes: Edited notes."));
            assert!(display.contains("Ancestor note: Parent notes."));
        }
    }
}

#[test]
fn primary_research_and_further_sources_render_once_with_or_without_description() {
    use auditorylab_app::document::recipe::{Origin, RecipeSnapshot};
    use auditorylab_core::SampleRate;
    let fixture =
        include_str!("../../../core/tests/fixtures/recipes/ioannou-2015-binaural-40-hz.toml");
    let mut recipe = Recipe::parse(fixture).unwrap().into_builder();
    recipe
        .content
        .sources
        .push(auditorylab_core::provenance::BibliographySource {
            key: "further".into(),
            label: "Further bibliography".into(),
            citation: "Distinct further citation.".into(),
            doi: None,
            url: Some("https://example.com/further".into()),
        });
    for description in [recipe.content.description.clone(), None] {
        let mut builder = recipe.clone();
        builder.content.description = description;
        let snapshot = RecipeSnapshot::new(Origin::Stream("test".into()), builder.build().unwrap());
        for text in [
            snapshot_description(&snapshot),
            snapshot_details_at(&snapshot, SampleRate::DEFAULT),
        ] {
            for expected in [
                "Evidence scope: Reference condition",
                "The study reported its clearest frequency-following result",
                "Electrical Brain Responses to an Auditory Illusion",
                "https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0129486",
                "Distinct further citation.",
            ] {
                assert_eq!(text.matches(expected).count(), 1, "{expected}: {text}");
            }
        }
    }

    recipe.content.evidence.clear();
    let bibliography_only = research_context(&recipe.build().unwrap());
    assert!(bibliography_only.contains("Distinct further citation."));
    assert!(!bibliography_only.contains("Evidence scope:"));
    assert!(!bibliography_only.contains("Research findings"));
}

#[cfg(test)]
const fn finite(value: f64) -> auditorylab_core::Finite {
    match auditorylab_core::Finite::new(value) {
        Some(value) => value,
        None => panic!("nonfinite fixture value"),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "Literal oracle specifies all seven authored source/modulation descriptions"
)]
fn authored_description_cases() -> [(ComponentForm, &'static str); 7] {
    use auditorylab_core::{ChannelRouting, Pair};
    let plain = ComponentForm {
        source: auditorylab_app::core::SoundSource::Tone {
            frequency_hz: finite(437.0),
            route: ChannelRouting::Left,
            peak_dbfs: finite(-24.0),
        },
        modulation: None,
    };
    let pair = Pair {
        first_hz: finite(200.0),
        offset_hz: finite(-6.0),
        first_peak_dbfs: finite(-20.0),
        second_peak_dbfs: finite(-30.0),
    };
    [
        (plain, "tone 437 Hz, peak -24 dBFS, left channel"),
        (
            {
                let mut form = plain;
                form.set_modulation(Some(Modulation::Sinusoidal {
                    rate_hz: finite(7.0),
                    depth: finite(0.5),
                }));
                form
            },
            "tone 437 Hz, peak -24 dBFS, left channel, sinusoidal AM 7 Hz, depth 50%",
        ),
        (
            {
                let mut form = plain;
                form.set_modulation(Some(Modulation::Pulsed {
                    pulse: auditorylab_app::core::PulseSpec {
                        rate_hz: finite(7.0),
                        width: auditorylab_app::core::PulseWidth::Duration {
                            seconds: finite(0.01),
                        },
                        shape: auditorylab_app::core::PulseShape::Rectangular {},
                    },
                }));
                form
            },
            "tone 437 Hz, peak -24 dBFS, left channel, shared pulsed modulation 7 pulses/s · \
                requested 10 ms fixed window · rectangular",
        ),
        (
            {
                let base = plain;
                ComponentForm {
                    source: auditorylab_app::core::SoundSource::PulseTrain {
                        route: base.route().unwrap(),
                        peak_dbfs: base.get(auditorylab_core::ParameterId::PeakLevel).unwrap(),
                        pulse: auditorylab_app::core::PulseSpec {
                            rate_hz: finite(7.0),
                            width: auditorylab_app::core::PulseWidth::Duration {
                                seconds: finite(0.01),
                            },
                            shape: auditorylab_app::core::PulseShape::Rectangular {},
                        },
                    },
                    modulation: base.modulation(),
                }
            },
            "pulse train 7 pulses/s · requested 10 ms fixed window · rectangular, peak -24 dBFS, \
                left channel",
        ),
        (
            {
                ComponentForm {
                    source: auditorylab_app::core::SoundSource::BinauralPair {
                        first_hz: pair.first_hz,
                        offset_hz: pair.offset_hz,
                        first_peak_dbfs: pair.first_peak_dbfs,
                        second_peak_dbfs: pair.second_peak_dbfs,
                    },
                    modulation: None,
                }
            },
            "binaural pair, first 200 Hz, beat offset -6 Hz, second 194 Hz, peaks -20 / -30 dBFS",
        ),
        (
            {
                let pair = Pair {
                    offset_hz: finite(6.0),
                    ..pair
                };
                ComponentForm {
                    source: auditorylab_app::core::SoundSource::MonauralPair {
                        route: ChannelRouting::Right,
                        first_hz: pair.first_hz,
                        offset_hz: pair.offset_hz,
                        first_peak_dbfs: pair.first_peak_dbfs,
                        second_peak_dbfs: pair.second_peak_dbfs,
                    },
                    modulation: None,
                }
            },
            "monaural pair, first 200 Hz, beat offset 6 Hz, second 206 Hz, peaks -20 / -30 dBFS",
        ),
        (
            {
                let base = plain;
                ComponentForm {
                    source: auditorylab_app::core::SoundSource::Tone {
                        frequency_hz: finite(-437.0),
                        route: base.route().unwrap(),
                        peak_dbfs: base.get(auditorylab_core::ParameterId::PeakLevel).unwrap(),
                    },
                    modulation: base.modulation(),
                }
            },
            "tone -437 Hz, peak -24 dBFS, left channel",
        ),
    ]
}
