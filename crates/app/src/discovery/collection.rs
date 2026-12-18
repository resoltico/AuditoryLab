//! Shared persistent/temporary collection summaries; no target compilation or I/O.
use crate::core::{DocumentUuid, Timestamp, rhythm};
use crate::discovery::query::{self, SearchIndex};
use crate::discovery::query::{Direction, GroupBy, QueryError, Scope, SortBy};
use crate::document::origin::{LibraryKey, VersionToken};
use crate::document::recipe::RecipeSnapshot;
use auditorylab_core::{
    provenance::ConditionRole, provenance::DoiIdentity, provenance::EvidenceScope,
    provenance::Measure, provenance::Population,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, btree_map::Entry};

/// Storage ownership, independent of scientific source or authorship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Collection {
    /// Curated immutable shipped recipe.
    #[serde(rename = "builtin")]
    BuiltIn,
    /// Locally managed recipe; not necessarily user-authored or validated.
    User,
    /// Temporary opened content, excluded from persistent All by default.
    External,
}
/// One correlated source/condition facet; ancestor scope cannot assert current study.
#[derive(Debug, Clone)]
pub struct EvidenceFacet {
    /// Local bibliography key within this recipe.
    pub source: String,
    /// Normalized DOI identity when declared.
    pub doi: Option<String>,
    /// Human bibliography label of the same source. Display text only: the
    /// presentation may identify the study by `source` and `doi`.
    pub label: Option<String>,
    /// Current-condition versus ancestor scope.
    pub scope: EvidenceScope,
    /// Population of this same record.
    pub population: Population,
    /// Experimental role of this same record.
    pub role: ConditionRole,
    /// Measures of this condition, empty when not assessed.
    pub measures: Vec<Measure>,
    /// Declared plain-language population and purpose of this same record. List
    /// text for human interpretation.
    pub population_detail: Option<String>,
}
/// Disposable index row; the managed envelope remains authoritative.
#[derive(Debug, Clone)]
pub struct EntrySummary {
    /// Stable key; never inferred from the title.
    pub key: LibraryKey,
    /// Portable identity, not a process snapshot number.
    pub document_id: DocumentUuid,
    /// Display fallback does not change the underlying portable document.
    pub title: String,
    /// Declared recipe creation, or Unknown.
    pub created_at: Option<Timestamp>,
    /// Declared recipe edit, or Unknown.
    pub modified_at: Option<Timestamp>,
    /// Local membership time, absent for built-in/external entries.
    pub added_at: Option<Timestamp>,
    /// Local Trash state, absent for active entries.
    pub trashed_at: Option<Timestamp>,
    /// Authoritative directory state, independent of optional membership dates.
    pub trashed: bool,
    /// Expected token for existing managed mutations.
    pub version_token: Option<VersionToken>,
    /// Cached pure nominal classification, with no device/export rate dependency.
    pub nominal: rhythm::Analysis,
    /// Correlated typed evidence facets.
    pub evidence: Vec<EvidenceFacet>,
    /// Requested duration; finite but not necessarily renderable at any given rate.
    pub duration_seconds: f64,
    pub(crate) normalized_title: String,
    pub(crate) search: SearchIndex,
}
impl EntrySummary {
    /// Summarize captured content without realizing a signal or retaining its full recipe.
    #[must_use]
    pub fn from_snapshot(
        key: LibraryKey,
        snapshot: &RecipeSnapshot,
        local: Option<(Timestamp, Option<Timestamp>, VersionToken)>,
    ) -> Self {
        let recipe = snapshot.recipe();
        let title = snapshot.title();
        let (added_at, trashed_at, version_token) = local
            .map_or((None, None, None), |(added, trashed, token)| {
                (Some(added), trashed, Some(token))
            });
        let evidence = recipe
            .evidence()
            .iter()
            .map(|e| {
                let source = recipe.sources().iter().find(|s| s.key == e.source);
                EvidenceFacet {
                    source: e.source.clone(),
                    doi: source.and_then(|s| s.doi.clone()),
                    label: source.map(|s| s.label.clone()),
                    scope: e.scope,
                    population: e.population,
                    role: e.condition_role,
                    measures: e.measures.clone(),
                    population_detail: e.population_detail.clone(),
                }
            })
            .collect();
        Self {
            key,
            document_id: recipe.document().id,
            normalized_title: query::normalize(&title),
            title,
            created_at: recipe.document().created_at,
            modified_at: recipe.document().modified_at,
            added_at,
            trashed_at,
            trashed: trashed_at.is_some(),
            version_token,
            nominal: snapshot.nominal().clone(),
            evidence,
            duration_seconds: recipe.timing().duration_seconds.get(),
            search: SearchIndex::from_snapshot(snapshot),
        }
    }
    /// Ownership derived exclusively from the runtime key.
    #[must_use]
    pub const fn collection(&self) -> Collection {
        match self.key {
            LibraryKey::BuiltIn(_) => Collection::BuiltIn,
            LibraryKey::User(_) => Collection::User,
            LibraryKey::External(_) => Collection::External,
        }
    }
    /// Shared token-AND search, including exact numeric terms and attributed prose.
    #[must_use]
    pub fn matches_search(&self, text: &str) -> bool {
        self.search.matches(text)
    }
}

/// Half-open explicit instants. Unknown dates never match a bounded interval.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DateRange {
    /// Inclusive instant.
    pub from: Option<Timestamp>,
    /// Exclusive instant.
    pub before: Option<Timestamp>,
}
impl DateRange {
    /// Verify strict ordering without treating an inverse range as empty results.
    ///
    /// # Errors
    /// Rejects before <= from.
    pub fn validate(&self) -> Result<(), crate::discovery::query::QueryError> {
        if let Some((from, before)) = self.from.zip(self.before)
            && before <= from
        {
            Err(crate::discovery::query::QueryError::RangeOrder { from, before })
        } else {
            Ok(())
        }
    }
    /// Compare instants precisely; no timezone-string or epoch substitution.
    #[must_use]
    pub fn contains(&self, value: Option<Timestamp>) -> bool {
        if self.from.is_none() && self.before.is_none() {
            return true;
        }
        value.is_some_and(|value| {
            self.from.is_none_or(|from| value >= from)
                && self.before.is_none_or(|before| value < before)
        })
    }
}
/// One correlated catalog query shared by Slint and ordinary CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogQuery {
    /// Persistent/temporary/Trash scope.
    pub scope: Scope,
    /// Explicit CLI temporary inputs may be added to All for that invocation.
    pub include_external: bool,
    /// Normalized token-AND search input.
    pub search: String,
    /// Correlated rhythmic facets.
    pub rhythm: query::RhythmQuery,
    /// DOI or local source-key alternatives, within one current evidence record.
    pub studies: Vec<String>,
    /// Role alternatives correlated to study/population on the same record.
    pub roles: Vec<ConditionRole>,
    /// Population alternatives correlated to study/role on the same record.
    pub populations: Vec<Population>,
    /// Optional nominal coverage restriction.
    pub analysis: Option<rhythm::Completeness>,
    /// Declared creation filter.
    pub created: DateRange,
    /// Declared edit filter.
    pub modified: DateRange,
    /// Local membership filter.
    pub added: DateRange,
    /// Primary sort; explicit choices survive scope changes.
    pub sort: SortBy,
    /// Explicit direction, otherwise the sort's normal default.
    pub direction: Option<Direction>,
    /// Group memberships reference unique flat keys.
    pub group_by: GroupBy,
}

enum StudySelector<'a> {
    Doi(DoiIdentity),
    Key(&'a str),
}

impl<'a> StudySelector<'a> {
    fn parse(value: &'a str) -> Result<Self, QueryError> {
        let invalid = || QueryError::Study {
            value: value.to_owned(),
        };
        let token = value.trim();
        if token.is_empty() || value.chars().any(char::is_control) {
            return Err(invalid());
        }
        if let Some(key) = value.strip_prefix("key:") {
            return (!key.trim().is_empty())
                .then_some(Self::Key(key))
                .ok_or_else(invalid);
        }
        if token.starts_with("10.")
            || token.split_once(':').is_some_and(|(prefix, rest)| {
                ["doi", "http", "https"]
                    .iter()
                    .any(|name| prefix.eq_ignore_ascii_case(name))
                    || rest.starts_with("//")
                        && prefix
                            .as_bytes()
                            .first()
                            .is_some_and(u8::is_ascii_alphabetic)
                        && prefix.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')
                        })
            })
        {
            return DoiIdentity::parse(token).map(Self::Doi).ok_or_else(invalid);
        }
        Ok(Self::Key(value))
    }

    fn matches(&self, evidence: &EvidenceFacet) -> bool {
        match self {
            Self::Doi(identity) => evidence
                .doi
                .as_deref()
                .is_some_and(|doi| identity.matches(doi)),
            Self::Key(key) => *key == evidence.source,
        }
    }
}

pub(crate) struct PreparedQuery<'a> {
    query: &'a CatalogQuery,
    studies: Vec<StudySelector<'a>>,
}

impl PreparedQuery<'_> {
    pub(crate) fn execute<'a>(&self, input: &'a [EntrySummary]) -> QueryResult<'a> {
        let mut seen = std::collections::BTreeSet::new();
        let mut entries = input
            .iter()
            .filter(|entry| {
                self.query.matches_prepared(entry, &self.studies) && seen.insert(entry.key.clone())
            })
            .collect::<Vec<_>>();
        self.query.sort(&mut entries);
        let groups = self.query.groups(&entries);
        QueryResult { entries, groups }
    }
}
impl Default for CatalogQuery {
    fn default() -> Self {
        Self {
            scope: Scope::All,
            include_external: false,
            search: String::new(),
            rhythm: query::RhythmQuery::default(),
            studies: Vec::new(),
            roles: Vec::new(),
            populations: Vec::new(),
            analysis: None,
            created: DateRange::default(),
            modified: DateRange::default(),
            added: DateRange::default(),
            sort: SortBy::Automatic,
            direction: None,
            group_by: GroupBy::None,
        }
    }
}
/// The membership that determines a virtual group label.
#[derive(Debug, Clone)]
pub enum GroupLabel {
    /// A disclosed nominal reference band.
    Band(rhythm::Band),
    /// A nominal coverage or multiplicity state.
    State(crate::discovery::query::RhythmState),
    /// A declared structural method.
    Method(rhythm::Method),
    /// No method is declared by the indexed source.
    NoMethod,
    /// Correlated DOI study display details.
    Study {
        /// Display DOI.
        identity: String,
        /// Human bibliography label when the source labels agree.
        label: Option<String>,
    },
    /// A study whose source identity belongs to one recipe entry.
    LocalStudy {
        /// Recipe-local bibliography key.
        source: String,
        /// Human bibliography label.
        label: Option<String>,
        /// Title of the owning recipe.
        recipe_title: String,
        /// Additional recipe identifier when titles repeat.
        recipe_identifier: Option<String>,
    },
    /// No current-condition study is declared.
    NoStudy,
    /// Runtime ownership collection.
    Collection(Collection),
}
/// A group references keys, never divergent duplicate entry objects.
#[derive(Debug, Clone)]
pub struct ResultGroup {
    /// Stable group identifier.
    pub key: String,
    /// Human label.
    pub label: GroupLabel,
    /// Unique keys within this group, in result order.
    pub keys: Vec<LibraryKey>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum StudyIdentity<'a> {
    Doi(DoiIdentity),
    Local {
        source: &'a str,
        entry: &'a LibraryKey,
    },
}

impl<'a> StudyIdentity<'a> {
    fn new(entry: &'a EntrySummary, evidence: &'a EvidenceFacet) -> Self {
        evidence
            .doi
            .as_deref()
            .and_then(DoiIdentity::from_stored)
            .map_or(
                Self::Local {
                    source: &evidence.source,
                    entry: &entry.key,
                },
                Self::Doi,
            )
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum GroupIdentity<'a> {
    Other(&'static str),
    Study(StudyIdentity<'a>),
}

impl GroupIdentity<'_> {
    fn wire_key(&self) -> String {
        match self {
            Self::Other(key) => (*key).into(),
            Self::Study(StudyIdentity::Doi(doi)) => format!("study:{}", doi.as_str()),
            Self::Study(StudyIdentity::Local { source, entry }) => {
                format!("study-local:{entry}:{source}")
            }
        }
    }
}
/// Borrowed results cannot accidentally outlive or mutate their input generation.
#[derive(Debug)]
pub struct QueryResult<'a> {
    /// Each matching key once, in deterministic order.
    pub entries: Vec<&'a EntrySummary>,
    /// Optional overlapping virtual groups.
    pub groups: Vec<ResultGroup>,
}
impl QueryResult<'_> {
    /// Distinct sounds, never descriptor/group membership count.
    #[must_use]
    pub fn unique_count(&self) -> usize {
        self.entries.len()
    }
}
/// Alternative counts omit their own facet restriction and retain correlation.
#[derive(Debug, Clone, Serialize)]
pub struct FacetCounts {
    /// Five prominent reference-band alternatives.
    pub bands: Vec<(rhythm::Band, usize)>,
    /// Structural method alternatives.
    pub methods: Vec<(rhythm::Method, usize)>,
}
impl CatalogQuery {
    /// Whether any nominal rhythm restriction is active.
    #[must_use]
    pub fn rhythm_filtered(&self) -> bool {
        self.rhythm != query::RhythmQuery::default()
    }
    /// Clear only nominal rhythm restrictions, retaining all other query state.
    #[must_use]
    pub fn cleared_rhythm(&self) -> Self {
        Self {
            rhythm: Self::default().rhythm,
            ..self.clone()
        }
    }

    /// Retain restrictions while restoring query-owned ordering defaults.
    #[must_use]
    pub fn reset_sort(&self) -> Self {
        Self {
            sort: Self::default().sort,
            direction: Self::default().direction,
            ..self.clone()
        }
    }

    /// Clear restrictions while retaining collection, sort, direction and grouping.
    #[must_use]
    pub fn cleared_filters(&self) -> Self {
        Self {
            scope: self.scope,
            sort: self.sort,
            direction: self.direction,
            group_by: self.group_by,
            ..Self::default()
        }
    }

    /// Validate explicit interval and study token syntax before discovery/mutation.
    ///
    /// # Errors
    /// Rejects inverse dates or malformed/empty study selectors.
    pub fn validate(&self) -> Result<(), crate::discovery::query::QueryError> {
        self.prepare().map(drop)
    }
    pub(crate) fn prepare(&self) -> Result<PreparedQuery<'_>, QueryError> {
        self.created.validate()?;
        self.modified.validate()?;
        self.added.validate()?;
        Ok(PreparedQuery {
            query: self,
            studies: self.study_selectors()?,
        })
    }
    fn study_selectors(&self) -> Result<Vec<StudySelector<'_>>, QueryError> {
        self.studies
            .iter()
            .map(|value| StudySelector::parse(value))
            .collect()
    }
    /// Resolve Automatic using the current scope without overwriting an explicit sort.
    #[must_use]
    pub fn effective_sort(&self) -> (SortBy, Direction) {
        let sort = if self.sort == SortBy::Automatic {
            if matches!(self.scope, Scope::User | Scope::Trash) {
                SortBy::Modified
            } else {
                SortBy::Rate
            }
        } else {
            self.sort
        };
        // Dates start with the most recent; every other sort starts with the lowest value.
        let direction = self
            .direction
            .unwrap_or(if sort.calendar_field().is_some() {
                Direction::Desc
            } else {
                Direction::Asc
            });
        (sort, direction)
    }
    /// Test one immutable summary, without I/O, device discovery or rendering.
    #[must_use]
    pub fn matches(&self, entry: &EntrySummary) -> bool {
        self.study_selectors()
            .is_ok_and(|studies| self.matches_prepared(entry, &studies))
    }
    fn matches_prepared(&self, entry: &EntrySummary, studies: &[StudySelector<'_>]) -> bool {
        let collection = entry.collection();
        let scope = match self.scope {
            Scope::All => {
                !entry.trashed && (collection != Collection::External || self.include_external)
            }
            Scope::BuiltIn => collection == Collection::BuiltIn,
            Scope::User => collection == Collection::User && !entry.trashed,
            Scope::OpenFiles => collection == Collection::External,
            Scope::Trash => collection == Collection::User && entry.trashed,
        };
        scope
            && entry.matches_search(&self.search)
            && self.rhythm.matches(&entry.nominal)
            && self
                .analysis
                .is_none_or(|a| entry.nominal.completeness == a)
            && self.created.contains(entry.created_at)
            && self.modified.contains(entry.modified_at)
            && self.added.contains(entry.added_at)
            && self.matches_evidence(entry, studies)
    }
    fn matches_evidence(&self, entry: &EntrySummary, studies: &[StudySelector<'_>]) -> bool {
        if studies.is_empty() && self.roles.is_empty() && self.populations.is_empty() {
            return true;
        }
        entry.evidence.iter().any(|e| {
            e.scope == EvidenceScope::ReferenceCondition
                && (studies.is_empty() || studies.iter().any(|selector| selector.matches(e)))
                && (self.roles.is_empty() || self.roles.contains(&e.role))
                && (self.populations.is_empty() || self.populations.contains(&e.population))
        })
    }
    /// Query a generation, preserving unique keys and deterministic tie-breaks.
    ///
    /// # Errors
    /// Refuses invalid input ranges/tokens before producing an apparently empty result.
    pub fn execute<'a>(
        &self,
        input: &'a [EntrySummary],
    ) -> Result<QueryResult<'a>, crate::discovery::query::QueryError> {
        Ok(self.prepare()?.execute(input))
    }
    fn sort(&self, entries: &mut [&EntrySummary]) {
        use std::cmp::Reverse;
        match self.effective_sort() {
            (SortBy::Study, Direction::Asc) => entries.sort_by_cached_key(|&entry| {
                (
                    study(entry).ok_or(()),
                    entry.normalized_title.as_str(),
                    &entry.key,
                )
            }),
            (SortBy::Study, Direction::Desc) => entries.sort_by_cached_key(|&entry| {
                (
                    study(entry).map(Reverse).ok_or(()),
                    entry.normalized_title.as_str(),
                    &entry.key,
                )
            }),
            _ => entries.sort_by(|a, b| self.compare(a, b)),
        }
    }
    fn compare(&self, a: &EntrySummary, b: &EntrySummary) -> std::cmp::Ordering {
        let (sort, direction) = self.effective_sort();
        let primary = match sort {
            SortBy::Automatic => unreachable!("effective_sort resolves automatic"),
            SortBy::Rate => optional_compare(
                rate(a, &self.rhythm),
                rate(b, &self.rhythm),
                direction,
                f64::total_cmp,
            ),
            SortBy::Title => directed(a.normalized_title.cmp(&b.normalized_title), direction),
            SortBy::Study => unreachable!("study sort uses cached identities"),
            SortBy::Collection => directed(a.collection().cmp(&b.collection()), direction),
            SortBy::Created => optional_compare(a.created_at, b.created_at, direction, Ord::cmp),
            SortBy::Modified => optional_compare(a.modified_at, b.modified_at, direction, Ord::cmp),
            SortBy::Added => optional_compare(a.added_at, b.added_at, direction, Ord::cmp),
            SortBy::Duration => {
                directed(a.duration_seconds.total_cmp(&b.duration_seconds), direction)
            }
        };
        primary
            .then_with(|| a.normalized_title.cmp(&b.normalized_title))
            .then_with(|| a.key.cmp(&b.key))
    }
    /// Count matching unique keys without sorting or constructing group memberships.
    ///
    /// # Errors
    /// Rejects the same invalid ranges/tokens as result execution.
    pub fn count(
        &self,
        input: &[EntrySummary],
    ) -> Result<usize, crate::discovery::query::QueryError> {
        let prepared = self.prepare()?;
        Ok(input
            .iter()
            .filter(|e| self.matches_prepared(e, &prepared.studies))
            .map(|e| &e.key)
            .collect::<std::collections::BTreeSet<_>>()
            .len())
    }
    /// Disjunctive unique-key counts; no per-row target validity work.
    #[must_use]
    pub fn facet_counts(&self, input: &[EntrySummary]) -> FacetCounts {
        let studies = self.study_selectors();
        let count = |q: &Self| {
            let Ok(studies) = &studies else {
                return 0;
            };
            input
                .iter()
                .filter(|e| q.matches_prepared(e, studies))
                .map(|e| &e.key)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        };
        let bands = rhythm::Band::ALL
            .into_iter()
            .map(|band| {
                let mut q = self.clone();
                q.rhythm.bands = vec![band];
                q.rhythm.state = None;
                (band, count(&q))
            })
            .collect();
        let methods = rhythm::Method::ALL
            .into_iter()
            .map(|method| {
                let mut q = self.clone();
                q.rhythm.methods = vec![method];
                (method, count(&q))
            })
            .collect();
        FacetCounts { bands, methods }
    }
    fn groups(&self, entries: &[&EntrySummary]) -> Vec<ResultGroup> {
        use GroupIdentity::Other;
        let mut groups = BTreeMap::<GroupIdentity<'_>, ResultGroup>::new();
        let mut titles = HashMap::new();
        let mut titled_documents = HashMap::new();
        if self.group_by == GroupBy::Study {
            for entry in entries {
                let title = entry.normalized_title.as_str();
                *titles.entry(title).or_insert(0_usize) += 1;
                *titled_documents
                    .entry((title, entry.document_id))
                    .or_insert(0_usize) += 1;
            }
        }
        for entry in entries {
            let mut values = Vec::new();
            match self.group_by {
                GroupBy::None => {}
                GroupBy::Band => {
                    for band in &entry.nominal.bands {
                        values.push((Other(band.key()), GroupLabel::Band(*band)));
                    }
                    if entry.nominal.outside_bands() {
                        values.push((
                            Other("other_rates"),
                            GroupLabel::State(crate::discovery::query::RhythmState::OutsideBands),
                        ));
                    }
                    if entry.nominal.no_rhythm() {
                        values.push((
                            Other("no_rhythm"),
                            GroupLabel::State(crate::discovery::query::RhythmState::None),
                        ));
                    }
                    if entry.nominal.multiple() {
                        values.push((
                            Other("multiple_rhythms"),
                            GroupLabel::State(crate::discovery::query::RhythmState::Multiple),
                        ));
                    }
                    if entry.nominal.completeness != rhythm::Completeness::Complete
                        || !entry.nominal.diagnostics.is_empty()
                    {
                        values.push((
                            Other("needs_review"),
                            GroupLabel::State(crate::discovery::query::RhythmState::NeedsReview),
                        ));
                    }
                }
                GroupBy::Method => {
                    for method in &entry.nominal.methods {
                        values.push((Other(method.key()), GroupLabel::Method(*method)));
                    }
                    if values.is_empty() {
                        values.push((Other("none"), GroupLabel::NoMethod));
                    }
                }
                GroupBy::Study => {
                    values = study_groups(entry, || {
                        let title = entry.normalized_title.as_str();
                        (titles[title] > 1).then(|| {
                            if titled_documents[&(title, entry.document_id)] > 1 {
                                entry.key.to_string()
                            } else {
                                entry.document_id.to_string()
                            }
                        })
                    });
                }
                GroupBy::Collection => {
                    // Group identities are wire data; render captions from GroupLabel.
                    let key = match entry.collection() {
                        Collection::BuiltIn => "Built-in",
                        Collection::User => "User",
                        Collection::External => "Open files",
                    };
                    values.push((Other(key), GroupLabel::Collection(entry.collection())));
                }
            }
            for (key, label) in values {
                add_group_member(&mut groups, key, label, &entry.key);
            }
        }
        let mut groups = groups.into_values().collect::<Vec<_>>();
        order_groups(&mut groups, self.group_by);
        groups
    }
}
fn add_group_member<'a>(
    groups: &mut BTreeMap<GroupIdentity<'a>, ResultGroup>,
    identity: GroupIdentity<'a>,
    label: GroupLabel,
    member: &LibraryKey,
) {
    let group = match groups.entry(identity) {
        Entry::Vacant(slot) => {
            let key = slot.key().wire_key();
            slot.insert(ResultGroup {
                key,
                label,
                keys: Vec::new(),
            })
        }
        Entry::Occupied(slot) => {
            let group = slot.into_mut();
            if let (GroupLabel::Study { label: agreed, .. }, GroupLabel::Study { label, .. }) =
                (&mut group.label, label)
                && *agreed != label
            {
                // Once labels disagree, the DOI alone represents the group.
                *agreed = None;
            }
            group
        }
    };
    // Each result key is visited once, so duplicate memberships for this
    // entry can only repeat the last key in a group.
    if group.keys.last() != Some(member) {
        group.keys.push(member.clone());
    }
}

fn study_groups(
    entry: &EntrySummary,
    recipe_identifier: impl Fn() -> Option<String>,
) -> Vec<(GroupIdentity<'_>, GroupLabel)> {
    let mut groups = Vec::new();
    for evidence in entry
        .evidence
        .iter()
        .filter(|e| e.scope == EvidenceScope::ReferenceCondition)
    {
        let identity = StudyIdentity::new(entry, evidence);
        let label = evidence.label.as_deref().map(str::trim).map(str::to_owned);
        let heading = match &identity {
            StudyIdentity::Doi(doi) => GroupLabel::Study {
                identity: doi.as_str().to_owned(),
                label,
            },
            StudyIdentity::Local { source, .. } => GroupLabel::LocalStudy {
                source: (*source).to_owned(),
                label,
                recipe_title: entry.title.clone(),
                recipe_identifier: recipe_identifier(),
            },
        };
        groups.push((GroupIdentity::Study(identity), heading));
    }
    if groups.is_empty() {
        groups.push((
            GroupIdentity::Other("no-current-study"),
            GroupLabel::NoStudy,
        ));
    }
    groups
}

fn directed(order: std::cmp::Ordering, direction: Direction) -> std::cmp::Ordering {
    if direction == Direction::Desc {
        order.reverse()
    } else {
        order
    }
}
fn optional_compare<T>(
    a: Option<T>,
    b: Option<T>,
    direction: Direction,
    compare: impl FnOnce(&T, &T) -> std::cmp::Ordering,
) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => directed(compare(&a, &b), direction),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}
fn rate(entry: &EntrySummary, query: &query::RhythmQuery) -> Option<f64> {
    entry
        .nominal
        .matching_rate(&query.bands, &query.methods)
        .or_else(|| entry.nominal.rhythms.iter().map(|r| r.hz).reduce(f64::min))
}
fn study(entry: &EntrySummary) -> Option<StudyIdentity<'_>> {
    entry
        .evidence
        .iter()
        .filter(|e| e.scope == EvidenceScope::ReferenceCondition)
        .map(|e| StudyIdentity::new(entry, e))
        .min()
}

fn order_groups(groups: &mut [ResultGroup], group_by: GroupBy) {
    if group_by == GroupBy::Band {
        let order = [
            "delta",
            "theta",
            "alpha",
            "beta",
            "gamma",
            "other_rates",
            "no_rhythm",
            "multiple_rhythms",
            "needs_review",
        ];
        groups.sort_by_key(|group| {
            order
                .iter()
                .position(|key| *key == group.key)
                .unwrap_or(order.len())
        });
    }
    if group_by == GroupBy::Collection {
        groups.sort_by_key(|group| match group.label {
            GroupLabel::Collection(collection) => collection,
            _ => unreachable!("collection grouping emits only collection labels"),
        });
    }
}
