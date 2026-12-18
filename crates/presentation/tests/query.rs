//! Shared search and correlated query behavior for built-in and external origins.

use auditorylab_app::document::recipe::{Origin, RecipeSnapshot};
#[expect(
    clippy::unwrap_used,
    reason = "Controlled search fixture has no invalid date ranges"
)]
fn matches_search(snapshot: &RecipeSnapshot, search: &str) -> bool {
    let entry = auditorylab_app::discovery::collection::EntrySummary::from_snapshot(
        auditorylab_app::document::origin::LibraryKey::BuiltIn(
            auditorylab_core::catalog::CatalogId::new("fixture").unwrap(),
        ),
        snapshot,
        None,
    );
    !auditorylab_app::discovery::collection::CatalogQuery {
        search: search.into(),
        ..Default::default()
    }
    .execute(&[entry])
    .unwrap()
    .entries
    .is_empty()
}
#[test]
fn normalized_text_terms_are_anded_and_numeric_terms_are_not_substrings() {
    let mut recipe = auditorylab_app::document::editing::Draft::new()
        .unwrap()
        .recipe()
        .unwrap()
        .into_builder();
    recipe.content.sound = {
        let fixture = auditorylab_app::core::test_support::FiniteFixture::new(
            finite(60.0),
            finite(0.1),
            (vec![auditorylab_app::core::ComponentForm {
                source: auditorylab_app::core::SoundSource::Tone {
                    frequency_hz: finite(200.0),
                    route: auditorylab_app::core::ChannelRouting::Both,
                    peak_dbfs: finite(-30.0),
                },
                modulation: Some(auditorylab_app::core::Modulation::Sinusoidal {
                    rate_hz: finite(20.0),
                    depth: finite(1.0),
                }),
            }])
            .into_iter()
            .enumerate()
            .map(|(index, voice)| auditorylab_core::Component {
                id: auditorylab_core::ComponentId::numbered(index).unwrap(),
                form: voice,
            })
            .collect(),
        )
        .unwrap_or_else(|error| panic!("invalid sound fixture: {error}"));
        recipe.content.timing = fixture.timing;
        fixture.sound
    };
    recipe.content.description = Some(auditorylab_app::core::provenance::Description {
        title: "Rīga reference 2015".into(),
        notes: Some("two words".into()),
    });
    recipe.document.id = "20abcdef-0000-4000-8000-000000000001".parse().unwrap();
    let snapshot = RecipeSnapshot::new(Origin::Stream("external".into()), recipe.build().unwrap());
    for search in [
        "RĪGA",
        "Ri\u{304}ga",
        "two words",
        "20",
        "20.0",
        "rīga 20",
        "2015",
    ] {
        assert!(matches_search(&snapshot, search), "{search}");
    }
    assert!(matches_search(
        &snapshot,
        "20abcdef-0000-4000-8000-000000000001"
    ));
    for search in ["2", "201", "two absent", "rīga 19"] {
        assert!(!matches_search(&snapshot, search), "{search}");
    }
    let mut steady = snapshot.recipe().clone().into_builder();
    let component = steady.content.sound.components()[0];
    let mut form = component.form;
    form.set_modulation(None);
    steady.content.sound.replace(component.id, form).unwrap();
    let steady = RecipeSnapshot::new(Origin::Stream("steady".into()), steady.build().unwrap());
    assert!(
        !matches_search(&steady, "20"),
        "200 Hz and 2015 must not match 20"
    );
}

#[test]
fn search_excludes_generated_labels_and_unknown_date_captions() {
    use auditorylab_app::core::{
        ChannelRouting, Component, ComponentForm, ComponentId, provenance::Description,
    };
    let mut recipe = auditorylab_app::document::editing::Draft::new()
        .unwrap()
        .recipe()
        .unwrap()
        .into_builder();
    recipe.document.created_at = None;
    recipe.document.modified_at = None;
    recipe.content.description = Some(Description {
        title: "Reference".into(),
        notes: None,
    });
    recipe.content.sound = {
        let fixture = auditorylab_app::core::test_support::FiniteFixture::new(
            recipe.content.timing.duration_seconds,
            recipe.content.timing.fade_seconds,
            vec![Component {
                id: ComponentId::new(1).unwrap(),
                form: ComponentForm {
                    source: auditorylab_app::core::SoundSource::Tone {
                        frequency_hz: finite(200.0),
                        route: ChannelRouting::Both,
                        peak_dbfs: finite(-30.0),
                    },
                    modulation: None,
                },
            }],
        )
        .unwrap_or_else(|error| panic!("invalid sound fixture: {error}"));
        recipe.content.timing = fixture.timing;
        fixture.sound
    };
    let snapshot = RecipeSnapshot::new(Origin::Stream("fixture".into()), recipe.build().unwrap());
    // These captions are deliberately present in display output, not authored facts.
    assert!(auditorylab_presentation::snapshot_description(&(snapshot)).contains("Document:"));
    assert!(
        auditorylab_presentation::analysis_summary(snapshot.nominal()).contains("No rhythmic rate")
    );
    for caption in ["unknown", "document", "rhythmic"] {
        assert!(
            !matches_search(&snapshot, caption),
            "display-only caption {caption}"
        );
    }
    assert!(matches_search(&snapshot, "steady_tone 200"));
}

const fn finite(value: f64) -> auditorylab_core::Finite {
    match auditorylab_core::Finite::new(value) {
        Some(value) => value,
        None => panic!("nonfinite fixture value"),
    }
}

#[test]
fn group_labels_preserve_human_captions_and_machine_identity() {
    use auditorylab_app::discovery::collection::{Collection, GroupLabel, ResultGroup};
    use auditorylab_app::discovery::query::RhythmState;
    use auditorylab_core::rhythm::{Band, Method};
    for (label, expected) in [
        (GroupLabel::Band(Band::Gamma), "Gamma"),
        (GroupLabel::Method(Method::Sinusoidal), "Sinusoidal AM"),
        (GroupLabel::State(RhythmState::None), "No rhythmic rate"),
        (GroupLabel::NoMethod, "No declared method"),
        (
            GroupLabel::Study {
                identity: "10.1234/study".into(),
                label: None,
            },
            "10.1234/study",
        ),
        (
            GroupLabel::Study {
                identity: "10.1234/study".into(),
                label: Some("Author et al. 2020".into()),
            },
            "Author et al. 2020 · 10.1234/study",
        ),
        (
            GroupLabel::LocalStudy {
                source: "local-key".into(),
                label: Some("local-key".into()),
                recipe_title: "A sound".into(),
                recipe_identifier: None,
            },
            "local-key · Recipe: A sound",
        ),
        (
            GroupLabel::LocalStudy {
                source: "local-key".into(),
                label: Some("A study".into()),
                recipe_title: "A sound".into(),
                recipe_identifier: Some("external:2".into()),
            },
            "A study · local-key · Recipe: A sound (external:2)",
        ),
        (GroupLabel::NoStudy, "No current study declaration"),
        (GroupLabel::Collection(Collection::BuiltIn), "Built-in"),
        (GroupLabel::Collection(Collection::User), "User"),
        (GroupLabel::Collection(Collection::External), "Open files"),
    ] {
        let group = ResultGroup {
            key: "independent-machine-key".into(),
            label,
            keys: Vec::new(),
        };
        let report = auditorylab_presentation::report::GroupReport::from_groups(
            std::slice::from_ref(&group),
        )
        .next()
        .unwrap();
        let value = serde_json::to_value(report).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "key": "independent-machine-key",
                "label": expected,
                "keys": []
            })
        );
    }
}

#[test]
fn group_captions_reserve_authored_labels_and_qualify_display_collisions() {
    use auditorylab_app::discovery::collection::{GroupLabel, ResultGroup};
    use auditorylab_app::discovery::query::SortBy;
    use auditorylab_app::workspace::LibraryRowView;
    use auditorylab_presentation::{library, report::GroupReport};
    let study = |key: &str, source: &str, label: &str, title: &str| ResultGroup {
        key: key.into(),
        label: GroupLabel::LocalStudy {
            source: source.into(),
            label: Some(label.into()),
            recipe_title: title.into(),
            recipe_identifier: None,
        },
        keys: vec!["builtin:example".parse().unwrap()],
    };
    let mut groups = [
        study("study-local:external:1:alpha", "alpha", "A", "Tone"),
        study(
            "study-local:external:1:A · alpha",
            "A · alpha",
            "A · alpha",
            "Tone",
        ),
        study(
            "study-local:external:2:alpha",
            "alpha",
            "A",
            r#"Tone · Group "study-local:external:1:alpha""#,
        ),
        study(
            "study-local:external:3:alpha",
            "alpha",
            "A",
            r#"Tone · Group "study-local:external:1:alpha" (2)"#,
        ),
        study("study-local:external:4:alpha", "alpha", "A", "Solo"),
        study("study-local:external:5:alpha", "alpha", "A", "Real\tTab"),
        study("study-local:external:6:alpha", "alpha", "A", r"Real\tTab"),
    ];
    let expected = [
        r#"A · alpha · Recipe: Tone · Group "study-local:external:1:alpha" (3)"#,
        r#"A · alpha · Recipe: Tone · Group "study-local:external:1:A · alpha""#,
        r#"A · alpha · Recipe: Tone · Group "study-local:external:1:alpha""#,
        r#"A · alpha · Recipe: Tone · Group "study-local:external:1:alpha" (2)"#,
        "A · alpha · Recipe: Solo",
        "A · alpha · Recipe: Real\tTab · Group \"study-local:external:5:alpha\"",
        r#"A · alpha · Recipe: Real\tTab · Group "study-local:external:6:alpha""#,
    ];
    for reverse in [false, true] {
        let rows = groups
            .iter()
            .cloned()
            .map(LibraryRowView::Group)
            .collect::<Vec<_>>();
        let labels = if reverse {
            expected.into_iter().rev().collect::<Vec<_>>()
        } else {
            expected.to_vec()
        };
        for ((report, row), (group, label)) in GroupReport::from_groups(&groups)
            .zip(library::rows(&rows, SortBy::Study))
            .zip(groups.iter().zip(labels))
        {
            assert_eq!(report.key, group.key);
            assert_eq!(report.keys, group.keys);
            assert_eq!(report.label, label);
            assert_eq!(row.text, format!("{label} · 1 unique sound"));
        }
        groups.reverse();
    }
}

#[test]
fn group_captions_apply_unicode_equivalence_to_authored_and_generated_text() {
    use auditorylab_app::discovery::collection::{GroupLabel, ResultGroup};
    use auditorylab_presentation::report::GroupReport;
    let study = |key: &str, source: &str, title: &str| ResultGroup {
        key: key.into(),
        label: GroupLabel::LocalStudy {
            source: source.into(),
            label: None,
            recipe_title: title.into(),
            recipe_identifier: None,
        },
        keys: Vec::new(),
    };
    let groups = [
        study("study-local:external:1:K", "K", "café"),
        study(
            "study-local:external:1:\u{212a}",
            "\u{212a}",
            "cafe\u{200b}\u{301}",
        ),
        study(
            "study-local:external:2:K",
            "K",
            "cafe\u{301} · Gro\u{200b}up \"study-local:external:1:\u{212a}\"",
        ),
    ];
    let captions = GroupReport::from_groups(&groups)
        .map(|report| report.label)
        .collect::<Vec<_>>();
    assert_eq!(
        captions,
        [
            "K · Recipe: café · Group \"study-local:external:1:K\" (2)",
            "\u{212a} · Recipe: cafe\u{200b}\u{301} · Group \"study-local:external:1:\u{212a}\" (3)",
            "K · Recipe: cafe\u{301} · Gro\u{200b}up \"study-local:external:1:\u{212a}\"",
        ],
    );

    for (first, second) in [
        ("café", "cafè"),
        ("क्\u{200d}ष", "क्ष"),
        ("✈", "✈\u{fe0f}"),
        ("office", "oﬃce"),
    ] {
        let groups = [
            study("study-local:external:1:a", first, "Tone"),
            study("study-local:external:1:b", second, "Tone"),
        ];
        let captions = GroupReport::from_groups(&groups)
            .map(|report| report.label)
            .collect::<Vec<_>>();
        assert_eq!(
            captions,
            [
                format!("{first} · Recipe: Tone"),
                format!("{second} · Recipe: Tone"),
            ],
        );
    }
}
