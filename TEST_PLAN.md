# MacroTask 0.1.0 — Verification and acceptance plan

## Actual verification (2026-12-26)

| Check | Result |
|---|---|
| Original archive located and extracted | Passed |
| Original archive retained | Passed |
| Cargo package, executable, entry symbol and window name updated | Source-level pass |
| Fixed repeat presets and pin control | Implemented, runtime pending |
| Modal-dialog command guard and bounded message processing | Implemented, runtime pending |
| Input-release retry and failure status | Implemented, runtime pending |
| Release build | Passed: offline, 13,312 bytes before and after modularization; no compiler warnings after refactor |
| Rust / MSVC / Windows SDK | Build and linking verified |
| Source organization | Nine Rust modules; release build verified |
| Size | 13,312 bytes (13 KiB) |
| Idle memory, idle CPU, startup | Benchmark attempted; process did not close within 3 seconds, no valid metrics; process later exited |
| Record / replay fidelity, emergency stop | Not measured |

Source review is not a compilation or functional test.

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
