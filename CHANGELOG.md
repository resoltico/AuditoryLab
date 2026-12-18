# Changelog

## [Unreleased]

### Contributors

- Verify shared installer harnesses against the existing source pin. Native Windows tests require a live prior executable during an update.
- Smoke-test the published installers by release tag on Linux and Windows.

## [0.16.0] - 2026-12-18

### Action required

- Prefix DOI-shaped or URL-shaped local study keys with `key:`. Correct malformed DOI or resolver URL selectors. [Recipe format](docs/formats.md#dates-evidence-and-ancestry)
- Remove control characters from DOI fields. Recipes containing them are refused. [Recipe schema](docs/formats.md#recipe-schema)
- Refresh cached Study group IDs. Equivalent DOI spellings share a canonical ID, and DOI-less groups use recipe-local IDs. [Output format](docs/formats.md#cli-json-output)

### Changes

- Install and uninstall report the target, planned PATH edits and any backup before activation or removal. [Installation](docs/INSTALL.md)
- Warn when a Windows machine PATH copy can take precedence in a fresh session. [Troubleshooting](docs/INSTALL.md#troubleshooting)
- Desktop builds use updated AccessKit adapters on macOS and Linux and updated Windows system bindings.
- Reduce live synthesis work during pulse rendering and target transitions.

### Fixed

- On Windows, report that the archive SHA-256 matches its checksum entry. On all platforms, name the checksum file when verification fails. [Installation](docs/INSTALL.md)
- Keep Study headings stable when DOI labels disagree, identify the owning recipe for DOI-less sources, and distinguish matching captions even when their Unicode spellings differ.
- Keep keyboard focus and selection on the Library row you chose when the same recipe appears in several groups.
- Announce Library group headings and storage diagnostics as text without opening Recipe Details.
- Move keyboard focus into compact Recipe Details and restore it to the selected Library row on return.
- Focus Filters when Close open file, Trash, Restore, or Purge removes the last result from the focused compact Details pane.
- Retry Windows uninstall after a failure removing the ownership receipt. [Uninstall](docs/INSTALL.md#uninstall)
- Treat Unix PATH aliases of the installed file as the same copy. [Troubleshooting](docs/INSTALL.md#troubleshooting)
- Preserve duplicate Unix startup entries and restore an installer-added separator when the original bytes still match. [Uninstall](docs/INSTALL.md#uninstall)
- Detect the native macOS processor when PATH omits `/usr/sbin`.
- Ignore inherited release pins during offline uninstall on macOS and Linux. [Uninstall](docs/INSTALL.md#uninstall)
- Fit the restored Windows startup and Details windows within the monitor work area. [Desktop](docs/desktop.md)
- Show Sound notes separately from current research and keep Recipe details available for every selected recipe. [Library](docs/desktop.md#browse-the-library)
- Open primary, ancestor and further references directly from Recipe Details using the keyboard or pointer. [Library](docs/desktop.md#browse-the-library)
- Keep number signs, question marks and backslashes in DOI-only identifiers when building reference links.
- Preserve Unicode and literal or percent-encoded dot segments in DOI-only links, and show immediate desktop reference-opening failures in the initiating pane.
- Preserve query and fragment text in pasted DOI resolver links and match study filters by DOI path. [Recipe format](docs/formats.md#dates-evidence-and-ancestry)
- Protect DOI paths in imported links and accept protected resolver links in study filters.
- Keep copy attribution neutral and show reference-condition research even when a recipe omits its description.
- Separate managed library membership from the audio description in CLI text output.

### Contributors

- Rerun callback benchmarks independently and reuse qualified artifacts from successful jobs in the same CI run. [Checks](CONTRIBUTING.md#callback-cost-check)
- Generate native Windows release notices from PowerShell 5.1 and 7. [Packaging](docs/releasing.md)
- Run installer same-directory, hard-link and symlink checks independently. Windows reports when symlink creation requires an unavailable privilege.

## [0.15.0] - 2026-12-07

- `analyze --start` and `--seconds` require values when supplied. Omit an option to use its default.
- Re-analyze recordings with unexpected pulsing. Analysis since v0.11.0 could report false rates, including Gamma, for steady tone pairs at standard sample rates.
- Recording analysis suppresses additional false reports near source Nyquist and the 100 Hz carrier split, while retaining resolvable modulation on separated carriers.
- `analyze --format json-with-coverage` adds per-band window counts. Ordinary JSON keeps its field set. `complete` means the job finished, even when some windows are unresolved.
- Recording reports identify narrowed or unresolved carrier-band coverage. Sustained recordings can take longer to analyze, especially at high sample rates.
- Cancelling recording analysis can now stop between inverse transforms, including during high-rate recordings.
- The README quick install leaves no installer script after success. Windows reports the temporary script path on installer failure so you can retry. [Install guide](docs/INSTALL.md#install)
- On Windows, the installer warns when a different executable wins on PATH and gives the full path to the installed copy. [Install guide](docs/INSTALL.md#troubleshooting)
- URL handling uses a dependency fix for origin calculation. [Advisory](https://rustsec.org/advisories/RUSTSEC-2026-0592.html)
- ZIP packaging picks up dependency fixes. The pinned Rust compiler and cargo-deny include upstream fixes.
- Desktop recording analysis shows each low-tone result once, with outlined empty bars and separate listener-specific interpretation.
- The desktop Recordings view gives one opening prompt when no recording is open.
- Recording reports label the mono spectrum and distinguish undefined energy shares from zero. Level summaries omit stereo comparisons for mono and remove units from undefined values.
- Stereo recording spectra use a solid left trace and a wider dashed right trace so both are identifiable where they overlap.
- Output monitor time labels appear only while a waveform capture is available.
- The desktop Edit menu offers Redo for changes in text fields.
- Desktop uses Slint 1.19.1. Tabbing into Sound notes leaves existing text unselected, and parts of aligned text no longer draw one pixel off.

## [0.14.0] - 2026-11-16

- Receipts with a different managed-file inventory are refused; uninstall with their matching installer or choose a fresh directory. No receipt conversion is performed.
- Conditional and repeated desktop content participates in natural layout sizing, including wrapped text, through Slint edition 1.19.
- Desktop uses Slint 1.19.0 and AccessKit Unix 0.24.1/Windows 0.35.2; native font-family selection, caret scrolling and application menus use current toolkit APIs.
- Installer refusals explain replacement or removal, offer quoted recovery commands, and link directly to matching Help; existing-file backups and ownership safeguards remain.

## [0.13.0] - 2026-11-15

- Software, documentation and project-owned artwork use AGPL-3.0-only, replacing MPL-2.0 software and proprietary artwork terms; third-party terms remain separate.
- Contributions retain copyright, use AGPL-3.0-only and also grant the owner commercial licensing rights; separate commercial terms are not currently offered.
- Unix uninstall and rollback protect startup files during failed or interrupted rewrites; unsafe restoration retains private complete recovery images and blocks retry pending review.
- CLI installers add explicit backed-up unmanaged replacement, missing-payload repair and precise ownership/recovery errors; backups remain outside shared bin directories.
- CLI installers preserve prior files and bounded PATH effects on handled interruption; incomplete restoration retains evidence. Windows PATH value kinds are preserved.
- Downloads include project licensing notices and matching source archives with locked dependencies; redistributors must provide Corresponding Source for their changes.
- Desktop notices select Slint's GPLv3 option and retain separate attribution and licenses for embedded third-party branding graphics.
- Builds use Rust 1.100.0 and zip 9.6.0; the macOS icon producer uses Xcode 26.6 while native macOS 15 builds retain Xcode 26.3.

## [0.12.0] - 2026-11-10

- CLI JSON now uses schema 4 with operation-specific fields; consumers must update. Inspection validity, partial inventories and publication states remain distinct.
- Recording analysis starts at zero by default; `--start` and the desktop start field select an absolute offset. Explicit lengths are 2–3600 s, with bounded cooperative work.
- Recording analysis streams one admitted file without a full-file counting pass, reports unknown source duration honestly and retains actual window resolution at early EOF.
- Invalid CLI inspections emit a complete report on stdout and retain a failing exit status, including every component diagnostic and available lane fact.
- Save checks its captured destination: external-file edits work without User Library setup, while managed writes explain missing explicit-root setup.
- Save sound supports Command-S on macOS and Ctrl-S on Windows/Linux through the existing validation and native menu action.
- Pair pattern diagrams label shared modulation once for both tones, retaining carrier facts without a false steady-secondary row.
- Human recording reports use one absolute interval block and a bounded candidate overview; complete comparisons and machine results remain available.
- Transport feedback removes identical visible blockers and names completed library mutations; empty Library and Recordings views give context-specific guidance.
- Windows accessibility selection arrays and related properties preserve their declared native provider interfaces and COM reference ownership.
- Component diagnostics retain every independent failure and valid lane fact, including pair arithmetic failures; invalid mixes remain unplayable.
- Copies retain full ancestry up to the existing 65,536-byte portable limit, including the final title, identity and attribution; the 16-generation ceiling is removed.
- Source HTTP(S) URLs require a valid authority and reject whitespace or controls while preserving valid authored text.
- Workspace action availability follows current admission policy; poisoned audio preparation retains its task slot until the worker joins.
- Input failures retain read context; library root creation, staging and cleanup I/O failures retain write context and their actual operation details.
- Confirmed publications survive terminal reporting failures; library initialization reports recovery and durability notices.
- Recording energy bars distinguish undefined silence from zero energy; changing Device check answers reinterprets retained findings without re-analysis.
- Catalog construction and captured WAV export preserve typed content through internal processing, with destination and publication safeguards retained.
- Add user-local CLI installers for macOS, Linux and Windows, with verified downloads, native checks, retained legal material and ownership-aware update/uninstall.
- CLI installers share the pinned PDFConcat/EML engine, support custom directories and PATH control, and leave recipes, recordings and the desktop app untouched.
- Contributor checks use formatters without a physical line-width gate; CI separates state checks, native tests, mutations and source-bound packaging.
- Native graphical qualification checks actual OS providers, input and dialogs; missing sessions or production GL capabilities fail instead of skipping.
- Update bundled dependencies, including thread-safety fixes in triple_buffer, overflow safety in fixedbitset and native file-dialog fixes.
- Slint build tools no longer resolve the unmaintained pin-utils crate; the patched executor uses Rust's standard pinning macro.

## [0.11.1] - 2026-11-04

- Recording analysis leaves slow rates unresolved when the window cannot separate them from DC; text and JSON state the lowest resolved rate.
- RF64 and BW64 recordings, including large WAV exports, now decode through a bounded streaming container reader.
- Starting desktop recording analysis immediately exposes progress and Cancel; Device check answers expose their selected state to accessibility clients.
- Invalid Library dates identify the field and calendar or midnight error beside Apply filters, retaining the previous query until correction.
- Recording analysis detects resolved 0.5 Hz and 100 Hz envelope-range boundaries; tone and envelope range checks now use interpolated frequencies with a narrow boundary allowance.
- Recording summaries explain beating, harmonics and modulation patterns for both channels, including additional band-specific findings and the limits of inferred intent.
- Update bundled dependencies and release tooling, including a ring-buffer memory-safety fix and replacements for yanked packages.

## [0.11.0] - 2026-11-04

- `analyze FILE` now decodes and measures audio; files that previously returned identity alone can fail. Opus, HE-AAC/SBR and 32-bit FLAC need conversion to WAV or FLAC.
- Recordings shows tones, channel differences, pulsing, low-tone energy and stereo levels, with native charts, cancellable analysis and a window-length field.
- CLI `--seconds N` selects analysis length; schema-3 JSON adds `recording.analysis` and the `caf` container key. Reports state the actual window, resolution, codec loss and measurement limits.
- Recording reports compare low-frequency energy with completed Device check answers; failed or cancelled re-analysis keeps the previous complete findings.

## [0.10.0] - 2026-11-03

- Device check: a new desktop tab and `auditorylab device-check` play left, right and low test tones and explain what your answers mean for binaural pairs and low tones.
- Recordings: a new desktop tab and `auditorylab analyze FILE` identify an audio file's container format and size from its first bytes; audio is not decoded or measured.
- CLI JSON adds the `analyze_recording` operation and `recording` object; new keys are listed in [formats](https://github.com/resoltico/AuditoryLab/blob/v0.10.0/docs/formats.md).
- The bundled `pulldown-cmark` Markdown parser is updated to 0.13.6 for RUSTSEC-2026-0433.
- Desktop workspace tabs wrap their labels onto two lines when a narrow window with large text cannot fit them on one.

## [0.9.2] - 2026-11-02

- Linux: reinstall `auditorylab-gui.desktop` from the archive; its new `StartupWMClass`, with the window's app ID, lets Wayland and X11 docks show Auditory Lab's own icon.
- Windows: confirmation dialogs show their real buttons, such as Save, Discard and Cancel, instead of Yes, No and Cancel, in the current Windows style.
- Windows executables declare Windows 10/11 support and long-path awareness and are built with Control Flow Guard.
- macOS: on Macs with two graphics processors, the desktop app stays on the power-saving integrated GPU.
- Linux desktop notices credit the Cantarell font that Wayland window decorations embed, under its SIL Open Font License.
- Notices list where each MPL-2.0 component's source code is published and no longer list Auditory Lab's own crates.
- Executables no longer contain the build machine's file paths; CLI READMEs describe only the CLI's terms and first run.

## [0.9.1] - 2026-11-02

- About, CLI help, Start here and download READMEs state that Auditory Lab is not a medical device and that cited researchers and publishers do not endorse it.
- Built-in recipes label each study by author and year, such as Ioannou et al. 2015; study groups in the Library and `list` show that label beside the DOI.
- Binaural-beat recipes name and cite the 2023 systematic review behind their caution; `describe` lists further sources by label with a link.
- `list --group-by` text output shows each group's heading and sound count before its rows; group headings say "1 unique sound" in the singular.

## [0.9.0] - 2026-11-01

- Recipe schema 5 replaces schema 4. Recreate old recipes with `new KIND` or updated built-ins; unsupported files remain intact and reported.
- Update method filters to `pulse_train`, `pulsed` and `sinusoidal`; JSON schema 3/classifier 3 reports source and shared modulation independently.
- AM and mixtures containing pairs can change sample bits under component sum-then-modulate order; see [waveforms](https://github.com/resoltico/AuditoryLab/blob/v0.9.0/docs/recipes.md#waveforms).
- Tone and AM sine use a portable quarter-cycle series, not libm; sample bits differ by about one unit ([waveforms](https://github.com/resoltico/AuditoryLab/blob/v0.9.0/docs/recipes.md#waveforms)).
- Exported WAV and recipe files get ordinary permissions instead of owner-only; a replaced external recipe keeps its permissions.
- Start here explains Library, six sound constructions and rhythm ranges with native light/dark diagrams, visible details and direct research references.
- Sound lessons show compiled carrier/rhythm facts, fitted stereo waveforms and source/modulation timing without opening a device.
- Lessons show all six constructions as choices, draw differing left/right channels in one plot and caption plots in plain words; band names select the rhythm.
- Open the selected example in Workbench through Save/Discard/Cancel, with title focus after success; New sound starts empty and silent.
- Reading retains session choices, drafts and tasks; choose Library or Workbench to Play, Save or Export. Stop and Cancel remain available in notice details.
- Fresh profiles open orientation; recording entry to work makes later launches start in Library. Preference errors preserve existing files and expose full recovery details.
- Desktop sections are always open: Library details show waveform, study, classification, export and dates; Workbench shows every component option and setting.
- Workbench puts the title, Save and New sound together and offers every component kind as a visible button instead of the Add component menu.
- Buttons share one height that follows text size; **Monitor** and **Audio details…** moved into the player row, which shows task outcomes beside Play.
- Library rows are two lines with duration beside the title; rhythm counts align, rail and list share one selection style, and the splitter is a hairline.
- Library options… is gone: Open recipe… joins the toolbar, storage tools follow the results, and applied filters show above the results with Clear all filters.
- The player shows why Play is unavailable; the preference notice is a centred, plainly worded popup.
- Editable onboarding SVGs add transparent light/dark variants and original drawing inputs under [artwork terms](https://github.com/resoltico/AuditoryLab/blob/v0.9.0/LICENSE); tools use MPL-2.0.
- Create tone, pulse-train, pair or pulsed-tone (isochronic) templates in the desktop Workbench or `auditorylab new KIND`; `--output` never overwrites.
- Pairs support shared sinusoidal or shaped pulsed modulation, with atomic component transitions within one 16-generator-lane budget.
- Pulse widths retain duration or duty intent; raised-cosine edges and calculated previews show requested and sample-quantized timing.
- Finite duration/overall fades govern Library playback and export independently of live audition and its 30 ms transitions.
- Routing names digital channels; intended separate-ear delivery is not verified. Small pair differences survive rounded carrier displays.
- Workbench patterns refresh after edits with the monitor closed.
- Add-component buttons and setting menus accept clicks while audio plays; live output no longer rebuilds the Workbench on every redraw.
- Library playback offers **Stop current & play recipe** beside Stop audio; opening Library rescans storage, and its status uses plain words without internal codes.
- Saving into a configured folder that was never initialized names the missing setup (`library.not_initialized`) instead of an I/O failure.
- Adding a component whose default carrier is already used starts at the next free interval step; voice-budget reasons show under the Add buttons.
- The player row keeps its listening advice readable beside a long sound summary instead of growing several lines tall.
- CLI messages no longer wrap when piped and never split paths or selectors; unknown recipe values list the accepted ones instead of an internal code.
- On macOS and Linux, WAV export refuses a file larger than the destination's free space before writing (`file.insufficient_space`, exit 1).
- Library operations wait up to 2 seconds for another to finish before reporting busy; `library trash`, `restore` and `rename` name what they did.
- Pulse errors name the window, period or rate bound in milliseconds and hertz instead of internal frame limits.
- `describe` states each research fact once (studied for, summary, measured, study, adaptation, citation, link); `inspect` text shows technical facts only.
- `list` rows and desktop Library rows show what each sound's study was about; built-in CLI rows show dates only while sorting by a date.
- CLI help describes every command and option in plain language; `export --output` and other options gained help.
- `export` checks the destination before announcing the file and now states its size, such as 15.4 MB.
- Desktop wording is plainer: **Waveform pattern**, **Query details…**, **Not playing**, **Applied rhythm**, **Peak level**, named band definitions and silent-draft hints.
- Desktop save confirmations name the saved sound; Filters label study role and rhythm analysis plainly and show the timezone once.
- The desktop has an Edit menu for text fields and **Help › Auditory Lab desktop guide**; macOS no longer lists Quit twice.
- Labels read **New sound**, **Open recipe…** and **Beat offset** (formerly signed offset).
- Sort the library by sound duration: `--sort duration` in the CLI and Duration in the desktop Sort menu; shortest first by default.

## [0.8.0] - 2026-10-29

- `--version` prints `X.Y.Z (REVISION)` with the full source revision, replacing `X.Y.Z (build N) · SHORT`; update scripts that parse it.
- About shows `Version X.Y.Z` with a 12-character source revision in place of the build number.
- Contributors must install `slint-lsp` at the resolved Slint version and run `cargo xtask check-style` for source width and Slint formatting.
- CI treats Clippy pedantic findings as errors.
- macOS `CFBundleVersion` derives from `X*10000 + Y*100 + Z`; packaging rejects version suffixes and minor or patch values above 99.
- Windows executables include version, product name, description and copyright details; the desktop shows as Auditory Lab and the CLI as Auditory Lab CLI.
- The macOS app records its copyright for Finder's Get Info.
- Each download's README.txt covers only its own platform.
- The relative `--library-dir` error names the rejected path.
- Desktop ignores stale Save actions outside Workbench and selected-sound playback activations outside Library.
- Update the bundled Markdown parser to address RUSTSEC-2026-0414.

## [0.7.0] - 2026-10-28

- Schema 4 puts duration, fade and components in `[sound]` and uses `clicks`/`am`/`gate`; [rewrite custom files](https://github.com/resoltico/AuditoryLab/blob/v0.7.0/docs/formats.md#recipe-schema).
- Schema-3 User files make discovery incomplete (`list` exits 5); [rewrite or move them out](https://github.com/resoltico/AuditoryLab/blob/v0.7.0/docs/formats.md#unsupported-and-unreadable-recipes).
- CLI values use snake_case, including `steady_tone`, `outside_bands` and `needs_review`; update scripts. `--method am` replaces `amplitude-modulation`; `--analysis` is `complete` or `invalid`.
- CLI JSON schema 2 exposes expanded generator lanes under `voices`; update consumers of schema-1 reports. Operation values use shared snake_case keys.
- Diagnostic `code` values are fixed identifiers; captured values move to optional `params`, including `storage_id`. Update scripts that extract values from codes.
- The Rust app package is `auditorylab-app`, exposing core as `auditorylab_app::core`. Native storage/audio adapters are private; use typed services and workspace APIs.
- App `LibraryError::{RecordRead,RecipeFile}` and `LoadError::Sound` box their causes; update direct constructors. This keeps Windows error sizes within Clippy limits.
- Workspace mutations use `apply(Command)` and typed responses. Library row actions require app-issued `EntryHandle` values; superseded or foreign listing handles are refused.
- Library services take one resolved `LibraryContext`; actions recheck current filesystem state. `export_rendition` exports the exact inspected rendition.
- Core `interpretation` and `nominal` APIs move to `rhythm`; `rhythm::Method` replaces `ComponentRole`. Headings choose Gate, active AM, Clicks or Steady tone.
- Rust authored numbers, including pair fields, use `Finite`. `Sound` fields are private; checked constructors and mutators enforce unique owners and both budgets.
- `Recipe` fields use accessors and checked builders; replace its `with_*` methods with `into_builder()` edits and `build()`. `Recipe::fork` requires an explicit attribution note.
- `Finite` equality preserves signed-zero bits; use `RecipeContent`/`Recipe` equality instead of manual content/document comparisons.
- `ComponentForm` replaces `Node` with flat tone/click/pair variants; `Voice` is private. Build forms with `Finite` values and use `get`/`set`.
- `Clicks`, `Am` and `Gate` replace `Click`, `Sinusoidal` and `Rectangular`; update Rust matches and recipe generation.
- Core uses `StructureError`/`SoundError`/`VoiceError` in place of `LoweringError`/`StimulusError`/`ComponentError`; `SoundError::Voice` identifies the owner/lane.
- `ComponentFacts` becomes `VoiceFacts`; target/signal `voices()` expose generator lanes, and target `observations()` returns origin-zero observations.
- `ComponentId` is nonzero; expanded generators use `VoiceId { component, lane }`. Update constructors and consumers of generator identities.
- App origin keys/tokens live in `document::origin`, job controls in `job` and outcome categories in `outcome`. Core owns shared vocabulary, operation terms and query choices.
- Use `Code::code` and `params` for machine diagnostics and presentation renderers for human text. App device errors retain opaque native causes without exposing CPAL types.
- `auditorylab-presentation` owns research/About views, help and reports. App owns the sole typed view tree; presentation returns string-only render bundles.
- Editable number text belongs to `document::input`; monitor/control models and typed views belong to workspace. Update app/presentation imports.
- Classifier revision 2 uses expanded owner/lane identities and removes inferred raw-tone pairings. Plain tones remain independent; author pairs explicitly.
- Nonfinite TOML fails at its field key with line/column diagnostics; finite but acoustically invalid documents remain savable for repair.
- Components are named by authored ID, including a pair’s second tone; removal keeps references stable. Method group captions use the owning vocabulary.
- Unedited numeric fields retain exact model bits. Explicit numeric input uses displayed units, whose binary64 conversions can round.
- Core users can drive finite playback and Stop fading through `finite_source::FiniteSource` without native app adapters.
- Runtime facet models provide semantic keys and explicit any/automatic options. App query commands validate advanced filters atomically and own clear/reset defaults.
- Workers and preference changes wake the GUI through coalesced events; the redraw timer runs only for bound audio or a visible monitor. macOS motion uses native notifications.
- `Runner` joins actual workers before completion notification and slot release; shutdown joins completion observers and reports typed failures with captured context.
- Workbench preview, copy, restore and export controls share admission. Stale selections, save failures and newer edits retain their captured context.
- App-owned buttons guard disabled actions. Toolkit patches include authenticated archive lockfiles and require verification during dependency maintenance.
- Component codecs, quantity metadata and GUI parameter bindings derive from one schema; extend that owner when adding component fields.
- Presentation tests run as a normal crate over the public app API. Shared behavioral fixtures use core’s dev-only `test-support` feature; app has no presentation dependency.
- GUI vocabulary generation builds core without app/audio build dependencies; product display identity comes from workspace metadata.
- Local hygiene warns; CI denies workspace Clippy/doc warnings. Core warns on missing documentation. Diagnostic and vocabulary reference tables are checked against their owners.

## [0.6.0] - 2026-10-26

- Schema 3 requires UUIDs and component IDs; schema 2 is not migrated. Recreate custom files using the [recipe guide](https://github.com/resoltico/AuditoryLab/blob/v0.6.0/docs/recipes.md).
- CLI sources require builtin:ID or user:UUID; bare catalog IDs reject. Files and streams still use --file or --stdin. Update scripts and saved command lines.
- CLI JSON schema 1, text reports and exit codes change; update consumers using the [CLI guide](https://github.com/resoltico/AuditoryLab/blob/v0.6.0/docs/cli.md#output-and-failures).
- Rust APIs use Sound, Component, Node, Voice and Rendition. Application APIs move into named modules under crates/app; core is exposed through auditorylab::core. Update imports and callers.
- The device-playback feature is removed; auditorylab always depends on CPAL. Remove the feature from dependency declarations; device-independent consumers can use auditorylab-core.
- Workspace construction requires a library binding; use typed jobs/responses and Runner for execution. File/audio slots remain occupied until their workers join.
- Library layout 1 stores plain recipe TOML with separate membership dates. Unsupported layouts, including incompatible prerelease stores, are refused without automatic conversion.
- CLI and desktop share a persistent User Library, immutable Built-ins, temporary Open files and recoverable Trash. Add, copy, rename, restore and confirmed purge preserve external originals.
- Absolute library overrides require initialization; see [setup](https://github.com/resoltico/AuditoryLab/blob/v0.6.0/docs/cli.md#root-and-lifecycle). Unavailable roots never silently fall back.
- Recipes retain dates, notes, bibliography and scoped evidence. Copies get fresh UUIDs and ancestry; copying or changing sound settings demotes current-study evidence to ancestor scope.
- Workbench and TOML support signed-offset binaural/monaural pairs with separate levels and stable IDs. Each pair uses two of 16 expanded voices; the authored-component limit is also 16.
- Shared search uses Unicode-normalized terms and whole numeric values. Correlated rhythm/evidence filters, unique grouping and deterministic sorts cover Built-in, User and temporary sounds.
- Desktop date filters use inclusive local days with selectable UTC details. Unknown dates sort last; draft and saved classifications follow their respective content.
- Managed writes lock and verify content; CLI --expect checks exact-byte SHA-256 tokens. GUI saves check captured versions. External Save rechecks identity/bytes but can still race another writer.
- Ambiguous publication, deletion and move results are verified. Unreadable outcomes remain unconfirmed; confirmed durability/cleanup warnings preserve successful saves.
- Library separates collection/band navigation, results and sound details. Filters and storage tools use bounded popups; committed query details remain accessible with empty or incomplete results.
- Library/Workbench tabs, Save and transport stay visible while scrolling. Component creation is grouped, coupled errors appear once, and About uses toolkit typography with system text scaling.
- Managed/external edits and independent-copy saves retain captured destinations. Newer edits stay dirty after saves; stale row callbacks cannot change replacement documents or restored controls.
- The Output monitor starts closed; waveform preview reveals it. Show/Hide preserves selection and audio, while persistent Stop remains available through browsing and file tasks.
- Linux uses SystemUi and upstream Xft DPI; GNOME Wayland text scaling needs GLib gsettings. X11 needs its xkbcommon library. Pango/GTK font-preference loading is removed.
- The catalog adds one-minute Ioannou 2015 binaural conditions at 2, 6, 20 and 40 Hz, with source evidence and adaptation limits. Rhythm labels describe audio structure rather than EEG effects.
- Pulse generation reduces integer division, and closed live pulses skip unused modulation work without changing phase or sample bits.
- Monitor publication avoids callback locks, keeps coherent bounded captures and counts dropped visual samples.
- CI qualifies callback cost with shipped optimization settings, authenticates vendor patches and checks authored-sound mutations. File-menu tests capture jobs before timers can complete them.

## [0.5.0] - 2026-10-23

[Published release notes](https://github.com/resoltico/AuditoryLab/releases/tag/v0.5.0).

- macOS desktop archives use ZIP; update tar.gz download/extraction scripts. Archives add SOURCE.txt, and Linux desktop packages add hicolor icons; update archive allowlists and launcher installs.
- macOS icon compilation requires Xcode 26+ on macOS 26+; macOS 15 assembly accepts matching precompiled icons. Windows desktop builds require the SDK resource compiler.
- Source packages without Git require AUDITORYLAB_SOURCE_REVISION and SOURCE_DATE_EPOCH from the release commit. Archive times and source identity are bound to that commit.
- Release builds require an increased product build counter. Dirty-tree packages identify base HEAD and remain development evidence.
- Rust APIs adopt Recipe, RecipeSnapshot, ParameterId, ComponentId, Session and EditorSession. Update imports and matches; recipe schema 2 and catalog signal parameters are unchanged.
- Library playback requires the device-playback feature; CLI and desktop enable it. Workspace coordinates editing, prompts, one audio session and one file task.
- Whole-draft input commits preserve invalid text for correction and allow finite-invalid saves. Playback and live edits validate at the actual device rate, independently of export settings.
- Workbench adds Undo remove, stable transport controls and requested/realized pulse widths. Equivalent live settings update revision facts without an audio transition.
- Icons have separate proprietary terms: unchanged art may accompany Auditory Lab distributions; modification or independent reuse requires permission. macOS apps retain legal resources when moved.
- macOS Quit shares the save/stop decision; file-panel Stop targets captured audio. Disabled accessibility presses, sliders, selection, layout and selected-rate inspection are corrected.
- Intel macOS CLI signatures are checked after extraction; downloads remain ad-hoc signed and unnotarized. Existing recipe/WAV output paths fail before rendering or writing.
- Contributor lint exceptions use scoped, reasoned attributes; check-lints and its manifest are removed. Vendor review authenticates source patches, and CI shards mutation checks.

## [0.4.0] - 2026-10-21

[Published release notes](https://github.com/resoltico/AuditoryLab/releases/tag/v0.4.0).

- macOS archives use tar.gz; update ZIP extraction scripts. Archives add COPYRIGHT-library.html; retain it with dependency notices when redistributing.
- Desktop drawing requires OpenGL, including OpenGL 2.0+ on Windows. Software-renderer recovery is unavailable; install a compatible driver.
- Integer-phase synthesis changes sample bits; regenerate sample-exact references. Pulses round widths to frames, reject widths above 2^36 frames and require a closed frame per period.
- Rust packages become auditorylab-core, auditorylab, auditorylab-cli and auditorylab-gui. WAV/device APIs join auditorylab; update imports, observation consumers and error matches.
- Source builds require Rust 1.99.1 and native MSVC tools on Windows. Linux uses system fontconfig and Pango/GTK 3/GIO for desktop fonts; install the tagged source prerequisites.
- --build-info and build-kind markers are removed; use --version or About. Playback start/status/completion use stderr; update identity and redirected-output consumers.
- Workbench edits up to 16 tone/click components live with ramps, glides and crossfades. Save custom schema-2 recipes or stop audio to export finite WAVs; Pattern explained shows static timing.
- Persistent transport, native typography and accessible scrolling preserve pending edits. Output captures retain source, rates, levels and Hold context; motion preferences control live drawing.
- Saves retain newer edits; Stop and file cancellation are independent. Export requires idle audio. Native dialogs select paths, and Quit protects dirty content and waits for workers.
- Windows failures use a native dialog, macOS shortcuts honor native modifiers, and ALSA fault polling is bounded. Finite Stop fades; live Stop may finish a transition before fading.
- cargo xtask replaces Python release tooling and generates product-specific notices. Release verification checks native archives and attestations; publication requires explicit authorization.

## [0.3.0] - 2026-10-16

[Published release notes](https://github.com/resoltico/AuditoryLab/releases/tag/v0.3.0).

- macOS packages require version 15+ on Apple silicon and Intel; users of older systems must upgrade to run them.
- The CLI executable becomes auditorylab, installed from crates/auditory-cli. Replace auditory-lab invocations and archive-name assumptions; no executable alias is provided.
- describe/recipe replace about/show. Describe, inspect, play and export require a built-in ID, --file or --stdin explicitly; update callers. Recipe accepts only a built-in ID; schema 2 is unchanged.
- Recipe paths admit only regular files and symlinks to them; use --stdin or load_reader for streams. FIFOs, devices and directories reject before reading; stalled filesystems have no read deadline.
- Rust application workflows own WAV publication; the encoder accepts a writer. Rendering spans, parameter diagnostics and device observations change; update callers and exhaustive matches.
- A native desktop provides research details, validation, WAV export, Play/Stop and generated-signal monitoring. Close/Quit waits for workers; charts describe generated samples, not acoustic output.
- Desktop packages include an unnotarized ad-hoc signed macOS app, console-free Windows executable and optional Linux launcher. Enabled accessibility does not establish screen-reader qualification.
- Recipe/WAV export stages and syncs complete output without replacement. Cancellation cleans owned stages; abnormal termination can leave one, and file sync does not guarantee directory durability.
- CLI help succeeds without arguments; reports distinguish requested/resolved facts. AM titles state 39.0625 Hz, and source adaptations retain calibration limits without changing catalog samples.
- Both frontends share application workflows and build identity. Package checks inspect extracted binaries, notices and architectures; portable arithmetic remains stable across GUI feature unification.

## [0.2.0] - 2026-10-15

[Published release notes](https://github.com/resoltico/AuditoryLab/releases/tag/v0.2.0).

- Windows source builds use native Rust GNU LLVM hosts with rust-mingw and a native --target, replacing MSVC. x86_64 requires SSE3, CMPXCHG16B and LAHF/SAHF.
- Recipes require schema 2, peak_dbfs and optional [about] metadata; schema 1 and old names reject. Rust callers must update Preset/About fields and exhaustive error matches.
- inspect omits research context; use about PRESET. show NAME --output FILE saves UTF-8 built-ins to a new destination without shell encoding changes; UTF-16 inputs receive an explicit diagnostic.
- Rectangular modulation adds gated tones. The catalog adds Martorell 8/40/80 Hz tone trains and Lahijanian 40 Hz tone pips, with study findings, limitations and adaptations.
- Natural catalog ordering handles numeric names. Archives contain the executable, README.txt, LICENSE and consolidated notices; replace INSTALL.txt/USAGE.txt and notice-directory assumptions.
- macOS deployment minima become 11 on Apple silicon and 10.12 on Intel; testing runs on macOS 15 and does not establish execution on the older minima.
- Windows binaries use MinGW/LLVM runtime code and system UCRT, requiring Windows 10+ on x86_64 or Windows 11 on ARM64. Redistribute the bundled runtime notices.
- Release tools require Python 3.9+. Publication checks uploaded digests and refuses automatic draft recovery; published versions must not be replaced.
- Native package checks bind runtime-link evidence to binary hashes; they do not establish Windows Ctrl-C/Ctrl-Break behavior after removal of the packaged-interruption harness.

## [0.1.0] - 2026-10-14

[Published release notes](https://github.com/resoltico/AuditoryLab/releases/tag/v0.1.0).

- First release: a CLI for inspecting, playing and exporting stereo research-inspired sounds, with editable TOML recipes and an attributed built-in catalog.
