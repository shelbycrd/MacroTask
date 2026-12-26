# Building MacroTask

[Back to README](../README.md)

## Requirements

- Windows 10/11 x64.
- [Rust stable](https://rustup.rs/) for the `x86_64-pc-windows-msvc` target.
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++, x64 MSVC tools and a Windows SDK.

The Rust and C++ build tools are needed only to compile MacroTask, not to run its prebuilt executable.

## Build

From the repository root in PowerShell:

```powershell
rustc --version
cargo --version
rustup target list --installed
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

If necessary, use the x64 Native Tools Command Prompt for Visual Studio. The build is offline once prerequisites are installed and produces `dist\MacroTask.exe`. The build script reports the executable size and SHA-256 hash.

## Verification

```powershell
cargo fmt --check
cargo check --offline
powershell -NoProfile -ExecutionPolicy Bypass -File .\benchmark.ps1
```

The benchmark measures executable size, startup, idle memory and CPU. Close other MacroTask instances first. Test recording, playback, interruption and file compatibility before distributing a build.

## Source layout

| Path | Purpose |
| --- | --- |
| `src/` | Native UI, recording, playback, settings and file handling |
| `assets/` | Original application icon and Windows resources |
| `build.rs` | Resource compilation and manifest embedding |
| `build.ps1` | Offline release build |
| `benchmark.ps1` | Performance measurements |

MacroTask uses native Win32 APIs and implements its own raw-input and absolute-anchor recording engine. Its design was informed by the general technique observed in [OnTyTask](https://github.com/Agzes/OntyTask), without copying that project's code.
