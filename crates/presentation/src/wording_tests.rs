//! Check authored wording before it is rendered or embedded in diagnostic JSON.
use std::{fs, path::Path};
use syn::visit::{self, Visit};
use syn::{BinOp, Expr, ExprIf, Lit, LitStr, Macro, Token, parse::Parser, punctuated::Punctuated};

#[derive(Default)]
struct Wording {
    problems: Vec<&'static str>,
    has_text: bool,
}

impl<'ast> Visit<'ast> for Wording {
    fn visit_lit_str(&mut self, literal: &'ast LitStr) {
        let text = literal.value();
        self.has_text |= !text.is_empty();
        // “http(s)” names two URL schemes in existing diagnostics.
        if text.replace("http(s)", "").contains("(s)") {
            self.problems.push("parenthesized plural suffix");
        }
        if matches!(text.as_str(), "s" | "es") {
            self.problems.push("standalone plural suffix");
        }
        if text.contains('−') {
            self.problems.push("typographic minus in a numeric message");
        }
    }

    fn visit_expr_if(&mut self, branch: &'ast ExprIf) {
        if let Some((_, other)) = &branch.else_branch
            && let Expr::Binary(test) = branch.cond.as_ref()
            && matches!(test.op, BinOp::Eq(_) | BinOp::Ne(_))
            && [test.left.as_ref(), test.right.as_ref()]
                .iter()
                .any(|operand| {
                    matches!(operand, Expr::Lit(literal)
                    if matches!(&literal.lit, Lit::Int(number) if number.base10_digits() == "1"))
                })
        {
            let mut first = Self::default();
            let mut second = Self::default();
            first.visit_block(&branch.then_branch);
            second.visit_expr(other);
            if first.has_text && second.has_text {
                self.problems.push("numeric comparison selecting wording");
            }
        }
        visit::visit_expr_if(self, branch);
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        // Formatting arguments can themselves select or contain wording.
        if mac.path.get_ident().is_some_and(|name| {
            ["format", "format_args", "write", "writeln"]
                .iter()
                .any(|item| name == *item)
        }) && let Ok(args) =
            Punctuated::<Expr, Token![,]>::parse_terminated.parse2(mac.tokens.clone())
        {
            for arg in &args {
                self.visit_expr(arg);
            }
        }
    }
}

fn check_directory(directory: &Path) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check_directory(&path);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .ends_with("_tests")
        {
            let source = fs::read_to_string(&path).unwrap();
            let mut wording = Wording::default();
            wording.visit_file(&syn::parse_file(&source).unwrap());
            assert!(
                wording.problems.is_empty(),
                "{}: {:?}",
                path.display(),
                wording.problems
            );
        }
    }
}

#[test]
fn presentation_uses_complete_plural_forms_and_ascii_minus() {
    check_directory(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
}

#[test]
fn wording_check_rejects_each_old_form() {
    for (example, expected) in [
        (
            r#"format!("{count} channel(s)")"#,
            "parenthesized plural suffix",
        ),
        (
            r#"format!("{count} channel{}", if count == 1 { "" } else { "s" })"#,
            "standalone plural suffix",
        ),
        (
            r#"if count == 1 { "1 sound" } else { "Several sounds" }"#,
            "numeric comparison selecting wording",
        ),
        (
            r#"format!("Peak level: −80 dBFS")"#,
            "typographic minus in a numeric message",
        ),
    ] {
        let mut wording = Wording::default();
        wording.visit_expr(&syn::parse_str(example).unwrap());
        assert_eq!(wording.problems, [expected]);
    }
}
