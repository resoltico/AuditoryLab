//! Recipe schema 4 preserves canonical bytes for every owned recipe.
use auditorylab_core::{Recipe, catalog};
use std::{collections::BTreeSet, fs, path::Path};

#[test]
fn resolver_url_import_preserves_its_locator_separately_from_the_doi() {
    let template = include_str!("fixtures/canonical/catalog/ioannou-2015-binaural-40-hz.toml");
    let base = "doi = \"10.1371/journal.pone.0129486\"\nurl = \"https://doi.org/10.1371/journal.pone.0129486\"";
    let locator = "HTTPS://doi.org:443/10.1371/JOURNAL.PONE.0129486?Source=Example#Fig1";
    let read = |fields: &str| Recipe::parse(&template.replace(base, fields)).unwrap();
    let resolver_field = format!("doi = \"{locator}\"");
    let imported = read(&resolver_field);
    let canonical = imported.to_toml().unwrap();
    assert_eq!(
        imported.sources()[0].doi.as_deref(),
        Some("10.1371/journal.pone.0129486")
    );
    assert_eq!(imported.sources()[0].url.as_deref(), Some(locator));
    assert_eq!(Recipe::parse(&canonical).unwrap(), imported);

    let explicit_url = "https://Example.COM/Paper#Original";
    let explicit = read(&format!("{resolver_field}\nurl = \"{explicit_url}\""));
    assert_eq!(explicit.sources()[0].url.as_deref(), Some(explicit_url));
    assert_eq!(explicit.sources()[0].doi, imported.sources()[0].doi);

    for prefix in ["", "doi:"] {
        let literal = read(&format!(
            "doi = \"{prefix}10.1371/journal.pone.0129486?source=example#fig1\""
        ));
        let source = &literal.sources()[0];
        assert_eq!(
            source.doi.as_deref(),
            Some("10.1371/journal.pone.0129486?source=example#fig1")
        );
        assert_eq!(source.url, None);
        assert_eq!(Recipe::parse(&literal.to_toml().unwrap()).unwrap(), literal);
    }
}

#[test]
fn catalog_and_fixture_serializations_preserve_the_schema_five_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected = root.join("canonical");
    let mut catalog_names = BTreeSet::new();
    for entry in catalog::ENTRIES {
        catalog_names.insert(format!("{}.toml", entry.id));
        let canonical = Recipe::parse(&entry.text()).unwrap().to_toml().unwrap();
        assert_eq!(
            canonical.as_bytes(),
            fs::read(expected.join("catalog").join(format!("{}.toml", entry.id))).unwrap(),
            "catalog {}",
            entry.id
        );
    }
    let expected_catalog: BTreeSet<_> = fs::read_dir(expected.join("catalog"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        catalog_names, expected_catalog,
        "catalog golden discovery must be complete"
    );
    let mut fixture_names = BTreeSet::new();
    for entry in fs::read_dir(root.join("recipes")).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(path.extension().unwrap(), "toml");
        fixture_names.insert(path.file_name().unwrap().to_owned());
        let canonical = Recipe::parse(&fs::read_to_string(&path).unwrap())
            .unwrap()
            .to_toml()
            .unwrap();
        assert_eq!(
            canonical.as_bytes(),
            fs::read(expected.join("recipes").join(path.file_name().unwrap())).unwrap(),
            "fixture {}",
            path.display()
        );
    }
    let expected_fixtures: BTreeSet<_> = fs::read_dir(expected.join("recipes"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(!catalog_names.is_empty() && !fixture_names.is_empty());
    assert_eq!(
        fixture_names, expected_fixtures,
        "fixture golden discovery must be complete"
    );
}
