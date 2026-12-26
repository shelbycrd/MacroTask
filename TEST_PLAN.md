# MacroTask - Verification and acceptance plan

## Actual verification (2026-12-26)

| Check | Result |
|---|---|
| Original archive located and extracted | Passed |
| Original archive retained | Passed |
| Cargo package, executable, entry symbol and window name updated | Source-level pass |
| Offline MSVC build, formatting and cargo check | Passed. 15,360 bytes, zero dependencies |
| Live UI | Record, Stop, speed, repeat, pin, shutdown and F10 conflict warning checked. Playback disabled while F10 unavailable. |
| Isolated checks | Two tests passed. Synthetic hooks and clock, simulated input delivery, real Windows file I/O. All 16 finite speed/repeat combinations, continuous repeat interruption, held-input cleanup, macro round trip, six malformed files, limits and shortcut guards. |
| Live replay, timing fidelity and emergency stop latency | Unverified with F10 unavailable. Further checks below remain pending. |

### Reproduce the isolated tests

From the repository root after building, run the following in PowerShell. Direct rustc invocation avoids the GUI linker entry point for this console test harness.

    rustc --edition=2021 --test src/main.rs -o target/checks.exe
    .\target\checks.exe

### Compact build benchmark

Windows 10.0.26300, 12 logical processors. Five launches, three seconds idle per run. All five closed cleanly. Startup samples in ms were 359.73, 130.46, 107.83, 118.54 and 125.36. Median startup was 125.36 ms, working set 14,786,560 bytes, private memory 2,326,528 bytes and normalized idle CPU 0.0000% at sample precision. The earlier three-run compact build with static buffers used 5,812,224 private bytes and 9,932,800 working-set bytes at the median. Private memory fell while the measured working set rose. These short samples do not establish long-term performance.

## Functional acceptance

Use a harmless test target (a fresh Notepad document or a dedicated input logger). Close production applications. Test under normal user privileges, not an elevated session.

1. Build offline; verify GUI subsystem and standalone startup without a console. Test all controls at 100%, 125% and 150% scaling.
2. Check initial pin and both toggle states by focusing another non-topmost window.
3. Record a known string via F8, pause predictably between characters, end via F8; replay via F9. Compare exact text and all down/up pairs.
4. Record mouse paths, left/right/middle buttons, X buttons, vertical/horizontal wheel and a drag. Replay in an identical layout, including negative multi-monitor coordinates.
5. Play at every speed; compare observed inter-event timings to scaled recorded timestamps. Verify at least 20 timestamped events per speed and report median, p95, max absolute timing error and missing events using a controlled input logger. Recording accuracy should compare the saved timestamps/types/coordinates to an independently timestamped source, not the recorder's own output.
6. Verify exactly 1/2/5/10 iterations, plus continuous until F10. Count complete iterations in the target. Verify initial 350 ms delay and 250 ms inter-run gap separately.
7. Stop during held keyboard and mouse input, initial delay, a long wait, a dense batch, and the inter-run gap; repeat at least 10 trials each. Check residual held inputs independently, report passed/total and F10-to-last-injected-event latency. Check Stop button and clean close too. No synthetic events should be emitted after cleanup.
8. Reserve F10 with another app or start a second MacroTask; verify playback disabled if F10 registration failed.
9. Open a file dialog and press F8/F9/F10. Verify no recording or playback starts. Cancel it and verify controls remain usable.
10. Save and reload, then save to a new path; compare bytes. Test truncated, extra bytes, invalid magic/count/kind/time/flags and out-of-order timestamps. Verify old recording remains after failed load.
11. Verify idle never installs recording hooks or records; exercise start/stop repeatedly and inspect all hook handles/debug output in an instrumented build if needed. Verify no network activity.
12. Verify recording ends cleanly with full storage; simulate the 24h timer with an instrumented test rather than waiting 24h.
13. Test Windows input restrictions without bypassing them; check blocked state and clean recovery where allowed. Never assume synthetic releases are guaranteed against OS restrictions.

## Performance reporting

Run benchmark.ps1 on an interactive Windows x64 desktop without other recorder instances. Startup is elapsed wall clock from process launch until the process exposes a main window, not cold boot or exact first paint. CPU is total process CPU delta / wall time / logical processor count; memory is working set and private bytes after a quiet settling period. Script uses multiple launches; baseline comparison is optional and only for a user-provided local TinyTask executable. Note hardware, Windows version, run count, and sample duration. The 36,352-byte reference is a goal, not a verified baseline.

## Physical cursor update

The new offline build is 15,872 bytes. Earlier startup and memory figures above describe the preceding build. Simulated checks verify absolute moves, button events and scrolling from two starting positions, including negative coordinates. Clipped positioning suppresses the click. Desktop validation was blocked by Windows error 5 (access denied) on SetPhysicalCursorPos in the managed shell. To run the opt-in movement-only check after compiling the tests, release the mouse buttons and run:

    .\target\checks.exe --ignored physical_pixel_roundtrip --nocapture

For live acceptance, record a click on a fixed marker in a disposable drawing. Start playback from opposite corners and compare the landing pixels at each display scaling setting. Use a fresh recording after changing the display layout.

## Hybrid engine update (v0.2.0, 2026-12-26)

| Check | Result |
|---|---|
| Offline release build and cargo check | Pass; 17,920 bytes (17.5 KiB), zero external crates |
| Raw Win32 structures | x64 compile-time size assertions for RAWINPUTDEVICE, RAWINPUTHEADER, RAWMOUSE and RAWINPUT |
| Capture lifecycle | Simulated registration, failure preserving existing macro, stop/unregistration, ignored packets while idle and zero-device packets |
| Raw motion | Simulated signed X/Y when cursor remains at (0,0); non-relative devices handled as absolute screen points; initial, burst and final anchors |
| Button/wheel capture | Simulated movement followed by button-down, release and negative wheel; no duplicated mouse-hook events in Hybrid |
| Relative playback | Assert signed dx/dy and MOVE + MOVE_NOCOALESCE flags without cursor teleport; anchor at valid origin; repeat and stop during held button simulated |
| File compatibility | LOP1 round-trip and validation retained; LOP2 round-trip, rejection of LOP2 events in LOP1, malformed input preserves active recording |
| Live startup and idle | Five launches and clean shutdowns; benchmark below |
| Live raw capture, movement and camera fidelity | Pending on interactive desktop; previous managed-shell physical-pointer smoke test denied by Windows (error 5) |

The isolated suite contains two passing tests, with many assertions, and one opt-in desktop movement test skipped. The simulated suite does not establish live capture/replay fidelity. Hybrid uses a single WM_INPUT mouse stream to keep motion and mouse button ordering, using MSG.pt for the screen anchor. Keyboard hook messages arrive through a separate path and rapid cross-device timing must be checked in a live test.

### Hybrid live acceptance (pending)

1. Open a fresh disposable drawing or input logger. Select Hybrid, focus target, position the cursor at a known point, and press F8. Move in a square, click and drag, pause, move again, and press F8. Replay from two different initial positions. Inspect the path, final coordinate, click positions, drag state and wheel directions. Repeat with Desktop mode and compare.
2. In a compatible application with cursor-lock/camera controls, record an intentional camera turn in Hybrid and replay from the same camera orientation and sensitivity. Check direction, angle, speed, and mouse-down/up ordering, including drag-to-turn and simultaneous keyboard movement. Compare against the Desktop mode. Do not use a protected target or attempt to bypass input restrictions.
3. Repeat with speed presets, loop interruption, low/high mouse polling rates and display scaling, negative multi-monitor origins and an absolute device if available. Observe record-buffer exhaustion with sustained high-rate input and verify F10 stops safely. Test touchpad input; choose Desktop if raw packets lack a usable device handle.
4. Validate switching the new mode button while idle and that playback follows the macro's stored event kinds, irrespective of the next-record selection. Confirm old LOP1 files load and new LOP2 files round-trip. Inspect the 284 x 82 client layout at all scaling levels.

### Measured v0.2.0 benchmark

Windows 10.0.26300, 12 logical processors; five launches, three seconds of idle sampling per launch. All five windows opened and closed cleanly. Startup samples: 394.61, 157.79, 127.60, 152.16, 172.32 ms. Median startup: 157.79 ms; median working set: 9,924,608 bytes (9.46 MiB); median private memory: 1,802,240 bytes (1.72 MiB); normalized idle CPU: 0.0000% at sampling precision. These are short idle-only measurements, not recording/playback CPU or long-term performance. SHA-256: `D223AFB5D9A8161213D1E8FC9B0D912CCC7DA61491EAA9D9BECA94CBAFF0F5ED`.

## Recording boundaries (v0.2.1, 2026-12-26)

The previous implementation registered raw input before defining its start timestamp, dropped the first external raw delta if the prior cursor point was invalid, and unregistered immediately on Stop. Because WM_HOTKEY is prioritized ahead of queued WM_INPUT, the last packets could be lost. The scheduler also ended keyboard-only/Desktop macros at their last action instead of their actual stop time. These defects are corrected: set the boundary and initial position before registering, start queuing raw input before allocation, capture the first external delta, filter and drain queued packets through the hotkey timestamp, and store the stop duration independently in LOP3.

| Check | Result |
|---|---|
| Offline release build, format and cargo check | Passed; 19,968 bytes (19.5 KiB), zero crates |
| Startup packet | Simulated registration delay of 7 ms: first external movement posted at 2 ms retained with signed X/Y and timestamp; earlier UI packet excluded |
| Initial position failure | First relative delta retained; screen point anchor follows |
| Tail queue | Simulated hotkey at 20 ms processed at 25 ms ahead of queued movement at 10 ms, down at 19 ms and up at 20 ms; all retained. The raw packet and hook event after stop are excluded; removed messages cleaned up |
| Tick wrap | Simulated capture crossing the 32-bit Windows tick rollover; boundaries retained |
| Capture duration | Simulated keyboard-only macro first action at 12 ms, stop at 500 ms; playback waits the initial 12 ms and remaining 488 ms, including repeats and F10 interruption |
| File integrity | New LOP3 Desktop/Hybrid round-trips, invalid duration/mode rejection, legacy LOP1/LOP2 byte-for-byte round-trips, failed load leaves recording intact |
| Isolated tests | 2 passed, 0 failed, 1 opt-in physical cursor test ignored |
| Live interactive input, stop timing, and benchmark | Not re-verified; the existing canonical executable was locked by another process. Versioned test build `dist/MacroTask-0.2.1.exe` created without terminating any user process. |

Live regression: with Hybrid selected, focus a disposable target, press F8 and move immediately, then move and click/release immediately before pressing F8. Repeat with a 1–2 second pause before start movement and after the last action. Replay under both modes and compare the path, first and final actions, and total duration. Use a fresh recording; old files cannot reconstruct dropped input or the missing stop time. Repeat with F10 and in a compatible cursor-locked target. Windows input capture still cannot receive packets before explicit registration, and clock-tick resolution limits ordering inside the same tick.

Versioned build SHA-256: `4436C2A1D06936E93F250F77EF6F3B65916B2B0F9F861210C4584DDEB53EFECC`.

## Compact interface and settings (v0.3.0)

| Check | Result |
|---|---|
| Offline release, cargo check, format | Pass; 24,064 bytes (23.5 KiB), zero external Rust crates |
| Isolated regression suite | 3 passed, 0 failed, 1 opt-in physical cursor test ignored |
| Main window | Actual native window client measured 284 x 54 physical pixels; Record, Play, Speed, Repeat (∞), Settings only. Old Stop/Open/Save/Mode controls absent. Screenshot inspected. |
| Record/Play to Stop, unlimited loop | Simulated active buttons stop their operation, inactive operations ignored, default Repeat=0, cycle 1/2/5/10/unlimited |
| Settings native window | Live open/close; three hotkey fields show loaded/edited values, duplicate rejected, owner disabled during edit and re-enabled on close, Save disabled with no recording, Open/Save/Apply/Close and pin controls present. Screenshot inspected. |
| Hotkey conflicts | Simulated registration, failure cleanup, validation, modifier mapping and action routing; captured control chord and unmatched key-up excluded, ordinary letter retained, macro with current shortcut refused. |
| Preferences | Pure decoder validates fields and distinct shortcuts; live reader loaded an isolated sidecar. Live Apply correctly reported existing/restricted hotkey registration; successful registration and persistence not verified on interactive desktop. |
| Recording compatibility | Prior LOP1/2/3 and boundary regressions pass; loading older files does not change the production hybrid capture method. |
| Live playback and performance | No live input injection test or updated idle benchmark; existing executable locked, packaged versioned local test build instead. |

For live acceptance, close all older MacroTask instances; open v0.3.0, click Settings and change the shortcuts to three unoccupied function keys or Ctrl/Alt chords, Apply, reopen Settings and restart the application to verify persistence. Test duplicate/unavailable choices and Close without Apply. Open a known LOP1/2/3 file in Settings, save a copy, and record a fresh macro. Check Record/Play become Stop only while active; use the dedicated Stop shortcut during unlimited looping and a long wait. Verify the main window and settings at multiple display scales and the pin option on/off. The raw capture engine remains default and the prior live movement acceptance checks still apply without selecting a capture mode.

Versioned executable SHA-256: `6DDAE497A65B26A2C1A0989EFFBA9F6576356B76369C427132B44FF047ADD369`.

## Native visual refresh (v0.3.1)

| Check | Result |
|---|---|
| Offline release, cargo check, format | Passed; 27,648 bytes (27.0 KiB); zero external Rust crates |
| Isolated regression suite | 3 passed, 0 failed, 1 opt-in physical cursor test ignored |
| Main window | Live client measured 336 x 80 physical pixels; 40-pixel-high controls, five controls retained, rounded surfaces, icon/label groups checked visually including 0.5x and 10x presets |
| Settings window | Live client measured 312 x 272 physical pixels; shortcut fields, pin, Open/Save/Apply/Close present; owner disabled during Settings and restored on close; screenshot inspected |
| Native visual styling | Embedded Common Controls v6 manifest confirmed; native control hover/press/focus/disabled drawing implemented; optional DWM styling falls back to system caption on unsupported Windows |
| Recording and playback | Underlying engine, formats and shortcut behavior unchanged; live physical input not re-tested. The isolated smoke environment could not register the dedicated Stop shortcut. |
| Layout and performance | Fixed physical-pixel layout retained; high-DPI and current idle/startup benchmark not re-verified. |

Both dist/MacroTask.exe and dist/MacroTask-0.3.1.exe were built from the same release executable. SHA-256: `E9A39EEE36FF2FE5417F6D19A966F9893564A9778083EA31E4F5E6774857C7D0`.
## Shared Stop shortcut and saved preferences (v0.3.2)

- Stop can share Record or Play; Record and Play remain distinct.
- Regression checks verify shared registrations use a single native hotkey, correct idle/recording/playback routing, failed shared registration disables Stop, and no phantom third registration.
- Persistence test writes, reads, replaces and reloads real temporary preference files; simulates a failed write with an occupied temporary path and verifies old settings survive. Legacy MTS1 layout unchanged.
- Offline release, format, cargo check and isolated tests passed (4 passed, 1 physical cursor test ignored). Size 29,184 bytes (28.5 KiB); SHA-256: 297C1FFD76565E2E981579E602F164475ED668E9F30D91F11DBD9A15F712643C.
- Interactive global hotkey activation and mouse replay remain unverified in the managed environment. On an interactive desktop, set Stop equal to Record, save, restart and test both operations; repeat with Stop equal to Play. Verify duplicate Record/Play, empty fields, unavailable shortcuts, and persistence of Always on top.
## Initial release candidate (v0.1.0, 2026-12-26)

Internal milestones 0.2.x–0.3.x preceded the first release. The release retains their functionality. Build with Rust stable/MSVC x64; offline formatting, check and optimized release succeeded. Four isolated tests passed; one physical cursor test was intentionally skipped. The binary is unsigned, 29,184 bytes (28.5 KiB), SHA-256 F78499A6D1442A6F9A883716FDFD9583977599E3046C5857ABCB88A28F3AB05A.

Five startup and three-second idle samples on Windows 10.0.26300, 12 logical processors: startup samples 295.65, 119.01, 115.49, 100.73, 121.95 ms; median 119.01 ms. Median working set 9,912,320 bytes (9.45 MiB), private memory 1,646,592 bytes (1.57 MiB), normalized idle CPU 0.0000% at measurement precision. All five processes opened and closed cleanly. These are idle-only samples, not recording or playback performance.

The release ZIP contains only MacroTask.exe and README.md; its executable matches the standalone file by SHA-256. No recordings, settings or credentials are included. Remaining manual acceptance: physical cursor accuracy, interactive global shortcuts, stop latency, cursor-locked playback and high-DPI layout. Treat this first release as an early preview, not a fully verified stable release.

## Embedded app icon (v0.1.1)

- Added an original blue/white play-and-loop mark, with 16, 24, 32, 48 and 128 pixel images embedded as native Windows icon resources. Main and Settings window classes load resource ID 101; the Windows-associated executable icon was extracted and visually checked.
- Offline formatting, check and optimized build passed; 4 isolated regression tests passed, 1 opt-in physical cursor test ignored. The capture/playback code and file schemas are unchanged.
- Size: 35,328 bytes (34.5 KiB), versus 29,184 bytes (28.5 KiB) in v0.1.0. SHA-256: 7F1214FC0C9268BB71F9AC8B9D79E81DFEF0385A605741B50439676D54FF1691.
- Five launches with three-second idle samples on Windows 10.0.26300, 12 logical processors: startup samples 551.67, 171.04, 136.15, 173.18, 165.57 ms; median 171.04 ms. Median working set 15,745,024 bytes (15.02 MiB), private memory 2,437,120 bytes (2.32 MiB), normalized idle CPU 0.0000% at measurement precision. All five processes opened and closed cleanly. Higher working set and startup in this run versus v0.1.0; not recording/playback metrics or a causal attribution.
- The v0.1.0 release/tag remains unchanged. v0.1.1 portable archive contains only executable and README; standalone and archived executable hashes match.
