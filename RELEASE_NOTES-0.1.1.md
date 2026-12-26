# MacroTask v0.1.1 — App icon

A visual-only patch to v0.1.0. MacroTask now has an original blue application icon featuring a white looping arrow around a play symbol.

- Five icon resolutions embedded directly into the Windows executable: 16, 24, 32, 48 and 128 px.
- Main and Settings window classes now use the embedded icon.
- Windows SDK resource compiler integration; no external runtime files or additional Rust dependencies.
- Existing recording, playback, settings and file compatibility are unchanged.

## Download and run

Download MacroTask.exe or extract the portable ZIP into a writable folder. Close any previous running copy before opening the new one. Settings remain in MacroTask.settings beside the executable.

The executable is unsigned. Verify its SHA-256 hash against SHA256SUMS.txt. This remains an early preview; full interactive playback, global shortcuts, high-DPI layouts and physical stop latency remain pending.

## Verification

- Executable: 35,328 bytes (34.5 KiB).
- Offline format, compile and release build passed; four regression tests passed, physical cursor test skipped.
- All five exact icon images are embedded and Windows extracted the expected associated icon.

SHA-256 (MacroTask.exe): 7F1214FC0C9268BB71F9AC8B9D79E81DFEF0385A605741B50439676D54FF1691
