# Contributing

Start from a clean checkout with the [source prerequisites](README.md#build-from-source). [rust-toolchain.toml](rust-toolchain.toml) owns the compiler/components; root [Cargo.toml](Cargo.toml) owns product name/copyright/version metadata, and [Cargo.lock](Cargo.lock) pins dependencies. [CI](.github/workflows/ci.yml) owns auxiliary tool versions and shard selection; [native target mapping](.github/native-targets.json) owns runner selection. Packaging owns supported target/platform pairs, checked against that map and deny policy by `cargo xtask check-targets`.

Before submitting, read the [contribution terms](PROJECT-NOTICE.md#contribution-terms).
Confirm your agreement using the checkbox in the pull request template. Contributors keep
their copyright and grant the stated public license and additional commercial licensing rights.

## Merging pull requests

1. Wait for the `required` GitHub Actions check to pass on the pull request. [Required CI rule](https://github.com/resoltico/AuditoryLab/rules/28821187)
2. Use **Squash and merge** to merge the pull request into `main`.
3. Delete the merged branch locally and on GitHub if it still exists there.

## Checks

Keep tool scratch under this checkout’s `target/`:

```sh
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
python3 artwork/onboarding/verify_art.py --scratch target/onboarding-art-qa
cargo fmt --all -- --check
cargo xtask check-style
cargo xtask check-targets
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p auditorylab-core --release --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo deny check
cargo xtask verify-vendor
actionlint
```

The Unix installer qualification harness needs Python 3.8+ for isolated signal and process-group cases. The installed CLI and standalone installers require no Python. The PowerShell harness tests actual runspace cancellation and ordinary failure on the production transaction. Windows registry, ACL and executable behavior require the native Windows harness.

The artwork check needs Python 3.9+ with its standard library; ordinary Rust builds use tracked SVGs without running Python. See the [editable source guide](artwork/onboarding/README.md) for generation and ownership.

The compiler warns about ordinary hygiene locally. Core emits missing-documentation warnings; unsafe-code rules remain denied. CI denies workspace Clippy pedantic findings and documentation warnings without applying a global warning denial to vendored path dependencies.

The desktop build and inline widget probes select Slint edition 1.19. Conditional and repeated children participate in natural layout sizing; decoration overlays use percentage sizes so they follow their fields without defining the fields' intrinsic size. Application controls and selected rows use `ensure-visible`; native About/Quit menus declare `MenuItem.role` and bind `ApplicationCommands` in every window.

Use the CI-pinned cargo-deny, cargo-mutants, cargo-about and actionlint versions. Install `slint-lsp` with `--locked --no-default-features` at the resolved Slint version in Cargo.lock; the style gate rejects a version mismatch. `cargo fmt` checks Rust modules, including newly added modules. `cargo xtask check-style` checks tracked and untracked Slint source and rejects nonempty string literals except import and image paths and direct equality comparison keys. Use the desktop vocabulary inventory for interface wording and runtime bindings for shared presentation. Presentation uses the English integer cardinal rule for complete messages and an ASCII hyphen-minus for negative values. On Windows, point TMP/TEMP to an absolute directory under `target/`. Linux calendar checks need system `tzdata`.

Unit tests exercise owners and private adapters; integration tests use public services and the actual CLI. GUI tests may use Slint’s internal APIs because the workspace pins Slint to an exact version. GUI tests install production callbacks on an offscreen platform with an injected deterministic executor; a separate test uses the real Runner and Slint event proxy to cover completion with no redraw timer and notification coalescing. Startup installs that same wake path. App unit tests assert typed state and causes. Presentation unit and integration suites render through the public app API. Shared behavioral recipes come from core’s dev-only `test-support` feature. Use independent numerical/structural expectations, relevant failures and negative controls. Check discovered/ignored counts and retain useful failure evidence.

The [determinism tests](crates/core/tests/determinism.rs) and [seek tests](crates/core/tests/seek.rs) pin sample bits. Preserve them unless an intended sample-contract change is authorized. Device checks stay ignored by default and use component-free silence. Preserve device, routing, volume and accessibility preferences.

Workspace/Runner tests cover captured inputs, typed responses, real threads, joining, panics and launch failures. A completed result cannot release a still-running task slot. Subprocess fixtures check locking, killed writers and isolated timezone behavior.

## Callback cost check

After other builds/tests finish, run once on the intended source:

```sh
cargo test -p auditorylab-app --profile dist --locked callback_cost -- --ignored --nocapture
```

This opens no device. It warms up 100 callbacks and measures 3,000 per configuration, using distinct carrier/modulation schedules, full target replacements and atomic components and at most 32 lane-equivalents during transitions. Coverage includes source and shared-pair families, rectangular/shaped pulse intent, f32 device conversion, 48/768 kHz, 64/256/1024/4096 frames and none/quantities/waveform monitoring. The median must fit half the buffer period; p99/maximum are reported. Investigate a failure before rerunning or changing its limit.

CI runs this check on Linux x64 and macOS ARM64 in separate required jobs. Use **Re-run job** on the affected job to repeat its measurement on the same commit. GitHub retains successful sibling jobs and reruns the dependent gate. The same targeted retry works for packaging and mutation shards. Artifacts have attempt-specific names, and a retried macOS package job downloads the icon artifact ID from its successful prerequisite.

## Mutation testing

Keep local runs short, scoped to one file, with a timeout and output under `target/`:

```sh
TMPDIR="$PWD/target/tmp" cargo mutants --file crates/core/src/render/synthesis.rs \
  --re 'in am_gain$' --timeout 60 --cargo-arg=--locked --output target/mutations
```

Use `--re` or a bounded shard for the question being investigated. Each selected shard checks its unmutated baseline. Keep Nyquist/pulse-width guards under mutation. Equivalent exclusions use operator/function names with a reason, without line/column numbers. Update CI scopes when code moves; `model/finite.rs` owns finite-value invariants and `model/catalog.rs` owns catalog-name grammar. Lint capping is disabled, so unsafe-code policies still apply to generated mutants. Each worker adds a compiler directory; parallel work needs explicit authorization and a concrete benefit.

## Ownership and implementation

Follow [architecture](docs/architecture.md) and the repository agent instructions. Core owns sound/format invariants. Application services own operations; the workspace owns interactive admission/continuation. Private adapters enforce checks against the actual action state. Frontends translate requests and render `auditorylab-presentation` descriptions. Number-entry grammar belongs to `document::input`; workspace views carry typed data and causes. State changes go through `Workspace::apply(Command)`; presentation produces string-only render bundles over those views. Runtime facet option keys come from the app. Diagnostic/vocabulary reference tables in `docs/formats.md` are checked against their compiled owners. GUI-only chrome stays in the GUI.

Preserve actual-rate validation, callback allocation/free/wait/I/O rules, typed causes, terminal-outcome authority, captured-save baselines and no-clobber publication. Use the existing shared rules and tests when changing affected consumers. [Formats](docs/formats.md) defines compatibility contracts.

Prefer removing unnecessary work over lint suppression. For a necessary numeric conversion, generated boundary or native ABI, put a reasoned `#[expect(...)]` on the narrowest item. Keep native `SAFETY` reasoning next to the operation. Core/application forbid unsafe code; native GUI adapters and generated output have scoped boundaries.

## Review checklist

- What does this frontend change decide? Admission, defaults and validity belong to app/core owners.
- Which owner holds the wording? Use its vocabulary/presentation function; labels are not protocol.
- Does each module have one subject, with private state and explicit typed boundaries?
- Are macro data tables written one entry per line? Formatters do not establish that layout.

## Dependencies and native toolkit

Review graph changes with Cargo.lock. `cargo deny check` covers advisories, source policy, duplicates and licenses. [Dependency integration](third_party/README.md) records archive pins, maintained behavior and qualification. Update source, patch, digest and affected consumer checks together. `cargo xtask verify-vendor` authenticates, applies and compares every source byte and checks target/product resolution.

## Build storage and cleanup

Keep rebuildable/disposable outputs under `target/`, with one build directory per profile. Ordinary profiles share dependency caches. Clean only idle profiles; full `cargo clean` also removes evidence.

Retain small open-failure evidence under `target/evidence/<topic>/` and explicitly requested reports/results/diffs. Discard passing logs, repeated check outputs and package snapshots after required evidence is retained. Inspect earlier/shared outputs and obtain owner approval before deleting them. Keep active builds and requested services intact.

Isolated outputs use a temporary target directory, removed after required outputs are saved. Put TMPDIR under target for subprocesses. Omit `--target-dir` for Cargo-installed tools so their installation intermediates stay temporary. Remove task-created containers/layers; preserve shared pre-existing images.

## Release summaries

[AGENTS.md](AGENTS.md#changelog-rules) owns the changelog rules. Keep `Unreleased` cumulative against the latest published non-prerelease release, and verify that publication through GitHub. Describe implemented compatibility effects and required action. Documentation-only maintenance does not need a changelog entry. The Rust crates are internal and unpublished; their API changes are not release-note material.

## Packaging

Use the [release guide](docs/releasing.md) for native toolchains, icon resources, identity, archives and extracted-package checks. Execute checks on the matching OS/CPU and use silent recipes for hardware checks. Before release, complete the [AppKit operator check](crates/gui/native/README.md#macos-appkit-qualification) on the source-bound macOS app in an authorized isolated session. Versioning, tagging, publication and upstream submission require the owner’s authorization. [LICENSE](LICENSE) and the [artwork guide](artwork/README.md) define distribution terms.

## CLI installer verification

Published installer Help links identify the full source commit stamped before
checksums are generated; source installers link to `main`. For local archive
qualification, `install/prepare-test-release.py DIRECTORY` stages source Help;
add `--revision FULL_COMMIT` only for archives built from that committed source.
The release workflow supplies its checked-out commit automatically. Staging
refuses existing installer/checksum files. Run the packaging and parity tests
with `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s install -p '*_test.py'`.
The same-directory, hard-link and symlink refusals are separate tests. On Windows,
the symlink fixture skips only if creating the link fails with WinError 1314.

The self-contained scripts in [install/](install/) share the reviewed
[PDFConcat](https://github.com/resoltico/pdfconcat/tree/main/install) engine with
EML Attachment Remover and HTMLCut. Only the bounded literal product settings differ.
`install/engine-source.txt` pins the canonical PDFConcat commit; end users do not
fetch code from either other repository at runtime. When changing behavior,
review and commit it in PDFConcat, synchronize all consumer engines while
preserving product settings, update their full commit pins, and qualify all four.
Keep archive layouts, architecture names and legal-material lists product-specific.

```sh
python3 install/check-sync.py /absolute/path/to/PDFConcat
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s install -p '*_test.py'
shellcheck install/*.sh
```

Omit the checkout argument to verify against the pinned HTTPS source. After
building a fresh native distribution with the [release instructions](docs/releasing.md),
stage checksum-bound installer copies beside its archives and exercise them:

```sh
python3 install/prepare-test-release.py target/dist
bash install/install_test.sh "$PWD/target/dist"
```

On Windows use `python install/prepare-test-release.py target/dist`, followed by
`./install/install_test.ps1 -Dist "$PWD/target/dist"` in PowerShell. Start with a
fresh output directory: staging refuses to overwrite installers or hashes.
The harnesses use isolated homes/directories and registry fixtures, qualify the
staged installer bytes against the manifest before execution, and test actual
CLI publication without opening an audio device. macOS and Linux exercise shell
startup ownership. Record the explicit skip for shell-resolution checks when
zsh or fish is unavailable. A full Unix harness run must reach the
`All installer checks passed.` marker and exit zero. The internal
`--verify-primary` mode checks the staged installer and native archive before
running the extracted CLI's version command. The rest of the install, update
and uninstall suite requires the full run.

Native packaging CI runs the matching suite, including PowerShell 5.1 and 7
on Windows. A translated-shell run on Apple Silicon exercises Bash translation
and selects the Arm64 archive. Qualifying the Intel macOS archive requires a
matching Intel runner. The release workflow also qualifies the exact prepared
asset set before publication.
