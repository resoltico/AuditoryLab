# Architecture

Auditory Lab separates authored sound and research, application decisions, and rendering. Arrows point from a consumer to its dependency; toolkit and serialization dependencies are omitted.

```mermaid
flowchart TD
    CLI[auditorylab CLI] --> P[auditorylab-presentation]
    GUI[auditorylab-gui] --> P
    CLI --> APP[auditorylab-app]
    GUI --> APP
    P --> APP
    P --> CORE[auditorylab-core]
    APP --> CORE
```

## Crates and owners

- [Core](../crates/core/src/lib.rs) forbids unsafe code and device or filesystem I/O. It owns portable recipes, sound and research invariants, validation, structural analysis, synthesis and numerical sample measurement. Its ordinary module tree groups [model](../crates/core/src/model/mod.rs), [analysis](../crates/core/src/analysis/mod.rs) and [rendering](../crates/core/src/render/mod.rs). Everyday types have one public root path; `catalog`, `provenance`, `vocabulary`, `diagnostic`, `rhythm`, `timing`, `live`, `waveform` and `finite_source` are namespaced families.
- [App](../crates/app/src/lib.rs) owns application decisions: editable documents, discovery, library/file operations, device preparation and interactive coordination. [Device check](../crates/app/src/device_check.rs) owns the test tones and the meaning of answers; [recording](../crates/app/src/recording.rs) owns container recognition, analysis window selection and the recording operation. The private Symphonia adapter streams decoded samples into core measurement. Private storage and audio adapters enforce rules against the resources used by the action.
- [Presentation](../crates/presentation/src/lib.rs) owns rendering. `sound`, `recipe`, `library`, `workspace`, `learning` and `numbers` expose typed free functions. The `errors` tree owns every `Explain` implementation, the presentation trait for polymorphic error chains. `report` owns machine JSON. It calls human renderers for diagnostic messages and group display captions; group keys and membership stay independent.
- [CLI](../crates/cli/src/main.rs) owns argument grammar, terminal I/O, interrupts and exit mapping. It passes explicit library overrides through the app constructor and renders app outcomes through presentation.
- [GUI](../crates/gui/src/adapter.rs) owns desktop chrome, native windows/dialogs, focus, layout and reconciliation of retained Slint models. Its build script sees GUI-owned chrome, Slint and validated product metadata; it has no core or app build dependency.
- [xtask](../xtask/src/main.rs) owns contributor gates, dependency notices, native resources, archives and independent extracted-package checks. [Packaging](releasing.md) defines supported inputs and deliverables.

A term lives with the type that gives it meaning. [Core vocabulary](../crates/core/src/model/vocabulary.rs) describes sound, research and portable document terms. [App vocabulary](../crates/app/src/vocabulary.rs) describes operations, statuses, query absence and application views. Discovery owns [query choices](../crates/app/src/discovery/query.rs), with defaults, reset behavior and execution in [collection queries](../crates/app/src/discovery/collection.rs). Desktop-only wording stays in [GUI terms](../crates/gui/src/terms.rs). Labels never identify commands or records. Both owners participate in the checked [diagnostic and vocabulary references](formats.md).

The built-in [catalog](../crates/core/src/model/catalog.rs) contains curated condition/study lists. Fallible typed entry construction merges the label, citation and DOI of each study it cites, and the shared limitation, into a checked recipe. Standalone schema-5 TOML is serialized at portable output boundaries; internal consumers retain the typed recipe. Directory/order tests check the lists; [catalog documentation](catalog.md) supplies explanations.

Root [Cargo.toml](../Cargo.toml) owns product name, copyright and version. Build readers share metadata validation. About and executable version text belong to [build-info presentation](../crates/presentation/src/build_info.rs); native version fields derive from the version. LICENSE supplies legal terms independently.

## Authored and compiled boundaries

`Sound` owns ordered components; `FiniteTiming` independently owns finite duration and overall fade in `RecipeContent`. Finite editable candidates can be serialized with diagnostics. Only a checked `Target` contains compiled components; `Signal` adds resolved finite timing. `CompiledComponent` owns source lanes and one shared modulation plan. The live component slot owns one modulation clock, origin and transition progress, including both pair lanes. Component order is retained after settlement; source-kind tags force atomic structural transitions. Rendering allocates nothing, locks nothing and performs no I/O.

[Pulse intent](../crates/core/src/model/pulse.rs), [resolved pulse queries](../crates/core/src/render/pulse.rs), [source compilation](../crates/core/src/render/source.rs), [acoustic failures](../crates/core/src/render/error.rs), [digital routing](../crates/core/src/model/routing.rs) and compositional analysis have separate responsibilities. Requested facts travel with their generator. Pair differences derive from integer phase-step differences, not rounded displayed carrier frequencies. Static previews use generator extrema; output captures remain actual pre-conversion samples. Timing processes retain typed generator or component scope: active shared pair gain appears once for both tones, separately from source pulse envelopes; carrier frequencies, levels and routes remain in their source facts.

Application construction/defaults belong to [document construction](../crates/app/src/document/construction.rs), independently of slider ranges. [Editor bindings](../crates/app/src/document/editing/bindings.rs), [portable drafts](../crates/app/src/document/editing/draft.rs), [candidate analysis](../crates/app/src/document/editing/candidate.rs) and [session transactions](../crates/app/src/document/editing/session.rs) are separate. The analysis cache includes sound, finite timing and sample rate. Numeric grammar and display conversion belong to `document::input`. Native [projection/reconciliation](../crates/gui/src/adapter/projection.rs) is separate from window/effect lifecycle.

Menu admission requires the current row generation. Field admission uses the birth generation of its continuously applicable semantic interpretation: surviving fields retain pending text and caret across unrelated changes; removed/reintroduced fields cannot accept old callbacks, including away/back and undo. Related rate/window staging participates atomically in pulse interpretation edits; unrelated staging stays staged. No UI range or display string defines authored defaults or acoustic validity.

## One desktop command end to end

An **Export WAV** click follows this path:

1. The Slint control receives an app-issued `ActionView` and a presentation-rendered label. Its callback becomes `Command::File(FileCommand::ExportWav)`; the adapter supplies no validity or admission rule.
2. [Workspace commands](../crates/app/src/workspace/commands.rs) route through the file part's typed request. The coordinator checks prompts, pending work and both task slots. The library or editor part prepares captured content at the selected export rate.
3. The coordinator emits `Effect::ChoosePath`. The native panel returns `Command::Answer { prompt, answer }`; stale answers change nothing. Admission is checked again against current state before work starts.
4. The coordinator captures a file job and emits `Effect::Run`. [Runner](../crates/app/src/workspace/tasks.rs) executes the service on a worker. Storage publishes with cancellation, conflict and no-clobber protections.
5. The executor joins the worker before delivering `Response::Finished`. `Response::Prepared` is the separate audio-preparation response; frontend answers never enter `respond`.
6. The coordinator records typed outcomes, continues pending work and advances its revision. `poll` refreshes captures/models and `take_effects` drains requested frontend work. Monitor captures and calculated-model refreshes are telemetry: they request a redraw without advancing the revision.
7. Command/response completion runs `poll` before draining effects and projecting, so closed-monitor models do not depend on a redraw timer. The adapter receives typed views, renders their text through presentation and updates retained Slint models. Document models are reprojected only when the revision or audio phase changes, and a choice model is replaced only when its contents change, so a press in progress survives playback telemetry. Callback handles keep their original document/component or listing lifetime across unrelated projections.

`Workspace::admission` queries actual commands against current learning, prompt, pending, resource and handle state. Projection uses cached readiness facts, allocates no identities and emits no effects; it does not retain a job capture or permission token. Execution queries again, then captures the work. Prompt continuation checks current action-state policy while retaining the content captured before the panel opened. Surface callbacks that have become harmless no-ops remain disabled in offered controls.

The audio worker owns either finite content with optional managed authority or a live draft. User provenance alone never grants managed-library authority. Coordinator metadata retains only finite/live ownership and an explicit preparation phase. Rejected preparation requests Stop and remains occupied and poisoned until Runner's actual joined completion; it cannot prepare again or submit further live edits. Playback control owns terminal/Stop state, and output state retains monitor data independently.

Managed `Creation` captures one actual creation observation and a final byte-checked recipe before publication. The same observation dates Created, Modified and Added here. Availability plans the exact canonical field shape without a clock or UUID; the actual identity, attribution, edited title and date fields are validated before a copy can replace the editor. Storage retains its locked identity/version/no-clobber checks and publishes the captured creation without rewriting dates. Plain editable copies and imported Add history retain their separate policies.

Save readiness follows the editor's captured destination: external file saves retain their observed identity/bytes and never require a managed-library capability. Their captured job has an explicit external arm; managed record jobs retain their store and require setup for a missing/uninitialized override. Initialize and ordinary reads stay outside record-setup admission. Common file-slot/prompt admission and actual storage identity/version/publication checks remain authoritative; a missing native default still initializes only during the first managed write.

Filesystem causes retain native action and cause. Input owners classify unreadable input separately from publication failure, including recording identification through worker completion. Confirmed publication outcomes carry notices that callers must handle. CLI completion reporting uses fallible writers for both terminals: reporting failure cannot revoke confirmed publication or panic after it. Nonmutating output retains its ordinary failure policy.

Library, editor, audio and file parts keep their fields private and accept their own typed commands/transitions. The coordinator owns cross-part admission, prompts, pending document actions, close/exit, effects and job context. `Workspace` coordination lives in `mod.rs` and `commands.rs`; `learning.rs` owns learning-surface transitions and admission.

Query, editor and monitor menus use app-issued `ChoiceView` values. Per-render tables retain typed choices, and callbacks resolve the offered option. Learning navigation and choices use app-owned topic/construction order and shared band examples; immutable native models retain identity across unrelated updates. Field rows carry opaque `FieldHandle` strings. An absent route has no selection. Shared operation labels and accessible names arrive before first show, and an exhaustive operation match forces each GUI binding decision.

## Learning and startup

The workspace retains the working `View` and session learning choices independently of learning visibility. Resuming a lesson preserves its choices; selecting the current destination is a no-op. The native reader resets scroll only when its topic changes. That context does not authorize hidden Play, Save, Export or editing actions. Actual Stop, export cancellation and task status retain their current targets. Manual workspace navigation applies one synchronous command; property projection emits no navigation intents.

Learning examples capture a complete recipe before entering the existing document continuation. Shared teaching prose lives in presentation. Core owns band membership; the application’s factual example-rate input also drives optional artwork generation. App-owned topic order and semantic keys govern native choices and page visibility. Selected construction examples use the same component forms as their compiled teaching projections; only explicit creation mints a fresh document identity. Capture failures record typed application status while retaining the current document and guide. Successful ShowView effects establish destination focus after projection, rather than focusing before a pending document decision resolves.

Teaching construction projections compile component forms without recipe UUIDs, devices or workspace tasks. Bounded cached waveform extrema and core timing models feed native paths. Learning trace views retain signed fitted amplitude versus unipolar gain semantics; presentation captions consume the actual timing kind. Source timing is not labeled as a combined beat envelope. Equal stereo arrays share one labeled trace; distinct channels remain separate. Application-owned normalized schematic samples feed the separate rhythm illustrations; native text supplies their labels and follows system sizing. Standalone SVG exports preserve the original editable artwork without defining runtime typography. [Learning types](../crates/app/src/learning/mod.rs), [compiled visuals](../crates/app/src/learning/visuals.rs), [teaching text](../crates/presentation/src/learning.rs) and the [native pane](../crates/gui/ui/learning-pane.slint) retain these boundaries.

The [onboarding preference](../crates/app/src/onboarding.rs) stores one seen flag under the native application configuration identity. GUI startup reads it before installing the workspace; an app-owned deliberate-departure effect publishes it atomically without replacing existing content. It is independent of library resolution; `--version` returns before startup UI and device work. Unknown bytes and publication failures remain nonblocking. Problems retain the actual path, operation and typed filesystem cause; shared presentation supplies actionable native notices. A bounded trigger opens selectable full details without moving the reading layout; the popup retains the same explicit Stop/Cancel actions as the guide footer. Learning reference URLs are app-owned typed choices independent of release-document URL fallbacks.

## Recording analysis

The CLI captures an analysis request directly; the desktop first identifies an admitted local file and starts a captured file task. [Recording storage](../crates/app/src/storage/recording/decode.rs) owns the opened handle, codec admission, decoded timeline, cancellation and bounded packet delivery. Symphonia performs sample decoding; the [dependency integration](../third_party/README.md) defines the maintained AAC and RIFF reader patches.

[Core measurement](../crates/core/src/measurement/accumulate.rs) owns Welch spectra, interpolated peak admission, analytic envelopes, resolution-dependent rate admission, attribution and stereo/energy statistics. The [envelope implementation](../crates/core/src/measurement/accumulate/envelope.rs) interpolates before forming magnitudes, then filters before downsampling. It checks carrier support at the 100 Hz split and near Nyquist, and checks for cancellation between inverse transforms. Its [typed sample result](../crates/core/src/measurement.rs) carries findings, measurement limits and per-channel carrier-band coverage. [Shared recording presentation](../crates/presentation/src/recording.rs) explains the results, and the CLI offers optional machine-readable coverage. See [Formats](formats.md#recording-measurements) for the numerical and JSON contracts.

Starting desktop analysis advances workspace revision so action availability, progress visibility and Cancel immediately reflect the occupied file slot. Progress updates use the existing worker notification path. Only joined completion releases the slot. Failed or cancelled re-analysis retains the last complete report; opening a different recording clears it. Device-check answers add interpretation without changing measured samples or findings.

## One CLI command end to end

For `auditorylab list --collection builtin --band alpha --format json`:

1. Clap translates stable argument keys into app query types. An explicit `--library-dir` is validated by `LibraryContext::from_override`; environment/default configuration retains the app's non-failing resolution behavior.
2. [Discovery services](../crates/app/src/services/discovery.rs) capture indexed recipe summaries. [Query execution](../crates/app/src/discovery/collection.rs) owns correlation, defaults, matching, sorting, grouping and unique-key counts. Listing opens no audio device.
3. The CLI selects the JSON renderer in [report](../crates/presentation/src/report.rs), whose `json_bytes` serializer preserves the machine contract independently of human sentences.
4. The CLI writes the bytes and maps the app outcome to the documented exit status. A relative explicit root is rejected before dispatch; an unusable absolute root remains a captured configuration diagnostic.

## Where changes go

### Add a component kind or recipe field

Define authored structure in [authored types](../crates/core/src/model/authored.rs), located nested decoding in [component tables](../crates/core/src/model/component_codec.rs), and semantic units/rules in [parameter metadata](../crates/core/src/model/parameter_schema.rs). Compile atomic components and their associated facts in core; source adaptation is bounded and shared modulation has one authority. Preserve authored order, owner/lane identity and sample contracts. Add independent structure, sample, round-trip and rejection expectations.

Portable metadata belongs in the recipe contract, including checked construction and strict serialization. [Document editing](../crates/app/src/document/editing.rs) stages untrusted text and commits the complete candidate atomically. The app projects applicable fields and diagnostics; presentation renders them. The GUI consumes handles and choices without generating parameter enums or copying defaults.

### Add a query choice or application operation

Put query meaning, defaults and reset behavior in discovery; put its application terms in the app vocabulary. Core must not name library, workspace, file-dialog or transport concepts. Update both checked format-reference tables where keys/codes change. New shared operations require app admission/projection and an exhaustive GUI binding.

### Add a CLI command or desktop control

Put shared policy and typed failures in the app owner/service. The CLI supplies grammar and I/O; a desktop control supplies geometry, focus and platform interaction. Use typed commands, current admission and opaque app handles. Reuse presentation functions for shared wording and keep interface punctuation local. Test actual executable output or production GUI bindings, including refusals and stale gestures.

### Change rendering or packaging

Choose one presentation subject. Keep JSON schema logic in `report`; human rendering is limited to diagnostic messages and the shared group-caption contract in [formats](formats.md#cli-json-output). Keep GUI sizing alternatives with GUI controls. Package changes belong in xtask and [release guidance](releasing.md), with extracted-content checks on the matching native OS/CPU.

## Shared terms

| Term | Meaning |
| --- | --- |
| Recipe | Portable document identity/history, authored sound and attributed research. |
| Component | One identified source relationship with one shared modulator; pairs cost two generator lanes. |
| Target | Sound validated and compiled at one sample rate, without a finite envelope. |
| Signal | Target plus its finite duration and edge envelope. |
| Snapshot | Immutable captured recipe with an origin and memoized interpretation. |
| Rendition | Captured snapshot with its checked finite signal. |
| Nominal analysis | Authored rhythmic meaning, independent of device realization. |
| Observation | Facts about generated frames and transition roles. |
| EntryHandle | Listing lifetime plus indexed identity/version and membership. |
| FieldHandle | Document/component lifetime plus the addressed editable field. |
| ChoiceView / ActionView | App-issued options or an operation with current availability. |
| Effect / Response | Requested external work versus executor preparation/joined completion. |

## Invariants and checks

- Authored numbers are finite, and equality/hash preserve signed-zero bits: [rejects_nonfinite_values_and_preserves_finite_bits](../crates/core/src/model/finite.rs).
- Sound construction and mutation preserve unique positive owners and both budgets: [raw_component_budget_and_duplicate_owners_are_checked_at_the_authored_boundary](../crates/core/src/model/authored/tests.rs).
- Nonfinite TOML fails at the actual field key with line/column context; unknown/duplicate fields remain rejected: [nonfinite_format_errors_locate_the_actual_component_and_modulation_fields](../crates/core/src/model/recipe/tests.rs) and [strict format checks](../crates/core/src/model/recipe/tests.rs).
- Seeking and finite/live rendering preserve the defined sample bits: [every_kind_of_component_renders_the_same_bits_on_every_platform](../crates/core/tests/determinism.rs), [seek properties](../crates/core/tests/seek.rs), and [every_builtin_matches_bit_for_bit_after_both_startup_envelopes](../crates/core/tests/live_equivalence.rs) with its different-carrier negative control.
- Committing a candidate is atomic across staged fields: [commit_is_atomic_over_the_whole_candidate](../crates/app/src/document/editing/tests.rs). An unedited display callback preserves model bits even when unit conversion has no exact binary64 inverse: [committing_an_unedited_display_preserves_unrepresentable_finite_model_bits](../crates/app/src/document/editing/tests.rs).
- A field handle binds document, authored owner and semantic field lifetime; removed/restored controls cannot accept retired callbacks: [retired_component_callbacks_stay_retired_after_undo](../crates/gui/src/adapter_tests.rs).
- Captured saves keep later edits independent, and final results cannot release a running worker slot: [save_before_close_waits_for_the_captured_job_completion](../crates/app/src/workspace/tests.rs) and [real_file_result_waits_for_thread_exit_before_releasing_save_and_close](../crates/app/src/workspace/tasks/tests.rs).
- Publication verifies candidate, previous and foreign bytes after ambiguous I/O; stale external identity refuses even a no-op save: [postcommit_failures_verify_candidate_previous_and_foreign_content](../crates/app/src/storage/publish/tests.rs) and [stale_bytes_or_same_bytes_in_a_new_file_refuse_even_noop_save](../crates/app/src/storage/external/tests.rs).
- The render callback performs no allocation/free, I/O or waiting; bounded waveform publication is checked at the maximum slot count: [maximum_rate_waveform_callback_does_not_allocate_or_free_at_32_slots](../crates/app/src/audio/session/monitor/tests.rs).
- The first terminal session result is retained; later supervision cannot replace it with a timeout: [a_published_terminal_outcome_is_never_replaced_by_a_timeout](../crates/app/src/audio/session/supervisor.rs).
- Catalog lists match condition/study directories and preserve ordering: [catalog tests](../crates/core/src/model/catalog/tests.rs).
- Both diagnostic registries and all vocabulary keys match the format reference: [diagnostic registry](../crates/presentation/tests/diagnostic_registry.rs) and [vocabulary reference](../crates/presentation/tests/vocabulary_reference.rs).
- First-show operation text has an accessible name: [window tests](../crates/gui/src/window_tests.rs).

App tests assert typed state, views and causes. GUI suites install production callbacks on an offscreen platform; the real-waker test also covers completion with the redraw timer stopped. Presentation suites retain wording assertions through the public app API. Core's dev-only `test-support` feature supplies behavioral fixtures, while numerical expectations and negative controls remain independent.

External saves recheck opened identity/bytes immediately before replacement; an uncooperating writer can still race the final check. Publication states its access: library records are owner-only, exported files follow the process umask, and a replaced external file keeps its permissions. Native filesystem guarantees remain platform-specific. Generated frames, submitted frames and estimated output position are distinct counters; held captures retain their samples and provenance together. Timing models describe origin-zero targets, while observations describe actual generated frames.

Core `Measurement::prefix_frames` owns the fitting FFT input size and cap used by both construction and recording prefix buffering; application frame/packet/skip budgets remain independent safeguards. Presentation owns recording energy-row selection, channel/threshold order and text; the native adapter owns models and drawing.

[Formats](formats.md) owns schema/layout/JSON/exit contracts. [Dependency integration](../third_party/README.md) records authenticated patches and qualification. [Contributing](../CONTRIBUTING.md) lists executable gates and the review checklist.
