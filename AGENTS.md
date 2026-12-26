# MacroTask development instructions

## Objective
Build a reliable, extremely small, offline Windows macro recorder. Respect the portable native Win32 approach and keep the UI approximately 320 x 134 logical pixels. Avoid unnecessary features, dependencies, networking and heavyweight UI frameworks.

## Architecture
- Rust edition 2021, x86_64-pc-windows-msvc only, no_std/no_main where practical.
- Use native Win32 APIs with reviewed C ABI declarations and explicit layout checks.
- All mutable application state is currently owned by the main message-loop thread, including hook callbacks. Avoid additional threads and reentrant mutable state access unless documented and justified.
- Keep callbacks short and allocation-free. Use monotonic QPC timing, a blocking wait when idle, bounded playback batches, and a reliable emergency-stop path.
- Record only after explicit user activation. Do not introduce background capture, persistence of input without consent, network calls, privilege escalation, or bypasses.
- Track injected key/button state; release on all controlled stop/failure/shutdown paths. Never report guaranteed cleanup if Windows rejects input.
- Retain versioned file validation and compatibility with valid existing .loop files. Do not accept malformed input or overwrite in-memory recordings after a failed load.

## Work process
1. Inspect current code and document the reason for changes before replacing architecture.
2. Use a visually distinct compact native UI. Keep controls usable and status explicit.
3. Favor zero external crates. Justify any dependency by measured benefit.
4. Build offline in release mode and run the full acceptance checklist before declaring a release verified.
5. Measure executable bytes, startup, idle CPU and memory on the same machine and test conditions as comparisons. Never label estimates as measurements.
6. Do not modify the original archive in the parent folder; it is the migration backup.
7. Keep generated target/ and dist/ files out of source control. Only distribute verified binaries.

## Commands
    powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
    powershell -NoProfile -ExecutionPolicy Bypass -File .\benchmark.ps1

See README.md and TEST_PLAN.md. The first release is v0.1.0; see TEST_PLAN.md for automated verification and pending interactive checks.
