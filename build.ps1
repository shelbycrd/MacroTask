$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $candidate = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (Test-Path -LiteralPath $candidate) { $env:Path = "$(Split-Path -Parent $candidate);$env:Path" }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Rust cargo not found. Install Rust stable via rustup and the Visual Studio C++ Build Tools, then retry.'
}
cargo build --release --offline
if ($LASTEXITCODE -ne 0) { throw 'MacroTask compilation failed.' }
$exe = Join-Path $PSScriptRoot 'target\x86_64-pc-windows-msvc\release\MacroTask.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw 'Executable missing after build.' }
New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot 'dist') | Out-Null
$dest = Join-Path $PSScriptRoot 'dist\MacroTask.exe'
try {
    Copy-Item -LiteralPath $exe -Destination $dest -Force -ErrorAction Stop
} catch {
    # Never terminate an open recorder (it may hold unsaved input).
    $match = [regex]::Match((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Raw), '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"')
    if (-not $match.Success) { throw }
    $dest = Join-Path $PSScriptRoot "dist\MacroTask-$($match.Groups[1].Value).exe"
    Copy-Item -LiteralPath $exe -Destination $dest -Force -ErrorAction Stop
    Write-Warning "Canonical executable unavailable; created $dest. Close the previous recorder before opening this build."
}
$item = Get-Item -LiteralPath $dest
Write-Host "MacroTask: $($item.Length) bytes ($([math]::Round($item.Length / 1KB, 2)) KiB)"
if ($item.Length -lt 36352) { Write-Host 'Below the classic TinyTask 36,352-byte comparison target.' } else { Write-Host 'Not yet below the TinyTask comparison target.' }
Get-FileHash -LiteralPath $dest -Algorithm SHA256
