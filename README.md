# MacroTask 0.2.0

A compact, portable Windows x64 macro recorder built in Rust using native Win32 APIs. No third-party crates, installer, service, network code, webview, or bundled GUI runtime. The interface is independently designed.

## Build status

Early development (v0.2.0). The new hybrid mouse engine builds offline using Rust stable x64 MSVC. See [test results](TEST_PLAN.md) for measured executable size and verification. Live playback in cursor-locked applications and stop latency remain unverified. The executable size goal is below the 36,352-byte reference target provided for comparison; this is not a measurement of a locally installed TinyTask version.

## Prerequisites (Windows 10/11 x64)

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
| Hybrid / Desktop | Set the mouse capture method for the next recording (Hybrid is the default) |

The repeat count is a compact preset selector, not a custom numeric input. Fixed and continuous repetitions have a 250 ms inter-run gap. Playback starts after a 350 ms launch delay. Use the controls or global shortcuts, then focus a harmless target window. F10 registration is required for playback; other unavailable shortcuts are reported.

## Mouse engine

Use **Hybrid** for physical mouse motion, dragging and cursor-locked camera controls. Start recording via F8 in the target application when possible, so the initial pointer anchor belongs to that application. Hybrid captures signed RAWMOUSE deltas through WM_INPUT, including movement with unchanged screen coordinates. Mouse transitions and wheel events come from the same packets, with the physical cursor snapshot attached to each queued Windows message as their screen anchor. A path begins with an absolute anchor, starts a new anchor after a 120 ms movement pause, and ends with a final anchor. Relative SendInput uses MOVE_NOCOALESCE; already-matched anchors do not warp the cursor. Absolute raw devices use screen points rather than treating their values as deltas. Raw packets without a device handle are ignored.

Use **Desktop** if exact screen pixels are more important than physical mouse deltas, or if a device does not supply supported raw input (including some touchpads). It preserves the low-level mouse hook and absolute physical positioning from v0.1.0. Re-record existing macros in Hybrid to obtain raw movement; previously saved coordinates cannot recover missing mouse deltas. Selecting a mode changes the next recording only; playing a loaded or recorded macro uses its stored event types automatically. Loading also selects that macro's capture mode for the next recording.

This is an independent implementation informed by the general raw-motion/absolute-anchor technique observed in [OnTyTask](https://github.com/Agzes/OntyTask) and the Windows Raw Input API. It contains no code copied from that project's GPL-licensed implementation. Keep target focus, display arrangement, pointer settings and camera sensitivity unchanged. Windows acceleration, queued input timing, cursor clipping and applications that reject synthetic input can affect replay. Hybrid is not a guarantee of identical game camera motion or exact intermediate desktop pixels.

## Architecture and limits

- Single native Windows message-loop thread; hooks and raw mouse registration are installed only while recording. Keyboard and Desktop mouse hooks ignore injected input; Hybrid excludes raw packets with no device handle. Capture excludes MacroTask's own controls. Raw registration is removed on stop/shutdown; if removal fails, idle messages are ignored and the app reports an error.
- QueryPerformanceCounter calculates millisecond event offsets; raw samples are retained individually until the event limit. Keyboard hook delivery and queued raw mouse packets have different delivery paths, so precise cross-device order at very short intervals is not guaranteed. Native SendInput replays keys, relative deltas and mouse actions; SetPhysicalCursorPos handles absolute desktop pixels and anchors. Button/wheel positions and hybrid anchors are verified with GetPhysicalCursorPos. A mismatch stops playback and triggers held-input cleanup. Wait-based scheduling avoids idle busy polling.
- The process requests per-monitor DPI awareness v2 before creating windows, with v1 fallback. Multi-monitor/high-DPI live validation is pending; the fixed compact layout is still sized in pixels.
- Up to 100,000 events and 24 hours per recording. The 2 MB capture buffer is allocated before recording or on load. File validation uses a temporary buffer and only replaces the active recording after validation.
- Playback tracks synthetic held inputs and attempts to release them on stop, failure, loop completion or clean shutdown. OS input restrictions, crashes, loss of focus, and abrupt termination can prevent cleanup. It cannot guarantee release under those conditions.
- Global screen coordinates are not semantic UI selectors; moving windows, changing DPI or displays, and unexpected dialogs can change the result. Mouse movements and keystrokes targeted at the application's own interface are intentionally excluded.
- Windows may reject synthetic input to elevated, secure, or protected applications. No elevation or bypass is implemented.
- No passwords, sensitive input, unknown recordings, or automated actions forbidden by the target application. Macro files are plaintext binary. No data is uploaded or automatically persisted.

## Macro formats v1 and v2

The .loop extension and existing LOP1 files remain supported; Desktop saves LOP1 and Hybrid saves LOP2. Binary little-endian layout: 4-byte magic LOP1 or LOP2, 4-byte event count, followed by that many 20-byte events containing timestamp (u32 milliseconds), kind (u32), a (i32), b (i32), c (u32). Kind 1 uses virtual key, scan code, extended/up flags; mouse kinds use supported WM_MOUSE* message codes, X, Y and mouseData. LOP2 adds kind 2 (signed relative X/Y, c=0, at least one nonzero delta) and kind 3 (absolute point anchor, c=0, including valid (0,0)). LOP1 readers will reject LOP2, and LOP1 files cannot contain the new kinds. The loader stages and validates data before replacing the existing macro. Unknown event types, invalid fields, excess count, truncated files, trailing bytes and out-of-order timestamps are rejected. Saving currently writes directly to the selected destination; it is not an atomic replace.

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
