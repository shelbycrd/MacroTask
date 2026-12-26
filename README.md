# MacroTask 0.1.1

A compact, portable Windows x64 macro recorder built in Rust using native Win32 APIs. No third-party crates, installer, service, network code, webview, or bundled GUI runtime. The interface is independently designed.

## Build status

Version v0.1.1 adds an original embedded Windows application icon to the v0.1.0 early preview; the earlier 0.2.x and 0.3.x numbers were internal development builds, not published releases. The five-control interface and Settings panel have a refreshed native visual design with larger, rounded buttons. The existing hybrid mouse engine and recording-boundary fixes are unchanged. See [test results](TEST_PLAN.md) for measured executable size and verification. Live playback in cursor-locked applications and stop latency remain unverified. The executable size goal is below the 36,352-byte reference target provided for comparison; this is not a measurement of a locally installed TinyTask version.

## Download and run

1. Open [MacroTask releases](https://github.com/shelbycrd/MacroTask/releases).
2. Download MacroTask.exe directly, or extract the portable ZIP to a writable folder.
3. Close any older instance and launch MacroTask.exe. No Rust toolchain, Visual Studio, installer or administrator privileges are required to use the prebuilt program.
4. Open Settings to configure your shortcuts, and select Save settings. Keep the generated MacroTask.settings file beside the executable to retain preferences.
5. Test Record, Play and Stop using a harmless target window before automating anything important.

The executable is unsigned; Windows may display a reputation or publisher warning. Verify the downloaded file against the SHA-256 checksum provided with the release before running it. Recordings and settings stay local and are not included in the release archive.

The app icon is embedded directly into the executable in five sizes (16, 24, 32, 48 and 128 pixels). No external icon file is required. The original icon source and its reproducible generator are in assets/. The existing Windows SDK resource compiler (rc.exe) handles embedding during the normal build.

## Build prerequisites (Windows 10/11 x64)

1. Install Visual Studio Build Tools with the **Desktop development with C++** workload, MSVC x64 tools and a Windows SDK.
2. Install Rust stable for the MSVC target using rustup.
3. Open a fresh PowerShell, and verify:

    rustc --version
    cargo --version
    rustup target list --installed

If required, use the x64 Native Tools Command Prompt for Visual Studio. Install prerequisites from official sources: https://rustup.rs/ and https://visualstudio.microsoft.com/downloads/ . The build itself is offline once prerequisites are installed.

## Build and benchmark

From the project directory:

    powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
    powershell -NoProfile -ExecutionPolicy Bypass -File .\benchmark.ps1

The build produces dist\MacroTask.exe (standalone portable application), reports bytes, KiB, and SHA-256. If the existing executable cannot be replaced, a versioned executable is produced instead, without closing a potentially unsaved recording. Cargo's target output is target\x86_64-pc-windows-msvc\release\MacroTask.exe.

The benchmark script samples executable size, warm/mixed startup time to a visible main window, idle working set, private memory, and normalized idle CPU. Close other instances first and do not interact with the benchmark window. Optionally pass -ComparisonExe 'C:\path\to\TinyTask.exe' to test an authorized local copy using the same method. See TEST_PLAN.md for recording, playback, and stop tests. Do not distribute an executable that has not passed the build and regression checks. Interactive acceptance is documented separately.

## Controls

The 336 x 80 pixel client area uses a single row of 40-pixel-high native buttons, with rounded owner-drawn surfaces, Segoe UI text, Segoe MDL2 icons, hover/press/focus feedback and a compact status line. The application embeds a Common Controls v6 manifest and requests matching caption styling and rounded window corners when supported by Windows. Only the active Record or Play button becomes Stop. Settings holds secondary controls; new recordings always use the existing hybrid input engine.

| Control | Action |
|---|---|
| Record / Stop (F8 by default) | Begin or finish explicit recording |
| Play / Stop (F9 by default) | Start or interrupt playback |
| Speed | Cycle 0.5x, 1x, 2x, 4x |
| Repeat | Unlimited (∞, default), 1, 2, 5, 10 runs |
| Settings (gear) | Edit shortcuts, toggle always-on-top, open/save .loop recordings |

The repeat count is a compact preset selector, not a custom numeric input. Fixed and continuous repetitions have a 250 ms inter-run gap. Playback starts after a 350 ms launch delay. Use the controls or global shortcuts, then focus a harmless target window. The dedicated Stop shortcut (F10 by default) can interrupt either recording or playback. Registration of that shortcut is required for playback; Settings reports unavailable bindings.

### Settings

The 312 x 302 pixel Settings client area uses the same color palette and button style, larger shortcut fields and clearer spacing. Choose global shortcuts with the native hotkey fields. Record and Play must differ, but Stop may share either. At idle the shared key starts its assigned action; during either operation it stops. Function keys F1–F11 and F13–F24 are supported (F12 is reserved); Ctrl/Alt combinations with letters, numbers and common navigation keys are also supported, with optional Shift. Click Save settings to activate and persist preferences. Close discards unsaved edits. Existing keys are temporarily suspended while editing, and invalid or unavailable combinations display a field-specific red error and cannot be saved. A macro containing an active shortcut chord is refused at playback start so its synthetic input cannot trigger the recorder's controls; change the shortcut to play it. Prefer plain F-keys for recording boundaries so shortcut modifiers are not captured before the control key. The defaults are F8, F9 and F10. Preferences are stored beside the executable in the small `MacroTask.settings` file only when Save settings succeeds, and reloaded automatically on startup. A flushed temporary file is used to replace the prior settings; if saving fails, the prior file is preserved and Settings remains open with an error. Keep the settings file beside the executable. Recordings themselves are never saved automatically. Always-on-top is initially enabled. Open/Save operate on the current recording regardless of unsaved preference edits.

New recordings retain the time from start activation to the final stop, including silence before the first and after the last action at each playback speed. The launch delay is separate from that recorded time. Start with the Record shortcut in the target application and end using Record or Stop. Raw mouse registration begins before first-use buffer allocation; the capture boundary is set before registration, not after it. Input before registration is not capturable, because MacroTask does not capture in the background. Stop drains queued raw input through the original hotkey timestamp, discards newer packets, and reports if the bounded tail cannot be exhausted. Input occurring in the identical Windows clock tick as Stop is retained. Re-record macros created before v0.2.1 to benefit from the corrected boundaries.

## Mouse engine

The **hybrid** engine is automatic for new recordings. Start recording via the Record shortcut in the target application when possible, so the initial pointer anchor belongs to that application. It captures signed RAWMOUSE deltas through WM_INPUT, including movement with unchanged screen coordinates. Mouse transitions and wheel events come from the same packets, with the physical cursor snapshot attached to each queued Windows message as their screen anchor. A path begins with an absolute anchor, starts a new anchor after a 120 ms movement pause, and ends with a final anchor. Relative SendInput uses MOVE_NOCOALESCE; already-matched anchors do not warp the cursor. Absolute raw devices use screen points rather than treating their values as deltas. Raw packets without a device handle are ignored.

The former Desktop/Hybrid selector has been removed. Existing Desktop or Hybrid macro files still replay using their stored event types, but opening an older macro never changes how the next recording is captured. Re-record existing macros to obtain raw movement; previously saved coordinates cannot recover missing mouse deltas. Some touchpads that supply no usable raw device handle may not record motion in the new default mode.

This is an independent implementation informed by the general raw-motion/absolute-anchor technique observed in [OnTyTask](https://github.com/Agzes/OntyTask) and the Windows Raw Input API. It contains no code copied from that project's GPL-licensed implementation. Keep target focus, display arrangement, pointer settings and camera sensitivity unchanged. Windows acceleration, queued input timing, cursor clipping and applications that reject synthetic input can affect replay. Hybrid is not a guarantee of identical game camera motion or exact intermediate desktop pixels.

## Architecture and limits

- Single native Windows message-loop thread; keyboard hooks and raw mouse registration are installed only while recording. The keyboard hook ignores injected input and configured control chords; raw capture excludes packets with no device handle. Capture excludes MacroTask's own controls. Raw registration is removed on stop/shutdown; if removal fails, idle messages are ignored and the app reports an error.
- QueryPerformanceCounter calculates millisecond event offsets, corrected by the estimated queue age from Windows message timestamps. Raw samples are retained individually until the event limit. Windows tick resolution and different keyboard/raw mouse delivery paths mean exact sub-tick timing and cross-device order are not guaranteed. Native SendInput replays keys, relative deltas and mouse actions; SetPhysicalCursorPos handles absolute desktop pixels and anchors. Button/wheel positions and hybrid anchors are verified with GetPhysicalCursorPos. A mismatch stops playback and triggers held-input cleanup. Wait-based scheduling avoids idle busy polling.
- The process requests per-monitor DPI awareness v2 before creating windows, with v1 fallback. Multi-monitor/high-DPI live validation is pending; the fixed compact layout is still sized in pixels.
- Up to 100,000 events and 24 hours per recording. The 2.4 MB buffer includes a temporary in-memory timestamp per event for precise stop filtering; these source ticks are not saved. It is allocated on the first recording or load, before any events are written. File validation uses a temporary buffer and only replaces the active recording after validation.
- Playback tracks synthetic held inputs and attempts to release them on stop, failure, loop completion or clean shutdown. OS input restrictions, crashes, loss of focus, and abrupt termination can prevent cleanup. It cannot guarantee release under those conditions.
- Global screen coordinates are not semantic UI selectors; moving windows, changing DPI or displays, and unexpected dialogs can change the result. Mouse movements and keystrokes targeted at the application's own interface are intentionally excluded.
- Windows may reject synthetic input to elevated, secure, or protected applications. No elevation or bypass is implemented.
- No passwords, sensitive input, unknown recordings, or automated actions forbidden by the target application. Macro files are plaintext binary. No recording data is uploaded or automatically persisted; shortcut and pin preferences are saved only on explicit Save settings.

## Macro formats v1, v2 and v3

The .loop extension and both legacy formats remain supported and are saved in their original format when re-saved. New recordings use LOP3. All fields are little-endian. The first 8 bytes are 4-byte magic (LOP1, LOP2 or LOP3) and event count (u32). LOP3 adds duration in milliseconds (u32) and recording mode (u32, 0=Desktop, 1=Hybrid) before event data. Each event is 20 bytes: timestamp (u32 milliseconds), kind (u32), a (i32), b (i32), c (u32). Kind 1 uses virtual key, scan code, extended/up flags; mouse kinds use supported WM_MOUSE* message codes, X, Y and mouseData. Hybrid formats support kind 2 (signed relative X/Y, c=0, at least one nonzero delta) and kind 3 (absolute point anchor, c=0, including valid (0,0)). LOP1 and LOP2 cannot preserve an independent stop time; playback ends after the final event. Old builds cannot open LOP3. The loader stages and validates data before replacing the existing macro. Invalid duration/mode, unknown event types, invalid fields, excess count, truncated files, trailing bytes and out-of-order timestamps are rejected. Saving currently writes directly to the selected destination; it is not an atomic replace.

## Files

- `src/main.rs`: no_std crate root and module wiring
- `src/app.rs`: native window bootstrap, hotkey registration and message loop
- `src/ui.rs`: native controls, layout, status updates and command routing
- `src/theme.rs`: shared native GDI control styling, typography and optional DWM styling
- `src/settings.rs`: native Settings panel and portable preferences
- `src/shortcuts.rs`: global shortcut registration, validation and replay conflict checks
- `src/state.rs`: shared single-threaded event buffers, timing and application state
- `src/recorder.rs`: explicit recording lifecycle and input hooks
- `src/playback.rs`: timed playback and injected-input cleanup
- `src/macro_file.rs`: validated `.loop` loading and saving
- `src/win32.rs`: native Windows FFI types and declarations
- `src/runtime.rs`: no-CRT memory primitives and panic handler
- Cargo.toml / .cargo/config.toml: dependency-free native x64 build and size-oriented linker options
- `app.manifest` / `build.rs`: embedded native Common Controls v6 manifest
- build.ps1: offline release build and packaging
- benchmark.ps1: controlled process metrics, optional local comparison
- TEST_PLAN.md: functional acceptance tests and current verification status
- AGENTS.md: development conventions

Generated binaries, build output and recorded macros are intentionally excluded from version control. Cargo.lock and the shared .cargo/config.toml are tracked for reproducible builds.
