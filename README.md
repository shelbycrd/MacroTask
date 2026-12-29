# MacroTask

A tiny, portable macro recorder for Windows. Record your mouse and keyboard, then replay repetitive actions with a single shortcut.

[Download MacroTask](https://github.com/shelbycrd/MacroTask/releases/latest) · [User guide](docs/usage.md) · [Build from source](docs/build.md)

## Features

- Record and replay mouse movements, clicks, scrolls and keystrokes.
- Adjustable playback speed and repeat count, including continuous looping.
- Customizable global shortcuts and persistent settings.
- Build reusable workflows with commands, nested control flow and screen conditions. See the [Macro Builder guide](docs/builder.md).
- Save and reopen recordings as `.loop` files.
- In the current source, edit event delays, trim idle time, pause between gestures, and reopen recent recordings. See the [editing guide](docs/usage.md#editing-a-recording).
- The current source includes a separate configurable Auto Clicker and optional Windows startup-to-tray; build from source to try them before a packaged release.
- Native Rust and Win32 implementation with zero third-party crates.
- Fully offline, portable and lightweight.

## Quick start

1. Download and run `MacroTask.exe` on Windows 10 or 11 (64-bit).
2. Press **F8** to record and **F8** again to stop.
3. Press **F9** to play, or **F10** to stop at any time.

No installation, administrator privileges, or Rust toolchain is needed for the prebuilt app.

MacroTask is an early preview. Use it with non-sensitive input and test your recordings before relying on them. The executable is unsigned; see the [user guide](docs/usage.md) for verification and limitations.
