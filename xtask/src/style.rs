//! Formatting checks over the repository's Rust and Slint source.
use crate::{Result, capture};
use std::{fs, path::Path, process::Command};

pub(crate) fn check() -> Result<()> {
    let files = capture(Command::new("git").args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        "*.rs",
        "*.slint",
        ":(exclude)third_party/**",
    ]))?;
    let paths = files
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(std::str::from_utf8)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !paths.iter().any(|path| {
        Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "rs")
    }) || !paths.iter().any(|path| {
        Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "slint")
    }) {
        return Err("style discovery must contain Rust and Slint source".into());
    }
    check_formatter_version()?;
    let mut failures = Vec::new();
    for path in paths {
        if Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            let output = Command::new("rustfmt")
                .args([
                    "--check",
                    "--edition",
                    "2024",
                    "--config",
                    "skip_children=true",
                    "--",
                    path,
                ])
                .output()?;
            if !output.status.success() {
                failures.push(format!(
                    "{path}: rustfmt check failed\n{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
        } else {
            let formatted = capture(Command::new("slint-lsp").args(["format", path]))?;
            if formatted != fs::read(path)? {
                failures.push(format!("{path}: slint-lsp format would change this file"));
            }
        }
    }
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    Ok(())
}
fn check_formatter_version() -> Result<()> {
    let lock = fs::read_to_string("Cargo.lock")?;
    let version = crate::resolved_slint_version(&lock)?;
    let installed = capture(Command::new("slint-lsp").arg("--version")).map_err(|error| {
        format!(
            "cannot run slint-lsp ({error}); install it with \
             `cargo install slint-lsp --version ={version} --locked --no-default-features`"
        )
    })?;
    let installed = String::from_utf8(installed)?;
    if installed.trim() != format!("slint-lsp {version}") {
        return Err(format!(
            "formatter version {} differs from resolved Slint {version}",
            installed.trim()
        )
        .into());
    }
    Ok(())
}
