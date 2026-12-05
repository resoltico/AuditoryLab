# Native graphical qualification

These bounded scripts drive the production debug GUI through OS accessibility providers and native keyboard input. They use isolated libraries/configuration, no application callbacks or audio actions, and no offscreen Slint renderer. `AUDITORYLAB_NATIVE_QA_DIRECTORY` is a private debug-only configuration seam absent from distributed builds. Initialize the isolated library with the ordinary CLI first; its production executable must be beside the GUI binary.

Linux requires a private D-Bus session, AT-SPI registry, GTK desktop portal, X11 display/authorization, Openbox, `xprop`/`xwininfo`, `xdotool` and system Python with `pyatspi` and Pillow. A separate Wayland case additionally uses real nested Sway/Pixman with verified xdg-foreign v2 export/import protocols. The outer X11 display supplies compositor input/output; it is not the Wayland implementation. AuditoryLab must still render actual NativeOpenGL frames through production Winit/FemtoVG. Hosted Xvfb provides no DRM render FD, so CPU composition is separate from the application's GL requirement.

```sh
scratch="$PWD/target/native-x11"
mkdir -p "$scratch"
target/debug/auditorylab --library-dir "$scratch/library" library init
timeout 240s dbus-run-session -- xvfb-run --auto-servernum --server-args='-screen 0 1920x1200x24 +extension GLX' bash crates/gui/native/linux-session.sh x11 "$PWD/target/debug/auditorylab-gui" "$PWD/crates/core/tests/fixtures/recipes/custom-derived-pair.toml" "$scratch"
```

Use `wayland` and distinct scratch for the second case. Both verify actual provider operation names, rendered geometry/pixels, native multiline input/modifier selection, current native chooser cancellation/reopening, exact location input, actual selected `My 3 Hz pair`, and nonempty protocol-specific portal parents. GTK's location shortcut is scoped to its Files content; its location entry exposes editable AT-SPI TEXT.

Wayland additionally opens a real chooser before and after a private one-shot main-window hide/show. Actual NativeOpenGL frame traces, surface destruction/creation/toplevel binding, fresh provider names and fresh actual portal parents must pass. The trace parser correlates actual portal tokens with exported handles and their surfaces; it allows legal numeric ID reuse and rejects decoy destruction. Independent literal trace controls run before the native session and do not substitute for it.

Both Linux sessions and Windows send actual Ctrl+S while the multiline notes field has keyboard focus. They require unchanged literal editor text and exactly one active User record: the ordinary CLI and actual canonical recipe file must agree on identity and notes. Clearing the notes and saving again must update that same record with a changed version before chooser qualification. Linux parses the persisted TOML with Python's standard library; Windows uses the CLI's validated canonical output and two fixed literal notes fixtures, with no added parser dependency. Results include document identity, version, file hash and both notes witnesses. These native checks complement the production admission tests for single queued saves and disabled/busy/staged states. The Linux harness requests the whole AT-SPI document in one call so a keyboard edit cannot invalidate a previously read character count.

Windows requires an interactive desktop, native keyboard access and the hosted MSVC/Windows SDK. Run `prepare-windows-control.ps1` before `windows.ps1 -Binary PATH -Fixture PATH -Scratch PATH`. The former compiles a narrow official-SDK MTA client under `target/native-ui-control`; it exposes no application endpoint and sends no input. The GUI driver uses native Ctrl+A, and the COM client always requires actual document text, empty end-caret GetText, full-selection endpoints and complete UTF-16 content equal to both the document and an independent input literal. It logs only HRESULTs, counts, endpoints and lengths. There are no skips, fallback clients or optional assertions.

Working Framework UIA bindings retain operation-name, Value, focus, geometry, actual common-dialog ownership/cancel/open and actual selected-fixture checks. Their installed Microsoft stock proxies initialize through the documented [ClientSettings startup API](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.clientsettings.registerclientsideproviderassembly?view=netframework-4.8.1), called from one small typed non-inlined boundary required by the Framework loader's declaring-type stack walk. No application proxy is supplied.

Windows graphical qualification requires OpenGL 2.0 or later. `prepare-windows-mesa.ps1` supplies a private test-only Mesa WGL runtime for hosted sessions. [windows-mesa.json](windows-mesa.json) pins official MSYS2 Mesa 26.2.6 and its inspected transitive PE import closure: 14 exact authenticated packages/15 DLLs. Archives/extractions stay in `target/native-driver-runtime`, DLLs only beside the debug executable, and small delivered-hash/package metadata in failure evidence. Separate distribution jobs/profile outputs receive no driver binaries. The native process uses llvmpipe and verifies the loaded app-local driver; production Winit/FemtoVG and its OpenGL 2.0 refusal remain intact. [Mesa delegates binaries to distributions](https://docs.mesa3d.org/precompiled.html); [MSYS2's package owner](https://packages.msys2.org/packages/mingw-w64-x86_64-mesa) supplies versions, digests, licenses and source-build records.

## Windows interoperability limitation

The managed `UIAutomationClient` GetSelection/UiaHTextRangeFromVariant conversion path is not supported for this adapter on Windows Server 2022; it can return invalid range handles. This does not qualify as a working text-selection integration path.

Required text-range qualification uses Microsoft's [public COM SDK selection API](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextpattern-getselection), with actual native input, exact caret/full-selection endpoints and complete selected content. Producer typed-interface/IID/ownership and failure-HRESULT unit controls complement that graphical integration check; they do not replace it.

Native waits and task-owned cleanup are bounded; CI also limits the outer process. Missing sessions/providers/controls fail rather than skip. Preserve small useful failure evidence and the final ledger, then remove passing task scratch. macOS AppKit repeated Quit with Save/Discard/Cancel is an operator check in an isolated native session; the automated graphical jobs cover Linux and Windows. Record its source identity and actual outcomes before release. Syntax checks and prepared harnesses are not native qualification: CI must exercise the delivered source.

X11 parent qualification obtains the showing main window's nonzero XID independently from the native X server using its exact process ID and title before every chooser request. It parses the first parent argument of each actual portal OpenFile call and requires that exact observed XID; captions, options and unrelated messages cannot substitute. The current native GTK chooser's XID/PID and `WM_TRANSIENT_FOR` are recorded; a published transient must identify that same main XID, while an unavailable property is explicit. Literal empty, zero, foreign and decoy controls run in the fast lint gate. These parser controls do not replace a source-bound native session.


## Wayland Details parent

In a nested Sway session, run the debug app with the initialized isolated library used above and use the session’s `WAYLAND_DISPLAY` and set `WAYLAND_DEBUG=client`. Open Audio Details from the Workbench. Interact with the main window while Details is open. Close and reopen Details and check that it stays above the main window and that main-window input still works. In the client protocol trace, each newly shown Details toplevel must send `xdg_toplevel.set_parent` with the current main toplevel. Record the source identity and trace. The automatic portal check above verifies a separate protocol operation.

## macOS Dock Quit operator check

Start a build with an isolated home and library. Make an unsaved recipe edit. Choose Quit from the app's Dock menu, then Cancel, and verify that the window and edit stay open. Choose Dock Quit again, then Discard, and verify that the process exits. Record the source identity and both outcomes. This exercises AppKit termination through Winit's delegate.
