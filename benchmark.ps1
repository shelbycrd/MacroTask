param(
    [string]$Executable = (Join-Path $PSScriptRoot 'dist\MacroTask.exe'),
    [string]$ComparisonExe,
    [ValidateRange(1,20)][int]$Runs = 3,
    [ValidateRange(2,60)][int]$IdleSeconds = 5
)
$ErrorActionPreference = 'Stop'
function Get-Median([double[]]$Values) {
    $ordered = @($Values | Sort-Object)
    $i = [int][Math]::Floor($ordered.Count / 2)
    if ($ordered.Count % 2) { return $ordered[$i] }
    return ($ordered[$i-1] + $ordered[$i]) / 2
}
function Measure-Recorder([string]$Path) {
    $item = Get-Item -LiteralPath $Path
    if ($item.PSIsContainer -or $item.Extension -ne '.exe') { throw "Expected a local executable: $Path" }
    if (Get-Process -Name $item.BaseName -ErrorAction SilentlyContinue) { throw "Close all $($item.BaseName) instances before benchmarking." }
    $samples = @()
    for ($i=0; $i -lt $Runs; $i++) {
        $p = $null
        try {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $p = Start-Process -FilePath $item.FullName -PassThru
            do {
                if ($p.HasExited) { throw "Application exited: $($p.ExitCode)" }
                $p.Refresh()
                if ($p.MainWindowHandle -ne [IntPtr]::Zero) { break }
                Start-Sleep -Milliseconds 10
            } while ($clock.ElapsedMilliseconds -lt 10000)
            if ($p.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Main window did not appear within 10 seconds.' }
            $startup = $clock.Elapsed.TotalMilliseconds
            Start-Sleep -Seconds 1
            $p.Refresh()
            $startCpu = $p.TotalProcessorTime.TotalMilliseconds
            $idleClock = [Diagnostics.Stopwatch]::StartNew()
            Start-Sleep -Seconds $IdleSeconds
            $p.Refresh()
            if ($p.HasExited) { throw 'Application exited during idle sample.' }
            $wall = $idleClock.Elapsed.TotalMilliseconds
            $samples += [pscustomobject]@{
                Run = $i+1
                StartupMs = [math]::Round($startup,2)
                WorkingSetBytes = $p.WorkingSet64
                PrivateBytes = $p.PrivateMemorySize64
                IdleCpuPercent = [math]::Round((($p.TotalProcessorTime.TotalMilliseconds - $startCpu) / $wall / [Environment]::ProcessorCount * 100),4)
            }
        } finally {
            if ($null -ne $p) {
                if (-not $p.HasExited) {
                    $null = $p.CloseMainWindow()
                    if (-not $p.WaitForExit(3000)) {
                        throw "Benchmark process PID $($p.Id) did not close. Close it manually before continuing."
                    }
                }
                $p.Dispose()
            }
        }
    }
    [pscustomobject]@{
        Executable = $item.FullName
        FileBytes = $item.Length
        SHA256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
        Runs = $Runs
        IdleSampleSeconds = $IdleSeconds
        LogicalProcessors = [Environment]::ProcessorCount
        OS = [Environment]::OSVersion.VersionString
        MedianStartupMs = Get-Median $samples.StartupMs
        MedianWorkingSetBytes = Get-Median $samples.WorkingSetBytes
        MedianPrivateBytes = Get-Median $samples.PrivateBytes
        MedianIdleCpuPercent = Get-Median $samples.IdleCpuPercent
        Samples = $samples
    }
}
$results = @(Measure-Recorder $Executable)
if ($ComparisonExe) { $results += Measure-Recorder $ComparisonExe }
$results | ConvertTo-Json -Depth 5
