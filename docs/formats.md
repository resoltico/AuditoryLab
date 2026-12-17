# Formats

Auditory Lab reads recipe schema **5**, emits CLI JSON output **4**, uses nominal classifier revision **3**, and stores User Library layout **1**. These are separate contracts.

## Recipe schema

A portable recipe is UTF-8 TOML, at most 65,536 bytes including metadata. A UTF-8 byte-order mark is accepted. Unsupported versions, unknown/duplicate keys, mistyped fields and nonfinite numbers are rejected. Required `[sound]` and `[timing]` tables separate ordered sound components from finite duration and overall fade. Nonfinite numeric input produces a format error naming its key, line and column.

```toml
schema_version = 5

[document]
id = "00000000-0000-4000-8000-000000000001"

[description]
title = "Silent example"

[timing]
duration_seconds = 2.0
fade_seconds = 0.01

[sound]
component = []
```

Use New or Edit a copy in the desktop, or CLI `library add --as-copy`, to allocate an independent identity. The example UUID identifies this illustrative document.

| Section / field | Contract |
| --- | --- |
| `schema_version` | Required integer, exactly 5. |
| `[document] id` | Required canonical lowercase UUIDv4. |
| `document.created_at`, `document.modified_at` | Optional declared history; omission means Unknown. |
| `[description] title`, `notes` | Optional section; a supplied title must be nonempty. Notes are optional. |
| `[timing] duration_seconds`, `fade_seconds` | Required finite seconds. Acoustic validity is checked separately at a rate. |
| `[[sound.component]] id` | Unique positive u32 authored owner; source order determines summation. |
| `[[source]]` | Unique nonempty `key`, nonempty `label` and `citation`, and a DOI and/or explicit HTTP(S) `url`. |
| `[[evidence]]` | Bibliography key, scope, population, condition role, measures, methods, summary, limitations and adaptation. |
| `[[lineage]]` | Flat ancestor title/note, optional `document_id`/`catalog_id` and referenced `source_keys`. |

One authored budget permits 16 generator lanes: a tone or pulse train costs one; an explicit pair costs two. The maximum of 16 components follows from this budget. Crossfades run at most 32 lane-equivalents. Metadata allows 16 sources and 32 evidence records. Flat lineage is limited by the 65,536-byte portable document capacity, including the final copy identity, creation dates, title and attribution. References must name existing bibliography keys.

### Components

Every `[[sound.component]]` requires a positive `id`, a `[sound.component.source]` table and a `[sound.component.modulation]` table. Components sum in authored order. Unknown or inapplicable fields are errors.

| Source `kind` | Required source fields |
| --- | --- |
| `tone` | `route`, `frequency_hz`, `peak_dbfs` |
| `pulse_train` | `route`, `peak_dbfs`, nested `pulse` |
| `binaural_pair` | `first_hz`, signed `offset_hz`, `first_peak_dbfs`, `second_peak_dbfs` |
| `monaural_pair` | `route`, `first_hz`, signed `offset_hz`, `first_peak_dbfs`, `second_peak_dbfs` |

`route` means digital channel routing: `left`, `right` or `both`. Both sends identical component samples to both channels. A binaural pair fixes the first carrier to the left channel and the second to the right. The second carrier is `first_hz + offset_hz`; a monaural pair sends both tones through its common route. Zero offset is permitted. A nonzero offset that disappears during binary64 addition cannot compile. Channel routing does not establish acoustic delivery to separate ears.

Human references retain the authored `id`; a pair's second lane is its second tone. No relationship is inferred between independent tone components.

| Modulation `kind` | Required modulation fields |
| --- | --- |
| `none` | No other fields |
| `sinusoidal` | `rate_hz`, `depth` |
| `pulsed` | Nested `pulse` |

A component has one shared nonnegative modulation gain, including both lanes of either pair kind. A pulse source with pulsed modulation contains two separate authored repetition processes. There is no persisted isochronic kind, modulation chain or general DSP graph.

Every pulse table requires `rate_hz`, a nested `width` and a nested `shape`. Width is either `{ kind = "duration", seconds = VALUE }` or `{ kind = "duty_cycle", fraction = VALUE }`; exactly one requested quantity is stored. Shape is `{ kind = "rectangular" }` or `{ kind = "raised_cosine", rise_seconds = VALUE, fall_seconds = VALUE }`. All numeric fields must be finite. Finite acoustic errors remain editable and serializable, with intrinsic/rate-specific diagnostics.

HTTP(S) bibliography locators require an explicit `http://` or `https://` authority and a usable host. Whitespace and control characters are refused before URL parsing. Valid credentials, ports, IPv6 and Unicode hosts follow the `url` parser's syntax. Accepted text is stored verbatim, including case and percent escapes; validation performs no network request. DOI handling is independent.

An explicit source `url` takes precedence over a generated DOI resolver link. Schema 5 strips DOI prefixes from the saved identity, so an existing percent triplet in a DOI-only record keeps its resolver interpretation. Supply an explicit source URL if the intended DOI contains a literal sequence such as `%23`. Its URL path must encode the percent as `%25`.

When a `doi` contains a pasted `doi.org` resolver URL with a query or fragment, import takes the DOI identity from the path. The default HTTP or HTTPS port may be written explicitly. If the source has no explicit `url`, import retains the full locator and protects any DOI path segments a browser would otherwise remove. The query and fragment keep their original spelling. A supplied `url` is used verbatim. Pasted resolver URLs can use the escaped path separators Auditory Lab generates. Literal control characters in DOI input cause an actionable recipe error.

In a bare DOI or `doi:` form, `?` and `#` remain part of the identifier. Old schema-5 records that already stored those characters without a resolver wrapper keep their saved interpretation. To repair an old record that meant a resolver URL, enter the DOI identity and full URL in their separate fields. A previously saved `url` retains precedence, including a locator inferred by an earlier release.

### Dates, evidence and ancestry

Timestamps use years 0001–9999, uppercase `T`/`Z`, explicit `Z` or a numeric offset, seconds 00–59 and at most nine fractional digits. Missing zones, `-00:00` and leap seconds are rejected. Instants serialize as UTC with nine fractional digits. Filesystem times and study years do not supply missing recipe dates.

Evidence requires `source`, `scope`, `population`, `condition_role`, `measures`, `methods_locator`, `summary`, `limitations` and `adaptation`; `population_detail` is optional.

- Scope: `reference_condition` or `ancestor`.
- Population: `human`, `mouse`, `other_animal`, `mixed`, `not_applicable`, `unspecified`.
- Condition role: `test`, `comparison`, `mixed`, `unspecified`.
- Measures: any list of `eeg`, `behavior`, `subjective`, `sleep`, `hearing`, `other`.

An independent editable copy starts with a new UUID and unknown declared dates, and appends an ancestor descriptor. Managed creation captures Created, Modified and Added here from one observation at actual save admission; importing a file preserves its declared dates. Managed-copy availability includes both final date fields without observing a clock or allocating an identity, and execution validates the final captured candidate before replacing the editor. The worker publishes that candidate without redating it; the editable draft keeps dates provisional until confirmed publication. Reference-condition evidence becomes ancestor evidence. Sound or finite-timing changes also demote applicable current evidence; title/notes changes alone do not. A reopened lineage record retains attribution rather than an ancestor waveform.

### Validation at a sample rate

Inspection/export accept integer sample rates from 1 through 768,000 Hz and default to 48,000 Hz. Playback uses the actual device rate.

- Duration must resolve to 1 through 2^36 frames. Fade is nonnegative, resolves within that bound, and satisfies `2F < N`.
- Carrier and modulation rates are positive and strictly below half the rate. Active sinusoidal AM on every tonal lane, including pairs, also requires `frequency_hz + rate_hz` below that boundary.
- Peak levels are at most 0 dBFS; AM depth is between 0 and 1.
- Pulse duty is strictly between zero and one. Pulse width resolves to `1 ≤ W ≤ 2^36` frames and satisfies `(W + 1) × rate_hz ≤ sample_rate`, leaving a closed frame per period.
- Each digital channel’s summed linear peak bound is at most 1.

Lengths resolve to nearest whole frames, with halves away from zero. A structurally valid finite document can fail these acoustic rules and remain savable for repair. [Waveform formulas](recipes.md#waveforms) define synthesis.

## Unsupported and unreadable recipes

Only recipe schema 5 is accepted. Every other version is rejected without conversion. Unsupported versions and malformed documents produce a diagnostic naming the file and the failed rule. The file remains unchanged. If it is inside `recipes/` or `trash/`, discovery is incomplete: healthy rows remain available and `list` exits **5**.

Back up the affected file. Correct it against the [recipe reference](#recipe-schema), or move it outside the library. Check the corrected file with `auditorylab inspect --file PATH` before returning it, then run `library check` or Refresh. Changing a declared schema number does not establish that a document satisfies the format.

## Queries and classification

Vocabulary values use snake_case in CLI options and JSON. CLI flag names use kebab-case. Source and modulation processes are described independently. Composed headings retain both the source relationship and its modulation.

<!-- query-options:begin -->
| Option | Values |
| --- | --- |
| `--collection` | `all`, `builtin`, `user` |
| `--band` | `delta`, `theta`, `alpha`, `beta`, `gamma` |
| `--method` | `binaural`, `monaural`, `pulse_train`, `pulsed`, `sinusoidal`, `steady_tone` |
| `--rhythms` | `outside_bands`, `none`, `multiple`, `needs_review` |
| `--population` | `human`, `mouse`, `other_animal`, `mixed`, `not_applicable`, `unspecified` |
| `--role` | `test`, `comparison`, `mixed`, `unspecified` |
| `--analysis` | `complete`, `invalid` |
| `--sort` | `rate`, `duration`, `title`, `created`, `modified`, `added`, `study`, `collection` |
| `--direction` | `asc`, `desc` |
| `--group-by` | `none`, `band`, `method`, `study`, `collection` |
<!-- query-options:end -->

Nominal classification reads authored settings without a sample rate. Its completeness is independent of rate-specific inspection validity. Plain tones remain independent steady tones; use explicit pairs for pair relationships. Generated descriptions use realized rates and transition roles. Pair differences derive from integer phase-step differences before conversion to hertz, so rounded carrier displays cannot erase a small difference. Nominal analysis includes authored muted processes; generated analysis includes a component/role when any lane has nonzero routing gain, retaining all of that component’s lanes. Zero-depth AM is inactive. Structural rates are not EEG measurements or verified perceptions.

Reference intervals are Delta `[0.1,4)`, Theta `[4,8)`, Alpha `[8,13]`, Beta `(13,30]`, Gamma `(30,80]` Hz. Other positive rhythmic rates lie outside these bands. See the [catalog convention](catalog.md#nominal-rhythm-references).

Repeated facet values are alternatives. Band/method correlation uses one descriptor. Study/population/role correlation uses one current evidence record. Ancestor-only evidence does not match a current study.

`--study` and the Library study filter accept a DOI, a doi.org resolver URL, or a source key. A DOI-shaped or URL-shaped selector matches only the recorded DOI. Surrounding whitespace and ASCII case are ignored for DOI selectors. Resolver URLs match on their DOI path, including Auditory Lab's escaped slashes and dots. Invalid DOI or URL selectors return `query.study`. Ordinary keys match exactly. Use `key:NAME` to select a local key that looks like a DOI or URL.

Unknown dates fail bounded filters and sort last in either direction. Date sorts default descending; other explicit sorts default ascending. Ties use normalized title, then stable key ascending. Groups reference unique flat entries; repeated group memberships do not increase the unique count.

### Vocabulary keys

These are the vocabulary keys used by queries, portable choices and JSON values. Sound/research terms belong to core; query choices, operations and statuses belong to app. Both compiled registries are checked against this table. CLI options expose the subsets above; `automatic` sorting and `open_files`/`trash` scope also describe app query state. GUI absence options use the explicit key `any`; direction uses `automatic` for its query-owned default.

<!-- vocabulary-keys:begin -->
| Vocabulary | Keys |
| --- | --- |
| `band` | `delta`, `theta`, `alpha`, `beta`, `gamma` |
| `calendar_field` | `created`, `modified`, `added` |
| `carrier_kind` | `tone`, `pulse_train` |
| `channel` | `left`, `right` |
| `channel_routing` | `both`, `left`, `right` |
| `completeness` | `complete`, `invalid` |
| `condition_role` | `test`, `comparison`, `mixed`, `unspecified` |
| `container_format` | `wav`, `aiff`, `flac`, `mp3`, `adts_aac`, `mp4`, `ogg`, `matroska`, `caf`, `unknown` |
| `device_answer` | `left`, `right`, `both`, `heard`, `not_heard` |
| `device_test` | `left_channel`, `right_channel`, `tone_100_hz`, `tone_60_hz`, `tone_40_hz` |
| `direction` | `asc`, `desc` |
| `evidence_scope` | `reference_condition`, `ancestor` |
| `group_by` | `none`, `band`, `method`, `study`, `collection` |
| `measure` | `eeg`, `behavior`, `subjective`, `sleep`, `hearing`, `other` |
| `method` | `binaural`, `monaural`, `pulse_train`, `pulsed`, `sinusoidal`, `steady_tone` |
| `modulation_kind` | `sinusoidal`, `pulsed` |
| `operation` | `list`, `list_trash`, `describe`, `inspect`, `recipe`, `export`, `play`, `stop`, `library_path`, `library_init`, `library_add`, `library_update`, `library_rename`, `library_trash`, `library_restore`, `library_purge`, `library_check`, `library_refresh`, `library_read`, `new_sound`, `edit_copy`, `save`, `save_copy`, `open_recipe`, `export_recipe`, `stop_current_and_play_recipe`, `play_selected_sound`, `play_live`, `edit_saved_recipe`, `edit_external_file`, `close_open_file`, `show_saved`, `cancel_export`, `add_component`, `undo_remove`, `remove_component`, `device_check`, `play_test_tone`, `clear_device_answers`, `open_recording`, `analyze_recording` |
| `pair_kind` | `binaural`, `monaural` |
| `parameter_id` | `tone_frequency`, `source_pulse_rate`, `source_pulse_duration`, `peak_level`, `modulation_rate`, `modulation_depth`, `modulation_pulse_rate`, `modulation_pulse_duration`, `pair_first_frequency`, `pair_offset`, `pair_first_level`, `pair_second_level`, `source_duty`, `source_rise`, `source_fall`, `modulation_duty`, `modulation_rise`, `modulation_fall`, `duration`, `fade` |
| `population` | `human`, `mouse`, `other_animal`, `mixed`, `not_applicable`, `unspecified` |
| `rhythm_state` | `outside_bands`, `none`, `multiple`, `needs_review` |
| `scope` | `all`, `builtin`, `user`, `open_files`, `trash` |
| `slot_role` | `continuing`, `outgoing`, `incoming` |
| `sort_by` | `automatic`, `rate`, `duration`, `title`, `created`, `modified`, `added`, `study`, `collection` |
| `status` | `saved`, `saved_with_warning`, `unchanged`, `unknown`, `none`, `operation_incomplete`, `operation_confirmed`, `waiting_for_generated_audio` |
<!-- vocabulary-keys:end -->

## CLI JSON output

Every schema-4 envelope contains `output_schema_version` and `operation`. Private operation-specific wire payloads define the remaining fields; internal model serialization does not define this protocol. There is no global success/validity flag. `complete` describes discovery/inspection/recording work only; publication uses `status`, while failed operations have a typed failure status. Inapplicable fields are absent. Only schema 4 is emitted.

| Operation | Data |
| --- | --- |
| List / Trash list | Exact query, `classifier_revision`, `effective_sort` as `[sort,direction]`, groups and retained `stages`. |
| Describe | Entry adds `recipe_toml` and `history_warnings`. |
| Inspect | `validation.status` is `valid` with rate/frames/peaks/`voices` facts, or `invalid` with rate/diagnostics. |
| Library path | `root` reports configured path/source, existence, layout and initialization; unavailable existence and unverified initialization can be null. |
| Initialization | Root result and published/published-with-warning/unchanged `status`. |
| Library check | Bounded inventory, diagnostics and retained stages. |
| Mutation | Confirmed `status`, `selector`, `version_token`, affected entries and diagnostics; purge has an explicit null token, unrelated payloads omit it. |
| Analyze recording | `recording` with opened `path`, size in `bytes`, recognized container `format` and optional `analysis` findings. |
| Failure | Outcome `status` and operation diagnostics. Read failures use `unreadable`; failed and unconfirmed mutations use `publication_failed` and `publication_unconfirmed`. |

The [diagnostic contract](#diagnostic-codes) applies to nominal diagnostics, rate-validation diagnostics, declared-history warnings and publication warnings. Inspection exposes generator lanes under `voices`; authored components remain in recipe TOML. Pulse facts retain requested width mode/quantity and shape, resolved window/edge frames, and rate. Pair facts retain signed requested and resolved differences; unresolved pair checks have no resolved difference. Digital routes use `route`, and peak diagnostics name a `channel`.

Entries identify key, collection, title, portable document identity, duration, dates, content token, directory-owned Trash state, nominal facts, evidence and validation. Unknown dates/values use null. Discovery validation is `not_checked`.

Study grouping and sorting use the same DOI identity as study filters. Equivalent DOI spellings share one group with a canonical `study:<doi>` key. A current source without a DOI has a `study-local:<entry-key>:<source-key>` group scoped to its recipe entry. For example, `study-local:external:2:shared-label` uses that invocation's external entry ID. DOI groups precede local studies in ascending Study sort. Entries without a current study sort last.

When recipes in a DOI group use conflicting study labels, the heading uses the canonical DOI. Local study headings include the recipe title. Duplicate titles are disambiguated by the document ID, or by the entry key when the document ID also repeats.

If different groups still have the same displayed caption, each receives its group ID as a qualifier. The comparison uses NFC and ignores U+200B zero-width spaces. The listing may add a number if an authored caption already uses equivalent qualified text. Group IDs and memberships are independent of captions.

Nominal descriptors contain `owner`, `method`, `hz` and optional `band` membership. Expanded owners use `{"component":N,"lane":"primary"}` or `secondary`. Each nominal descriptor identifies its generator lane and structural method. Transition roles belong to generated observations, not nominal JSON descriptors. Display labels are separate from serialized keys; method group captions use the same owning vocabulary labels as the other views. `groups[].label` is a human display caption rendered by the shared library presentation owner, independently of the group key and membership.

Read-only partial inventories return healthy entries with `complete:false`. IDs output emits no stdout selectors for incomplete discovery and rejects grouping or temporary inputs. Prose escapes controls/bidi overrides; raw portable output retains its bytes. JSON escaping preserves decoded string data.

### Diagnostic codes

Diagnostics use fixed `code` values, human `message` text and an optional `params` object. Parameters retain captured values separately from the code; inventory locations use `params.storage_id`. Nonfinite quantities use `"NaN"`, `"inf"` or `"-inf"` because JSON has no nonfinite numbers. Transport wrappers report the cause’s code; aggregate failures and confirmed-outcome warnings keep their own rules. Codes identify rules; the operation’s outcome and [exit category](#exit-codes) remain authoritative.

For example, an out-of-range rate reports `sample_rate.range` with `hz`, `min_hz` and `max_hz`; duplicate component identities report `structure.identity` with `component_id`; unsupported recipe versions report `recipe.schema_version` with `found` and `supported`.

<!-- diagnostic-codes:begin -->
| Code |
| --- |
| `capture.invalid_span` |
| `capture.non_finite_sample` |
| `cli.argument` |
| `cli.format` |
| `cli.interrupt` |
| `cli.json` |
| `cli.output` |
| `clock.range` |
| `contract.dangling_bibliography_reference` |
| `contract.duplicate_source_key` |
| `contract.empty_lineage_note` |
| `contract.empty_lineage_title` |
| `contract.empty_source_citation` |
| `contract.empty_source_key` |
| `contract.empty_source_label` |
| `contract.empty_title` |
| `contract.evidence_budget` |
| `contract.invalid_doi` |
| `contract.invalid_source_url` |
| `contract.missing_source_locator` |
| `contract.reused_copy_identity` |
| `contract.source_budget` |
| `contract.source_url_scheme` |
| `device.abandoned` |
| `device.backend` |
| `device.invalid_timing` |
| `device.misaligned_buffer` |
| `device.no_default_output` |
| `device.route_changed` |
| `device.timed_out` |
| `device.too_few_channels` |
| `device.unsupported_sample_format` |
| `edit.budget_exceeded` |
| `edit.commit` |
| `edit.identities_exhausted` |
| `edit.inapplicable` |
| `edit.nothing_removed` |
| `edit.pulse_conversion` |
| `edit.pulse_window` |
| `edit.stale_document` |
| `edit.stale_row` |
| `edit.unknown_component` |
| `file.after_mutation` |
| `file.cancelled` |
| `file.changed` |
| `file.destination_exists` |
| `file.insufficient_space` |
| `file.missing_filename` |
| `file.missing_parent` |
| `file.not_regular` |
| `file.read_limit` |
| `file.relocation_exists` |
| `identity.entropy` |
| `identity.exhausted` |
| `input.nonfinite` |
| `input.unparseable` |
| `inventory.duplicate_identity` |
| `inventory.interrupted_move` |
| `inventory.orphan_membership` |
| `inventory.reserved_builtin_identity` |
| `inventory.unknown_entry` |
| `inventory.unknown_root_entry` |
| `inventory.uuid_filename_required` |
| `io.cause` |
| `io.failure` |
| `library.ambiguous_record` |
| `library.busy` |
| `library.cancelled` |
| `library.duplicate_builtin` |
| `library.entry_disappeared` |
| `library.expected_user` |
| `library.history_replacement` |
| `library.identity_exists` |
| `library.lock_not_regular` |
| `library.lock_unavailable` |
| `library.marker_format` |
| `library.marker_utf8` |
| `library.membership_encode` |
| `library.membership_format` |
| `library.membership_size` |
| `library.membership_utf8` |
| `library.membership_without_marker` |
| `library.missing_marker_on_create` |
| `library.missing_marker_on_mutation` |
| `library.must_restore` |
| `library.native_root_unavailable` |
| `library.not_initialized` |
| `library.proposed_identity` |
| `library.purge_requires_trash` |
| `library.purge_unconfirmed` |
| `library.read_only_builtin` |
| `library.recipes_without_marker` |
| `library.record_identity` |
| `library.relative_root` |
| `library.reserved_builtin` |
| `library.root_disappeared` |
| `library.root_missing` |
| `library.scan_budget` |
| `library.stale_content` |
| `library.stale_playback` |
| `library.temporary_selection` |
| `library.unknown_managed` |
| `library.unknown_root_contents` |
| `library.unsupported_layout` |
| `live_update.rate_mismatch` |
| `live_update.revision_limit` |
| `live_update.session_closed` |
| `live_update.unavailable` |
| `load.read` |
| `load.temporary_selector` |
| `load.unknown_builtin` |
| `measurement.budget_exceeded` |
| `measurement.cancelled` |
| `measurement.invalid_frame` |
| `measurement.too_short` |
| `measurement.unsupported_channels` |
| `monitor.fixed_range_exceeded` |
| `monitor.incomplete_coverage` |
| `monitor.stale` |
| `origin.fingerprint` |
| `origin.selector` |
| `pair.nonfinite` |
| `pair.nonpositive` |
| `pair.unrepresentable_difference` |
| `playback.missing_document` |
| `playback.missing_terminal_outcome` |
| `playback.monitor_in_use` |
| `playback.trashed` |
| `preview.unavailable` |
| `query.local_date` |
| `query.local_order` |
| `query.range_order` |
| `query.study` |
| `query.temporary_files_scope` |
| `recording.budget_exceeded` |
| `recording.cancelled` |
| `recording.decode` |
| `recording.invalid_window` |
| `recording.no_audio_track` |
| `recording.too_short` |
| `recording.unsupported_channels` |
| `recording.unsupported_codec` |
| `recipe.format` |
| `recipe.schema_version` |
| `recipe.size` |
| `recipe.utf16` |
| `recipe.utf8` |
| `recipe.write` |
| `sample_rate.range` |
| `save.history_replacement` |
| `save_feedback.editor_refresh` |
| `save_feedback.editor_reset` |
| `save_feedback.invalid_at_rate` |
| `save_refusal.input` |
| `shutdown.failed` |
| `sound.duration` |
| `sound.fade` |
| `sound.fades_overlap` |
| `sound.peak` |
| `storage.clock_predates_edit` |
| `storage.clock_predates_history` |
| `storage.deleted_after_io` |
| `storage.deleted_durability` |
| `storage.future_history` |
| `storage.membership_read_failed` |
| `storage.membership_update_failed` |
| `storage.modification_precedes_creation` |
| `storage.moved_after_io` |
| `storage.moved_durability` |
| `storage.recovered_move` |
| `storage.removed_memberships` |
| `storage.removed_stage` |
| `storage.retained_stage` |
| `storage.saved_after_io` |
| `storage.saved_durability` |
| `storage.trash_link` |
| `storage.unavailable_history_clock` |
| `structure.identity` |
| `structure.voice_budget` |
| `value.depth` |
| `value.duty` |
| `value.peak` |
| `value.positive` |
| `vocabulary.band` |
| `vocabulary.calendar_field` |
| `vocabulary.carrier_kind` |
| `vocabulary.channel_routing` |
| `vocabulary.channel` |
| `vocabulary.completeness` |
| `vocabulary.condition_role` |
| `vocabulary.container_format` |
| `vocabulary.device_answer` |
| `vocabulary.device_test` |
| `vocabulary.direction` |
| `vocabulary.evidence_scope` |
| `vocabulary.group_by` |
| `vocabulary.measure` |
| `vocabulary.method` |
| `vocabulary.modulation_kind` |
| `vocabulary.operation` |
| `vocabulary.pair_kind` |
| `vocabulary.parameter_id` |
| `vocabulary.population` |
| `vocabulary.rhythm_state` |
| `vocabulary.scope` |
| `vocabulary.slot_role` |
| `vocabulary.sort_by` |
| `vocabulary.status` |
| `voice.depth` |
| `voice.frequency` |
| `voice.peak_dbfs` |
| `voice.pulse` |
| `voice.sideband` |
| `wav.cancelled` |
| `wav.io` |
| `worker.invalid_outcome` |
| `worker.launch` |
| `worker.panicked` |
| `workspace.action_pending` |
| `workspace.audio_playing` |
| `workspace.detached_draft` |
| `workspace.device_playback_unavailable` |
| `workspace.existing_saved_identity` |
| `workspace.exporting` |
| `workspace.file_busy` |
| `workspace.input` |
| `workspace.invalid` |
| `workspace.learning_visible` |
| `workspace.no_audio` |
| `workspace.no_export` |
| `workspace.no_selection` |
| `workspace.no_sound_in_view` |
| `workspace.not_finite` |
| `workspace.prompt_open` |
| `workspace.purge_selection_changed` |
| `workspace.restore_before_playback` |
| `workspace.saved_entry_unreadable` |
| `workspace.selection_changed` |
| `workspace.temporary_required` |
| `workspace.unoffered_answer` |
<!-- diagnostic-codes:end -->

## Library layout

Configuration precedence is explicit absolute CLI override, absolute `AUDITORYLAB_LIBRARY_DIR`, then native per-user application data. Override roots require initialization. A missing default root can be created by first publication; reads never initialize it.

Layout 1 contains:

```text
library.toml                 # layout = 1
recipes/<uuid>.toml           # active User content
trash/<uuid>.toml             # recoverable content
membership.toml              # local Added here / Trashed here timestamps
.library.lock                # persistent cooperative lock
.stage/                      # owned staging artifacts
```

Directory location owns active/Trash membership. Missing local dates are Unknown. A content token is lowercase SHA-256 of exact recipe bytes and excludes directory membership and local timestamps. CLI `--expect` is optional; desktop managed saves use the captured token. Expected tokens are checked even for a no-op.

## Publication and recovery

Managed writes hold the exclusive cooperative lock through read, expected-token/history checks, publication and verification. An operation waits up to 2 seconds for another one to release the lock before reporting `library.busy`. Recipe bytes are published before membership dates. An interruption can lose a local timestamp while retaining readable content.

On Unix, WAV export refuses with `file.insufficient_space` before writing when the staged file’s volume has less free space than the complete WAV size; other platforms perform no free-space check. Writers use an exclusive adjacent stage, synchronize it, check cancellation and publish by no-clobber link or confirmed replacement. Before-publication failure preserves previous bytes. After ambiguous I/O, verified candidate bytes mean saved with a warning; verified previous state means not applied; differing or unreadable state is an error naming the path. Confirmed durability/cleanup warnings remain success. The adapter explicitly synchronizes directory entries on Unix; non-Unix adapters perform no separate directory-sync operation.

Trash/Restore use a no-clobber link then unlink. Same-file links in both directories retain Trash authority; a locked write removes the redundant active link. Different files sharing a UUID remain for explicit reconciliation. Purge confirms absence under the same lock and affects only the chosen Trash entry.

`library check` retains unknown artifacts. Locked writes prune orphan membership rows and recognized abandoned stages, without promoting their contents. Forced termination can leave `.auditorylab-UUID.partial` beside a destination. External Save checks the opened identity and bytes immediately before replacement; an uncooperating writer can still race that final check.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Completed, unchanged or complete empty result; confirmed publication warnings remain success. |
| 1 | Input/output, identity generation or device failure; destination already exists. |
| 2 | Usage, unknown selector, unsupported/invalid recipe or sound, Built-in mutation refusal. |
| 3 | Captured-content conflict, history mismatch or reserved identity. |
| 4 | Busy library or unavailable required locking assurance. |
| 5 | Incomplete discovery or unreadable requested managed content. |
| 130 | Cooperative cancellation before completion, or forced interrupt exit. |

Read-only broken pipes are quiet success. A confirmed mutation remains successful if printing its result fails; stderr reports confirmed publication and the reporting failure. [CLI workflows](cli.md) describe commands and interrupts.

## Recording measurements

CLI JSON schema 4 represents recording identity with `path`, `bytes` and container `format`; successful analysis supplies `recording.analysis`. Successful CLI analysis includes exact integer `frames`, `source_frames` (null when unknown), `start_frame` (inclusive) and `end_frame` (exclusive), then `codec`, `lossy`, `duration_seconds`, `sample_rate`, `channels`, `window` and `envelope_window` (`start_seconds`, `end_seconds`), `resolution_hz`, `envelope_resolution_hz`, `minimum_resolved_envelope_hz`, `minimum_envelope_relative_power`, `tones`, `ear_differences`, `coincident_tones`, `pulsing`, `low_energy`, `stereo`, chart `spectrum` and machine `limits`. Failed work emits a diagnostic without partial analysis. Desktop identification can open undecodable files; Analyze performs decoding.

The opt-in `analyze --format json-with-coverage` adds `recording.analysis.envelope_coverage` to the successful schema-4 payload. Ordinary `--format json` omits this field. For either format, `complete: true` means the recording analysis job finished. A finished job can have unresolved windows, including every window in a carrier band. For example, four-second steady tones at 1 kHz and 23,999.25 Hz sampled at 48 kHz can both return an empty `pulsing` array. The opt-in reports unrestricted windows for the 1 kHz tone and unresolved `whole` and `above100` windows for the near-Nyquist tone.

Each coverage entry has zero-based `channel`, `envelope_band`, `windows`, `narrowed`, and `unresolved`. Counts refer to overlapping source FFT windows, not duration. `narrowed` counts windows whose estimate used a restricted carrier range. `unresolved` counts windows that could not contribute a defensible estimate for that band. The remaining windows had unrestricted coverage, including silence. An empty `pulsing` array with unresolved or narrowed coverage describes only the parts that could be measured. `envelope_window` describes the outer interval after FFT edge trimming. It does not report per-band availability. Failure payloads are the same in both JSON modes.

### Input and selected window

Measurements stream decoded f32 frames at their native sample rate. The absolute start defaults to zero; `--start SECONDS` selects whole seconds from 0 through 86400. At-most duration defaults to 600 seconds; an explicit `--seconds SECONDS` accepts 2 through 3600. Explicit CLI values must be nonempty unsigned ASCII decimal integers. The decoder rate converts them to frame counts by checked multiplication. Selected start/end and trustworthy source extent are retained as exact integer frames; absolute seconds derive once from those counts, avoiding floating-point addition at clipped endpoints. The selected endpoint clips to a trustworthy declared source end; every successful report still contains at least two seconds of actual samples. Unknown/estimated source duration remains absent and is never inferred from window length. EOF before a trustworthy selected endpoint is a decode failure. Reaching the requested endpoint does not validate later packets.

There is no counting pass or reopen: one admitted handle/decoder sequentially skips to the selected frame under a work budget. Buffering starts with at most 2²⁰ source frames per channel, chooses a fitting FFT plan at clean early EOF, and replays that prefix exactly once. Mono/stereo rates of at least 1000 Hz remain separate from synthesis sample-rate admission. Measurement and skipped-frame budgets are each 2³² frames; packet count is at most 2²⁴ and one decoded packet at most 2²² frames. Exceeding a budget refuses the result rather than silently shortening it. These limits support a 3600-second window at 768 kHz and retain sparse RF64/BW64 support without a file-size ceiling. Welch window counters use u64; overlap and the 2³²-frame budget leave them far below overflow. No whole-file sample buffer is retained. Format changes and nonfinite samples are refused.

Cooperative checkpoints cannot interrupt a decoder allocation/call, FFT call or blocked read; these bounds cover owned buffering and application-controlled work, not total third-party allocation or hard wall-clock latency. Pure `core::measurement` results contain no codec, file, job or absolute-placement placeholders. App composes those measurements with validated recording source facts and absolute placement.

Symphonia 0.6.1 decodes PCM WAV, AIFF, FLAC up to 24 bits, MP3, AAC-LC, Vorbis, ALAC and CAF in enabled containers. Opus and 32-bit FLAC receive `recording.unsupported_codec`; the latter avoids a confirmed 33-bit stereo-side-channel decoder defect. HE-AAC/SBR is unsupported; the checked AAC patch rejects non-LC ADTS profiles and in-band SBR before samples can be mistaken for a complete LC decode. Decoder failures include packet position and preserve any previous desktop findings. Numerical checks compare resolved frequencies within one bin and levels within 0.5 dB. Synthesis has its own bit-level contract.

RF64 and BW64 WAV input uses the same streaming sample decoders as RIFF. The patched RIFF reader validates the mandatory first `ds64` chunk, parent/data bounds, sample count and block alignment before decoding. Its retained size table is limited to 4096 entries and the `ds64` chunk to 64 KiB; larger tables receive an explicit unsupported-format diagnostic. Audio payload sizes and offsets remain 64-bit.

### Spectra and tone differences

Tone spectra use periodic Hann Welch windows up to 2²⁰ samples with 50% overlap and a final full window covering any remaining tail. Short inputs use the largest power of two that fits, without padding. Resolution is sample rate divided by actual window length. Each channel reports at most 16 strongest local peaks through 2 kHz, at least 12 dB above the median within ±2 Hz (at least four bins for coarse resolutions). Peaks below −80 dB relative to the strongest PSD bin are omitted. Log-parabolic interpolation locates peaks; integrating the surrounding five bins gives RMS dBFS. Peak-range admission uses the interpolated frequency, including candidates in bins adjacent to either edge. Estimates up to 0.02 bin outside an inclusive edge are snapped to it to allow for Hann log-parabolic interpolation bias; farther estimates are rejected. This applies to the tone ceiling and the admitted envelope-rate range. Closely spaced main lobes can overlap and cannot be reliably separated by interpolation alone.

A binaural-difference candidate has 0.5–100 Hz separation exceeding two tone bins, levels within 6 dB, and each pitch at least 15 dB stronger in its own channel. `coincident_tones` is true only for stereo when every detected peak matches in the other channel within two bins. Neither an empty candidate list nor silence establishes identical channels. IFCN rhythm bands come from core's shared classifier.

### Envelope rates and interpretation

Envelope rates below `minimum_resolved_envelope_hz` are unresolved, not absent. This field is the greater of 0.5 Hz and two envelope bins: the Hann main lobe of a closer peak overlaps DC, so interpolation cannot establish periodicity. Short windows can still resolve faster modulation. Text summaries and Limits state this lower bound; a longer window can improve it until the analysis window-size cap is reached.

Analytic amplitude envelopes normally reuse each Hann-windowed tone spectrum. When a concentrated source-Nyquist peak qualifies for tapered reconstruction, the Whole envelope uses a lower-sidelobe Kaiser taper. The 100 Hz split bands choose their taper as described below. A taper-weighted DC estimate is removed first. Level and low-energy statistics keep the original Hann analysis and DC energy. Frequency-domain bands split at 100 Hz. The analysis evaluates each band's complex signal between source samples before taking its magnitude. Its interpolation grid has at least 32 samples per bandwidth period and at least 2 kHz. A common shift of the band's frequencies does not affect magnitude, so smaller bands can use smaller inverse FFTs. Only contiguous spectral tails with a bounded RMS contribution within 0.003% of the measured mean magnitude can be omitted. Sampling phases reuse a bounded single-precision inverse transform with band scaling and avoid allocating the full interpolated waveform. The source spectrum and envelope accumulation use double precision. Dividing by the analysis taper near the center removes window amplitude from the envelope.

Before sampling the envelopes at 1 kHz, a centered, DC-normalized quintic B-spline filters each envelope. Its kernel is equivalent to six convolved 1 ms rectangular averages, evaluated at the interpolated points around each millisecond center. It uses up to 3 ms of input on either side of a center, preserving the retained central 75% of each audio window. Overlapping windows cover the interval disclosed as `envelope_window`. The filter loses at most 1 dB from DC through 100 Hz and rejects sinusoidal envelope components within 100 Hz of each positive multiple of 1 kHz, through the interpolated Nyquist, by more than 60 dB. Near source Nyquist, the largest edge bin must carry at least 10⁻⁴ of whole spectral power and stand at least 16 times above the mean of the preceding 64 bins before the edge policy applies. Distributed broadband edge energy does not by itself establish an unresolved carrier. For a concentrated edge, signed images are treated as unresolved when the dominant bin is within four FFT bins of the boundary, or when a bin in the closest three bins meets the same material power floor and carries at least one eighth of the largest local bin power. The guard also treats the images as unresolved when the closest three bins and the boundary bin together carry at least 4.5% of the nine-bin edge neighborhood power. This accounts for a nearer component whose power is distributed across bins. The nominal carrier split stays at 100 Hz. The lower band uses the Hann spectrum for both qualification and reconstruction. The upper band uses the Hann spectrum if the Kaiser spectrum raises a concern at the split, keeping the support used for the cut and reconstruction consistent. Its guard checks the three bins on each side for material energy on both sides, with concentration on at least one side. Bin-centered Hann lobes whose three-bin pattern verifies entirely within a band do not count as crossing energy. Distributed broadband energy alone does not establish a crossing lobe. In the affected band, analysis looks up to 32 FFT bins inward for a cut whose surrounding power is at most 10⁻⁶ of the retained band's power. This can preserve actual modulation on separated carriers. If no qualifying cut exists, that band omits the window. Human reports give the actual narrowed and unresolved window counts when they occur. Tone, stereo and level measurements still use the full selected input.

Envelopes use mean-centered Hann Welch spectra with the largest fitting power-of-two window up to 2¹⁸ samples at 1 kHz. Rates from the resolution-dependent lower bound through 100 Hz require 15 dB prominence over that admitted range's median and peak power at least `minimum_envelope_relative_power` (10⁻⁶, −60 dB) times squared mean envelope amplitude. This contrast floor excludes tiny FFT-boundary fluctuations. Very shallow modulation may be missed. Bands carrying less than 10⁻⁸ of the original window’s one-sided Hann spectral energy are omitted to avoid interpreting filter leakage as a separate signal.

Attribution uses only tones in the measured envelope band (the 100 Hz boundary belongs to the lower band). Symmetric sidebands are labeled `modulation`; otherwise a match to two reported pitches within two bins is `beating` with both pitches and `harmonic` (1 for the fundamental). Higher beat harmonics require an observed fundamental and power consistent with the equal-tone envelope model (3 dB allowance), and stop when that model falls below the contrast floor; unmatched rates are `modulation`. Matching uses the coarser tone/envelope resolution. These structural labels cannot establish creator intent; separately synthesized symmetric tones can be mathematically identical to AM.

`low_energy` holds per-channel cumulative PSD fractions below 40, 50, 60, 100 and 300 Hz; the 40 Hz threshold supports device-check comparison. `stereo` holds per-channel peak/RMS dBFS, mean-centered channel correlation and side/mid energy in dB. Undefined or nonfinite logarithmic values serialize as null (including digital silence and zero side energy). Energy fractions are null when that channel’s measured PSD sums to zero. `spectrum` is a bounded log-frequency peak-preserving display projection in dBFS/Hz. Machine limits disclose digital-sample-only measurement, possible missed quiet pairs, pattern attribution rather than intent, and the relative peak floor. Codec loss and both resolutions are explicit fields.

In recording findings, `channel` is zero-based: 0 means mono or left, and 1 means right. Tone `dbfs` is RMS, while `relative_db` compares with the strongest reported tone in that channel. `envelope_band` is `whole`, `below100` or `above100`; a pulsing `cause` is tagged `modulation` or `beating`. Beating includes `first_hz`, `second_hz` and `harmonic` (1 means their direct difference). Band assignments use the shared IFCN convention. Channel correlation ranges from −1 to 1; side/mid uses summed squared L−R versus L+R samples, whose common scaling cancels.

Plain-language recording summaries explain direct tone-difference beating, its harmonics and modulation patterns separately for each channel. Whole-band findings are supplemented by band-specific findings when the same attribution and rate are not already represented within one envelope-resolution bin. Different causes at the same rate remain separate. Summary and detailed findings share the caution that spectral patterns do not establish creator intent; JSON retains the typed causes and full per-band findings.
