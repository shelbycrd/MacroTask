# MacroTask v0.1.0

Initial portable Windows x64 release (early preview). Previous development version numbers were internal milestones.

## Features

- Explicit keyboard and mouse macro recording, including raw motion and absolute cursor anchors.
- Timed playback with 0.5x, 1x, 2x and 4x speeds.
- Unlimited repetition by default, or 1, 2, 5 or 10 runs.
- Compact native interface with Record/Play toggles and Settings.
- Customizable global Record, Play and Stop shortcuts; Stop can share either action.
- Persistent shortcuts and always-on-top preference, with visible validation/save errors.
- Open/save validated .loop recordings; compatibility with LOP1, LOP2 and LOP3.
- Offline, no external Rust crates, no installer or background service.

## Quick start

Download MacroTask.exe or extract the ZIP to a writable folder. Launch the executable. Record with F8, play with F9, and stop with F10 by default. Customize keys in Settings. Check the dedicated Stop shortcut on a harmless target before looping.

The executable is unsigned. Check its SHA-256 against SHA256SUMS.txt; Windows may show an unknown publisher or reputation warning. Settings and macro files are local and are not included in the portable package.

## Verification and known limits

- Windows x64 optimized build: 29,184 bytes (28.5 KiB).
- Offline format, compile and regression checks passed (4 tests passed; opt-in physical cursor test skipped).
- Live settings loading and error display were previously verified. Interactive global shortcut activation, cursor-locked application playback, high-DPI layouts and physical stop latency still need acceptance testing.
- Keep the same target window, screen layout, and pointer settings for best results. Protected or elevated applications may reject synthetic input.

SHA-256 (MacroTask.exe): F78499A6D1442A6F9A883716FDFD9583977599E3046C5857ABCB88A28F3AB05A
