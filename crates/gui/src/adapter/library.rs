//! Library model updates depend only on an immutable library projection.
use super::{
    Arc, CatalogRow, MainWindow, Model, ModelRc, SharedString, SlintAdapter, VecModel, read_only,
    sync_rows,
};
use auditorylab_app::document::origin::LibraryKey;
use auditorylab_app::workspace::{
    ChoiceView, Command, EntryHandle, FacetCounts, LibraryCommand, LibraryRowView, LibraryView,
    QueryFacet, View,
};
use auditorylab_presentation::Explain;

pub(super) const DETAILS_PANE_ID: &str = "library-details-pane";

#[derive(Clone, PartialEq, Eq)]
struct LibraryEntryRow {
    handle: EntryHandle,
    occurrence: SharedString,
}

#[derive(PartialEq, Eq)]
pub(super) struct EntryHandles(Vec<Option<LibraryEntryRow>>);
impl slint::Model for EntryHandles {
    type Data = i32;
    fn row_count(&self) -> usize {
        self.0.len()
    }
    fn row_data(&self, row: usize) -> Option<i32> {
        (row < self.0.len())
            .then(|| i32::try_from(row).ok())
            .flatten()
    }
    fn model_tracker(&self) -> &dyn slint::ModelTracker {
        &()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
pub(super) fn entry_handle(address: &crate::generated::EntryAddress) -> Option<EntryHandle> {
    Some(addressed_row(address)?.handle.clone())
}

fn addressed_row(address: &crate::generated::EntryAddress) -> Option<&LibraryEntryRow> {
    address
        .table
        .as_any()
        .downcast_ref::<EntryHandles>()?
        .0
        .get(usize::try_from(address.row).ok()?)?
        .as_ref()
}

impl EntryHandles {
    fn for_rows(rows: &[LibraryRowView]) -> Self {
        let mut group = None;
        Self(
            rows.iter()
                .map(|row| match row {
                    LibraryRowView::Group(value) => {
                        group = Some(value.key.as_str());
                        None
                    }
                    LibraryRowView::Entry { handle, entry, .. } => {
                        // A Library key cannot contain a newline. Group IDs can carry
                        // authored text, so the separator belongs after the Library key.
                        let occurrence = match group {
                            Some(group) => format!("{}\n{group}", entry.key),
                            None => entry.key.to_string(),
                        };
                        Some(LibraryEntryRow {
                            handle: handle.clone(),
                            occurrence: occurrence.into(),
                        })
                    }
                    _ => None,
                })
                .collect(),
        )
    }

    fn selected_index(&self, default: usize, preferred: &SharedString) -> usize {
        let Some(selected) = self.0[default].as_ref() else {
            return default;
        };
        self.0
            .iter()
            .position(|row| {
                row.as_ref().is_some_and(|row| {
                    row.occurrence.as_str() == preferred.as_str() && row.handle == selected.handle
                })
            })
            .unwrap_or(default)
    }

    fn navigate(&self, current: usize, direction: i32) -> Option<usize> {
        let present = |index: &usize| self.0[*index].is_some();
        match direction {
            -2 => (0..self.0.len()).find(present),
            2 => (0..self.0.len()).rev().find(present),
            -1 => (0..current).rev().find(present),
            _ => (current + 1..self.0.len()).find(present),
        }
    }
}

pub(super) fn select_choice(ui: &MainWindow, facet: QueryFacet, view: &ChoiceView) {
    let Some(selected) = view
        .options
        .iter()
        .position(|option| option.selected)
        .and_then(|index| i32::try_from(index).ok())
    else {
        return;
    };
    match facet {
        QueryFacet::Scope => ui.set_collection_choice(selected),
        QueryFacet::Sort => ui.set_sort_choice(selected),
        QueryFacet::Direction => ui.set_direction_choice(selected),
        QueryFacet::Group => ui.set_group_choice(selected),
        QueryFacet::Band => ui.set_band_choice(selected),
        QueryFacet::Method => ui.set_method_choice(selected),
        QueryFacet::Population => ui.set_population_choice(selected),
        QueryFacet::Role => ui.set_role_choice(selected),
        QueryFacet::Analysis => ui.set_analysis_choice(selected),
    }
}
impl SlintAdapter {
    pub(super) fn prepare_library_removal_handoff(&self, key: &LibraryKey) {
        let Some(ui) = self.main_window() else {
            return;
        };
        if !ui.get_compact() || !ui.get_library_detail() || self.dialog_open.get() {
            return;
        }
        let projected = self.library.borrow();
        let Some(old) = projected.as_ref() else {
            return;
        };
        let Some(LibraryRowView::Entry { entry, .. }) = old.selected.and_then(|i| old.rows.get(i))
        else {
            return;
        };
        if &entry.key != key {
            return;
        }
        let workspace = self.workspace.borrow();
        let Some(workspace) = workspace.as_ref() else {
            return;
        };
        if workspace.view() != View::Library || workspace.learning().is_some() {
            return;
        }
        let current = workspace.library_view();
        if old.query.scope == current.query.scope
            && !has_results(&current)
            && details_has_focus(&ui)
        {
            ui.invoke_prepare_library_results_restoration();
        }
    }

    pub(super) fn select_library_row(
        self: &super::Rc<Self>,
        address: &crate::generated::EntryAddress,
    ) -> bool {
        let Some(row) = addressed_row(address) else {
            return false;
        };
        self.command(|workspace| {
            let result =
                workspace.apply(Command::Library(LibraryCommand::Select(row.handle.clone())));
            if result.is_ok() {
                *self.selected_library_row.borrow_mut() = row.occurrence.clone();
            }
            result
        })
        .is_some_and(|result| result.is_ok())
    }

    pub(super) fn navigate_library_rows(self: &super::Rc<Self>, direction: i32) {
        let Some(ui) = self.main.upgrade() else {
            return;
        };
        let address = ui.get_library_entry();
        let Some(rows) = address.table.as_any().downcast_ref::<EntryHandles>() else {
            return;
        };
        let Some(target) = usize::try_from(address.row)
            .ok()
            .and_then(|current| rows.navigate(current, direction))
            .and_then(|target| i32::try_from(target).ok())
        else {
            return;
        };
        self.select_library_row(&crate::generated::EntryAddress {
            table: address.table,
            row: target,
        });
    }

    /// Both navigation and combo rows address the same actual rendered options.
    pub(super) fn project_choice_models(
        &self,
        ui: &MainWindow,
        counts: &FacetCounts,
        choices: Vec<(QueryFacet, ChoiceView)>,
    ) {
        let strings = |labels: Vec<String>| {
            ModelRc::new(VecModel::from(
                labels
                    .into_iter()
                    .map(SharedString::from)
                    .collect::<Vec<_>>(),
            ))
        };
        let bands = counts
            .bands
            .iter()
            .map(|count| {
                (
                    count.kind.key(),
                    auditorylab_presentation::library::facet(count),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        let methods = counts
            .methods
            .iter()
            .map(|count| {
                (
                    count.kind.key(),
                    auditorylab_presentation::library::facet(count).text,
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        for (facet, view) in &choices {
            let labels = strings(
                view.options
                    .iter()
                    .map(|option| option.label.to_string())
                    .collect(),
            );
            let app_selection_changed = self
                .choices
                .borrow()
                .iter()
                .find(|(kind, _)| kind == facet)
                .is_none_or(|(_, old)| old != view);
            match facet {
                QueryFacet::Scope => ui.set_collection_labels(labels),
                QueryFacet::Sort => ui.set_sort_labels(labels),
                QueryFacet::Direction => ui.set_direction_labels(labels),
                QueryFacet::Group => ui.set_group_labels(labels),
                QueryFacet::Population => ui.set_population_labels(labels),
                QueryFacet::Role => ui.set_role_labels(labels),
                QueryFacet::Analysis => ui.set_analysis_labels(labels),
                QueryFacet::Method => ui.set_method_labels(strings(
                    view.options
                        .iter()
                        .map(|option| {
                            methods
                                .get(option.key)
                                .cloned()
                                .unwrap_or_else(|| option.label.into())
                        })
                        .collect(),
                )),
                QueryFacet::Band => {
                    let navigation = view
                        .options
                        .iter()
                        .enumerate()
                        .map(|(index, option)| {
                            let text = bands.get(option.key);
                            crate::generated::LibraryFacet {
                                choice_index: i32::try_from(index).unwrap_or(-1),
                                selected: option.selected,
                                label: text.map_or(option.label, |text| text.label.as_str()).into(),
                                detail: text.map_or("", |text| text.detail.as_str()).into(),
                                count: text
                                    .map_or(
                                        auditorylab_app::vocabulary::Status::Unknown.label(),
                                        |text| text.count.as_str(),
                                    )
                                    .into(),
                                text: text.map_or(option.label, |text| text.text.as_str()).into(),
                            }
                        })
                        .collect::<Vec<_>>();
                    ui.set_band_labels(strings(
                        navigation.iter().map(|row| row.text.to_string()).collect(),
                    ));
                    ui.set_band_navigation(ModelRc::new(VecModel::from(navigation)));
                }
            }
            if app_selection_changed
                || matches!(
                    facet,
                    QueryFacet::Scope | QueryFacet::Sort | QueryFacet::Band | QueryFacet::Method
                )
            {
                select_choice(ui, *facet, view);
            }
        }
        *self.choices.borrow_mut() = choices;
    }
    pub(super) fn facet_key(&self, facet: QueryFacet, index: i32) -> Option<String> {
        self.choices
            .borrow()
            .iter()
            .find(|(kind, _)| *kind == facet)?
            .1
            .options
            .get(usize::try_from(index).ok()?)
            .map(|option| option.key.to_string())
    }

    pub(super) fn project_library(
        &self,
        ui: &MainWindow,
        library: Arc<auditorylab_app::workspace::LibraryView>,
    ) {
        if self
            .library
            .borrow()
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, &library))
        {
            return;
        }
        let source = library;
        if self.library.borrow().as_ref().and_then(|old| {
            old.snapshot
                .as_ref()
                .map(auditorylab_app::document::recipe::RecipeSnapshot::id)
        }) != source
            .snapshot
            .as_ref()
            .map(auditorylab_app::document::recipe::RecipeSnapshot::id)
        {
            ui.set_reference_error(SharedString::default());
        }
        let restore_focus = !ui.get_focused_library_row().is_empty();
        let handles = EntryHandles::for_rows(&source.rows);
        let selected = source
            .selected
            .map(|default| handles.selected_index(default, &self.selected_library_row.borrow()));
        let occurrence = selected
            .and_then(|index| handles.0[index].as_ref())
            .map_or_default(|row| row.occurrence.clone());
        let addresses = self
            .entry_handles
            .borrow()
            .as_ref()
            .filter(|table| table.as_ref() == &handles)
            .cloned()
            .unwrap_or_else(|| super::Rc::new(handles));
        *self.entry_handles.borrow_mut() = Some(addresses.clone());
        let table = ModelRc::from(addresses.clone());
        let selected = selected
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1);
        ui.set_library_entry(crate::generated::EntryAddress {
            table: table.clone(),
            row: selected,
        });
        let library = auditorylab_presentation::workspace::library_view(&source);
        ui.set_library_heading(read_only(&library.heading));
        ui.set_rhythm_filtered(source.query.rhythm_filtered());
        ui.set_open_files_scope(
            source.query.scope == auditorylab_app::discovery::query::Scope::OpenFiles,
        );
        ui.set_show_built_in_dates(source.sort.calendar_field().is_some());
        self.counts
            .library_projections
            .set(self.counts.library_projections.get() + 1);
        sync_rows(
            &self.catalog,
            source
                .rows
                .iter()
                .zip(auditorylab_presentation::library::rows(
                    &source.rows,
                    source.sort,
                ))
                .enumerate()
                .map(|(index, (source_row, row))| {
                    catalog_row(
                        source_row,
                        &row,
                        crate::generated::EntryAddress {
                            table: table.clone(),
                            row: i32::try_from(index).unwrap_or(-1),
                        },
                        addresses.0[index].as_ref(),
                    )
                })
                .collect(),
        );
        *self.selected_library_row.borrow_mut() = occurrence.clone();
        ui.set_selected_library_row(occurrence.clone());
        if restore_focus {
            ui.set_focused_library_row(occurrence);
        }
        self.project_library_context(ui);
        project_library_selection(ui, &source, &library);
        *self.library.borrow_mut() = Some(source);
    }
}

fn catalog_row(
    source: &LibraryRowView,
    text: &auditorylab_presentation::workspace::LibraryRowText,
    entry: crate::generated::EntryAddress,
    address: Option<&LibraryEntryRow>,
) -> CatalogRow {
    CatalogRow {
        entry,
        built_in: matches!(source, LibraryRowView::Entry { entry, .. }
            if matches!(entry.key, LibraryKey::BuiltIn(_))),
        text: read_only(&text.text),
        binding: text.key.as_str().into(),
        occurrence: address.map_or_default(|row| row.occurrence.clone()),
        title: read_only(&text.title),
        collection: read_only(&text.collection),
        bands: read_only(&text.bands),
        teaser: read_only(&auditorylab_presentation::library::entry_teaser(
            &text.summary,
            &text.studied_for,
        )),
        duration: read_only(&text.duration),
        dates: read_only(&text.dates),
    }
}

impl SlintAdapter {
    fn project_library_context(&self, ui: &MainWindow) {
        if let Some(w) = self.workspace.borrow().as_ref() {
            let binding = auditorylab_presentation::library::selection_binding(w.library_binding());
            ui.set_library_key(binding.key.into());
            ui.set_library_token(binding.token.into());
            ui.set_library_trashed(binding.trashed);
            ui.set_library_status(read_only(
                &auditorylab_presentation::library::workspace_library_status(w),
            ));
            let filter = w.library_data().filter_error;
            ui.set_filter_error(filter.map_or_else(Default::default, |e| read_only(&e.explain())));
            let field = match filter {
                Some(
                    auditorylab_app::discovery::query::QueryError::LocalDate { field, .. }
                    | auditorylab_app::discovery::query::QueryError::LocalOrder { field, .. },
                ) => field.key(),
                _ => "",
            };
            ui.set_filter_error_field(field.into());
            ui.set_library_alert(read_only(
                &auditorylab_presentation::library::workspace_library_alert(w),
            ));
            ui.set_library_dates(read_only(
                &auditorylab_presentation::library::workspace_library_dates(w),
            ));
            ui.set_library_dates_utc(read_only(
                &auditorylab_presentation::library::workspace_library_dates_utc(w),
            ));
            ui.set_library_count(read_only(
                &auditorylab_presentation::library::workspace_library_count(w),
            ));
            ui.set_library_restrictions(
                auditorylab_presentation::library::workspace_library_restrictions(w)
                    .join(" · ")
                    .into(),
            );
            ui.set_library_overview(read_only(
                &auditorylab_presentation::library::workspace_library_overview(w),
            ));
            ui.set_library_empty_message(read_only(
                auditorylab_presentation::library::workspace_library_empty_message(w),
            ));
            ui.set_library_filters_active(
                *w.catalog_query() != w.catalog_query().cleared_filters(),
            );
            let choices = [
                QueryFacet::Scope,
                QueryFacet::Sort,
                QueryFacet::Direction,
                QueryFacet::Group,
                QueryFacet::Band,
                QueryFacet::Method,
                QueryFacet::Population,
                QueryFacet::Role,
                QueryFacet::Analysis,
            ]
            .into_iter()
            .map(|facet| (facet, w.library_choices(facet)))
            .collect();
            self.project_choice_models(ui, &w.library_facets(), choices);
            ui.set_calendar_context(
                auditorylab_presentation::library::calendar::local_context().into(),
            );
        }
    }
}

fn project_library_selection(
    ui: &MainWindow,
    source: &auditorylab_app::workspace::LibraryView,
    library: &auditorylab_presentation::workspace::LibraryText,
) {
    let has_results = has_results(source);
    ui.set_has_results(has_results);
    if !has_results {
        ui.set_library_detail(false);
    }
    ui.set_sound_title(auditorylab_presentation::display_scalar(&(library.title)).into());
    ui.set_structure(read_only(&library.structure));
    ui.set_library_classification(read_only(&library.classification));
    ui.set_library_ownership(read_only(&library.ownership));
    ui.set_studied(read_only(&library.studied));
    ui.set_recipe_timing(read_only(&library.timing));
    ui.set_sound_notes(read_only(&library.notes));
    ui.set_research_summary(read_only(&library.research_summary));
    ui.set_can_show_recipe_details(source.snapshot.is_some());
    ui.set_can_open_study(!library.study_url.is_empty());
}

fn has_results(source: &LibraryView) -> bool {
    // Virtual group/diagnostic rows do not create a selectable sound.
    source
        .rows
        .iter()
        .any(|row| matches!(row, LibraryRowView::Entry { .. }))
}

fn details_has_focus(ui: &MainWindow) -> bool {
    use slint::ComponentHandle as _;
    use slint::private_unstable_api::re_exports::{AccessibleStringProperty, WindowInner};
    use std::ops::ControlFlow;

    let window = WindowInner::from_pub(ui.window());
    let Some((root, focus)) = window
        .window_item_rc()
        .zip(window.focus_item.borrow().upgrade())
        .filter(|_| window.active())
    else {
        return false;
    };
    let pane = root.visit_descendants(|item| {
        if item
            .accessible_string_property(AccessibleStringProperty::Id)
            .is_some_and(|id| id == DETAILS_PANE_ID)
        {
            ControlFlow::Break(item.clone())
        } else {
            ControlFlow::Continue(())
        }
    });
    pane.is_some_and(|pane| {
        pane == focus
            || pane
                .visit_descendants(|item| {
                    if *item == focus {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                })
                .is_some()
    })
}
