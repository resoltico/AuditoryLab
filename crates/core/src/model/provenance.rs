// Copyright 2026 Ervins Strauhmanis
// SPDX-License-Identifier: AGPL-3.0-only
//! Portable bibliography and scoped evidence; declarations never grant ownership.
use crate::DocumentUuid;
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// Maximum portable bibliography records.
pub const MAX_SOURCES: usize = 16;
/// Maximum scoped evidence records.
pub const MAX_EVIDENCE: usize = 32;

/// User-visible description of the current authored sound.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    /// Nonempty title when a description is supplied.
    pub title: String,
    /// Notes about this version, independent of ancestor evidence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}
/// One bibliography record, referenced by a local key.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BibliographySource {
    /// Unique local reference key.
    pub key: String,
    /// Human-readable label.
    pub label: String,
    /// Publication citation.
    pub citation: String,
    /// DOI identity, normalized independently of the citation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// Explicit http(s) URL, never fetched automatically.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl BibliographySource {
    pub(crate) fn normalize_doi(&mut self) {
        if let Some((doi, resolver)) = self.doi.as_deref().and_then(doi_input) {
            if self.url.is_none() {
                self.url = resolver.and_then(|resolver| resolver.decorated_locator(&doi));
            }
            self.doi = Some(doi);
        }
    }

    /// Locate the source, preferring its explicit URL over the DOI resolver.
    #[must_use]
    pub fn locator(&self) -> Option<HttpLocator> {
        if let Some(url) = self.url.as_deref() {
            return HttpLocator::new(url);
        }

        let path = doi_resolver_path(self.doi.as_deref()?)?;
        HttpLocator::new(&format!("https://doi.org/{path}"))
    }
}
/// Which authored content an evidence declaration concerns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceScope {
    /// Published reference condition with disclosed adaptations, not validation.
    ReferenceCondition,
    /// Retained ancestor context, not findings for the changed sound.
    Ancestor,
}
/// Population declared in one evidence record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Population {
    /// Human participants.
    Human,
    /// Mice.
    Mouse,
    /// Nonhuman animals other than mice.
    OtherAnimal,
    /// Multiple populations.
    Mixed,
    /// No population applies.
    NotApplicable,
    /// Not declared; never inferred from a title.
    Unspecified,
}
/// Experimental role declared for a single condition/evidence record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionRole {
    /// Test condition.
    Test,
    /// Comparison/control condition.
    Comparison,
    /// Multiple roles.
    Mixed,
    /// Unknown role.
    Unspecified,
}
/// A measure assessed by a source, not a promised outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// EEG recordings.
    Eeg,
    /// Behavioral measure.
    Behavior,
    /// Subjective report.
    Subjective,
    /// Sleep measurement.
    Sleep,
    /// Hearing measurement.
    Hearing,
    /// Another described measure.
    Other,
}
/// One scoped condition declaration; facets must correlate within this record.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// Bibliography key; dangling keys are rejected.
    pub source: String,
    /// Current reference condition versus retained ancestor.
    pub scope: EvidenceScope,
    /// Population of this declaration only.
    pub population: Population,
    /// Optional participant/sample detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub population_detail: Option<String>,
    /// Role of the stated condition.
    pub condition_role: ConditionRole,
    /// Measured quantities; empty means not assessed.
    pub measures: Vec<Measure>,
    /// Primary methods location.
    pub methods_locator: String,
    /// Findings and context, without guaranteed efficacy.
    pub summary: String,
    /// Evidence limitations, including animal/combined/null-result scope.
    pub limitations: String,
    /// Synthesis and presentation deviations from the source.
    pub adaptation: String,
}
/// One flat ancestor descriptor, never a recursive document or private path.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lineage {
    /// Ancestor's title at the time of copying.
    pub title: String,
    /// Explicit relationship and changes, without inherited validation.
    pub note: String,
    /// Ancestor's declared identity when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<DocumentUuid>,
    /// Catalog identifier, never ownership authority or exact reconstruction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Bibliography keys retained for this ancestor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_keys: Vec<String>,
}
/// Check bounded metadata, explicit URLs and source references without I/O.
///
/// # Errors
/// Rejects capacity overflow, duplicate/dangling keys and malformed source shape.
pub fn validate(
    sources: &[BibliographySource],
    evidence: &[Evidence],
    lineage: &[Lineage],
) -> Result<(), crate::ContractError> {
    use crate::{ContractError as E, ReferenceOwner};
    if sources.len() > MAX_SOURCES {
        return Err(E::SourceBudget {
            count: sources.len(),
        });
    }
    if evidence.len() > MAX_EVIDENCE {
        return Err(E::EvidenceBudget {
            count: evidence.len(),
        });
    }
    for (index, source) in sources.iter().enumerate() {
        if source.key.trim().is_empty() {
            return Err(E::EmptySourceKey { index });
        }
        if source.label.trim().is_empty() {
            return Err(E::EmptySourceLabel {
                key: source.key.clone(),
            });
        }
        if source.citation.trim().is_empty() {
            return Err(E::EmptySourceCitation {
                key: source.key.clone(),
            });
        }
        if sources[..index].iter().any(|other| other.key == source.key) {
            return Err(E::DuplicateSourceKey {
                key: source.key.clone(),
            });
        }
        if source.doi.is_none() && source.url.is_none() {
            return Err(E::MissingLocator {
                key: source.key.clone(),
            });
        }
        if let Some(url) = &source.url {
            if http_address(url).is_none() {
                return Err(E::UrlScheme {
                    key: source.key.clone(),
                    url: url.clone(),
                });
            }
            if HttpLocator::new(url).is_none() {
                return Err(E::InvalidUrl {
                    key: source.key.clone(),
                    url: url.clone(),
                });
            }
        }
        if let Some(doi) = &source.doi
            && normalize_doi(doi).is_none()
        {
            return Err(E::InvalidDoi {
                key: source.key.clone(),
                doi: doi.clone(),
            });
        }
    }
    let exists = |key: &str| sources.iter().any(|source| source.key == key);
    for (index, value) in evidence.iter().enumerate() {
        if !exists(&value.source) {
            return Err(E::DanglingReference {
                owner: ReferenceOwner::Evidence(index),
                key: value.source.clone(),
            });
        }
    }
    for (index, value) in lineage.iter().enumerate() {
        for key in &value.source_keys {
            if !exists(key) {
                return Err(E::DanglingReference {
                    owner: ReferenceOwner::Lineage(index),
                    key: key.clone(),
                });
            }
        }
    }
    for (index, value) in lineage.iter().enumerate() {
        if value.title.trim().is_empty() {
            return Err(E::EmptyLineageTitle { index });
        }
        if value.note.trim().is_empty() {
            return Err(E::EmptyLineageNote { index });
        }
    }
    Ok(())
}
/// Validated explicit HTTP(S) locator, stored exactly as authored and never fetched.
/// Credentials, valid ports, IPv6 and Unicode domains follow `url` authority syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpLocator(String);
impl HttpLocator {
    /// Refuse whitespace/control characters and absent or invalid HTTP authorities.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        parse_http_url(text)?;
        Some(Self(text.into()))
    }
    /// Original valid authored text, without parser normalization.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn http_address(text: &str) -> Option<&str> {
    let (scheme, address) = text.split_once("://")?;
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(address)
}

fn parse_http_url(text: &str) -> Option<url::Url> {
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    // WHATWG parsing accepts missing slashes; require an authored authority
    // before parsing so normalization cannot turn a path into the host.
    let authority = http_address(text)?.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('\\') {
        return None;
    }
    let parsed = url::Url::parse(text).ok()?;
    parsed.host_str().filter(|host| !host.is_empty())?;
    Some(parsed)
}

/// Normalize DOI identity. For a doi.org URL, only the path contributes to the identity.
#[must_use]
pub fn normalize_doi(doi: &str) -> Option<String> {
    doi_input(doi).map(|(identity, _)| identity)
}

/// A parsed DOI or resolver URL for matching against stored bibliography identities.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DoiIdentity(String);

impl DoiIdentity {
    /// Parse a DOI selector using the same identity rules as recipe input.
    #[must_use]
    pub fn parse(selector: &str) -> Option<Self> {
        Self::from_stored(&normalize_doi(selector)?)
    }

    /// Canonical study identity for a stored DOI, without rewriting the recipe.
    #[must_use]
    pub fn from_stored(doi: &str) -> Option<Self> {
        use core::fmt::Write as _;
        if !doi.contains('%') {
            doi_parts(doi)?;
            return Some(Self(doi.to_ascii_lowercase()));
        }

        // Compare what the generated URL identifies. Escape literal percent
        // signs and non-displayable bytes so the resulting key is reversible.
        let path = doi_resolver_path(doi)?;
        let bytes: Vec<_> = resolver_path_bytes(&path).collect();
        let mut key = String::new();
        for chunk in bytes.utf8_chunks() {
            for character in chunk.valid().chars() {
                if character == '%' || character.is_control() || character.is_whitespace() {
                    for byte in character.encode_utf8(&mut [0; 4]).bytes() {
                        let _ = write!(key, "%{byte:02x}");
                    }
                } else {
                    key.push(character);
                }
            }
            for byte in chunk.invalid() {
                let _ = write!(key, "%{byte:02x}");
            }
        }
        Some(Self(key))
    }

    /// Stable text for displaying and identifying a DOI study group.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Match a stored DOI without changing its spelling.
    #[must_use]
    pub fn matches(&self, stored: &str) -> bool {
        if stored.contains('%') {
            Self::from_stored(stored).as_ref() == Some(self)
        } else {
            self.0.eq_ignore_ascii_case(stored)
        }
    }
}

/// Match a study selector against a stored DOI without changing its spelling.
#[must_use]
pub fn matches_doi(selector: &str, stored: &str) -> bool {
    DoiIdentity::parse(selector).is_some_and(|identity| identity.matches(stored))
}

fn resolver_path_bytes(path: &str) -> impl Iterator<Item = u8> + '_ {
    let mut remaining = path.as_bytes();
    core::iter::from_fn(move || {
        let (&first, rest) = remaining.split_first()?;
        if first == b'%'
            && let Some(hex) = remaining.get(1..3)
            && let Ok(hex) = core::str::from_utf8(hex)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            remaining = &remaining[3..];
            Some(byte.to_ascii_lowercase())
        } else {
            remaining = rest;
            Some(first.to_ascii_lowercase())
        }
    })
}

struct ResolverInput<'a> {
    origin: &'a str,
    path: &'a str,
    tail: &'a str,
}

impl<'a> ResolverInput<'a> {
    fn parse(input: &'a str) -> Option<Self> {
        let (authority, path_and_tail) = http_address(input)?.split_once('/')?;
        let url = parse_http_url(input)?;
        if authority.contains(['@', '?', '#'])
            || url.host_str() != Some("doi.org")
            || url.port().is_some()
        {
            return None;
        }
        // Use the authored path. The URL parser may already have removed a
        // dot segment, which can be part of the actual DOI.
        let (path, tail) = path_and_tail.split_at(
            path_and_tail
                .find(['?', '#'])
                .unwrap_or(path_and_tail.len()),
        );
        Some(Self {
            origin: input.strip_suffix(path_and_tail)?,
            path,
            tail,
        })
    }

    fn decorated_locator(&self, identity: &str) -> Option<String> {
        if self.tail.is_empty() {
            return None;
        }
        if self.path.contains('\\') || self.path.split('/').any(is_dot_segment) {
            let path = doi_resolver_path(identity)?;
            return Some(format!("{}{path}{}", self.origin, self.tail));
        }
        Some(format!("{}{}{}", self.origin, self.path, self.tail))
    }
}

fn doi_input(input: &str) -> Option<(String, Option<ResolverInput<'_>>)> {
    if input.chars().any(char::is_control) {
        return None;
    }
    let input = input.trim();
    let resolver = ResolverInput::parse(input);
    let identity = if let Some(resolver) = &resolver {
        // An explicitly authored resolver URL can use our escaped separators.
        // Decode those once without changing other legacy percent triplets.
        resolver.path.to_ascii_lowercase().replace("%2f", "/")
    } else if let Some((prefix, value)) = input.split_once(':')
        && prefix.eq_ignore_ascii_case("doi")
    {
        value.trim().to_ascii_lowercase()
    } else {
        input.to_ascii_lowercase()
    };
    doi_parts(&identity)?;
    Some((identity, resolver))
}

fn doi_parts(value: &str) -> Option<(&str, &str)> {
    let (prefix, suffix) = value.split_once('/')?;
    (prefix.starts_with("10.")
        && prefix[3..].bytes().all(|b| b.is_ascii_digit())
        && prefix.len() > 3
        && !suffix.is_empty()
        && !value.chars().any(|c| c.is_whitespace() || c.is_control()))
    .then_some((prefix, suffix))
}

fn is_dot_segment(segment: &str) -> bool {
    [".", "..", "%2e", ".%2e", "%2e.", "%2e%2e"]
        .iter()
        .any(|dot| segment.eq_ignore_ascii_case(dot))
}

fn doi_resolver_path(doi: &str) -> Option<String> {
    use core::fmt::Write as _;
    let (prefix, suffix) = doi_parts(doi)?;
    // A standalone dot suffix could shorten the browser path. Encode the
    // prefix separator in that case, and encode internal suffix slashes.
    let separator = if is_dot_segment(suffix) { "%2F" } else { "/" };
    let mut path = format!("{prefix}{separator}");
    for (index, byte) in suffix.bytes().enumerate() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
            // Preserve schema 5's resolver interpretation of percent triplets.
            || byte == b'%' && suffix.as_bytes().get(index + 1..index + 3)
                .is_some_and(|escape| escape.iter().all(u8::is_ascii_hexdigit))
        {
            path.push(char::from(byte));
        } else {
            let _ = write!(path, "%{byte:02X}");
        }
    }
    Some(path)
}

crate::vocabulary::vocabulary! { Population,"population" {
    Human => ("human","Human","human"),
    Mouse => ("mouse","Mouse","mouse"),
    OtherAnimal => ("other_animal","Other animal","other animal"),
    Mixed => ("mixed","Mixed population","mixed population"),
    NotApplicable => ("not_applicable",crate::vocabulary::NOT_APPLICABLE.label,
        crate::vocabulary::NOT_APPLICABLE.phrase),
    Unspecified => ("unspecified","Unspecified population","unspecified population"),
}}

crate::vocabulary::vocabulary! { ConditionRole,"condition_role" {
    Test => ("test","Test condition","test condition"),
    Comparison => ("comparison","Comparison condition","comparison condition"),
    Mixed => ("mixed","Mixed roles","mixed roles"),
    Unspecified => ("unspecified","Unspecified role","unspecified role"),
}}

crate::vocabulary::vocabulary! { EvidenceScope,"evidence_scope" {
    ReferenceCondition => ("reference_condition","Reference condition","reference condition"),
    Ancestor => ("ancestor","Ancestor","ancestor"),
}}

crate::vocabulary::vocabulary! { Measure,"measure" {
    Eeg => ("eeg","EEG","EEG"),
    Behavior => ("behavior","Behavior","behavior"),
    Subjective => ("subjective","Subjective report","subjective report"),
    Sleep => ("sleep","Sleep","sleep"),
    Hearing => ("hearing","Hearing","hearing"),
    Other => ("other","Other","other"),
}}

#[cfg(test)]
mod locator_tests {
    use super::*;

    #[test]
    fn authored_resolver_paths_survive_browser_parsing_and_round_trip_as_study_selectors() {
        let mut source = BibliographySource {
            key: "source".into(),
            label: "Source".into(),
            citation: "Synthetic bibliography entry.".into(),
            doi: None,
            url: None,
        };
        let origin = "https://doi.org:443/";
        for (authored_path, identity, protected_path) in [
            ("10.1000/a/../b", "10.1000/a/../b", "10.1000/a%2F..%2Fb"),
            ("10.1000/%2e", "10.1000/%2e", "10.1000%2F%2e"),
            ("10.1000/.%2e", "10.1000/.%2e", "10.1000%2F.%2e"),
            ("10.1000%2F.%2e", "10.1000/.%2e", "10.1000%2F.%2e"),
            ("10.1000/A%252F", "10.1000/a%252f", "10.1000/A%252F"),
        ] {
            let tail = "?source=Example#Fig1";
            source.doi = Some(format!("{origin}{authored_path}{tail}"));
            source.url = None;
            source.normalize_doi();
            assert_eq!(source.doi.as_deref(), Some(identity));
            let inferred = source.locator().unwrap();
            assert_eq!(inferred.as_str(), format!("{origin}{protected_path}{tail}"));
            let parsed = url::Url::parse(inferred.as_str()).unwrap();
            assert_eq!(parsed.path(), format!("/{protected_path}"));
            assert_eq!(parsed.query(), Some("source=Example"));
            assert_eq!(parsed.fragment(), Some("Fig1"));
            assert!(matches_doi(inferred.as_str(), identity));

            source.url = None;
            assert!(matches_doi(source.locator().unwrap().as_str(), identity));
        }
        source.doi = Some(format!("{origin}10.1000/a/../b?source=Example#Fig1"));
        let explicit = "https://doi.org/10.1000/a/../b?source=Explicit#Original";
        source.url = Some(explicit.into());
        source.normalize_doi();
        assert_eq!(source.locator().unwrap().as_str(), explicit);

        assert!(matches_doi("10.1000/..", "10.1000/.%2e"));
        assert!(matches_doi(
            "https://doi.org/10.1000/a%2F..%2Fb",
            "10.1000/a%2f..%2fb"
        ));
        assert!(matches_doi(
            "https://doi.org/10.1000/caf%C3%A9",
            "10.1000/café"
        ));
        assert!(matches_doi("https://doi.org/10.1000/a%23b", "10.1000/a#b"));
        assert!(matches_doi("https://doi.org/10.1000/a%5Cb", "10.1000/a\\b"));
        assert!(!matches_doi(
            "https://doi.org/10.1000/a%252Fb",
            "10.1000/a/b"
        ));
    }

    #[test]
    fn doi_validation_and_locator_reject_control_characters_and_wrong_origins() {
        for input in [
            "https://doi.org:444/10.1000/a",
            "https://doi.org.evil.test/10.1000/a",
            "https://name@doi.org/10.1000/a",
            "https://@doi.org/10.1000/a",
            "https://doi.org@evil.test/10.1000/a",
            "https://doi.org./10.1000/a",
            "10.1000/with\u{7f}control",
            "10.1000/with\u{0085}control",
        ] {
            assert_eq!(normalize_doi(input), None, "{input:?}");
        }
        let source = BibliographySource {
            key: "source".into(),
            label: "Source".into(),
            citation: "Synthetic bibliography entry.".into(),
            doi: Some("10.1000/with\u{7f}control".into()),
            url: None,
        };
        assert!(source.locator().is_none());
        assert!(matches!(
            validate(&[source], &[], &[]),
            Err(crate::ContractError::InvalidDoi { .. })
        ));
    }

    #[test]
    fn resolver_keeps_dot_segments_unicode_and_explicit_addresses() {
        let mut source = BibliographySource {
            key: "source".into(),
            label: "Source".into(),
            citation: "Synthetic bibliography entry.".into(),
            doi: None,
            url: None,
        };
        for (doi, path) in [
            ("10.1000/a/../b", "/10.1000/a%2F..%2Fb"),
            ("10.1000/..", "/10.1000%2F.."),
            ("10.1000/%2e", "/10.1000%2F%2e"),
            ("10.1000/.%2e", "/10.1000%2F.%2e"),
            ("10.1000/%2E.", "/10.1000%2F%2E."),
            ("10.1000/%2e%2E", "/10.1000%2F%2e%2E"),
            ("10.1000/%252e", "/10.1000/%252e"),
            ("10.1000/café", "/10.1000/caf%C3%A9"),
            ("10.1000/res#test?", "/10.1000/res%23test%3F"),
            ("10.1000/a%23b", "/10.1000/a%23b"),
        ] {
            source.doi = Some(doi.into());
            let locator = source.locator().unwrap();
            let url = url::Url::parse(locator.as_str()).unwrap();
            assert_eq!(url.path(), path);
            assert_eq!(url.query(), None);
            assert_eq!(url.fragment(), None);
        }
        let explicit = "https://Example.COM/A%23B?Q=one";
        source.url = Some(explicit.into());
        assert_eq!(source.locator().unwrap().as_str(), explicit);
    }

    #[test]
    fn real_authorities_are_required_without_normalizing_authored_text() {
        for text in [
            "https://user@",
            "https://:",
            "https:///path",
            "https://",
            "https://?x",
            "https://#x",
            "https://host:65536/",
            "https://[::1",
            "https://host\\bad/",
            "ftp://host/",
            "https://host/ x",
            "https://host/\n",
            " https://host",
            "https://host/\u{0085}",
        ] {
            assert!(HttpLocator::new(text).is_none(), "{text:?}");
        }
        for text in [
            "https://Example.COM/%2f?q=A#B",
            "http://name:password@example.com:8080/a",
            "https://[::1]:443/",
            "https://münich.example/path",
            "https://host.example/space%20here",
        ] {
            assert_eq!(HttpLocator::new(text).unwrap().as_str(), text);
        }
    }
}
