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
        if Path::new(path).starts_with("crates/gui/ui") {
            failures.extend(wording_violations(path, source)?);
        }
    }
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    Ok(())
}

// Visible and spoken wording must come from the desktop vocabulary inventory
// or a runtime binding to presentation. Inspect the Slint syntax tree so comments,
// wrapping, and literal fragments within expressions are handled as Slint handles them.
const WORDING_PROPERTIES: &[&str] = &[
    "text",
    "title",
    "label",
    "accessible-label",
    "accessible-description",
    "placeholder-text",
    "tooltip",
    "action",
];

fn wording_violations(path: &str, source: String) -> Result<Vec<String>> {
    let mut diagnostics = BuildDiagnostics::default();
    let document = parser::parse(source, Some(SourcePath::new(path)), &mut diagnostics);
    if diagnostics.has_errors() {
        return Err(diagnostics.to_string_vec().join("\n").into());
    }

    let mut failures = Vec::new();
    for node in document.descendants() {
        let binding = node.child_node(SyntaxKind::BindingExpression);
        let (name, value) = match node.kind() {
            SyntaxKind::Binding => (parser::identifier_text(&node), binding),
            SyntaxKind::PropertyDeclaration => (
                node.child_node(SyntaxKind::DeclaredIdentifier)
                    .and_then(|identifier| parser::identifier_text(&identifier)),
                binding,
            ),
            SyntaxKind::StatePropertyChange => (
                node.child_node(SyntaxKind::QualifiedName)
                    .as_ref()
                    .and_then(last_identifier)
                    .map(|token| parser::normalize_identifier(token.text())),
                binding,
            ),
            SyntaxKind::ObjectMember => (
                parser::identifier_text(&node),
                node.child_node(SyntaxKind::Expression),
            ),
            SyntaxKind::SelfAssignment => (
                node.children()
                    .next()
                    .and_then(|target| target.child_node(SyntaxKind::QualifiedName))
                    .as_ref()
                    .and_then(last_identifier)
                    .map(|token| parser::normalize_identifier(token.text())),
                node.children().nth(1),
            ),
            _ => continue,
        };
        let Some(name) = name.filter(|name| {
            WORDING_PROPERTIES.contains(&name.as_str())
                || matches!(
                    (path, name.as_str()),
                    ("crates/gui/ui/main.slint", "scale-label")
                        | ("crates/gui/ui/monitor.slint", "limit")
                )
        }) else {
            continue;
        };
        if let Some(literal) = value.as_ref().and_then(wording_literal) {
            let (line, column) = literal.source_file().map_or((0, 0), |file| {
                file.line_column(literal.span().offset, ByteFormat::Utf8)
            });
            failures.push(format!(
                "{path}:{line}:{column}: {name} has a string literal; use desktop vocabulary or presentation"
            ));
        }
    }
    Ok(failures)
}

fn last_identifier(name: &SyntaxNode) -> Option<SyntaxToken> {
    name.children_with_tokens()
        .filter_map(parser::NodeOrToken::into_token)
        .filter(|token| token.kind() == SyntaxKind::Identifier)
        .last()
}

fn wording_literal(node: &SyntaxNode) -> Option<SyntaxToken> {
    // Strings checked for equality are keys, not text contributed to the result.
    if node.kind() == SyntaxKind::BinaryExpression
        && (node.child_token(SyntaxKind::EqualEqual).is_some()
            || node.child_token(SyntaxKind::NotEqual).is_some())
    {
        return None;
    }
    node.children_with_tokens().find_map(|part| match part {
        parser::NodeOrToken::Node(child) => wording_literal(&child),
        parser::NodeOrToken::Token(token)
            if token.kind() == SyntaxKind::StringLiteral && token.text() != "\"\"" =>
        {
            Some(token)
        }
        parser::NodeOrToken::Token(_) => None,
    })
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
    fn wording_properties_reject_direct_and_embedded_literals() {
        for property in WORDING_PROPERTIES {
            for value in [r#""A literal""#, r#"root.caption + " suffix""#] {
                let source = format!("component Probe {{ {property}: {value}; }}");
                let violations = wording_violations("probe.slint", source).unwrap();
                assert_eq!(violations.len(), 1, "{property}: {value}");
                assert!(violations[0].contains(&format!("{property} has a string literal")));
            }
        }
        for source in [
            r#"component Probe { property <string> accessible_label: "A literal"; }"#,
            r#"component Probe { states [ selected: { item.text: "A literal"; } ] }"#,
            r#"component Probe { clicked => { item.text = "A literal"; } }"#,
            r#"component Probe { property <{label: string}> entry: { label: "A literal" }; }"#,
        ] {
            assert_eq!(
                wording_violations("probe.slint", source.into())
                    .unwrap()
                    .len(),
                1
            );
        }
    }

    #[test]
    fn waveform_axis_aliases_reject_literal_defaults() {
        for (path, property) in [
            ("crates/gui/ui/main.slint", "scale-label"),
            ("crates/gui/ui/monitor.slint", "limit"),
        ] {
            let source = format!(r#"component Plot {{ in property <string> {property}: "1"; }}"#);
            let violations = wording_violations(path, source.clone()).unwrap();
            assert_eq!(violations.len(), 1);
            assert!(violations[0].contains(&format!("{property} has a string literal")));
            assert_eq!(
                wording_violations("crates/gui/ui/another.slint", source).unwrap(),
                [] as [String; 0]
            );
        }
    }

    #[test]
    fn runtime_wording_comparisons_and_shortcut_arguments_are_allowed() {
        let source = r#"
            component Probe {
                text: state == "ready" ? root.caption : "";
                // title: "Not a binding";
                clicked => { root.edit-shortcut("z"); }
            }
        "#;
        assert_eq!(
            wording_violations("probe.slint", source.into()).unwrap(),
            [] as [String; 0]
        );
    }
}
