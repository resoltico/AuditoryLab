//! Workspace commands and path-independent action callbacks.
use super::{
    ComponentHandle, Duration, MainWindow, Rc, SlintAdapter, View, Weak, Windows, Workspace,
    library, open_trusted_target, present_details, read_only,
};
use auditorylab_app::device_check::{DeviceAnswer, DeviceTest};
use auditorylab_app::workspace::{
    AudioCommand, Command, EditorCommand, FileCommand, LibraryCommand, OutputCommand,
};
use auditorylab_app::workspace::{DeviceCheckCommand, FilterInput, QueryFacet};
use slint::{ModelRc, VecModel};

macro_rules! on {
        ($adapter:expr, $ui:expr, $setter:ident, |$a:ident $(, $arg:ident)*| $body:expr) => {{
            let weak: Weak<SlintAdapter> = Rc::downgrade($adapter);
            $ui.$setter(move |$($arg),*| {
                if let Some($a) = weak.upgrade() {
                    $body;
                }
            });
        }};
    }

pub(super) fn install_application_actions(adapter: &Rc<SlintAdapter>, windows: &Windows) {
    for commands in [
        windows
            .main
            .global::<crate::generated::ApplicationCommands>(),
        windows
            .about
            .global::<crate::generated::ApplicationCommands>(),
        windows
            .licenses
            .global::<crate::generated::ApplicationCommands>(),
        windows
            .monitor
            .global::<crate::generated::ApplicationCommands>(),
        windows
            .details
            .global::<crate::generated::ApplicationCommands>(),
        windows
            .audio_controls
            .global::<crate::generated::ApplicationCommands>(),
    ] {
        on!(adapter, commands, on_about, |a| a.show_about());
        on!(adapter, commands, on_quit, |a| a
            .command(|w| w.apply(Command::Close)));
    }
}

pub(super) fn install_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    install_learning_actions(adapter, ui);
    let weak = Rc::downgrade(adapter);
    ui.on_select(move |address| {
        weak.upgrade()
            .is_some_and(|a| a.select_library_row(&address))
    });
    on!(adapter, ui, on_collection_filter, |a, scope, sort| {
        if let (Some(scope), Some(sort)) = (
            a.facet_key(QueryFacet::Scope, scope),
            a.facet_key(QueryFacet::Sort, sort),
        ) {
            a.command(|w| {
                w.apply(Command::Library(LibraryCommand::SetFacets(vec![
                    (QueryFacet::Scope, scope),
                    (QueryFacet::Sort, sort),
                ])))
            });
        }
    });
    install_library_filters(adapter, ui);
    on!(adapter, ui, on_clear_rhythm_filters, |a| a
        .command(|w| w.apply(Command::Library(
            LibraryCommand::ClearRhythmFilters
        ))));
    on!(adapter, ui, on_clear_library_filters, |a| a.command(
        |w| w.apply(Command::Library(LibraryCommand::ClearFilters))
    ));
    on!(adapter, ui, on_refresh_library, |a| a.command(
        |w| w.apply(Command::Library(LibraryCommand::Refresh))
    ));
    on!(adapter, ui, on_reset_library_sort, |a| a.command(
        |w| w.apply(Command::Library(LibraryCommand::ResetSort))
    ));
    on!(adapter, ui, on_initialize_library, |a| a.command(
        |w| w.apply(Command::Library(LibraryCommand::Initialize))
    ));
    install_library_actions(adapter, ui);
    on!(adapter, ui, on_tab_changed, |a, index| {
        let view = match index {
            0 => View::Library,
            1 => View::Workbench,
            2 => View::DeviceCheck,
            3 => View::Recordings,
            _ => return,
        };
        a.command(|w| w.apply(Command::SetView(view)));
    });
    install_workbench_actions(adapter, ui);
    install_text_edit_actions(adapter, ui);
    install_detail_actions(adapter, ui);
    on!(adapter, ui, on_hold_changed, |a| {
        if let Some(ui) = a.main.upgrade() {
            let held = ui.get_held();
            a.command(|w| w.apply(Command::Output(OutputCommand::SetHold(held))));
        }
    });
    on!(adapter, ui, on_follow_motion, |a| a.command(
        |w| w.apply(Command::Output(OutputCommand::FollowMotion))
    ));
    on!(adapter, ui, on_window_changed, |a| {
        // Layout change handlers also run while drawing; native window
        // transitions wait until the current frame completes.
        let weak = Rc::downgrade(&a);
        a.deferred
            .start(slint::TimerMode::SingleShot, Duration::ZERO, move || {
                if let Some(a) = weak.upgrade() {
                    a.apply_waveform_choice();
                }
            });
    });
    let weak = Rc::downgrade(adapter);
    ui.window().on_close_requested(move || {
        if let Some(a) = weak.upgrade() {
            a.command(|w| w.apply(Command::Close));
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
}

// Only explicit reveal/reset commands clear pending native filter entry. Ordinary
// selection, worker and telemetry projections preserve unfinished date/study text.
pub(super) fn reset_filter_inputs(ui: &MainWindow, workspace: &Workspace) {
    ui.set_query(workspace.query().into());
    for facet in [
        QueryFacet::Population,
        QueryFacet::Role,
        QueryFacet::Analysis,
        QueryFacet::Direction,
        QueryFacet::Group,
    ] {
        library::select_choice(ui, facet, &workspace.library_choices(facet));
    }
    ui.set_study_query("".into());
    ui.set_created_from("".into());
    ui.set_created_through("".into());
    ui.set_modified_from("".into());
    ui.set_modified_through("".into());
    ui.set_added_from("".into());
    ui.set_added_through("".into());
}

fn install_library_filters(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    on!(
        adapter,
        ui,
        on_more_filters,
        |a, study, population, role, analysis, direction, group, created, modified, added| {
            let facets = [
                (QueryFacet::Population, population),
                (QueryFacet::Role, role),
                (QueryFacet::Analysis, analysis),
                (QueryFacet::Direction, direction),
                (QueryFacet::Group, group),
            ]
            .into_iter()
            .map(|(facet, index)| a.facet_key(facet, index).map(|key| (facet, key)))
            .collect::<Option<Vec<_>>>();
            let Some(facets) = facets else {
                return;
            };
            let applied = a
                .command(|w| {
                    w.apply(Command::Library(LibraryCommand::SetFilters(Box::new(
                        FilterInput {
                            study: study.into(),
                            facets,
                            dates: [
                                [created.from_text.into(), created.through_text.into()],
                                [modified.from_text.into(), modified.through_text.into()],
                                [added.from_text.into(), added.through_text.into()],
                            ],
                        },
                    ))))
                })
                .is_some_and(|result| result.is_ok());
            if applied && let Some(ui) = a.main.upgrade() {
                ui.invoke_close_library_filters();
            }
        }
    );
}

fn install_library_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    ui.set_library_details_accessible_id(library::DETAILS_PANE_ID.into());
    on!(adapter, ui, on_edit_saved, |a, address| {
        if let Some(entry) = library::entry_handle(&address) {
            a.command(|w| w.apply(Command::Library(LibraryCommand::EditEntry(entry))));
        }
    });
    on!(adapter, ui, on_save_copy, |a| a
        .command(|w| w.apply(Command::File(FileCommand::SaveCopy))));
    on!(adapter, ui, on_add_to_library, |a, address| {
        if let Some(entry) = library::entry_handle(&address) {
            a.command(|w| w.apply(Command::Library(LibraryCommand::AddEntry(entry))));
        }
    });
    on!(adapter, ui, on_show_saved, |a| a.command(
        |w| w.apply(Command::Library(LibraryCommand::ShowSaved))
    ));
    on!(
        adapter,
        ui,
        on_library_action,
        |a, address, action, title| {
            use auditorylab_app::workspace::EntryMutation;
            let mutation = match action {
                crate::generated::LibraryMutationAction::Rename => EntryMutation::Rename {
                    title: title.into(),
                },
                crate::generated::LibraryMutationAction::Trash => EntryMutation::Trash,
                crate::generated::LibraryMutationAction::Restore => EntryMutation::Restore,
                crate::generated::LibraryMutationAction::RequestPurge => {
                    EntryMutation::RequestPurge
                }
            };
            if let Some(entry) = library::entry_handle(&address) {
                a.command(|w| {
                    w.apply(Command::Library(LibraryCommand::Mutate { entry, mutation }))
                });
            }
        }
    );
    on!(adapter, ui, on_navigate_library, |a, direction| a
        .navigate_library_rows(direction));
    on!(adapter, ui, on_search, |a, query| a.command(|w| w.apply(
        Command::Library(LibraryCommand::Search(query.to_string()))
    )));
    on!(adapter, ui, on_rhythm_filter, |a, band, method| {
        if let (Some(band), Some(method)) = (
            a.facet_key(QueryFacet::Band, band),
            a.facet_key(QueryFacet::Method, method),
        ) {
            a.command(|w| {
                w.apply(Command::Library(LibraryCommand::SetFacets(vec![
                    (QueryFacet::Band, band),
                    (QueryFacet::Method, method),
                ])))
            });
        }
    });
}

fn install_workbench_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    on!(adapter, ui, on_rate_changed, |a, index| {
        a.choose_control(
            auditorylab_app::workspace::ControlMenu::ExportRate,
            None,
            index,
        );
    });
    on!(adapter, ui, on_play_stop, |a| a
        .command(|w| w.apply(Command::Audio(AudioCommand::Toggle))));
    on!(adapter, ui, on_play_recipe, |a| a.command(
        |w| w.apply(Command::Audio(AudioCommand::PlaySelected))
    ));
    on!(adapter, ui, on_stop_audio, |a| a
        .command(|w| w.apply(Command::Audio(AudioCommand::Stop))));
    on!(adapter, ui, on_preview_selected, |a| {
        if let Some(ui) = a.main.upgrade() {
            ui.set_monitor_open(true);
        }
        a.command(|w| w.apply(Command::Output(OutputCommand::Preview)));
    });
    on!(adapter, ui, on_open_recipe, |a| a
        .command(|w| w.apply(Command::File(FileCommand::Import))));
    on!(adapter, ui, on_open_recording, |a| a.command(
        |w| w.apply(Command::File(FileCommand::OpenRecording))
    ));
    on!(adapter, ui, on_analyze_recording, |a, start, seconds| {
        match auditorylab_app::recording::AnalysisOptions::from_text(&start, &seconds) {
            Ok(options) => {
                if let Some(ui) = a.main.upgrade() {
                    ui.set_recording_input_error("".into());
                }
                a.command(|w| w.apply(Command::File(FileCommand::AnalyzeRecording(options))));
            }
            Err(error) => {
                use auditorylab_presentation::errors::Explain;
                if let Some(ui) = a.main.upgrade() {
                    ui.set_recording_input_error(read_only(&error.explain()));
                }
            }
        }
    });
    on!(adapter, ui, on_cancel_recording_analysis, |a| a.command(
        |w| w.apply(Command::File(FileCommand::CancelAnalysis))
    ));
    on!(adapter, ui, on_play_device_test, |a, key| {
        if let Ok(test) = key.parse::<DeviceTest>() {
            a.command(|w| w.apply(Command::DeviceCheck(DeviceCheckCommand::Play(test))));
        }
    });
    on!(adapter, ui, on_answer_device_test, |a, key, answer| {
        if let (Ok(test), Ok(answer)) = (key.parse::<DeviceTest>(), answer.parse::<DeviceAnswer>())
        {
            a.command(|w| {
                w.apply(Command::DeviceCheck(DeviceCheckCommand::Answer(
                    test, answer,
                )))
            });
        }
    });
    on!(adapter, ui, on_clear_device_answers, |a| a.command(
        |w| w.apply(Command::DeviceCheck(DeviceCheckCommand::Clear))
    ));
    on!(adapter, ui, on_save_recipe, |a| a
        .command(|w| w.apply(Command::File(FileCommand::Save))));
    on!(adapter, ui, on_export_recipe, |a| a.command(
        |w| w.apply(Command::File(FileCommand::ExportRecipe))
    ));
    let weak = Rc::downgrade(adapter);
    ui.on_close_open_file(move |address| {
        let Some((adapter, entry)) = weak.upgrade().zip(library::entry_handle(&address)) else {
            return false;
        };
        adapter
            .command(|w| w.apply(Command::Library(LibraryCommand::CloseEntry(entry))))
            .is_some_and(|result| result.is_ok())
    });
    let main = ui.as_weak();
    ui.on_library_window_active(move || {
        main.upgrade().is_some_and(|ui| {
            slint::private_unstable_api::re_exports::WindowInner::from_pub(ui.window()).active()
        })
    });
    on!(adapter, ui, on_export_wav, |a| a
        .command(|w| w.apply(Command::File(FileCommand::ExportWav))));
    on!(adapter, ui, on_cancel_file, |a| a.command(
        |w| w.apply(Command::File(FileCommand::CancelExport))
    ));
    on!(adapter, ui, on_open_workbench, |a| a.command(
        |w| w.apply(Command::Editor(EditorCommand::CopySelected))
    ));
    on!(adapter, ui, on_new_draft, |a| a
        .command(|w| w.apply(Command::Editor(EditorCommand::New))));
    on!(adapter, ui, on_based_on_source, |a| a.command(
        |w| w.apply(Command::Editor(EditorCommand::ShowBasedOnSource))
    ));
    on!(adapter, ui, on_open_guide, |_a| open_trusted_target(
        auditorylab_app::identity::BUILD_IDENTITY
            .document_url("docs/desktop.md")
            .as_ref()
    ));
}

fn install_text_edit_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    on!(adapter, ui, on_edit_shortcut, |a, shortcut| {
        use crate::generated::EditShortcut;
        if let Some(ui) = a.main.upgrade() {
            let key = match shortcut {
                EditShortcut::Undo => "z",
                EditShortcut::Cut => "x",
                EditShortcut::Copy => "c",
                EditShortcut::Paste => "v",
                EditShortcut::SelectAll => "a",
            };
            forward_shortcut(ui.window(), key, false);
        }
    });
    on!(adapter, ui, on_edit_redo, |a| {
        if let Some(ui) = a.main.upgrade() {
            // Slint uses Ctrl+Y on Windows and Shift+Control+Z elsewhere.
            let (key, shift) = if cfg!(target_os = "windows") {
                ("y", false)
            } else {
                ("z", true)
            };
            forward_shortcut(ui.window(), key, shift);
        }
    });
}

fn install_detail_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    on!(adapter, ui, on_open_study, |a| {
        let view = a.workspace.borrow().as_ref().map(Workspace::library_view);
        if let (Some(ui), Some(view)) = (a.main.upgrade(), view)
            && let Some(snapshot) = view.snapshot.as_ref()
            && let Some(locator) =
                auditorylab_presentation::recipe::primary_locator(snapshot.recipe())
        {
            ui.set_reference_error(a.open_reference(&locator, ui.window()));
        }
    });
    on!(adapter, ui, on_show_diagnostics, |a| {
        if let Some(ui) = a.main.upgrade() {
            a.show_diagnostics(&ui);
        }
    });
    on!(adapter, ui, on_show_recipe_details, |a| {
        let view = a.workspace.borrow().as_ref().map(Workspace::library_view);
        if let (Some(window), Some(ui), Some(view)) = (a.details.upgrade(), a.main.upgrade(), view)
            && let Some(snapshot) = view.snapshot.as_ref()
        {
            window.set_heading(
                crate::terms::Caption::sound_details(&auditorylab_presentation::display_scalar(
                    &snapshot.title(),
                ))
                .into(),
            );
            window.set_can_refresh(false);
            window.set_reference_error(slint::SharedString::default());
            window.set_content(read_only(&auditorylab_presentation::snapshot_details_at(
                snapshot, view.rate,
            )));
            window.set_citations(ModelRc::new(VecModel::from(
                auditorylab_presentation::recipe::citations(snapshot.recipe())
                    .into_iter()
                    .filter_map(|citation| {
                        let locator = citation.locator?;
                        Some(crate::generated::CitationAction {
                            label: read_only(&citation.action_label),
                            citation: read_only(&citation.text),
                            url: locator.as_str().into(),
                        })
                    })
                    .collect::<Vec<_>>(),
            )));
            present_details(&window, &ui);
        }
    });
}

/// Deliver a standard editing shortcut to the focused field exactly as the
/// keyboard would, so every text field keeps its own editing behavior. Slint's
/// Control is the Command key on macOS.
fn forward_shortcut(window: &slint::Window, key: &str, shift: bool) {
    use slint::platform::{Key, WindowEvent};
    let control = slint::SharedString::from(Key::Control);
    let shift_key = slint::SharedString::from(Key::Shift);
    let key = slint::SharedString::from(key);
    let press = |text| window.dispatch_event(WindowEvent::KeyPressed { text });
    let release = |text| window.dispatch_event(WindowEvent::KeyReleased { text });
    press(control.clone());
    if shift {
        press(shift_key.clone());
    }
    press(key.clone());
    release(key);
    if shift {
        release(shift_key);
    }
    release(control);
}

fn install_learning_actions(adapter: &Rc<SlintAdapter>, ui: &MainWindow) {
    use auditorylab_app::learning::{Construction, LearningCommand, Topic};
    on!(adapter, ui, on_resume_learning, |a| {
        let entering = a
            .workspace
            .borrow()
            .as_ref()
            .is_some_and(|w| w.learning().is_none());
        a.command(|w| w.apply(Command::Learning(LearningCommand::Resume)));
        if entering && let Some(ui) = a.main.upgrade() {
            ui.invoke_focus_learning();
        }
    });
    on!(adapter, ui, on_open_learning, |a, index| {
        if let Ok(index) = usize::try_from(index)
            && let Some(topic) = Topic::ALL.get(index)
        {
            let entering = a
                .workspace
                .borrow()
                .as_ref()
                .is_some_and(|w| w.learning().is_none());
            a.command(|w| w.apply(Command::Learning(LearningCommand::Open(*topic))));
            if entering && let Some(ui) = a.main.upgrade() {
                ui.invoke_focus_learning();
            }
        }
    });
    on!(adapter, ui, on_open_learning_source, |_a, index| {
        if let Ok(index) = usize::try_from(index)
            && let Some(source) = auditorylab_app::learning::LearningSource::ALL.get(index)
        {
            open_trusted_target(source.url().as_ref());
        }
    });
    on!(adapter, ui, on_select_learning_band, |a, index| {
        if let Ok(index) = usize::try_from(index)
            && let Some(example) = auditorylab_app::learning::band_examples().get(index)
        {
            a.command(|w| w.apply(Command::Learning(LearningCommand::SelectBand(example.band))));
        }
    });
    on!(adapter, ui, on_select_learning_construction, |a, index| {
        if let Ok(index) = usize::try_from(index)
            && let Some(construction) = Construction::ALL.get(index)
        {
            a.command(|w| {
                w.apply(Command::Learning(LearningCommand::SelectConstruction(
                    *construction,
                )))
            });
        }
    });
    on!(adapter, ui, on_browse_learning_library, |a| {
        a.command(|w| w.apply(Command::Learning(LearningCommand::BrowseLibrary)));
        if let Some(ui) = a.main.upgrade() {
            ui.invoke_focus_workspace_navigation();
        }
    });
    on!(adapter, ui, on_create_learning_example, |a| a.command(
        |w| {
            let Some(learning) = w.learning() else {
                return Err(auditorylab_app::workspace::Refusal::SelectionChanged);
            };
            let construction = if learning.topic == Topic::SoundTypes {
                learning.construction
            } else {
                Construction::PulsedTone
            };
            w.apply(Command::Learning(LearningCommand::CreateExample(
                construction,
            )))
        }
    ));
}
