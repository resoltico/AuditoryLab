//! Shared query counterexamples using actual authored classification and typed evidence.
use auditorylab_app::core::{
    ChannelRouting, Component, ComponentForm, ComponentId, DocumentIdentity, Recipe, Timestamp,
    rhythm::{Band, Method},
};
use auditorylab_app::discovery::query::{Direction, GroupBy, Scope, SortBy};
use auditorylab_app::document::recipe::{Origin, RecipeSnapshot};
use auditorylab_app::{
    discovery::collection::{CatalogQuery, DateRange, EntrySummary, EvidenceFacet, GroupLabel},
    document::origin::LibraryKey,
};
#[expect(
    clippy::unwrap_used,
    reason = "Curated UUID/time fixture construction must fail rather than silently substitute data"
)]
fn entry(id: u32, title: &str, nodes: Vec<Component>, modified: Option<&str>) -> EntrySummary {
    let document = DocumentIdentity {
        id: format!("00000000-0000-4000-8000-{id:012}").parse().unwrap(),
        created_at: None,
        modified_at: modified.map(|s| s.parse().unwrap()),
    };
    let mut recipe = Recipe::builder(document);
    recipe.content.description = Some(auditorylab_app::core::provenance::Description {
        title: title.into(),
        notes: None,
    });
    recipe.content.sound = {
        let fixture =
            auditorylab_core::test_support::FiniteFixture::new(finite(60.0), finite(0.1), nodes)
                .unwrap_or_else(|error| panic!("invalid sound fixture: {error}"));
        recipe.content.timing = fixture.timing;
        fixture.sound
    };
    let key = LibraryKey::User(recipe.document.id);
    let snapshot = RecipeSnapshot::new(Origin::Stream("fixture".into()), recipe.build().unwrap());
    EntrySummary::from_snapshot(key, &snapshot, None)
}
#[expect(
    clippy::unwrap_used,
    reason = "The fixture owner is a positive constant"
)]
fn pair(offset_hz: f64) -> Component {
    Component {
        id: ComponentId::new(7).unwrap(),
        form: ComponentForm {
            source: auditorylab_core::SoundSource::BinauralPair {
                first_hz: finite(200.0),
                offset_hz: finite(offset_hz),
                first_peak_dbfs: finite(-30.0),
                second_peak_dbfs: finite(-30.0),
            },
            modulation: None,
        },
    }
}
#[expect(
    clippy::unwrap_used,
    reason = "The fixture owner is a positive constant"
)]
fn am(rate_hz: f64) -> Component {
    Component {
        id: ComponentId::new(90).unwrap(),
        form: ComponentForm {
            source: auditorylab_core::SoundSource::Tone {
                frequency_hz: finite(1000.0),
                route: ChannelRouting::Both,
                peak_dbfs: finite(-30.0),
            },
            modulation: Some(auditorylab_app::core::Modulation::Sinusoidal {
                rate_hz: finite(rate_hz),
                depth: finite(1.0),
            }),
        },
    }
}
fn study_facet(source: &str, doi: Option<&str>, label: &str) -> EvidenceFacet {
    use auditorylab_core::provenance::{ConditionRole, EvidenceScope, Population};
    EvidenceFacet {
        source: source.into(),
        doi: doi.map(str::to_owned),
        label: Some(label.into()),
        scope: EvidenceScope::ReferenceCondition,
        population: Population::Human,
        role: ConditionRole::Test,
        measures: Vec::new(),
        population_detail: None,
    }
}

#[test]
fn study_groups_and_sort_share_canonical_dois_and_entry_local_sources() {
    let mut recorded = entry(1, "Recorded", vec![pair(2.0)], None);
    recorded.evidence = vec![
        study_facet("literal", Some("10.1000/a/b"), "Shared study"),
        study_facet("escaped", Some("10.1000/a%2fb"), "Same study"),
    ];
    let mut escaped = entry(2, "Alternate spelling", vec![pair(2.0)], None);
    escaped.evidence = vec![study_facet(
        "different-key",
        Some("10.1000/a%2fb"),
        "Shared study",
    )];
    let mut similar_key = entry(3, "Local source", vec![pair(2.0)], None);
    similar_key.evidence = vec![study_facet("10.1000/a/b", None, "Independent source")];
    let mut local_a = entry(4, "Local A", vec![pair(2.0)], None);
    local_a.evidence = vec![study_facet("reused", None, "Independent A")];
    let mut local_b = entry(5, "Local B", vec![pair(2.0)], None);
    local_b.evidence = vec![study_facet("reused", None, "Independent B")];
    // Two entries can carry versions of the same portable document.
    local_b.document_id = local_a.document_id;
    let mut ancestor = entry(6, "Ancestor only", vec![pair(2.0)], None);
    ancestor.evidence = vec![study_facet("ancestor", Some("10.1000/a/b"), "Ancestor")];
    ancestor.evidence[0].scope = auditorylab_core::provenance::EvidenceScope::Ancestor;
    let input = [
        local_b,
        similar_key,
        ancestor,
        escaped,
        recorded.clone(),
        local_a,
        recorded,
    ];
    let mut query = CatalogQuery {
        group_by: GroupBy::Study,
        sort: SortBy::Study,
        ..Default::default()
    };
    let result = query.execute(&input).unwrap();
    assert_eq!(
        result
            .entries
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        [
            "Alternate spelling",
            "Recorded",
            "Local source",
            "Local A",
            "Local B",
            "Ancestor only"
        ]
    );
    assert_eq!(
        result
            .groups
            .iter()
            .map(|group| group.key.clone())
            .collect::<Vec<_>>(),
        [
            "no-current-study".to_owned(),
            "study:10.1000/a/b".to_owned(),
            format!("study-local:{}:10.1000/a/b", input[1].key),
            format!("study-local:{}:reused", input[5].key),
            format!("study-local:{}:reused", input[0].key),
        ]
    );
    assert_eq!(
        result.groups[1].keys,
        [input[3].key.clone(), input[4].key.clone()]
    );
    assert_eq!(result.groups[2].keys, [input[1].key.clone()]);
    assert_eq!(result.groups[3].keys, [input[5].key.clone()]);
    assert_eq!(result.groups[4].keys, [input[0].key.clone()]);
    query.direction = Some(Direction::Desc);
    let result = query.execute(&input).unwrap();
    assert_eq!(
        result
            .entries
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        [
            "Local B",
            "Local A",
            "Local source",
            "Alternate spelling",
            "Recorded",
            "Ancestor only"
        ]
    );
    query.studies = vec!["https://doi.org/10.1000/a%2Fb".into()];
    let filtered = query.execute(&input).unwrap();
    assert_eq!(filtered.unique_count(), 2);
    assert_eq!(filtered.groups.len(), 1);
    assert_eq!(filtered.groups[0].key, "study:10.1000/a/b");
}

#[test]
fn shared_study_membership_is_unique_at_the_library_scan_cap() {
    let mut template = entry(1, "Shared", vec![pair(2.0)], None);
    template.evidence = vec![
        study_facet("first", Some("10.1000/a/b"), "Shared study"),
        study_facet("second", Some("10.1000/a%2fb"), "Same study"),
    ];
    // Exercise the normal 10,000-record scan cap without creating 10,000 sounds.
    let rows = (1..=10_000)
        .map(|id| {
            let mut row = template.clone();
            row.document_id = format!("00000000-0000-4000-8000-{id:012}").parse().unwrap();
            row.key = LibraryKey::User(row.document_id);
            row
        })
        .collect::<Vec<_>>();
    let query = CatalogQuery {
        group_by: GroupBy::Study,
        ..Default::default()
    };
    let result = query.execute(&rows).unwrap();
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].keys.len(), rows.len());
    assert!(
        result.groups[0]
            .keys
            .iter()
            .eq(rows.iter().map(|row| &row.key))
    );
}

#[test]
fn study_headings_use_agreed_labels_and_disambiguate_duplicate_titles() {
    let mut alpha = entry(1, "Alpha", vec![pair(2.0)], None);
    alpha.evidence = vec![study_facet("a", Some("10.1000/a/b"), "First wording")];
    let mut zulu = entry(2, "Zulu", vec![pair(2.0)], None);
    zulu.evidence = vec![study_facet("z", Some("10.1000/a%2fb"), "Second wording")];
    let mut local_a = entry(3, "Duplicate title", vec![pair(2.0)], None);
    local_a.evidence = vec![study_facet("shared-key", None, "Same displayed name")];
    let mut local_b = entry(4, "Duplicate title", vec![pair(2.0)], None);
    local_b.evidence.clone_from(&local_a.evidence);
    let mut local_copy = entry(5, "Duplicate title", vec![pair(2.0)], None);
    local_copy.evidence.clone_from(&local_a.evidence);
    local_copy.document_id = local_b.document_id;
    let mut no_match = local_copy.clone();
    no_match.evidence.clear();
    let input = [local_copy, zulu, local_b, alpha, local_a];

    for sort in [SortBy::Title, SortBy::Study] {
        for direction in [Direction::Asc, Direction::Desc] {
            let query = CatalogQuery {
                group_by: GroupBy::Study,
                sort,
                direction: Some(direction),
                ..Default::default()
            };
            let result = query.execute(&input).unwrap();
            assert_eq!(result.unique_count(), 5);
            assert_eq!(result.groups.len(), 4);
            assert_eq!(result.groups[0].keys.len(), 2);
            assert!(matches!(
                &result.groups[0].label,
                GroupLabel::Study { identity, label: None } if identity == "10.1000/a/b"
            ));
            for (group, entry) in result.groups[1..]
                .iter()
                .zip([&input[4], &input[2], &input[0]])
            {
                let expected = if entry.key == input[4].key {
                    entry.document_id.to_string()
                } else {
                    entry.key.to_string()
                };
                assert_eq!(group.keys, std::slice::from_ref(&entry.key));
                assert!(matches!(
                    &group.label,
                    GroupLabel::LocalStudy { recipe_title, recipe_identifier: Some(id), .. }
                        if recipe_title == "Duplicate title" && id == &expected
                ));
            }
        }
    }

    let mut agreement = input[1].clone();
    agreement.evidence[0].label = Some("  First wording  ".into());
    let controls = [agreement, input[3].clone(), no_match];
    let result = CatalogQuery {
        group_by: GroupBy::Study,
        ..Default::default()
    }
    .execute(&controls)
    .unwrap();
    assert!(matches!(
        &result.groups[1].label,
        GroupLabel::Study { label: Some(label), .. } if label == "First wording"
    ));
}

#[test]
fn correlated_rate_sort_and_groups_use_unique_actual_authored_keys() {
    let mixed = entry(1, "Mixed", vec![pair(2.0), am(40.0)], None);
    let lower = entry(2, "Lower gamma", vec![am(35.0)], None);
    let input = vec![mixed.clone(), lower, mixed];
    let mut q = CatalogQuery::default();
    q.rhythm.bands = vec![Band::Gamma];
    q.rhythm.methods = vec![Method::Binaural];
    assert_eq!(q.execute(&input).unwrap().unique_count(), 0);
    q.rhythm.methods = vec![Method::Sinusoidal];
    q.group_by = GroupBy::Band;
    let result = q.execute(&input).unwrap();
    assert_eq!(result.unique_count(), 2);
    assert_eq!(result.entries[0].title, "Lower gamma");
    assert_eq!(
        result.entries[1].title, "Mixed",
        "Gamma-filtered sorting must use 40, not the unrelated 2 Hz process"
    );
    assert!(
        result
            .groups
            .iter()
            .any(|g| g.key == "delta" && g.keys == vec![input[0].key.clone()])
    );
    assert_eq!(
        result
            .groups
            .iter()
            .find(|g| g.key == "gamma")
            .unwrap()
            .keys
            .len(),
        2
    );
    let counts = q.facet_counts(&input);
    assert_eq!(
        counts
            .bands
            .iter()
            .find(|(b, _)| *b == Band::Gamma)
            .unwrap()
            .1,
        2
    );
    assert_eq!(
        counts
            .methods
            .iter()
            .find(|(m, _)| *m == Method::Binaural)
            .unwrap()
            .1,
        0,
        "method alternatives retain the Gamma restriction and same-descriptor correlation"
    );
}
#[test]
fn evidence_filters_cannot_borrow_population_or_role_and_ancestors_never_assert_current_study() {
    use auditorylab_core::{
        provenance::BibliographySource, provenance::ConditionRole as R, provenance::Evidence,
        provenance::EvidenceScope as S, provenance::Population as P,
    };
    let mut recipe = auditorylab_app::document::editing::Draft::new()
        .unwrap()
        .recipe()
        .unwrap()
        .into_builder();
    recipe.content.sources = (0..3)
        .map(|i| BibliographySource {
            key: format!("study-{i}"),
            label: format!("Study {i}"),
            citation: "declared citation".into(),
            doi: Some(if i == 0 {
                "10.1000/a/../b".into()
            } else {
                format!("10.1000/study-{i}")
            }),
            url: None,
        })
        .collect();
    recipe.content.evidence = [
        (0, S::ReferenceCondition, P::Human, R::Test),
        (1, S::ReferenceCondition, P::Mouse, R::Comparison),
        (2, S::Ancestor, P::Human, R::Test),
    ]
    .into_iter()
    .map(|(n, scope, population, condition_role)| Evidence {
        source: format!("study-{n}"),
        scope,
        population,
        condition_role,
        population_detail: None,
        measures: Vec::new(),
        methods_locator: "Methods".into(),
        summary: if n == 2 {
            "unique ancestor phrase".into()
        } else {
            "source findings".into()
        },
        limitations: "not validation".into(),
        adaptation: "declared adaptation".into(),
    })
    .collect();
    let key = LibraryKey::User(recipe.document.id);
    let snapshot = RecipeSnapshot::new(Origin::Stream("fixture".into()), recipe.build().unwrap());
    let input = [EntrySummary::from_snapshot(key, &snapshot, None)];
    let mut q = CatalogQuery {
        studies: vec!["10.1000/a/../b".into()],
        roles: vec![R::Test],
        populations: vec![P::Mouse],
        ..Default::default()
    };
    assert_eq!(q.execute(&input).unwrap().unique_count(), 0);
    q.populations = vec![P::Human];
    assert_eq!(q.execute(&input).unwrap().unique_count(), 1);
    for selector in [
        "https://doi.org:443/10.1000/a/../b?Source=Example#Fig1",
        "http://doi.org/10.1000/a/../b#Fig1",
        "https://doi.org/10.1000/a%2F..%2Fb",
        "key:study-0",
    ] {
        q.studies = vec![selector.into()];
        assert_eq!(q.execute(&input).unwrap().unique_count(), 1, "{selector}");
    }
    for selector in [
        "10.1000/a/../b?Source=Example#Fig1",
        "doi:10.1000/a/../b#Fig1",
        "key:10.1000/a/../b",
        "https://doi.org/10.1000/a%252F..%252Fb",
    ] {
        q.studies = vec![selector.into()];
        assert_eq!(q.execute(&input).unwrap().unique_count(), 0, "{selector}");
    }
    q.studies = vec!["study-2".into()];
    assert_eq!(q.execute(&input).unwrap().unique_count(), 0);
    q.studies.clear();
    q.roles.clear();
    q.populations.clear();
    q.search = "unique ancestor phrase".into();
    assert_eq!(q.execute(&input).unwrap().unique_count(), 1);
}
#[test]
fn study_selectors_classify_doi_inputs_before_matching_source_keys() {
    use auditorylab_app::discovery::query::QueryError;

    let recipe = auditorylab_core::Recipe::parse(include_str!(
        "../../core/tests/fixtures/canonical/catalog/ioannou-2015-binaural-10-hz.toml"
    ))
    .unwrap();
    let key = LibraryKey::User(recipe.document().id);
    let snapshot = RecipeSnapshot::new(Origin::Stream("fixture".into()), recipe);
    let mut entry = EntrySummary::from_snapshot(key, &snapshot, None);
    entry.evidence[0].source = "10.1000/unrelated".into();

    let mut query = CatalogQuery::default();
    for (selector, count) in [
        ("10.1000/unrelated", 0),
        ("key:10.1000/unrelated", 1),
        ("10.1371/journal.pone.0129486", 1),
        ("  DOI:10.1371/JOURNAL.PONE.0129486  ", 1),
        (
            "  HTTPS://DOI.ORG:443/10.1371/journal.pone.0129486?example=1#Fig1  ",
            1,
        ),
        ("http://doi.org:80/10.1371/journal.pone.0129486", 1),
    ] {
        query.studies = vec![selector.into()];
        assert_eq!(
            query.count(std::slice::from_ref(&entry)).unwrap(),
            count,
            "{selector}"
        );
        assert_eq!(
            query
                .execute(std::slice::from_ref(&entry))
                .unwrap()
                .unique_count(),
            count
        );
    }

    for selector in [
        "  DOI:10.1000/  ",
        "https://doi.org:444/10.1371/journal.pone.0129486",
        "http://doi.org:443/10.1371/journal.pone.0129486",
        "https://doi.org.example.test/10.1371/journal.pone.0129486",
        "https://user@doi.org/10.1371/journal.pone.0129486",
        "https://example.test/10.1371/journal.pone.0129486",
        "ftp://doi.org/10.1371/journal.pone.0129486",
    ] {
        query.studies = vec![selector.into()];
        let expected = QueryError::Study {
            value: selector.into(),
        };
        assert_eq!(query.validate(), Err(expected.clone()));
        assert_eq!(query.count(std::slice::from_ref(&entry)), Err(expected));
        assert!(matches!(
            query.execute(std::slice::from_ref(&entry)),
            Err(QueryError::Study { .. })
        ));
        assert!(!query.matches(&entry));
    }

    entry.evidence[0].source = "https://doi.org:444/10.1000/key".into();
    query.studies = vec!["key:https://doi.org:444/10.1000/key".into()];
    assert!(query.matches(&entry));
    entry.evidence[0].source = "ioannou-2015".into();
    for selector in ["ioannou-2015", "key:ioannou-2015"] {
        query.studies = vec![selector.into()];
        assert!(query.matches(&entry));
    }
}

#[test]
fn date_nulls_stay_last_in_both_directions_and_ties_do_not_reverse() {
    let rows = vec![
        entry(1, "z", Vec::new(), Some("2026-10-24T06:00:00.123456789Z")),
        entry(
            2,
            "a",
            Vec::new(),
            Some("2026-10-24T09:00:00.123456789+03:00"),
        ),
        entry(3, "Unknown", Vec::new(), None),
        entry(
            4,
            "Earlier",
            Vec::new(),
            Some("2026-10-24T06:00:00.123456788Z"),
        ),
    ];
    let mut q = CatalogQuery {
        scope: Scope::User,
        sort: SortBy::Modified,
        ..Default::default()
    };
    for direction in [Direction::Asc, Direction::Desc] {
        q.direction = Some(direction);
        let result = q.execute(&rows).unwrap();
        assert_eq!(result.entries.last().unwrap().title, "Unknown");
        let same = result
            .entries
            .iter()
            .filter(|e| matches!(e.title.as_str(), "a" | "z"))
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>();
        assert_eq!(same, ["a", "z"]);
    }
    let from: Timestamp = "2026-10-24T06:00:00.123456789Z".parse().unwrap();
    q.modified = DateRange {
        from: Some(from),
        before: Some("2026-10-24T06:00:00.123456790Z".parse().unwrap()),
    };
    assert_eq!(q.execute(&rows).unwrap().unique_count(), 2);
    q.modified.before = Some(from);
    assert!(q.execute(&rows).is_err());
}
#[test]
fn duration_sort_starts_shortest_and_keeps_title_ties_ascending() {
    let rows = [
        ("long", 300.0),
        ("b tie", 60.0),
        ("short", 0.5),
        ("a tie", 60.0),
    ]
    .into_iter()
    .zip(1..)
    .map(|((title, seconds), id)| {
        let mut row = entry(id, title, Vec::new(), None);
        row.duration_seconds = seconds;
        row
    })
    .collect::<Vec<_>>();
    let mut q = CatalogQuery {
        sort: SortBy::Duration,
        ..Default::default()
    };
    assert_eq!(q.effective_sort(), (SortBy::Duration, Direction::Asc));
    let titles = |q: &CatalogQuery| {
        q.execute(&rows)
            .unwrap()
            .entries
            .iter()
            .map(|e| e.title.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(&q), ["short", "a tie", "b tie", "long"]);
    q.direction = Some(Direction::Desc);
    assert_eq!(titles(&q), ["long", "a tie", "b tie", "short"]);
}
#[test]
fn automatic_defaults_follow_scope_but_explicit_sort_is_retained() {
    let mut q = CatalogQuery::default();
    assert_eq!(q.effective_sort(), (SortBy::Rate, Direction::Asc));
    q.scope = Scope::User;
    assert_eq!(q.effective_sort(), (SortBy::Modified, Direction::Desc));
    q.sort = SortBy::Title;
    assert_eq!(q.effective_sort(), (SortBy::Title, Direction::Asc));
    q.scope = Scope::BuiltIn;
    assert_eq!(q.effective_sort(), (SortBy::Title, Direction::Asc));
    let mut external = entry(4, "temporary", Vec::new(), None);
    external.key =
        LibraryKey::External(auditorylab_app::document::origin::ExternalId::allocate().unwrap());
    let mut trashed = entry(5, "trash", Vec::new(), None);
    trashed.trashed = true;
    trashed.trashed_at = Some("2026-10-24T06:00:00Z".parse().unwrap());
    let active = entry(6, "active", Vec::new(), None);
    let input = [external, trashed, active];
    let mut all = CatalogQuery::default();
    assert_eq!(all.execute(&input).unwrap().unique_count(), 1);
    all.include_external = true;
    assert_eq!(all.execute(&input).unwrap().unique_count(), 2);
    all.scope = Scope::Trash;
    assert_eq!(all.execute(&input).unwrap().unique_count(), 1);
}

const fn finite(value: f64) -> auditorylab_core::Finite {
    match auditorylab_core::Finite::new(value) {
        Some(value) => value,
        None => panic!("nonfinite fixture value"),
    }
}

#[test]
fn search_indexes_actual_pulse_intent_and_modulation_on_pairs() {
    use auditorylab_core::{Modulation, PulseShape, PulseSpec, PulseWidth};
    let mut shaped = pair(6.0);
    shaped.form.modulation = Some(Modulation::Pulsed {
        pulse: PulseSpec {
            rate_hz: finite(10.0),
            width: PulseWidth::DutyCycle {
                fraction: finite(0.5),
            },
            shape: PulseShape::RaisedCosine {
                rise_seconds: finite(0.002),
                fall_seconds: finite(0.003),
            },
        },
    });
    let mut rectangular = shaped;
    let Some(Modulation::Pulsed { pulse }) = &mut rectangular.form.modulation else {
        panic!("specified pulse fixture");
    };
    pulse.shape = PulseShape::Rectangular {};
    pulse.width = PulseWidth::Duration {
        seconds: finite(0.05),
    };
    let input = [
        entry(1, "A", vec![shaped], None),
        entry(2, "B", vec![rectangular], None),
    ];
    for (search, titles) in [
        ("pulsed modulation", vec!["A", "B"]),
        ("raised cosine duty", vec!["A"]),
        ("rectangular duration", vec!["B"]),
        ("rectangular duty", vec![]),
        ("sinusoidal", vec![]),
    ] {
        let result = CatalogQuery {
            search: search.into(),
            ..Default::default()
        }
        .execute(&input)
        .unwrap();
        assert_eq!(
            result
                .entries
                .iter()
                .map(|e| e.title.as_str())
                .collect::<Vec<_>>(),
            titles,
            "{search}"
        );
    }
}

#[test]
fn isochronic_search_names_only_a_tone_under_pulsed_gain() {
    use auditorylab_core::{Modulation, SoundSource};
    let modulation = Some(Modulation::Pulsed {
        pulse: auditorylab_core::test_support::rectangular_pulse(10.0, 0.05),
    });
    let mut tone = am(8.0);
    tone.form.modulation = modulation;
    let mut train = tone;
    train.form.source = SoundSource::PulseTrain {
        pulse: auditorylab_core::test_support::rectangular_pulse(40.0, 0.001),
        route: ChannelRouting::Both,
        peak_dbfs: finite(-30.0),
    };
    let mut coupled = pair(6.0);
    coupled.form.modulation = modulation;
    let input = [
        entry(1, "A", vec![tone], None),
        entry(2, "B", vec![train], None),
        entry(3, "C", vec![coupled], None),
        entry(4, "D", vec![am(10.0)], None),
    ];
    let result = CatalogQuery {
        search: "isochronic 10".into(),
        ..Default::default()
    }
    .execute(&input)
    .unwrap();
    assert_eq!(
        result
            .entries
            .iter()
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>(),
        ["A"]
    );
}
