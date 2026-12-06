//! Slint formatting and wording ownership checks.
use crate::{Result, capture};
use i_slint_compiler::{
    diagnostics::{BuildDiagnostics, ByteFormat, Spanned},
    parser::{self, SyntaxKind, SyntaxNode, SyntaxToken},
    source_path::SourcePath,
};
use std::{fs, path::Path, process::Command};

pub(crate) fn check() -> Result<()> {
    let files = capture(Command::new("git").args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        "*.slint",
        ":(exclude)third_party/**",
    ]))?;
    let paths = files
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(std::str::from_utf8)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !paths
        .iter()
        .any(|path| Path::new(path).starts_with("crates/gui/ui"))
    {
        return Err("style discovery must include desktop Slint source".into());
    }
    check_formatter_version()?;
    let mut failures = Vec::new();
    for path in paths {
        let source = fs::read_to_string(path)?;
        let formatted = capture(Command::new("slint-lsp").args(["format", path]))?;
        if formatted != source.as_bytes() {
            failures.push(format!("{path}: slint-lsp format would change this file"));
        }
        failures.extend(wording_violations(path, source)?);
    }
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    Ok(())
}

// Visible and spoken wording comes from desktop vocabulary or presentation.
fn wording_violations(path: &str, source: String) -> Result<Vec<String>> {
    let mut diagnostics = BuildDiagnostics::default();
    let document = parser::parse(source, Some(SourcePath::new(path)), &mut diagnostics);
    if diagnostics.has_errors() {
        return Err(diagnostics.to_string_vec().join("\n").into());
    }

    Ok(document
        .descendants()
        .flat_map(|node| node.children_with_tokens())
        .filter_map(parser::NodeOrToken::into_token)
        .filter(|token| {
            token.kind() == SyntaxKind::StringLiteral
                && token.text() != "\"\""
                && !is_path_or_comparison_key(&token)
        })
        .map(|literal| {
            let (line, column) = literal.source_file().map_or((0, 0), |file| {
                file.line_column(literal.span().offset, ByteFormat::Utf8)
            });
            format!(
                "{path}:{line}:{column}: string literal {}; use desktop vocabulary or presentation",
                literal.text()
            )
        })
        .collect())
}

fn is_path_or_comparison_key(literal: &SyntaxToken) -> bool {
    match literal.parent().kind() {
        SyntaxKind::ImportSpecifier | SyntaxKind::ExportModule | SyntaxKind::AtImageUrl => true,
        SyntaxKind::Expression => std::iter::successors(Some(literal.parent()), SyntaxNode::parent)
            // Walk past expression wrappers, including parentheses, but never
            // past an operation inside either operand.
            .find(|node| node.kind() != SyntaxKind::Expression)
            .is_some_and(|node| {
                node.kind() == SyntaxKind::BinaryExpression
                    && (node.child_token(SyntaxKind::EqualEqual).is_some()
                        || node.child_token(SyntaxKind::NotEqual).is_some())
            }),
        _ => false,
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wording_gate_rejects_literals_regardless_of_their_destination() {
        for property in [
            "text",
            "title",
            "label",
            "accessible-label",
            "accessible-description",
            "placeholder-text",
            "tooltip",
            "action",
            "accessible-name",
            "heading",
            "body",
        ] {
            for value in [r#""A literal""#, r#"root.caption + " suffix""#] {
                let source = format!("component Probe {{ {property}: {value}; }}");
                let violations = wording_violations("probe.slint", source).unwrap();
                assert_eq!(violations.len(), 1, "{property}: {value}");
            }
        }
        for source in [
            r#"component Probe { in property <string> heading: "A literal"; }"#,
            r#"component Probe { property <string> accessible_label: "A literal"; }"#,
            r#"component Probe { states [ selected: { item.text: "A literal"; } ] }"#,
            r#"component Probe { clicked => { item.text = "A literal"; } }"#,
            r#"component Probe { property <{caption: string}> entry: { caption: "A literal" }; }"#,
            r#"component Probe { clicked => { root.render("A literal"); } }"#,
            r#"component Probe { chosen: key == (root.prefix + "A literal"); }"#,
            r#"component Probe { text: "A literal \{root.value}"; }"#,
        ] {
            let violations = wording_violations("probe.slint", source.into()).unwrap();
            assert!(
                violations.iter().any(|entry| entry.contains("A literal")),
                "{source}"
            );
        }
    }

    #[test]
    fn waveform_axis_aliases_reject_literal_defaults() {
        for property in ["scale-label", "limit"] {
            let source = format!(r#"component Plot {{ in property <string> {property}: "1"; }}"#);
            assert_eq!(wording_violations("probe.slint", source).unwrap().len(), 1);
        }
    }

    #[test]
    fn paths_comparison_keys_and_runtime_wording_are_allowed() {
        let source = r#"
            import { Terms } from "vocabulary.slint";
            export { Actions } from "actions.slint";
            component Probe {
                source: @image-url("icon.svg");
                text: state == ("ready") && topic != "overview" ? root.caption : "";
                // title: "Not a binding";
                clicked => { root.edit-shortcut(EditShortcut.undo); }
            }
        "#;
        assert_eq!(
            wording_violations("probe.slint", source.into()).unwrap(),
            [] as [String; 0]
        );
    }
}
