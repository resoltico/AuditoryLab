//! Build, license and package Auditory Lab downloads.
mod archive;
mod fonts;
mod macos;
mod notices;
mod package;
mod pe_icon;
mod source;
mod style;
mod targets;
mod vendor;
use serde_json::Value;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use targets::platform;
const LEGAL_FILES: [&str; 7] = [
    "LICENSE",
    "README.txt",
    "THIRD-PARTY-NOTICES.txt",
    "COPYRIGHT-library.html",
    "SOURCE.txt",
    "PROJECT-NOTICE.md",
    "LICENSE-COMMERCIAL.md",
];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn run(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{command:?} exited with {status}").into());
    }
    Ok(())
}
fn capture(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "{command:?} exited with {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(output.stdout)
}
fn metadata(target: Option<&str>) -> Result<Value> {
    let mut command = Command::new("cargo");
    command.args(["metadata", "--locked", "--format-version", "1"]);
    if let Some(target) = target {
        command.args(["--filter-platform", target]);
    }
    Ok(serde_json::from_slice(&capture(&mut command)?)?)
}
fn native_bundle_version(version: &str) -> Result<u32> {
    let parts = version
        .split('.')
        .map(|part| {
            if part.is_empty()
                || part.len() > 1 && part.starts_with('0')
                || !part.bytes().all(|b| b.is_ascii_digit())
            {
                return Err("native packaging requires X.Y.Z without suffixes".into());
            }
            part.parse::<u32>().map_err(Into::into)
        })
        .collect::<Result<Vec<_>>>()?;
    let [major, minor, patch] = parts.as_slice() else {
        return Err("native packaging requires X.Y.Z without suffixes".into());
    };
    if *minor > 99 || *patch > 99 {
        return Err("native packaging requires minor and patch at most 99".into());
    }
    major
        .checked_mul(10000)
        .and_then(|n| n.checked_add(minor * 100))
        .and_then(|n| n.checked_add(*patch))
        .ok_or_else(|| "native bundle version overflow".into())
}
fn version(metadata: &Value) -> Result<&str> {
    metadata["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "auditorylab-app"))
        .and_then(|p| p["version"].as_str())
        .ok_or_else(|| "workspace version missing".into())
}

fn resolved_slint_version(lock: &str) -> Result<String> {
    let lock: toml::Table = toml::from_str(lock)?;
    let packages = lock
        .get("package")
        .and_then(toml::Value::as_array)
        .ok_or("Cargo.lock packages missing")?;
    let mut slint = packages
        .iter()
        .filter(|package| package.get("name").and_then(toml::Value::as_str) == Some("slint"));
    let package = slint
        .next()
        .filter(|_| slint.next().is_none())
        .ok_or("one resolved Slint package is required in Cargo.lock")?;
    package
        .get("version")
        .and_then(toml::Value::as_str)
        .filter(|version| !version.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Slint version missing from Cargo.lock".into())
}

fn rust_version() -> Result<String> {
    let source = fs::read_to_string("rust-toolchain.toml")?;
    source
        .lines()
        .find_map(|l| l.strip_prefix("channel = "))
        .map(|v| v.trim_matches('"').to_owned())
        .ok_or_else(|| "pinned Rust version missing".into())
}
#[expect(
    clippy::unnecessary_debug_formatting,
    reason = "Native diagnostic paths retain escaped, quoted bytes, including non-UTF-8 names"
)]
fn rust_standard_library_copyright() -> Result<Vec<u8>> {
    let compiler = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let actual = String::from_utf8(capture(Command::new(&compiler).arg("--version"))?)?;
    if actual.split_whitespace().nth(1) != Some(rust_version()?.as_str()) {
        return Err(
            "distribution compiler differs from rust-toolchain.toml; use the pinned toolchain"
                .into(),
        );
    }
    let sysroot = String::from_utf8(capture(
        Command::new(compiler).args(["--print", "sysroot"]),
    )?)?;
    let path = Path::new(sysroot.trim()).join("share/doc/rust/COPYRIGHT-library.html");
    let bytes = fs::read(&path).map_err(|error| {
        format!("cannot read Rust standard-library notices at {path:?}: {error}")
    })?;
    if bytes.is_empty() {
        return Err("Rust standard-library copyright file is empty".into());
    }
    Ok(bytes)
}
fn readme(version: &str, gui: bool, target: &str) -> String {
    let os = if target.contains("apple") {
        "macos"
    } else if target.contains("windows") {
        "windows"
    } else {
        "linux"
    };
    let start = if gui {
        let launcher = match os {
            "macos" => "Auditory Lab.app",
            "windows" => "auditorylab-gui.exe",
            _ => "auditorylab-gui",
        };
        format!(
            "Open {launcher}. Start here offers optional orientation and Create a pulsed tone. \
            Browse Library opens the real collection; select a sound and read its summary \
            before Play selected sound or Export WAV…. Nothing starts automatically."
        )
    } else {
        "Run auditorylab --help, then auditorylab list. Use auditorylab describe \
        builtin:ID to read about a sound, and auditorylab recipe builtin:ID \
        --output recipe.toml to edit one."
            .to_owned()
    };
    let needs = match (gui, os) {
        (true, "macos") => {
            "macOS 15 or later. If first launch is blocked, use System Settings > \
            Privacy & Security > Open Anyway after trying to open the app. Apple \
            instructions: https://support.apple.com/en-us/102445"
        }
        (false, "macos") => {
            "macOS 15 or later. If macOS blocks the first run, use System Settings > \
            Privacy & Security > Open Anyway after trying to run auditorylab, then run \
            it again. Apple instructions: https://support.apple.com/en-us/102445"
        }
        (true, "windows") => {
            "Windows 10 or later on x86_64; Windows 11 on ARM64. Desktop drawing \
            needs an OpenGL 2.0 or newer graphics driver."
        }
        (false, "windows") => "Windows 10 or later on x86_64; Windows 11 on ARM64.",
        (true, _) => {
            "Linux with glibc 2.35 or later, ALSA, X11 or Wayland, fontconfig, \
            xkbcommon (including its X11 library on X11), fonts, GLib gsettings for \
            GNOME Wayland text scaling, OpenGL and an xdg-desktop-portal for file \
            dialogs."
        }
        (false, _) => "Linux with glibc 2.35 or later and ALSA.",
    };
    let notes = match (gui, os) {
        (false, _) => {
            "\nInstaller-managed documentation and legal material are kept in \
            .auditorylab-install/legal. Install/update/uninstall guide:\n\
            https://github.com/resoltico/AuditoryLab/blob/main/docs/INSTALL.md\n\
            Use the executable path printed by the installer; archive layout \
            instructions apply to manual extraction.\n"
        }
        (true, "macos") => {
            "\nAll legal materials are also inside the app at Contents/Resources.\n\
            The About window provides Licenses and component notices.\n"
        }
        (true, "windows") => "\nThe About window provides Licenses and component notices.\n",
        (true, _) => {
            "\nThe About window provides Licenses and component notices.\n\n\
            For a desktop launcher, keep the extracted folder and its legal files\n\
            together and add that folder to PATH. Install auditorylab-gui.desktop under\n\
            ~/.local/share/applications/ and merge hicolor/ into \
            ~/.local/share/icons/hicolor/.\nKeep icon names unchanged.\n"
        }
    };
    include_str!("../templates/archive-readme.txt")
        .replace("{version}", version)
        .replace("{product}", if gui { "Desktop" } else { "CLI" })
        .replace("{start}", &start)
        .replace("{platform_needs}", needs)
        .replace(
            "{legal}",
            if gui {
                "Software: AGPL-3.0-only; project-owned artwork uses the same public license.\n\
                See PROJECT-NOTICE.md for license scope and Corresponding Source."
            } else {
                "Software: AGPL-3.0-only; see LICENSE and PROJECT-NOTICE.md."
            },
        )
        .replace("{platform_notes}\n", notes)
}
fn section<'a>(changelog: &'a str, version: &str) -> Result<(&'a str, &'a str)> {
    let marker = format!("## [{version}]");
    let dated = format!("{marker} - ");
    let mut tail = changelog;
    while !tail.is_empty() {
        let (heading, body) = tail.split_once('\n').unwrap_or((tail, ""));
        if heading == marker || heading.starts_with(&dated) {
            let end = if body.starts_with("## ") {
                0
            } else {
                body.find("\n## ").unwrap_or(body.len())
            };
            return Ok((heading, body[..end].trim()));
        }
        tail = body;
    }
    Err("changelog version section missing".into())
}
fn release_notes<'a>(changelog: &'a str, version: &str) -> Result<&'a str> {
    let (heading, body) = section(changelog, version)?;
    let date = heading
        .strip_prefix(&format!("## [{version}] - "))
        .ok_or("release needs a dated changelog section")?;
    let fields: Vec<_> = date.split('-').collect();
    if fields.len() != 3
        || fields[0].len() != 4
        || fields[1].len() != 2
        || fields[2].len() != 2
        || fields
            .iter()
            .any(|field| !field.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("release date must be YYYY-MM-DD".into());
    }
    let year: u32 = fields[0].parse()?;
    let month: usize = fields[1].parse()?;
    let day: u32 = fields[2].parse()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        31,
        28 + u32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if year == 0
        || !(1..=12).contains(&month)
        || day == 0
        || day > days[month - 1]
        || body.is_empty()
    {
        return Err("release needs a valid date and nonempty changelog section".into());
    }
    Ok(body)
}
/// Linux launcher entry. Its file name, `StartupWMClass` and the window's XDG app ID
/// (set from the binary name at startup) agree, so desktops match the window to it.
fn desktop_entry(binary: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Auditory Lab\nComment=Explore and make sounds \
        described in research\nExec={binary}\nIcon=org.resoltico.auditorylab\nTerminal=false\n\
        Categories=Science;\nStartupWMClass={binary}\n"
    )
}
// Cargo metadata merges host/target and workspace feature sets. The selected
// product's selected tree supplies the enabled graph; metadata supplies IDs.
fn product_dependencies(
    metadata: &Value,
    product: &str,
    target: &str,
    edges: &str,
) -> Result<std::collections::BTreeSet<String>> {
    let tree = String::from_utf8(capture(Command::new("cargo").args([
        "tree", "--locked", "--target", target, "-p", product, "--edges", edges, "--prefix",
        "none", "--format", "{p}",
    ]))?)?;
    notices::identities(metadata, &tree)
}
fn generate_about(command: &mut Command) -> Result<Value> {
    // cargo-about requires a file when invoked under PowerShell on Windows.
    let scratch = tempfile::tempdir()?;
    let output = scratch.path().join("about.json");
    capture(command.arg("--output-file").arg(&output))?;
    let data =
        fs::read(&output).map_err(|error| format!("Could not read cargo-about output: {error}"))?;
    serde_json::from_slice(&data)
        .map_err(|error| format!("Invalid cargo-about output: {error}").into())
}

/// Product notices; fonts embedded in `executable` are credited when it is supplied.
fn about(product: &str, target: &str, meta: &Value, executable: Option<&Path>) -> Result<String> {
    let manifest = format!("crates/{product}/Cargo.toml");
    let json = generate_about(Command::new("cargo").args([
        "about",
        "generate",
        "--format",
        "json",
        "--locked",
        "-c",
        "about.toml",
        "-m",
        &manifest,
        "--target",
        target,
    ]))?;
    let dependencies = product_dependencies(
        meta,
        if product == "cli" {
            "auditorylab-cli"
        } else {
            "auditorylab-gui"
        },
        target,
        "normal,build",
    )?;
    let normal = product_dependencies(
        meta,
        if product == "cli" {
            "auditorylab-cli"
        } else {
            "auditorylab-gui"
        },
        target,
        // Procedural macros use normal Cargo edges but run only at compile time.
        "normal,no-proc-macro",
    )?;
    let mut text = notices::assemble(
        &json,
        meta,
        &dependencies,
        &normal,
        &rust_version()?,
        target.contains("windows"),
    )?;
    if let Some(executable) = executable {
        text.push_str(&fonts::notices(&fonts::embedded(&fs::read(executable)?))?);
    }
    if product == "gui" {
        if target.contains("linux") {
            text.push_str(include_str!("../templates/accesskit-unix-notice.txt"));
        }
        let slint_version = resolved_slint_version(&fs::read_to_string("Cargo.lock")?)?;
        // The Taffy crate archive omits its source LICENSE copyright notices.
        text.push_str(include_str!("../templates/taffy-notice.txt"));
        text.push_str(&notices::slint_notice(
            include_str!("../templates/slint-badge-notice.txt"),
            &slint_version,
        )?);
        text.push_str(include_str!(
            "../templates/slint-widget-licenses/CC-BY-ND-4.0.txt"
        ));
        if target.contains("apple") {
            text.push_str(&notices::slint_notice(
                include_str!("../templates/slint-cupertino-notice.txt"),
                &slint_version,
            )?);
            text.push_str(include_str!(
                "../templates/slint-widget-licenses/Apache-2.0.txt"
            ));
        } else if target.contains("windows") || target.contains("linux") {
            text.push_str(&notices::slint_notice(
                include_str!("../templates/slint-fluent-notice.txt"),
                &slint_version,
            )?);
            text.push_str(include_str!("../templates/slint-widget-licenses/MIT.txt"));
        }
    }
    Ok(text)
}
fn version_line(binary: &str, version: &str, revision: Option<&str>) -> Result<String> {
    let source = match revision {
        Some(rev) => {
            if !matches!(rev.len(), 40 | 64) || !rev.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(
                    "AUDITORYLAB_SOURCE_REVISION must be a full 40- or 64-character ASCII \
                    hex commit ID"
                        .into(),
                );
            }
            format!(" ({rev})")
        }
        None => String::new(),
    };
    Ok(format!("{binary} {version}{source}"))
}
#[expect(
    clippy::unnecessary_debug_formatting,
    reason = "Native diagnostic paths retain escaped, quoted bytes, including non-UTF-8 names"
)]
fn smoke(cli: &Path, scratch: &Path) -> Result<()> {
    let listing = String::from_utf8(capture(Command::new(cli).args([
        "list",
        "--collection",
        "builtin",
    ]))?)?;
    for entry in fs::read_dir("crates/core/catalog")? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "toml")
            && !listing.contains(
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("invalid catalog filename")?,
            )
        {
            return Err(format!("catalog ID absent from list: {path:?}").into());
        }
    }
    let path = scratch.join("one-frame.wav");
    for expected_success in [true, false] {
        let existing = b"preserve this existing destination";
        if !expected_success {
            fs::write(&path, existing)?;
        }
        let mut child = Command::new(cli)
            .args(["export", "--stdin", "--sample-rate", "8000", "--output"])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().ok_or("stdin missing")?.write_all(
            b"schema_version=5\n[timing]\nduration_seconds=0.000125\n\
                fade_seconds=0\n[sound]\ncomponent=[]\n\
                [document]\nid='00000000-0000-4000-8000-000000000001'\n",
        )?;
        let output = child.wait_with_output()?;
        if output.status.success() != expected_success {
            return Err(format!(
                "export smoke status {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        let bytes = fs::read(&path)?;
        if expected_success {
            if bytes.len() != 66 || &bytes[..4] != b"RIFF" {
                return Err("one-frame export must be a 66-byte RIFF file".into());
            }
        } else if bytes != existing {
            return Err("no-clobber export modified the existing destination".into());
        }
    }
    fs::remove_file(path)?;
    println!("Smoke checks passed: catalog, one-frame RIFF, no-clobber.");
    Ok(())
}
fn source_notice(version: &str, source: &source::Source) -> String {
    format!(
        "Auditory Lab {version}\nSource revision: {}\nSource commit epoch: {} \
            (Unix UTC seconds)\nMatching Corresponding Source archive: \
            auditorylab-{version}-source.tar.gz\nDownload: \
            https://github.com/resoltico/AuditoryLab/releases/download/v{version}/auditorylab-{version}-source.tar.gz\n\
            CI binaries: download a corresponding-source-attempt-* artifact from the same \
            workflow run as the binary archive and verify this source revision.\n\
            Software uses AGPL-3.0-only; see LICENSE and PROJECT-NOTICE.md. Owner \
            artwork uses the same public license.\nProvide matching \
            Corresponding Source, including modifications and required build/install \
            inputs, when the AGPL requires it. Upstream archives do not cover \
            downstream changes.\n",
        source.revision, source.epoch
    )
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let path = entry?.path();
        let name = path.file_name().ok_or("asset name missing")?;
        if path.is_dir() {
            copy_tree(&path, &destination.join(name))?;
        } else {
            fs::copy(&path, destination.join(name))?;
        }
    }
    Ok(())
}

fn dist(target: &str, out: &Path, icons: Option<&Path>) -> Result<()> {
    let platform = platform(target)?;
    let meta = metadata(Some(target))?;
    let version = version(&meta)?.to_owned();
    let bundle_version = native_bundle_version(&version)?;
    let source = source::Source::resolve()?;
    let rust_copyright = distribution_tools(target, icons, &source)?;
    build_binaries(target, &source)?;
    let target_dir = PathBuf::from(
        meta["target_directory"]
            .as_str()
            .ok_or("target directory missing")?,
    );
    let scratch = target_dir.join("dist-stage");
    if scratch.exists() {
        fs::remove_dir_all(&scratch)?;
    }
    fs::create_dir_all(&scratch)?;
    fs::create_dir_all(out)?;
    let result: Result<()> = (|| {
        let mut executables = Vec::new();
        for (product, binary) in targets::PRODUCTS {
            let folder = scratch.join(format!("{binary}-{version}-{platform}"));
            fs::create_dir_all(&folder)?;
            let exe = if target.contains("windows") {
                format!("{binary}.exe")
            } else {
                binary.into()
            };
            let built = target_dir.join(target).join("dist").join(&exe);
            let destination = folder.join(&exe);
            fs::copy(&built, &destination)?;
            let notice = about(product, target, &meta, Some(&built))?;
            println!("{product} notices: {} bytes", notice.len());
            fs::write(folder.join("THIRD-PARTY-NOTICES.txt"), notice)?;
            fs::write(
                folder.join("README.txt"),
                readme(&version, product == "gui", target),
            )?;
            for name in ["LICENSE", "PROJECT-NOTICE.md", "LICENSE-COMMERCIAL.md"] {
                fs::copy(name, folder.join(name))?;
            }
            fs::write(folder.join("COPYRIGHT-library.html"), &rust_copyright)?;
            fs::write(folder.join("SOURCE.txt"), source_notice(&version, &source))?;
            if product == "gui" && target.contains("apple") {
                macos::bundle(
                    &destination,
                    &folder,
                    &version,
                    bundle_version,
                    icons,
                    &source,
                )?;
                fs::remove_file(&destination)?;
            } else if target.contains("apple") {
                // Both architectures have the same declared ad-hoc signing contract.
                run(Command::new("codesign")
                    .args(["--sign", "-", "--force"])
                    .arg(&destination))?;
            }
            if product == "gui" && target.contains("linux") {
                fs::write(
                    folder.join(format!("{binary}.desktop")),
                    desktop_entry(binary),
                )?;
                copy_tree(
                    Path::new("artwork/auditorylab-icon/assets/linux/hicolor"),
                    &folder.join("hicolor"),
                )?;
            }
            let name = folder
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("archive name missing")?;
            let format = archive::Format::for_product(product == "gui", target);
            let archive_path = out.join(format!("{name}.{}", format.extension()));
            archive::write(&folder, &archive_path, format, source.epoch)?;
            executables.push(package::inspect(
                &archive_path,
                &scratch.join("extracted"),
                target,
                &version,
                bundle_version,
                &rust_copyright,
                &source,
            )?);
            println!("Wrote {}", archive_path.display());
        }
        smoke(&executables[0], &scratch)?;
        Ok(())
    })();
    if let Err(error) = result {
        return Err(format!(
            "{error}\nFailed staging inputs retained at {}",
            scratch.display()
        )
        .into());
    }
    fs::remove_dir_all(&scratch)?;
    Ok(())
}
fn main() -> Result<()> {
    env::set_current_dir(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .ok_or("workspace root missing")?,
    )?;
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-style") if args.len() == 1 => style::check(),
        Some("check-targets") if args.len() == 1 => targets::check(),
        Some("verify-vendor") if args.len() == 1 => vendor::verify(),
        Some("source-archive") if args.len() == 2 => source::archive(Path::new(&args[1])),
        Some("dist") => run_dist(&args),
        Some("compile-icons") if args.len() == 2 => {
            macos::compile_icons(Path::new(&args[1]), &source::Source::resolve()?)
        }
        Some("inspect-package") if args.len() == 3 => {
            let meta = metadata(None)?;
            let _ = package::inspect(
                Path::new(&args[2]),
                Path::new(
                    "target/package-inspection",
                ),
                &args[1],
                version(&meta)?,
                native_bundle_version(version(&meta)?)?,
                &rust_standard_library_copyright()?,
                &source::Source::resolve()?,
            )?;
            Ok(())
        }
        Some("collect-assets") if args.len() == 4 => {
            targets::collect(&args[1], Path::new(&args[2]), Path::new(&args[3]))
        }
        Some("notes") if args.len() == 2 => {
            println!(
                "{}",
                section(
                    &fs::read_to_string(
                        "CHANGELOG.md"
                    )?,
                    &args[1]
                )?
                .1
            );
            Ok(())
        }
        Some("check-release") if args.len() == 2 => {
            let meta = metadata(None)?;
            if version(&meta)? != args[1] {
                return Err("workspace version differs from requested release"
                    .into());
            }
            let text = fs::read_to_string(
                "CHANGELOG.md",
            )?;
            release_notes(&text, &args[1])?;
            rust_standard_library_copyright()?;
            Ok(())
        }
        Some("notices") if (4..=5).contains(&args.len()) => {
            let meta = metadata(Some(&args[2]))?;
            let executable = args.get(4).map(Path::new);
            fs::write(&args[3], about(&args[1], &args[2], &meta, executable)?)?;
            Ok(())
        }
        _ => Err(
            "use cargo xtask check-style, check-targets, verify-vendor, dist --target TARGET [--out DIR] \
            [--icons DIR], compile-icons OUTPUT, inspect-package TARGET ARCHIVE, \
            collect-assets VERSION INPUT OUTPUT, notices PRODUCT TARGET OUTPUT [EXECUTABLE], \
            source-archive OUTPUT, notes VERSION, or check-release VERSION"
                .into(),
        ),
    }
}

fn distribution_tools(
    target: &str,
    icons: Option<&Path>,
    source: &source::Source,
) -> Result<Vec<u8>> {
    if let Some(icons) = icons {
        if !target.contains("apple") {
            return Err("--icons is supported only for macOS distributions".into());
        }
        macos::validate_icons(icons, source)?;
    } else if target.contains("apple") {
        archive::actool()?;
    }
    let rust_copyright = rust_standard_library_copyright()?;
    capture(Command::new("cargo").args(["about", "--version"])).map_err(|error| {
        format!(
            "cargo-about is required for dist; install it with its cli \
            feature (see CONTRIBUTING.md).\n{error}"
        )
    })?;
    Ok(rust_copyright)
}
/// Distribution-only compiler flags for one target, as a Cargo `--config` value.
///
/// Cargo joins this array with `.cargo/config.toml`'s target flags (the Windows static
/// runtime), whereas RUSTFLAGS would replace them. Build-host directories are remapped
/// so executables carry no checkout or Cargo-home paths; when several prefixes match,
/// rustc applies the last, so the more specific Cargo home follows the checkout.
/// Windows executables also get Control Flow Guard checks.
fn dist_rustflags(target: &str, root: &Path, cargo_home: &Path) -> String {
    let mut flags = vec![
        format!("--remap-path-prefix={}=/auditorylab", root.display()),
        format!("--remap-path-prefix={}=/cargo", cargo_home.display()),
    ];
    if target.contains("windows") {
        flags.push("-Ccontrol-flow-guard".into());
    }
    let array = toml::Value::Array(flags.into_iter().map(toml::Value::String).collect());
    format!("target.{target}.rustflags={array}")
}
pub(crate) fn cargo_home() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("CARGO_HOME") {
        return Ok(PathBuf::from(home));
    }
    let user = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .ok_or("cannot locate the Cargo home directory")?;
    Ok(PathBuf::from(user).join(".cargo"))
}
fn build_binaries(target: &str, source: &source::Source) -> Result<()> {
    let mut command = Command::new("cargo");
    command.args([
        "build",
        "--locked",
        "--profile",
        "dist",
        "-p",
        "auditorylab-cli",
        "-p",
        "auditorylab-gui",
        "--target",
        target,
        "--config",
        &dist_rustflags(
            target,
            // Plain absolute paths: Windows canonical forms carry a `\\?\` prefix that
            // compiler source paths do not.
            &std::env::current_dir()?,
            &std::path::absolute(cargo_home()?)?,
        ),
    ]);
    if target.contains("apple") {
        command.env("MACOSX_DEPLOYMENT_TARGET", "15.0");
    }
    command
        .env("AUDITORYLAB_SOURCE_REVISION", &source.revision)
        .env("SOURCE_DATE_EPOCH", source.epoch.to_string());
    run(&mut command)
}

fn run_dist(args: &[String]) -> Result<()> {
    let mut target = None;
    let mut icons = None;
    let mut out = PathBuf::from("target/dist");
    let mut i = 1;
    while i < args.len() {
        let value = args.get(i + 1).ok_or("missing option value")?;
        match args[i].as_str() {
            "--target" => target = Some(value.as_str()),
            "--out" => out = PathBuf::from(value),
            "--icons" => icons = Some(Path::new(value)),
            _ => {
                return Err("use dist --target TARGET [--out DIR] [--icons DIR]".into());
            }
        }
        i += 2;
    }
    dist(target.ok_or("dist requires --target")?, &out, icons)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_installers_retain_the_archive_legal_materials() {
        let shell = include_str!("../../install/install.sh");
        let shell_files = shell
            .lines()
            .find_map(|line| {
                line.strip_prefix("legal_files='")
                    .and_then(|s| s.strip_suffix('\''))
            })
            .expect("literal installer legal files");
        assert_eq!(
            shell_files.split_whitespace().collect::<Vec<_>>(),
            LEGAL_FILES
        );
        let powershell = include_str!("../../install/install.ps1");
        let ps_files = powershell
            .lines()
            .find_map(|line| {
                line.trim()
                    .strip_prefix("LegalFiles = @(")
                    .and_then(|s| s.strip_suffix(')'))
            })
            .expect("literal installer legal files");
        let ps_files = ps_files
            .split(',')
            .map(|s| s.trim().trim_matches('\''))
            .collect::<Vec<_>>();
        assert_eq!(ps_files, LEGAL_FILES);
    }

    #[test]
    fn native_bundle_identity_is_derived_and_rejects_unsupported_versions() {
        for (version, expected) in [
            ("0.7.0", 700),
            ("0.8.0", 800),
            ("1.2.3", 10203),
            ("1.99.99", 19999),
        ] {
            assert_eq!(native_bundle_version(version).unwrap(), expected);
        }
        assert!(native_bundle_version("0.7.0").unwrap() > 4);
        for version in [
            "0.100.0",
            "0.0.100",
            "0.8.0-beta.1",
            "0.8.0+local",
            "0.8",
            "",
            "1.a.0",
            "01.2.3",
            "999999999.0.0",
        ] {
            assert!(native_bundle_version(version).is_err(), "{version}");
        }
    }
    #[test]
    fn archive_names_and_readmes_follow_the_product_and_platform() {
        assert!(platform("universal-apple-darwin").is_err());
        assert_eq!(
            platform("aarch64-pc-windows-msvc").unwrap(),
            "windows-aarch64"
        );
        assert!(platform("unknown").is_err());
        let text = readme("0.4.0", true, "aarch64-unknown-linux-gnu");
        assert!(text.contains("Desktop") && text.contains("xdg-desktop-portal"));
        assert!(text.contains("Install auditorylab-gui.desktop under"));
        assert!(!text.contains("{version}"));
    }
    #[test]
    fn readmes_state_only_their_own_product_terms_and_launch_steps() {
        let cli = readme("0.4.0", false, "aarch64-apple-darwin");
        assert!(
            cli.contains("Software: AGPL-3.0-only; see LICENSE and PROJECT-NOTICE.md."),
            "{cli}"
        );
        assert!(
            !cli.contains("artwork") && !cli.contains("open the app"),
            "{cli}"
        );
        assert!(cli.contains("after trying to run auditorylab"), "{cli}");
        let gui = readme("0.4.0", true, "aarch64-apple-darwin");
        assert!(gui.contains("project-owned artwork uses the same public license"));
        assert!(gui.contains("after trying to open the app"));
        assert!(!gui.contains("{legal}") && !cli.contains("{legal}"));
    }
    #[test]
    fn the_linux_launcher_names_the_window_class_of_its_binary() {
        let entry = desktop_entry("auditorylab-gui");
        for line in [
            "Exec=auditorylab-gui",
            "StartupWMClass=auditorylab-gui",
            "Icon=org.resoltico.auditorylab",
            "Terminal=false",
        ] {
            assert!(entry.lines().any(|actual| actual == line), "{entry}");
        }
    }
    #[test]
    fn dist_flags_remap_host_paths_and_harden_only_windows() {
        let parse = |target| {
            let config = dist_rustflags(
                target,
                Path::new("/work/repo"),
                Path::new("/work/repo/cargo"),
            );
            let value: toml::Table = toml::from_str(&config).unwrap();
            value["target"][target]["rustflags"]
                .as_array()
                .unwrap()
                .iter()
                .map(|flag| flag.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let windows = parse("x86_64-pc-windows-msvc");
        assert_eq!(
            windows,
            [
                "--remap-path-prefix=/work/repo=/auditorylab",
                "--remap-path-prefix=/work/repo/cargo=/cargo",
                "-Ccontrol-flow-guard",
            ]
        );
        assert!(!parse("x86_64-unknown-linux-gnu").contains(&"-Ccontrol-flow-guard".to_owned()));
        let config = dist_rustflags(
            "aarch64-pc-windows-msvc",
            Path::new(r"C:\a\repo"),
            Path::new(r"C:\Users\me\.cargo"),
        );
        let value: toml::Table = toml::from_str(&config).unwrap();
        assert_eq!(
            value["target"]["aarch64-pc-windows-msvc"]["rustflags"][0].as_str(),
            Some(r"--remap-path-prefix=C:\a\repo=/auditorylab")
        );
    }
    #[test]
    fn each_readme_names_only_its_own_platform() {
        let cases = [
            ("aarch64-apple-darwin", true, "Open Auditory Lab.app."),
            ("x86_64-pc-windows-msvc", true, "Open auditorylab-gui.exe."),
            ("x86_64-unknown-linux-gnu", true, "Open auditorylab-gui."),
            ("aarch64-pc-windows-msvc", false, "Run auditorylab --help"),
        ];
        for (target, gui, start) in cases {
            let text = readme("0.4.0", gui, target);
            assert!(text.contains(start), "{target}");
            assert_eq!(text.contains("Start here"), gui, "{target}");
            assert_eq!(
                text.contains("Nothing starts automatically"),
                gui,
                "{target}"
            );
            assert!(!text.contains('{'), "{target}: unreplaced placeholder");
            assert!(text.ends_with(".\n") && !text.ends_with("\n\n"), "{target}");
            let mentions = [
                (
                    "macos",
                    ["macOS", "Auditory Lab.app", "Contents/Resources"].as_slice(),
                ),
                ("windows", ["Windows", ".exe"].as_slice()),
                ("linux", ["Linux", ".desktop", "hicolor"].as_slice()),
            ];
            for (os, words) in mentions {
                if !target.contains(if os == "macos" { "apple" } else { os }) {
                    for word in words {
                        assert!(!text.contains(word), "{target} mentions {word}");
                    }
                }
            }
            assert_eq!(text.contains("About window"), gui, "{target}");
        }
    }

    #[test]
    fn release_checks_reject_malformed_dates_and_version_headings() {
        for date in ["2026-10-19", "2028-02-29", "2000-02-29"] {
            let text = format!("## [0.4.0] - {date}\n\nA change.\n");
            assert_eq!(release_notes(&text, "0.4.0").unwrap(), "A change.");
        }
        for date in [
            "2026-99-99",
            "2026-02-29",
            "2100-02-29",
            "2026-04-31",
            "0000-01-01",
            "2026-1-01",
            "+026-01-01",
            "2026-+1-01",
        ] {
            assert!(release_notes(&format!("## [0.4.0] - {date}\nA change."), "0.4.0").is_err());
        }
        for text in [
            "## [0.4.0]extra - 2026-10-19\nA change.",
            "prefix ## [0.4.0] - 2026-10-19\nA change.",
            "## [0.4.0] - 2026-10-19\n\n## [0.3.0]\nOlder.",
            "## [0.4.0] - 2026-10-19\n## [0.3.0]\nOlder.",
        ] {
            assert!(release_notes(text, "0.4.0").is_err());
        }
    }
    #[test]
    fn changelog_extraction_keeps_only_the_requested_version() {
        let text = "## [Unreleased]\n\n## [1.0] - 2026-10-18\n\nA change.\n\n## [0.9]\nOlder.";
        assert_eq!(section(text, "1.0").unwrap().1, "A change.");
        assert!(section(text, "1.1").is_err());
    }
    #[test]
    fn product_version_comes_from_the_renamed_application_package() {
        let metadata = serde_json::json!({"packages": [
            {"name": "auditorylab-core", "version": "9.0.0"},
            {"name": "auditorylab-app", "version": "1.2.3"}
        ]});
        assert_eq!(super::version(&metadata).unwrap(), "1.2.3");
        let retired_name =
            serde_json::json!({"packages": [{"name": "auditorylab", "version": "1.2.3"}]});
        assert!(super::version(&retired_name).is_err());
    }
}
