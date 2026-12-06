//! Reproduce maintained patches from authenticated published archives.
use crate::{Result, capture, run};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path, process::Command};

fn digest(bytes: &[u8], expected: &str) -> Result<()> {
    let mut actual = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(actual, "{byte:02x}")?;
    }
    if actual != expected {
        return Err(format!("archive SHA-256 mismatch: {actual}, expected {expected}").into());
    }
    Ok(())
}

#[expect(
    clippy::unnecessary_debug_formatting,
    reason = "Native diagnostic paths retain escaped, quoted bytes, including non-UTF-8 names"
)]
fn files(root: &Path, relative: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(format!("unexpected vendor symlink {path:?}").into());
        }
        if kind.is_dir() {
            // Cargo's own compiler outputs are not dependency source.
            if path != Path::new("target") {
                files(root, &path, out)?;
            }
        } else if path != Path::new(".cargo_vcs_info.json") {
            out.insert(
                path.to_str()
                    .ok_or("non-UTF8 vendor path")?
                    .replace('\\', "/"),
                fs::read(entry.path())?,
            );
        }
    }
    Ok(())
}

fn same_tree(upstream: &Path, vendor: &Path) -> Result<()> {
    let mut expected = BTreeMap::new();
    let mut actual = BTreeMap::new();
    files(upstream, Path::new(""), &mut expected)?;
    files(vendor, Path::new(""), &mut actual)?;
    if expected != actual {
        let changed: Vec<_> = expected
            .keys()
            .chain(actual.keys())
            .filter(|key| expected.get(*key) != actual.get(*key))
            .collect();
        return Err(format!("vendor source differs from reviewed patch: {changed:?}").into());
    }
    Ok(())
}

fn resolved_source(package: &serde_json::Value, version: &str, vendor: &Path) -> bool {
    package["version"] == version
        && package["source"].is_null()
        && package["manifest_path"]
            .as_str()
            .is_some_and(|path| Path::new(path).parent() == Some(vendor))
}

fn expected_in_product(name: &str, product: &str, target: &str) -> Result<bool> {
    Ok(match name {
        "accesskit_windows" => product == "gui" && target.contains("windows"),
        "i-slint-core" | "i-slint-backend-winit" | "winit" => product == "gui",
        "symphonia-codec-aac" | "symphonia-format-riff" => true,
        _ => return Err(format!("missing target/product policy for patch {name}").into()),
    })
}

// Each maintained override must link to distinct issue records in this project.
fn validate_issues(patch: &toml::Value) -> Result<()> {
    let name = patch
        .get("name")
        .and_then(toml::Value::as_str)
        .unwrap_or("<unnamed>");
    let issues = patch
        .get("issues")
        .and_then(toml::Value::as_array)
        .filter(|issues| !issues.is_empty())
        .ok_or_else(|| format!("patch {name} requires a nonempty issues array"))?;
    if patch.get("issue").is_some() {
        return Err(format!("patch {name} must use issues, not issue").into());
    }
    let mut numbers = std::collections::BTreeSet::new();
    for issue in issues {
        let number = issue
            .as_str()
            .and_then(|url| url.strip_prefix("https://github.com/resoltico/AuditoryLab/issues/"))
            .filter(|number| {
                !number.starts_with('0') && number.bytes().all(|digit| digit.is_ascii_digit())
            })
            .and_then(|number| number.parse::<u64>().ok())
            .ok_or_else(|| {
                format!("patch {name} has an invalid AuditoryLab GitHub issue URL: {issue}")
            })?;
        if !numbers.insert(number) {
            return Err(format!("patch {name} lists issue #{number} more than once").into());
        }
    }
    Ok(())
}

fn validate_patch_inventory(patches: &[toml::Value], overrides: &toml::Table) -> Result<()> {
    let mut names = std::collections::BTreeSet::new();
    for patch in patches {
        validate_issues(patch)?;
        let name = patch
            .get("name")
            .and_then(toml::Value::as_str)
            .ok_or("patch name missing")?;
        if !names.insert(name) {
            return Err(format!("duplicate vendor record for {name}").into());
        }
    }
    let declared = overrides.keys().map(String::as_str).collect();
    if names.is_empty() || names != declared {
        return Err("vendor records must match Cargo.toml's crates.io patch inventory".into());
    }
    Ok(())
}

pub(crate) fn verify() -> Result<()> {
    let record: toml::Table = toml::from_str(&fs::read_to_string("third_party/patches.toml")?)?;
    let patches = record
        .get("patch")
        .and_then(toml::Value::as_array)
        .ok_or("patch records missing")?;
    let manifest: toml::Value = toml::from_str(&fs::read_to_string("Cargo.toml")?)?;
    let overrides = manifest
        .get("patch")
        .and_then(|patches| patches.get("crates-io"))
        .and_then(toml::Value::as_table)
        .ok_or("crates.io patch declarations missing")?;
    validate_patch_inventory(patches, overrides)?;
    fs::create_dir_all("target/tmp")?;
    fs::create_dir_all("target/vendor-review")?;
    let scratch = tempfile::tempdir_in("target/tmp")?;
    let meta = crate::metadata(None)?;
    for patch in patches {
        let field = |key| {
            patch
                .get(key)
                .and_then(toml::Value::as_str)
                .ok_or("invalid patch record")
        };
        let name = field("name")?;
        let version = field("version")?;
        let archive = Path::new("target/vendor-review").join(format!("{name}-{version}.crate"));
        if !archive.exists() {
            run(Command::new("curl")
                .args(["--fail", "--location", "--retry", "3", "--output"])
                .arg(&archive)
                .arg(field("url")?))?;
        }
        let bytes = fs::read(&archive)?;
        digest(&bytes, field("sha256")?)?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
        for entry in tar.entries()? {
            let mut entry = entry?;
            if !entry.header().entry_type().is_file() && !entry.header().entry_type().is_dir() {
                return Err("nonregular upstream archive member".into());
            }
            if !entry.unpack_in(scratch.path())? {
                return Err("unsafe upstream archive path".into());
            }
        }
        let upstream = scratch.path().join(format!("{name}-{version}"));
        let diff =
            fs::canonicalize(Path::new("third_party/patches").join(format!("{name}.patch")))?;
        run(Command::new("git")
            .current_dir(&upstream)
            .args(["apply", "--check"])
            .arg(&diff))?;
        run(Command::new("git")
            .current_dir(&upstream)
            .arg("apply")
            .arg(&diff))?;
        let vendor = fs::canonicalize(Path::new("third_party").join(name))?;
        same_tree(&upstream, &vendor)?;
        let packages = meta["packages"]
            .as_array()
            .ok_or("metadata packages missing")?;
        let matches: Vec<_> = packages.iter().filter(|p| p["name"] == name).collect();
        if matches.len() != 1 || !resolved_source(matches[0], version, &vendor) {
            return Err(format!("wrong resolved Cargo source for {name}").into());
        }
        println!(
            "Verified {name} {version}: archive, exact reviewed patch, source tree and Cargo source"
        );
    }
    verify_product_resolution(patches)
}

fn verify_product_resolution(patches: &[toml::Value]) -> Result<()> {
    for (target, _) in crate::targets::TARGETS {
        for (product, _) in crate::targets::PRODUCTS {
            let package = format!("auditorylab-{product}");
            let tree = String::from_utf8(capture(Command::new("cargo").args([
                "tree",
                "--locked",
                "-p",
                &package,
                "--target",
                target,
                "-e",
                "normal,build",
                "--prefix",
                "none",
                "--format",
                "{p}",
            ]))?)?;
            for patch in patches {
                let name = patch["name"].as_str().ok_or("patch name missing")?;
                let vendor = fs::canonicalize(Path::new("third_party").join(name))?;
                let lines = tree
                    .lines()
                    .filter(|line| line.starts_with(&format!("{name} v")))
                    .collect::<Vec<_>>();
                let present = !lines.is_empty();
                if present != expected_in_product(name, product, target)? {
                    return Err(format!(
                        "{package} {target}: unexpected patch reachability for {name}"
                    )
                    .into());
                }
                for line in lines {
                    if !line.contains(vendor.to_str().ok_or("vendor path not UTF8")?) {
                        return Err(format!("{package} {target}: patch bypassed: {line}").into());
                    }
                }
            }
            println!("Verified resolved graph {package} {target}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patches_require_distinct_project_issue_urls() {
        const PROJECT: &str = "https://github.com/resoltico/AuditoryLab/issues/";
        let check = |fields: &str| {
            let patch = toml::from_str(&format!("name = 'winit'\n{fields}")).unwrap();
            validate_issues(&patch)
        };
        let valid = format!("issues = ['{PROJECT}42', '{PROJECT}43']");
        check(&valid).unwrap();
        for fields in ["", "issues = []", &format!("issue = '{PROJECT}42'")] {
            assert!(
                check(fields)
                    .unwrap_err()
                    .to_string()
                    .contains("nonempty issues array")
            );
        }
        assert!(check(&format!("{valid}\nissue = '{PROJECT}42'")).is_err());
        assert!(
            check(&format!("issues = ['{PROJECT}42', '{PROJECT}42']"))
                .unwrap_err()
                .to_string()
                .contains("#42 more than once")
        );
        for invalid in [
            "https://github.com/rust-windowing/winit/issues/4256",
            "https://github.com/resoltico/AuditoryLab/pull/42",
            "https://github.com/resoltico/AuditoryLab/issues/0",
            "https://github.com/resoltico/AuditoryLab/issues/42?redirect=1",
        ] {
            assert!(
                check(&format!("issues = ['{PROJECT}42', '{invalid}']"))
                    .unwrap_err()
                    .to_string()
                    .contains("invalid AuditoryLab GitHub issue URL")
            );
        }
    }
    #[test]
    fn every_cargo_override_requires_one_reviewed_record() {
        let overrides: toml::Table =
            toml::from_str("winit = { path = 'third_party/winit' }").unwrap();
        let patch: toml::Value = toml::from_str(
            "name = 'winit'\nissues = ['https://github.com/resoltico/AuditoryLab/issues/42']",
        )
        .unwrap();
        validate_patch_inventory(std::slice::from_ref(&patch), &overrides).unwrap();
        assert!(validate_patch_inventory(&[], &overrides).is_err());
        assert!(validate_patch_inventory(&[patch.clone(), patch], &overrides).is_err());
    }
    #[test]
    fn platform_adapters_reach_only_their_native_gui_products() {
        assert!(expected_in_product("accesskit_windows", "gui", "x86_64-pc-windows-msvc").unwrap());
        assert!(
            expected_in_product("accesskit_windows", "gui", "aarch64-pc-windows-msvc").unwrap()
        );
        assert!(
            !expected_in_product("accesskit_windows", "cli", "x86_64-pc-windows-msvc").unwrap()
        );
        assert!(!expected_in_product("accesskit_windows", "gui", "aarch64-apple-darwin").unwrap());
        assert!(
            !expected_in_product("accesskit_windows", "gui", "x86_64-unknown-linux-gnu").unwrap()
        );
        assert!(
            expected_in_product("symphonia-codec-aac", "cli", "aarch64-pc-windows-msvc").unwrap()
        );
        assert!(expected_in_product("unknown", "gui", "x86_64-pc-windows-msvc").is_err());
    }
    #[test]
    fn registry_or_other_checkout_cannot_replace_the_reviewed_source() {
        let mut package = serde_json::json!({"version":"1.0.0", "source":null,
            "manifest_path":"vendor/Car\
            go.toml"});
        assert!(resolved_source(&package, "1.0.0", Path::new("vendor")));
        package["source"] = "registry+https://github.com/rust-lang/crates.io-index".into();
        assert!(!resolved_source(&package, "1.0.0", Path::new("vendor")));
        package["source"] = serde_json::Value::Null;
        package["manifest_path"] = "other/Cargo.toml".into();
        assert!(!resolved_source(&package, "1.0.0", Path::new("vendor")));
    }
    #[test]
    fn incorrect_archive_and_unexpected_or_missing_source_fail_closed() {
        let original = "0682c5f2076f099c34cfdd15a9e063849ed437a49677e6fcc5b4198c76575be5";
        digest(b"original", original).unwrap();
        assert!(digest(b"changed", original).is_err());
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fs::write(a.path().join("patch.rs"), "reviewed").unwrap();
        assert!(same_tree(a.path(), b.path()).is_err());
        fs::write(b.path().join("patch.rs"), "reviewed").unwrap();
        same_tree(a.path(), b.path()).unwrap();
        fs::write(b.path().join("unexpected.rs"), "unreviewed").unwrap();
        assert!(same_tree(a.path(), b.path()).is_err());
    }
}
