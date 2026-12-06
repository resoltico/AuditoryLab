# Dependency integration

The workspace patches toolkit focus and window behavior, Windows UI Automation, and two Symphonia readers. The application uses toolkit font selection, fallback shaping and X11 DPI. It embeds no fonts of its own. Winit's Wayland decorations embed Cantarell, which packaging credits under its SIL Open Font License.

[patches.toml](patches.toml) records the source archives, SHA-256 digests and a nonempty `issues` array of distinct Auditory Lab issue URLs for each patch. [patches/](patches/) contains the exact unified diffs. Vendored source must equal its authenticated archive with the corresponding patch applied. Archive `Cargo.lock` files are retained when present.

```sh
cargo xtask verify-vendor
```

The verifier authenticates archives before extraction, compares every source byte and checks Cargo resolution for both products on every target in `xtask/src/targets.rs`. Temporary extraction stays under `target/tmp`; authenticated archives stay under `target/vendor-review` until cleanup. Symlinks, unexpected additions, missing changes and registry resolutions that bypass a patch fail. Only Cargo metadata and compiler outputs are excluded. `curl`, Git and the pinned Rust toolchain are required.

## Patched behavior

| Component | Maintained behavior | Qualification |
| --- | --- | --- |
| [Slint core · retired focus](https://github.com/resoltico/AuditoryLab/issues/45) | A retained input cannot keep focus after its model row or conditional parent is removed. | `control_focus_scrolls_into_view` and `retired_component_callbacks_stay_retired_after_undo`. |
| [Slint core · accumulated clips](https://github.com/resoltico/AuditoryLab/issues/46) | Focus survives scroll clipping by intersecting ancestor clips in order. | `partly_scrolled_editor_keeps_focus_through_keys`. |
| [Slint core · oversized focus reveal](https://github.com/resoltico/AuditoryLab/issues/52) | Keyboard focus reveals an oversized control across the available viewport. | `tab_reveals_oversized_control_in_short_window` and `reveal_bounds_tests`. |
| [Slint Winit backend and Winit · AppKit termination](https://github.com/resoltico/AuditoryLab/issues/47) | The toolkit delegate defers native quit requests while the application resolves unsaved edits. | Winit `termination_tests` and the [macOS Dock Quit operator check](../crates/gui/native/README.md#macos-dock-quit-operator-check). |
| [Winit · Wayland modeless parent](https://github.com/resoltico/AuditoryLab/issues/48) | Details requests the current Wayland parent without making the window modal. | The [Wayland Details operator check](../crates/gui/native/README.md#wayland-details-parent). |
| [AccessKit Windows · typed selection arrays](https://github.com/resoltico/AuditoryLab/issues/49) | UIA selection arrays preserve typed provider pointers, IIDs and COM reference ownership. | `selection_tests` and the [Windows UI Automation harness](../crates/gui/native/windows.ps1). |
| [AccessKit Windows · unsupported text search](https://github.com/resoltico/AuditoryLab/issues/53) | Unimplemented text range searches return a failure HRESULT. | `unsupported_range_searches_return_failure_hresult` in `selection_tests`. |
| [Symphonia AAC · unsupported features](https://github.com/resoltico/AuditoryLab/issues/50) | Non-LC ADTS profiles and in-band SBR are refused before returning incomplete decode results. | `unsupported_aac_profiles_name_the_supported_profile` and `in_band_sbr_is_refused_instead_of_returning_only_the_lc_core`. |
| [Symphonia RIFF · RF64/BW64 bounds](https://github.com/resoltico/AuditoryLab/issues/51) | RF64/BW64 ds64 lengths use checked bounds and bounded table metadata. | `rf64_and_bw64_decode_exporter_samples_and_reject_invalid_sizes` and `rf64_seeks_and_reads_past_four_gibibytes_without_copying_the_payload`. |

Application widgets use `ensure-visible(ScrollBehavior.instant)` on their own rectangles when focused, and Library rows use that same public API. Slint owns caret scrolling and native smooth-scrolling requests. Focus validity intersects clipping rectangles through the ancestor chain; active-row checks reject retained controls from retired rows.

Application buttons use [the app-owned component](../crates/gui/ui/button.slint). It retains toolkit rendering and focus, gives every button one height that follows the window's text size, exposes one accessible button, and forwards toolkit activation to its `triggered` application callback. The toolkit owns disabled-input admission, including accessibility actions. `accessibility_presses_respect_disabled_buttons` exercises this component through the production accessibility action.

The macOS application menu's About item opens the application's window containing its project and license actions. AppKit termination is intercepted through Winit's own application delegate; the delegate is not replaced. Repeated Quit joins one pending request; unavailable or abandoned handlers deny it.

## Modifications to Slint

Auditory Lab modified the following crates on 2026-12-05 for distribution under Slint's GPL-3.0-only option. The linked diffs identify the modified files and preserve the original notices.

- [i-slint-core 1.19.1](patches/i-slint-core.patch) validates focus against active dynamic ancestors and accumulated clipping, and reveals oversized targets across the viewport.
- [i-slint-backend-winit 1.19.1](patches/i-slint-backend-winit.patch) routes native AppKit termination requests to the application handler.

## Dependency boundaries

[Cargo.toml](../Cargo.toml) and [Cargo.lock](../Cargo.lock) pin the same Slint version for the compiler, core and backend. The backend uses Slint's Winit 0.30 API. Slint and Winit handle native modifier changes, including releasing keys the platform no longer reports as held. Slint owns shaped caret geometry and scrolling. Slint's build script and procedural macros use the registry executor. The runtime dependency view uses `cargo tree -e normal,no-proc-macro` and excludes `pin-utils` for both products. The [maintenance advisory exception](../deny.toml) is removed when Slint's build tools leave `pin-utils`.

Modeless parent-request retention belongs to the [Details binding](../crates/gui/src/details_parent.rs). It requests a parent with current native handles and releases those handles before Slint can retire the surface. Wayland's xdg-shell parent request is separate from the xdg-foreign handles used by file choosers.

## Checks

The workspace GUI tests exercise the production controls and retained focus and input behavior. The [native graphical harness](../crates/gui/native/README.md) exercises the registry Unix accessibility adapter, native focus and input, and file-chooser parent handles on X11 and Wayland. The Windows harness exercises native UIA across process boundaries.

The oversized reveal test tabs to a button at 44 px text size in a 120 px window. With the patch the button covers the 84 px viewport. Without it, Tab focuses the button but leaves 52 px of the viewport uncovered. The core `reveal_bounds_tests` check scroll limits and nonfinite inputs independently of widget behavior:

```sh
CARGO_TARGET_DIR="$PWD/target/vendor-tests" cargo test --locked --manifest-path third_party/i-slint-core/Cargo.toml --no-default-features --features std --lib reveal_bounds_tests
```

Qualification of upstream multiline extents uses the full GUI suite on macOS, Linux and Windows.

On Windows, provider-array tests exercise the native SAFEARRAY ABI and reference ownership:

```sh
CARGO_TARGET_DIR="$PWD/target/vendor-tests" cargo test --manifest-path third_party/accesskit_windows/Cargo.toml --lib --locked selection_tests
```

The Windows patch preserves `ITextRangeProvider` and `IRawElementProviderSimple` pointers where UIA contracts require those interfaces. Canonical `IUnknown` identity is a different pointer/vtable for the resolved `windows-implement`; returning it in a typed selection array can crash clients reading selected text. `SafeArrayPutElement` retains the supplied interface and AddRefs it; `SafeArrayCreateVectorEx` retains the corresponding typed IID in the descriptor across COM/UIA boundaries. In-process pointer/lifetime checks and the actual out-of-process UIA text/selection harness prove different boundaries; neither substitutes for the other. Ordinary `GetPatternProvider` identity handling is unchanged. Unsupported optional text-range searches return `E_NOTIMPL`; returning an empty Rust error would encode `S_OK` without initializing the output interface. The adapter's original licenses and archive lockfile remain intact.

On macOS, termination state tests exercise the request implementation:

```sh
CARGO_TARGET_DIR="$PWD/target/vendor-tests" cargo test --manifest-path third_party/winit/Cargo.toml --lib --locked termination
```

Linux X11 scaling follows Xft DPI through Winit. The GNOME Wayland text-scaling reader obtains `text-scaling-factor` through GLib's `gsettings` utility because the toolkit's font-name preference does not include that factor. The reader runs on one worker with bounded process waits; no native font-family parsing or Pango/GTK loading is involved. Native backend identity determines whether the reader starts, so an X11 window does not apply the factor twice. macOS reads AppKit’s `systemFontSize`; its supported-app preferred-reading-size control is not an input to this adapter. Windows uses message-font metrics at 96 DPI. The [desktop guide](../docs/desktop.md#appearance-typography-and-accessibility) describes user-facing behavior.
