//! Desktop interface to Auditory Lab.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod adapter;

mod details_parent;
mod dialogs;

mod licenses;
mod motion;
#[cfg(target_os = "macos")]
mod native_application;
#[cfg(debug_assertions)]
mod native_qualification;
mod native_text;
mod open_target;
mod preference_wake;
mod scope;
#[expect(
    dead_code,
    reason = "the shared build-time table constructs Slint-only terms in build.rs; \
        native menus use a subset"
)]
mod terms;
#[cfg(test)]
mod test_platform;

mod typography;
#[cfg(target_os = "windows")]
mod window_placement;

#[expect(
    unreachable_pub,
    clippy::unwrap_used,
    clippy::todo,
    reason = "Slint generates unreachable public UI items, unwraps and TODO \
        branches; removing these exceptions produces compiler/Clippy errors \
        in generated output. This module contains only include_modules"
)]
mod generated {
    slint::include_modules!();
}
use crate::native_text::{CommandProblem, InterfaceOperation};
use adapter::{Preferences, SlintAdapter, Windows};
use auditorylab_app::workspace::{Capabilities, Workspace};
use generated::{DetailsWindow, MainWindow};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let result = run();
    #[cfg(target_os = "windows")]
    if let Err(error) = &result {
        let _ = rfd::MessageDialog::new()
            .set_title(crate::terms::Caption::application_error_title())
            .set_description(InterfaceOperation::Application.failure(error))
            .set_level(rfd::MessageLevel::Error)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    result
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args == ["--version"] {
        println!(
            "{}",
            auditorylab_presentation::build_info::build_identity_version_line(
                auditorylab_app::identity::BUILD_IDENTITY,
                "auditorylab-gui"
            )
        );
        return Ok(());
    }
    if !args.is_empty() {
        return Err(CommandProblem::DesktopArguments.message().into());
    }
    let selector = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into());
    #[cfg(target_os = "macos")]
    let (selector, handler_slot) = {
        let (handler, slot) = native_application::ApplicationHandler::new();
        (
            selector.with_winit_custom_application_handler(handler),
            slot,
        )
    };
    selector.select()?;
    // Wayland and X11 desktops match windows to auditorylab-gui.desktop by this ID.
    slint::set_xdg_app_id(env!("CARGO_BIN_NAME"))?;
    let windows = Windows::new()?;
    let mut workspace = Workspace::with_binding(
        auditorylab_app::services::catalog()?,
        Capabilities::available(),
        auditorylab_app::workspace::LibraryBinding::configured()?,
    )?;
    // A debug-only native qualification run keeps onboarding state isolated.
    // This is a private test seam, absent from distributed builds.
    #[cfg(debug_assertions)]
    let qualification =
        std::env::var_os("AUDITORYLAB_NATIVE_QA_DIRECTORY").map(std::path::PathBuf::from);
    #[cfg(not(debug_assertions))]
    let qualification: Option<std::path::PathBuf> = None;
    let onboarding = if let Some(root) = &qualification {
        Ok(auditorylab_app::onboarding::Preference::at_config_directory(root.join("config")))
    } else {
        auditorylab_app::onboarding::Preference::configured()
    };
    let (seen, notice) = match &onboarding {
        Ok(preference) => match preference.seen() {
            Ok(seen) => (seen, String::new()),
            Err(error) => (false, auditorylab_presentation::Explain::explain(&error)),
        },
        Err(error) => (false, auditorylab_presentation::Explain::explain(error)),
    };
    if !notice.is_empty() {
        eprintln!("{notice}");
        windows.main.set_onboarding_notice(notice.into());
    }
    if !seen {
        workspace.apply(auditorylab_app::workspace::Command::Learning(
            auditorylab_app::learning::LearningCommand::Open(
                auditorylab_app::learning::Topic::Overview,
            ),
        ))?;
    }
    let adapter = SlintAdapter::install(
        &windows,
        workspace,
        Box::new(dialogs::NativeShell),
        Box::new(auditorylab_app::workspace::Runner::new()),
        Some(Preferences::start()),
    );
    adapter.set_onboarding_preference(onboarding.ok());
    #[cfg(target_os = "macos")]
    {
        *handler_slot.borrow_mut() = std::rc::Rc::downgrade(&adapter);
    }
    #[cfg(debug_assertions)]
    if std::env::var_os("AUDITORYLAB_NATIVE_QA_RECREATE_SURFACE").is_some()
        && let Some(directory) = std::env::var_os("AUDITORYLAB_NATIVE_QA_DIRECTORY")
    {
        native_qualification::install(&windows.main, &std::path::PathBuf::from(directory))?;
    }
    adapter.show_main()?;
    let result = slint::run_event_loop_until_quit();
    // Leaving the loop by any route still ends every task and reports failures.
    let shutdown = adapter.shutdown();
    if let Err(error) = &shutdown {
        eprintln!("{}", InterfaceOperation::Shutdown.failure(error));
    }
    result?;
    shutdown.map_err(Into::into)
}

#[cfg(test)]
use auditorylab_core::test_support as test_recipes;

mod labels;

#[cfg(test)]
mod adapter_tests;

#[cfg(test)]
mod timing_projection_tests;

#[cfg(test)]
mod focus_reflow_tests;

#[cfg(test)]
mod focus_scroll_tests;

#[cfg(test)]
mod text_edit_tests;

#[cfg(test)]
mod window_tests;
