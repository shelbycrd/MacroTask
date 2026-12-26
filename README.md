# MacroTask 0.1.0

A compact, portable Windows x64 macro recorder built in Rust using native Win32 APIs. No third-party crates, installer, service, network code, webview, or bundled GUI runtime. The interface is independently designed.

## Build status

Early development (v0.1.0). Offline release builds now succeed using Rust stable x64 MSVC. The compact build measures 15,872 bytes (15.5 KiB). Live playback and stop latency remain unverified. See [test results](TEST_PLAN.md). The executable size goal is below the 36,352-byte reference target provided for comparison; this is not a measurement of a locally installed TinyTask version.

## Prerequisites (Windows x64)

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

The build produces dist\MacroTask.exe (standalone portable application), reports bytes, KiB, and SHA-256. Cargo's target output is target\x86_64-pc-windows-msvc\release\MacroTask.exe.

The benchmark script samples executable size, warm/mixed startup time to a visible main window, idle working set, private memory, and normalized idle CPU. Close other instances first and do not interact with the benchmark window. Optionally pass -ComparisonExe 'C:\path\to\TinyTask.exe' to test an authorized local copy using the same method. See TEST_PLAN.md for recording, playback, and stop tests. Do not distribute an unverified executable.

## Controls

The 284 x 82 client area uses native buttons with Segoe MDL2 icons. The gauge changes speed, the arrows change repetitions and the pin toggles always-on-top. If F10 is unavailable, free the shortcut in the other application and reopen MacroTask. The Stop button can still end recording.

| Control | Action |
|---|---|
| Record F8 / End F8 | Begin or finish explicit recording |
| Play F9 | Play the current recording |
| Stop F10 | Interrupt recording or playback |
| Open / Save | Load or save a .loop macro |
| Speed | Cycle 0.5x, 1x, 2x, 4x |
| Repeat | Cycle Once, 2 runs, 5 runs, 10 runs, continuous Loop |
| Pin (On/Off) | Toggle always-on-top (initially on) |

The repeat count is a compact preset selector, not a custom numeric input. Fixed and continuous repetitions have a 250 ms inter-run gap. Playback starts after a 350 ms launch delay. Use the controls or global shortcuts, then focus a harmless target window. F10 registration is required for playback; other unavailable shortcuts are reported.

## Architecture and limits

- Single native Windows message-loop thread; low-level Win32 hooks are installed only while recording. Hooks ignore other injected input and MacroTask's own controls.
- QueryPerformanceCounter calculates millisecond event offsets. Native SendInput replays keys and mouse actions; SetPhysicalCursorPos replays absolute desktop pixels, independent of the starting pointer position. Before a button or wheel event, GetPhysicalCursorPos checks that the pointer reached the recorded pixel. A mismatch stops playback and triggers held-input cleanup. Keep monitor layout and target locations fixed. Wait-based scheduling avoids idle busy polling.
- Up to 100,000 events and 24 hours per recording. The 2 MB capture buffer is allocated before recording or on load. File validation uses a temporary buffer and only replaces the active recording after validation.
- Playback tracks synthetic held inputs and attempts to release them on stop, failure, loop completion or clean shutdown. OS input restrictions, crashes, loss of focus, and abrupt termination can prevent cleanup. It cannot guarantee release under those conditions.
- Global screen coordinates are not semantic UI selectors; moving windows, changing DPI or displays, and unexpected dialogs can change the result. Mouse movements and keystrokes targeted at the application's own interface are intentionally excluded.
- Windows may reject synthetic input to elevated, secure, or protected applications. No elevation or bypass is implemented.
- No passwords, sensitive input, unknown recordings, or automated actions forbidden by the target application. Macro files are plaintext binary. No data is uploaded or automatically persisted.

## Macro format v1

The existing .loop extension and LOP1 magic are deliberately retained for migration compatibility. Binary little-endian layout: 4-byte magic LOP1, 4-byte event count, followed by that many 20-byte events containing timestamp (u32 milliseconds), kind (u32), a (i32), b (i32), c (u32). Kind 1 uses virtual key, scan code, extended/up flags; mouse kinds use supported WM_MOUSE* message codes, X, Y and mouseData. The loader stages and validates data before replacing the existing macro. Unknown event types, invalid fields, excess count, truncated files, trailing bytes and out-of-order timestamps are rejected. Saving currently writes directly to the selected destination; it is not an atomic replace.

## Files

- `src/main.rs`: no_std crate root and module wiring
- `src/app.rs`: native window bootstrap, hotkey registration and message loop
- `src/ui.rs`: native controls, layout, status updates and command routing
- `src/state.rs`: shared single-threaded event buffers, timing and application state
- `src/recorder.rs`: explicit recording lifecycle and input hooks
- `src/playback.rs`: timed playback and injected-input cleanup
- `src/macro_file.rs`: validated `.loop` loading and saving
- `src/win32.rs`: native Windows FFI types and declarations
- `src/runtime.rs`: no-CRT memory primitives and panic handler
- Cargo.toml / .cargo/config.toml: dependency-free native x64 build and size-oriented linker options
- build.ps1: offline release build and packaging
- benchmark.ps1: controlled process metrics, optional local comparison
- TEST_PLAN.md: functional acceptance tests and current verification status
- AGENTS.md: development conventions

Generated binaries, build output and recorded macros are intentionally excluded from version control. Cargo.lock and the shared .cargo/config.toml are tracked for reproducible builds.
