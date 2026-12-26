# MacroTask 0.1.0 — Verification and acceptance plan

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
