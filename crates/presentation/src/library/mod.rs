//! Shared collection rows, query descriptions and document-location wording.
use crate::plural::Cardinal;
use crate::workspace::{LibraryFacetText, LibraryRowText};
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::Explain;
use crate::numbers::NumberStyle;
use auditorylab_app::discovery::collection::CatalogQuery;
use auditorylab_app::discovery::collection::EntrySummary;
use auditorylab_app::discovery::collection::ResultGroup;
use auditorylab_app::discovery::query::{CalendarField, RhythmState, Scope};
use auditorylab_app::document::origin::LibraryKey;
use auditorylab_app::document::recipe::RecipeSnapshot;
use auditorylab_app::services::library::LibraryDiagnostic;
use auditorylab_app::vocabulary::Status;
use unicode_normalization::UnicodeNormalization;
/// What an entry's current reference condition was studied for, or that it is a
/// custom recipe without one; the same rule as its research details.
#[must_use]
pub fn entry_studied_for(entry: &EntrySummary) -> String {
    entry
        .evidence
        .iter()
        .find(|e| e.scope == auditorylab_core::provenance::EvidenceScope::ReferenceCondition)
        .map_or_else(
            || "Custom recipe".into(),
            |e| crate::recipe::studied_for(e.population_detail.as_deref(), e.population, e.role),
        )
}
/// Add the unique-sound count to a projected group caption.
fn group_heading(group: &ResultGroup, label: &str) -> String {
    let count = group.keys.len();
    match Cardinal::english(count) {
        Cardinal::One => format!("{label} · {count} unique sound"),
        Cardinal::Other => format!("{label} · {count} unique sounds"),
    }
}
/// Render Library rows together so visible and accessible group captions are unique.
pub fn rows(
    rows: &[auditorylab_app::workspace::LibraryRowView],
    sort: auditorylab_app::discovery::query::SortBy,
) -> impl Iterator<Item = LibraryRowText> + '_ {
    use auditorylab_app::workspace::LibraryRowView as Row;
    let captions = group_captions(rows.iter().filter_map(|row| match row {
        Row::Group(group) => Some(group),
        _ => None,
    }))
    .map(|(group, caption)| (group.key.as_str(), caption))
    .collect::<HashMap<_, _>>();
    rows.iter().map(move |row| match row {
        Row::Entry {
            entry,
            requires_read,
            ..
        } => entry_row(entry, sort, *requires_read),
        Row::Group(group) => heading_row(group_heading(group, &captions[group.key.as_str()])),
        Row::Unreadable => {
            heading_row("Unreadable storage entries · not included in sound counts".into())
        }
        Row::Diagnostic(problem) => heading_row(format!(
            "Needs review · {}\n{}",
            problem.storage_id,
            crate::errors::library_diagnostic_message(problem)
        )),
    })
}
fn entry_row(
    e: &EntrySummary,
    sort: auditorylab_app::discovery::query::SortBy,
    requires_read: bool,
) -> LibraryRowText {
    let (date_label, date) = match sort.calendar_field() {
        Some(CalendarField::Modified) => {
            (auditorylab_core::vocabulary::EDITED.label, e.modified_at)
        }
        Some(CalendarField::Added) => (CalendarField::Added.label(), e.added_at),
        None if matches!(e.key, LibraryKey::User(_) | LibraryKey::External(_)) => {
            (auditorylab_core::vocabulary::EDITED.label, e.modified_at)
        }
        Some(CalendarField::Created) | None => (CalendarField::Created.label(), e.created_at),
    };
    let shown = |date: Option<auditorylab_core::Timestamp>| {
        date.map_or_else(
            || Status::Unknown.label().into(),
            crate::library::calendar::local_timestamp,
        )
    };
    let mut dates = format!("{date_label}: {}", shown(date));
    if matches!(e.key, LibraryKey::User(_)) {
        if date_label != auditorylab_core::vocabulary::EDITED.label {
            let _ = write!(
                dates,
                "\n{}: {}",
                auditorylab_core::vocabulary::EDITED.label,
                shown(e.modified_at)
            );
        }
        if e.modified_at.is_none() && date_label != CalendarField::Added.label() {
            let _ = write!(
                dates,
                "\n{}: {}",
                CalendarField::Added.label(),
                shown(e.added_at)
            );
        }
    }
    let collection = entry_collection(e, requires_read);
    let title = crate::display_scalar(&(e.title));
    let summary = crate::analysis_summary(&(e.nominal));
    let duration = format!(
        "Duration {}",
        crate::numbers::format(NumberStyle::Duration, e.duration_seconds)
    );
    let mut memberships: Vec<String> = e.nominal.bands.iter().map(ToString::to_string).collect();
    if e.nominal.outside_bands() {
        memberships.push(RhythmState::OutsideBands.label().into());
    }
    if e.nominal.no_rhythm() {
        memberships.push(RhythmState::None.label().into());
    }
    if e.nominal.multiple() {
        memberships.push(RhythmState::Multiple.label().into());
    }
    if e.nominal.completeness != auditorylab_core::rhythm::Completeness::Complete {
        memberships.push(RhythmState::NeedsReview.label().into());
    }
    let bands = memberships.join(" · ");
    let studied_for = crate::display_scalar(&entry_studied_for(e));
    LibraryRowText {
        key: e.key.to_string(),
        text: format!(
            "{title} · {collection}\n{summary}\n{studied_for}\n{bands}\n{duration}\n{dates}"
        ),
        title,
        collection,
        summary,
        bands,
        studied_for,
        duration,
        dates,
    }
}
pub(crate) fn entry_collection(e: &EntrySummary, requires_read: bool) -> String {
    format!(
        "{}{}",
        match e.key {
            LibraryKey::BuiltIn(_) => Scope::BuiltIn.label(),
            LibraryKey::User(_) if e.trashed => Scope::Trash.label(),
            LibraryKey::User(_) => Scope::User.label(),
            LibraryKey::External(_) => "Open file · Temporary",
        },
        if requires_read {
            " · Last observed · Needs review"
        } else {
            ""
        }
    )
}

fn heading_row(text: String) -> LibraryRowText {
    LibraryRowText {
        key: String::new(),
        title: text.clone(),
        text,
        collection: String::new(),
        summary: String::new(),
        bands: String::new(),
        studied_for: String::new(),
        duration: String::new(),
        dates: String::new(),
    }
}
/// Render already-counted navigation memberships.
#[must_use]
pub fn facets(
    counts: &auditorylab_app::workspace::FacetCounts,
) -> (Vec<LibraryFacetText>, Vec<String>) {
    (
        counts.bands.iter().map(facet).collect(),
        counts.methods.iter().map(|f| facet(f).text).collect(),
    )
}
/// Render one counted navigation membership without assigning its control position.
#[must_use]
pub fn facet(facet: &auditorylab_app::workspace::LibraryFacetView) -> LibraryFacetText {
    use auditorylab_app::workspace::FacetKind;

    let (label, detail) = match facet.kind {
        FacetKind::AllSounds => (auditorylab_app::vocabulary::ALL_SOUNDS.label.into(), ""),
        FacetKind::AllMethods => (auditorylab_app::vocabulary::ALL_METHODS.label.into(), ""),
        FacetKind::Band(band) => (band.to_string(), band.interval()),
        FacetKind::State(state) => (state.label().into(), ""),
        FacetKind::Method(method) => (method.label().into(), ""),
    };
    let count = if facet.complete {
        facet.count.to_string()
    } else {
        format!("{} observed", facet.count)
    };
    let text = if detail.is_empty() {
        format!("{label} · {count}")
    } else {
        format!("{label} · {detail} · {count}")
    };
    LibraryFacetText {
        label,
        detail: detail.into(),
        count,
        text,
    }
}
pub(crate) fn overview(query: &CatalogQuery, visible: usize, complete: bool) -> String {
    let q = query;
    let count = match (Cardinal::english(visible), complete) {
        (Cardinal::One, true) => format!("{visible} unique sound"),
        (Cardinal::Other, true) => format!("{visible} unique sounds"),
        (Cardinal::One, false) => {
            format!("{visible} unique sound · some saved sounds could not be read")
        }
        (Cardinal::Other, false) => {
            format!("{visible} unique sounds · some saved sounds could not be read")
        }
    };
    if *q == q.cleared_filters() {
        count
    } else {
        format!("{count} · Filters active")
    }
}
/// One line per committed restriction, in the order the query applies them.
#[must_use]
pub fn restrictions(q: &CatalogQuery) -> Vec<String> {
    let mut restrictions = Vec::new();
    if !q.search.is_empty() {
        restrictions.push(format!("Search: {}", crate::display_scalar(&(q.search))));
    }
    if q.include_external {
        restrictions.push("Include temporary Open files".into());
    }
    for band in &q.rhythm.bands {
        restrictions.push(format!("Band: {band} · {}", band.interval()));
    }
    for method in &q.rhythm.methods {
        restrictions.push(format!("Method: {}", method.label()));
    }
    if let Some(state) = q.rhythm.state {
        let label = state.label();
        restrictions.push(format!("Rhythm state: {label}"));
    }
    for study in &q.studies {
        restrictions.push(format!("Study: {}", crate::display_scalar(study)));
    }
    for population in &q.populations {
        restrictions.push(format!("Population: {}", population.label()));
    }
    for role in &q.roles {
        restrictions.push(format!("Condition role: {}", role.label()));
    }
    if let Some(analysis) = q.analysis {
        restrictions.push(format!("Analysis: {}", analysis.label()));
    }
    for (name, range) in [
        (CalendarField::Created.label(), &q.created),
        (auditorylab_core::vocabulary::EDITED.label, &q.modified),
        (CalendarField::Added.label(), &q.added),
    ] {
        for (label, value) in [
            ("from inclusive", range.from),
            ("before exclusive", range.before),
        ] {
            if let Some(value) = value {
                restrictions.push(format!(
                    "{name} {label}: {} · UTC {value}",
                    crate::library::calendar::local_timestamp(value)
                ));
            }
        }
    }
    restrictions
}

pub(crate) fn count(query: &CatalogQuery, visible: usize, complete: bool) -> String {
    {
        let q = query;
        let (sort, direction) = q.effective_sort();
        let mut lines = vec![format!(
            "{} · {} · Sort {} {} · Group {}",
            overview(query, visible, complete),
            q.scope.label(),
            sort.label(),
            direction.label(),
            q.group_by.label()
        )];
        let restrictions = restrictions(q);
        if restrictions.is_empty() {
            lines.push("Applied filters: None".into());
        } else {
            lines.push("Applied filters (committed query):".into());
            lines.extend(restrictions);
        }
        lines.join("\n")
    }
}
pub(crate) fn empty_message(
    query: &CatalogQuery,
    entries: &[EntrySummary],
    visible: usize,
    complete: bool,
) -> &'static str {
    if visible > 0 {
        return "";
    }
    if !matches!(query.scope, Scope::BuiltIn | Scope::OpenFiles) && !complete {
        return crate::library::INVENTORY_INCOMPLETE;
    }
    if query.cleared_filters().count(entries).unwrap_or(0) > 0 {
        return crate::library::EMPTY_FILTERED_LIBRARY;
    }
    match query.scope {
        Scope::User => {
            "Your User Library is empty. Create a sound or edit a Built-in copy to \
                start your collection."
        }
        Scope::OpenFiles => "No open files. Open a portable recipe to use it for this session.",
        Scope::Trash => "Trash is empty. Deleted User sounds appear here.",
        Scope::All | Scope::BuiltIn => {
            "No sounds in this collection. Open a recipe or create a sound."
        }
    }
}
pub(crate) fn alert(
    problem: Option<&LibraryDiagnostic>,
    filter_error: Option<&auditorylab_app::discovery::query::QueryError>,
    read_failure: Option<&LibraryDiagnostic<auditorylab_app::workspace::TaskFailure>>,
    complete: bool,
) -> String {
    let mut notices = Vec::new();
    if let Some(problem) = problem {
        notices.push(format!(
            "User Library unavailable: {}. Configure an absolute \
            AUDITORYLAB_LIBRARY_DIR and restart; drafts are retained.",
            crate::errors::library_diagnostic_message(problem)
        ));
    }
    if let Some(error) = filter_error {
        notices.push(error.explain());
    }
    if let Some(problem) = read_failure {
        notices.push(format!(
            "Library read failed · {}: {}",
            problem.storage_id,
            crate::errors::library_diagnostic_message(problem)
        ));
    }
    if !complete {
        notices.push(
            "Some saved sounds could not be read, so this list may be incomplete or out of \
            date. Press Refresh below before changing them."
                .into(),
        );
    }
    notices.join("\n")
}
pub(crate) fn dates(
    entry: Option<&EntrySummary>,
    snapshot: Option<&RecipeSnapshot>,
    utc: bool,
) -> String {
    entry.map_or(String::new(), |e| {
        let shown = |date: Option<auditorylab_core::Timestamp>| {
            date.map_or_else(
                || Status::Unknown.label().into(),
                |d| {
                    if utc {
                        d.to_string()
                    } else {
                        crate::library::calendar::local_timestamp(d)
                    }
                },
            )
        };
        format!(
            "Created: {}\nModified: {}\nAdded here: {}{}{}",
            shown(e.created_at),
            shown(e.modified_at),
            if matches!(e.key, LibraryKey::User(_)) {
                shown(e.added_at)
            } else {
                auditorylab_core::vocabulary::NOT_APPLICABLE.label.into()
            },
            e.trashed_at.map_or(String::new(), |d| format!(
                "\nTrashed here: {}",
                shown(Some(d))
            )),
            snapshot.map_or(String::new(), |s| {
                auditorylab_app::services::history_warnings(s.recipe())
                    .iter()
                    .fold(String::new(), |mut text, warning| {
                        use std::fmt::Write as _;
                        let _ = write!(text, "\n{warning}");
                        text
                    })
            })
        )
    })
}
pub(crate) fn document_location(
    problem: Option<&LibraryDiagnostic>,
    detached: Option<&LibraryKey>,
    external: Option<&auditorylab_app::document::origin::ObservedFile>,
    managed: Option<(&LibraryKey, auditorylab_app::document::origin::VersionToken)>,
) -> (&'static str, String) {
    if let Some(error) = problem {
        return (
            "User Library unavailable",
            format!(
                "Unsaved · User Library unavailable: {}",
                crate::errors::library_diagnostic_message(error)
            ),
        );
    }
    if let Some(key) = detached {
        return (
            "Detached draft · save an independent copy or restore/edit saved entry",
            format!(
                "Detached draft · {key} · restore/edit the saved version or Save independent copy"
            ),
        );
    }
    if let Some(external) = external {
        return (
            "External file",
            format!(
                "External file · {} · observed {}",
                external.path().display(),
                external.fingerprint()
            ),
        );
    }
    if let Some((key, token)) = managed {
        return ("User Library", format!("User Library · {key} · {token}"));
    }
    (
        "Unsaved · Save to User Library",
        "Unsaved · Save to User Library".into(),
    )
}

pub(crate) const MODIFICATION_PRECEDES_CREATION: &str =
    "declared modification precedes creation; history was not clamped.";

pub(crate) const CLOCK_PREDATES_HISTORY: &str =
    "observed clock is earlier than prior history; exact bytes remain the conflict authority.";

pub(crate) const FUTURE_HISTORY: &str = "declared history lies in the future; it was preserved.";

pub(crate) const UNKNOWN_ROOT_ENTRY: &str = "unknown root entry retained";

pub(crate) const UNKNOWN_ENTRY: &str = "unknown entry retained";

pub(crate) const UUID_FILENAME_REQUIRED: &str = "expected a canonical UUID.toml filename";

pub(crate) const RESERVED_BUILTIN_IDENTITY: &str = "managed file uses a reserved built-in UUID";

pub(crate) const INTERRUPTED_MOVE: &str =
    "same-file links in both directories; Trash is authoritative until relocation completes";

pub(crate) const DUPLICATE_IDENTITY: &str =
    "different files with the same UUID exist in recipes and trash; both were retained";

pub(crate) fn orphan_membership(id: auditorylab_core::DocumentUuid) -> String {
    format!("membership for {id} has no recipe; the next locked write will drop it")
}
pub(crate) fn unavailable_history_clock(error: auditorylab_app::clock::ClockError) -> String {
    format!(
        "Cannot compare declared history with the observed clock: {}",
        error.explain()
    )
}

pub(crate) fn removed_memberships(removed: usize) -> String {
    format!("Removed {removed} orphan membership timestamp rows")
}
pub(crate) fn membership_update_failed(
    error: &auditorylab_app::services::library::LibraryError,
) -> String {
    format!(
        "Saved; membership timestamps could not be updated: {}",
        error.explain()
    )
}
pub(crate) fn membership_read_failed(
    error: &auditorylab_app::services::library::LibraryError,
) -> String {
    format!(
        "Saved; membership dates are Unknown because their state could not be read: {}",
        error.explain()
    )
}
pub(crate) fn recovered_move(name: &std::ffi::OsStr) -> String {
    format!(
        "Recovered interrupted move for {}; Trash remains authoritative",
        name.to_string_lossy()
    )
}
pub(crate) fn removed_stage(path: &std::path::Path) -> String {
    format!("Removed abandoned stage {}", path.display())
}

pub(crate) fn inventory_notice(
    notice: &auditorylab_app::services::library::InventoryNotice,
) -> String {
    use auditorylab_app::services::library::InventoryNotice as N;
    match notice {
        N::UnknownRootEntry => UNKNOWN_ROOT_ENTRY.into(),
        N::UnknownEntry => UNKNOWN_ENTRY.into(),
        N::UuidFilenameRequired => UUID_FILENAME_REQUIRED.into(),
        N::ReservedBuiltinIdentity => RESERVED_BUILTIN_IDENTITY.into(),
        N::InterruptedMove => INTERRUPTED_MOVE.into(),
        N::DuplicateIdentity => DUPLICATE_IDENTITY.into(),
        N::OrphanMembership(id) => orphan_membership(*id),
    }
}

/// Human library and document-location projections over typed coordinator data.
pub fn workspace_library_status(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    match d.path {
        Some(path) => format!(
            "{}\n{}{}",
            path.display(),
            crate::workspace::status::inventory_status_description(d.inventory),
            d.read_failure.map_or(String::new(), |problem| format!(
                "\n{}: {}",
                problem.storage_id,
                crate::errors::library_diagnostic_message(problem)
            ))
        ),
        None => d
            .problem
            .map_or_default(crate::errors::library_diagnostic_message),
    }
}
/// A folder that was never set up holds nothing, so it reads as complete
/// rather than as having unreadable entries; its setup notice is separate.
fn known_complete(inventory: &auditorylab_app::workspace::status::InventoryStatus) -> bool {
    inventory.complete || inventory.not_initialized
}
pub fn workspace_library_alert(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    alert(
        d.problem,
        d.filter_error,
        d.read_failure,
        known_complete(d.inventory),
    )
}
pub fn workspace_library_overview(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    overview(d.query, d.visible, known_complete(d.inventory))
}
pub fn workspace_library_count(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    count(d.query, d.visible, known_complete(d.inventory))
}
pub fn workspace_library_restrictions(
    value: &auditorylab_app::workspace::Workspace,
) -> Vec<String> {
    restrictions(value.library_data().query)
}
pub fn workspace_library_empty_message(
    value: &auditorylab_app::workspace::Workspace,
) -> &'static str {
    let d = value.library_data();
    empty_message(d.query, d.entries, d.visible, known_complete(d.inventory))
}
pub fn workspace_library_dates(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    dates(d.selected_entry, d.selected, false)
}
pub fn workspace_library_dates_utc(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    dates(d.selected_entry, d.selected, true)
}
pub fn workspace_document_location(value: &auditorylab_app::workspace::Workspace) -> String {
    let d = value.library_data();
    document_location(d.problem, d.detached, d.external, d.managed).1
}
pub fn workspace_document_location_label(
    value: &auditorylab_app::workspace::Workspace,
) -> &'static str {
    let d = value.library_data();
    document_location(d.problem, d.detached, d.external, d.managed).0
}

/// Resolve caption collisions against the whole listing, including authored
/// text that already resembles a generated qualifier.
pub(super) fn group_captions<'a>(
    groups: impl IntoIterator<Item = &'a ResultGroup>,
) -> impl Iterator<Item = (&'a ResultGroup, String)> {
    use std::collections::hash_map::Entry;
    let mut reserved = HashMap::new();
    let mut captions = Vec::new();
    for group in groups {
        let caption = group_label(&group.label);
        let rendered = caption_key(&caption);
        *reserved.entry(rendered.clone()).or_insert(0_usize) += 1;
        captions.push((group, caption, rendered));
    }
    let mut collisions = captions
        .iter_mut()
        .filter(|(_, _, rendered)| reserved[rendered] > 1)
        .collect::<Vec<_>>();
    collisions.sort_unstable_by(|a, b| a.0.key.cmp(&b.0.key));
    for (group, caption, _) in collisions {
        // Quoting keeps a key containing punctuation distinct from the caption
        // and from the numeric suffix used if an authored caption claims it.
        let qualified = format!("{caption} · Group {:?}", group.key);
        for variant in 1.. {
            let candidate = if variant == 1 {
                qualified.clone()
            } else {
                format!("{qualified} ({variant})")
            };
            if let Entry::Vacant(slot) = reserved.entry(caption_key(&candidate)) {
                slot.insert(1);
                *caption = candidate;
                break;
            }
        }
    }
    captions
        .into_iter()
        .map(|(group, caption, _)| (group, caption))
}

fn caption_key(caption: &str) -> String {
    crate::display_scalar(caption)
        .chars()
        .filter(|&character| character != '\u{200b}')
        .nfc()
        .collect()
}

fn group_label(label: &auditorylab_app::discovery::collection::GroupLabel) -> String {
    use auditorylab_app::discovery::collection::Collection;
    use auditorylab_app::discovery::collection::GroupLabel as L;
    match label {
        L::Band(band) => band.to_string(),
        L::State(state) => state.label().into(),
        L::Method(method) => method.label().into(),
        L::NoMethod => "No declared method".into(),
        L::Study { identity, label } => study_label(identity, label.as_deref()),
        L::LocalStudy {
            source,
            label,
            recipe_title,
            recipe_identifier,
        } => {
            let source = study_label(source, label.as_deref());
            match recipe_identifier {
                Some(identifier) => format!("{source} · Recipe: {recipe_title} ({identifier})"),
                None => format!("{source} · Recipe: {recipe_title}"),
            }
        }
        L::NoStudy => "No current study declaration".into(),
        L::Collection(collection) => match collection {
            Collection::BuiltIn => "Built-in",
            Collection::User => Scope::User.label(),
            Collection::External => "Open files",
        }
        .into(),
    }
}

fn study_label(identity: &str, label: Option<&str>) -> String {
    match label.map(str::trim) {
        Some(label) if !label.is_empty() && label != identity => format!("{label} · {identity}"),
        _ => identity.into(),
    }
}

/// Concise confirmed publication result with an unwrapped comparison token.
pub fn write_outcome_description(
    value: &auditorylab_app::services::library::WriteOutcome,
) -> String {
    let mut text = format!(
        "{}: {}",
        mutation_label(value.kind, value.status),
        value.key
    );
    if let Some(record) = &value.record {
        let _ = write!(text, "\nVersion token: {}", record.version_token);
    }
    for diagnostic in &value.diagnostics {
        text.push('\n');
        text.push_str(&crate::errors::publication::warning(diagnostic));
    }
    text
}
/// What a confirmed mutation did, named for its kind.
pub(crate) fn mutation_label(
    kind: auditorylab_app::services::library::MutationKind,
    status: auditorylab_app::services::library::MutationStatus,
) -> String {
    use auditorylab_app::services::library::{MutationKind as K, MutationStatus as S};
    let done = match kind {
        _ if status == S::Unchanged => return status.label().to_owned(),
        K::Create | K::Add => "Added to User Library",
        K::Update => "Updated",
        K::Rename => "Renamed",
        K::Trash => "Moved to Trash",
        K::Restore => "Restored from Trash",
        K::Purge => "Permanently deleted",
    };
    if status == S::PublishedWithWarning {
        format!("{done} with warnings")
    } else {
        done.to_owned()
    }
}
/// Confirmed truth retained when completion output fails.
pub fn write_outcome_completion_failure(
    value: &auditorylab_app::services::library::WriteOutcome,
    error: impl std::fmt::Display,
) -> String {
    format!(
        "Operation confirmed\n{}\nCompletion output failed: {error}",
        crate::library::write_outcome_description(value)
    )
}

/// Encoded selection fields for frontends whose binding properties are strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionBindingText {
    /// Canonical runtime key, empty only when no indexed selection exists.
    pub key: String,
    /// Canonical content token, empty when no readable managed token exists.
    pub token: String,
    /// Directory-owned state; false when no indexed selection exists.
    pub trashed: bool,
}
/// Encode one already-selected identity without choosing or admitting an action.
#[must_use]
pub fn selection_binding(
    binding: Option<auditorylab_app::workspace::SelectionBinding<'_>>,
) -> SelectionBindingText {
    binding.map_or_else(
        || SelectionBindingText {
            key: String::new(),
            token: String::new(),
            trashed: false,
        },
        |binding| SelectionBindingText {
            key: binding.key.to_string(),
            token: binding
                .version_token
                .map_or_default(|token| token.to_string()),
            trashed: binding.trashed,
        },
    )
}

pub mod calendar;
mod operations;
pub use operations::*;

/// A completed operation remains confirmed if rendering or writing its report fails.
#[must_use]
pub fn report_completion_failure(complete: bool, error: impl std::fmt::Display) -> String {
    let truth = if complete {
        auditorylab_app::vocabulary::Status::OperationConfirmed
    } else {
        auditorylab_app::vocabulary::Status::OperationIncomplete
    }
    .label();
    format!("{truth}; completion output failed: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_inventory_and_read_failures_stay_visible() {
        use auditorylab_app::services::library::DiagnosticDetail;
        use auditorylab_app::workspace::{TaskFailure, WorkerFailure};
        let problem = LibraryDiagnostic {
            storage_id: "captured entry".into(),

            detail: DiagnosticDetail::Failure(Box::new(TaskFailure::Worker(
                WorkerFailure::InvalidOutcome,
            ))),
        };
        assert!(alert(None, None, Some(&problem), false).contains("read failed"));
        assert!(
            crate::workspace::status::inventory_status_description(
                &(auditorylab_app::workspace::status::InventoryStatus::default())
            )
            .contains("could not be read")
        );
    }
}

#[cfg(test)]
mod mutation_label_tests {
    use super::mutation_label;
    use auditorylab_app::services::library::{MutationKind as K, MutationStatus as S};

    #[test]
    fn each_mutation_reports_what_it_did() {
        assert_eq!(mutation_label(K::Trash, S::Published), "Moved to Trash");
        assert_eq!(
            mutation_label(K::Restore, S::Published),
            "Restored from Trash"
        );
        assert_eq!(mutation_label(K::Rename, S::Published), "Renamed");
        assert_eq!(
            mutation_label(K::Add, S::PublishedWithWarning),
            "Added to User Library with warnings"
        );
        assert_eq!(mutation_label(K::Trash, S::Unchanged), "Unchanged");
    }
}

/// Recovery for a captured managed destination requiring explicit setup.
pub(crate) fn initialization_required(path: &str) -> String {
    format!(
        "Initialize the User Library at {} before saving there. Draft retained. Open Library storage and choose Initialize configured library.",
        crate::display_scalar(path)
    )
}

/// Combined summary displayed in a compact library entry.
pub fn entry_teaser(summary: &str, studied_for: &str) -> String {
    match (summary.is_empty(), studied_for.is_empty()) {
        (true, _) => studied_for.into(),
        (_, true) => summary.into(),
        (false, false) => format!("{summary} · {studied_for}"),
    }
}
