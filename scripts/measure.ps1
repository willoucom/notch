<#
.SYNOPSIS
    Measures the island's CPU and memory and checks them against the budgets of specs/principles.md (P2).

.DESCRIPTION
    By default, measures the measurement build with the fixed data set (spec
    SKL, "Measurement with a fixed data set"): builds it and the local server
    (examples/fixed_data), starts the server, then runs notch.exe with
    --fixed-data, so that every run shows the same content, whatever the
    user's accounts.

    Three runs: at rest, never expanded; then (unless -NoToggle)
    --measure-toggle, where the island expands and collapses by itself every
    700 ms, measured 3 times, keeping the median; then (unless -NoTabs)
    --measure-tabs, where the island expands, switches between "Home" and the
    first component tab, opens and closes the settings panel (spec CMP, AC34)
    and collapses by itself a few times, then rests:
    measured at rest again (spec SKL, AC42). The memory budgets are checked
    on this last measurement; the never-expanded one is shown for information
    (AC57), or checked with -NoTabs (AC63). The memory budget is the base of
    P2 plus the share each enabled component declares in its spec, read from
    the specs (AC61, AC62). The mouse is never moved, and the island runs on a desktop of
    its own that is never shown: the screen does not change and the user can
    keep working during the measurement.

    -MemoryOnly measures the memory only, in about a minute: never expanded
    after $MemoryOnlyIdleSeconds s, then after the tab switches. The CPU,
    whose periodic checks need 120 s at rest, is measured by a full run.

    -Live measures the delivered release build with the user's own settings
    and accounts, the same way, for information only (AC58).

.EXAMPLE
    ./scripts/measure.ps1                              # every component, fixed data set

.EXAMPLE
    ./scripts/measure.ps1 -Components clock,gitlab     # the clock and GitLab only

.EXAMPLE
    ./scripts/measure.ps1 -MemoryOnly -Components clock,gitlab -Scale 2   # memory only, twice the merge requests

.EXAMPLE
    cargo build --release; ./scripts/measure.ps1 -Live # the user's own accounts, for information
#>
param(
    # Components enabled with the fixed data set, by id; every component when empty. The clock is always enabled.
    [string[]]$Components = @(),
    # Measures the delivered build with the user's own settings and accounts, for information.
    [switch]$Live,
    [string]$Exe,
    # Seconds at rest; 0: 120 s with a component that has a periodic check, 10 s otherwise.
    [int]$IdleSeconds = 0,
    [int]$ToggleSeconds = 10,
    [int]$ToggleRuns = 3,
    [switch]$NoToggle,
    [switch]$NoTabs,
    # Measures the binaries as they are, without building them first.
    [switch]$NoBuild,
    # N times the merge requests of each GitLab column, to measure what one kept merge request costs.
    [int]$Scale = 1,
    # Memory only, never expanded and after the tab switches, without the CPU measurements.
    [switch]$MemoryOnly
)

$ErrorActionPreference = 'Stop'
$Root = Join-Path $PSScriptRoot '..'
. (Join-Path $PSScriptRoot 'budgets.ps1')

# Budgets (specs/principles.md, P2); the memory budgets are read from the specs (spec SKL, design D11).
$BudgetIdleCpu = 0.0          # % of one core
# A component with an approved periodic check is measured over 120 s or more, with its own budget.
$PeriodicIdleSeconds = 120
$BudgetPeriodicIdleCpu = 0.1  # % of one core, strict
$BudgetToggleCpu = 2.0        # % of one core, expanding and collapsing every 700 ms

# Components with a periodic check (specs OTK, GML, OTC, GCL, GLB, GHB).
$Periodic = @('outlook365', 'gmail', 'outlook365_calendar', 'google_calendar', 'gitlab', 'github', 'github_issues')

# Startup work (first checks of the enabled components) is over after this delay.
$SettleSeconds = 3
$ToggleSettleSeconds = 10
# --measure-tabs switches for about 29 s after launch, then rests.
$TabsSettleSeconds = 33
# -MemoryOnly: rest before reading the memory, never expanded and after the tab switches.
$MemoryOnlyIdleSeconds = 30
$MemoryOnlyTabsIdleSeconds = 10

# The island runs on a desktop of its own, never switched to: nothing shows on the user's screen.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class HiddenDesktop {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo { public int cb; public string reserved; public string desktop; public string title; public int x, y, width, height, xChars, yChars, fill, flags; public short show, reserved2; public IntPtr reserved3, input, output, error; }
    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInfo { public IntPtr process, thread; public int processId, threadId; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, uint flags, uint access, IntPtr attributes);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcessW(string application, System.Text.StringBuilder command, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr environment, string directory, ref StartupInfo startup, out ProcessInfo info);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")]
    static extern bool GetExitCodeProcess(IntPtr process, out uint code);
    const string Name = "NotchMeasure";
    static IntPtr desktop;
    // The island's process, opened while the handle of CreateProcessW is still held, so that an
    // island that quit at once can still be read, with its exit code (design D13).
    public static System.Diagnostics.Process Start(string exe, string arguments) {
        if (desktop == IntPtr.Zero) {
            // GENERIC_ALL; the handle stays open while the script runs.
            desktop = CreateDesktopW(Name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            if (desktop == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
        }
        var startup = new StartupInfo();
        startup.cb = Marshal.SizeOf(startup);
        startup.desktop = Name;
        ProcessInfo info;
        var command = new System.Text.StringBuilder("\"" + exe + "\" " + arguments);
        if (!CreateProcessW(exe, command, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out info)) throw new System.ComponentModel.Win32Exception();
        try {
            var process = System.Diagnostics.Process.GetProcessById(info.processId);
            // Opens the process handle now: Process opens it only when first read.
            GC.KeepAlive(process.Handle);
            return process;
        } catch (ArgumentException) {
            // Already quit: GetProcessById no longer finds it, its exit code is read from the handle kept.
            uint code;
            GetExitCodeProcess(info.process, out code);
            throw new InvalidOperationException("notch.exe quit with exit code " + code);
        } finally {
            CloseHandle(info.thread);
            CloseHandle(info.process);
        }
    }
}

// The key of a local server that had to be killed (design D14).
public static class FixedDataKey {
    [DllImport("ncrypt.dll", CharSet = CharSet.Unicode)]
    static extern int NCryptOpenStorageProvider(out IntPtr provider, string name, int flags);
    [DllImport("ncrypt.dll", CharSet = CharSet.Unicode)]
    static extern int NCryptOpenKey(IntPtr provider, out IntPtr key, string name, int legacyKeySpec, int flags);
    [DllImport("ncrypt.dll")]
    static extern int NCryptDeleteKey(IntPtr key, int flags);
    [DllImport("ncrypt.dll")]
    static extern int NCryptFreeObject(IntPtr handle);
    const int AtKeyExchange = 1;
    const int Silent = 0x40;
    public static void Delete(int serverId) {
        IntPtr provider;
        if (NCryptOpenStorageProvider(out provider, "Microsoft Software Key Storage Provider", 0) != 0) return;
        IntPtr key;
        if (NCryptOpenKey(provider, out key, "NotchFixedData-" + serverId, AtKeyExchange, Silent) == 0) {
            // Frees the key handle as well.
            NCryptDeleteKey(key, Silent);
        }
        NCryptFreeObject(provider);
    }
}
'@

# A measurement of an island that quit would read a process that is gone (design D13, AC65).
function Assert-Running([System.Diagnostics.Process]$Process) {
    if ($Process.HasExited) { throw "notch.exe quit with exit code $($Process.ExitCode)" }
}

function Measure-Cpu([System.Diagnostics.Process]$Process, [int]$Seconds) {
    Assert-Running $Process
    $Process.Refresh()
    $cpuStart = $Process.TotalProcessorTime
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    Assert-Running $Process
    $Process.Refresh()
    $cpu = ($Process.TotalProcessorTime - $cpuStart).TotalMilliseconds
    return [math]::Round(100 * $cpu / $clock.Elapsed.TotalMilliseconds, 2)
}

function Measure-Memory([System.Diagnostics.Process]$Process) {
    Assert-Running $Process
    $Process.Refresh()
    $privateMB = [math]::Round($Process.PrivateMemorySize64 / 1MB, 2)
    # Private working set: resident pages that belong to this process only (not shared DLL pages).
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $($Process.Id)"
    return $privateMB, [math]::Round($perf.WorkingSetPrivate / 1MB, 2)
}

# -MemoryInfo: the memory is shown, not checked (never expanded, AC57).
function New-IdleResults([string]$Suffix, [double]$IdleCpu, [double]$PrivateMB, [double]$PrivateWorkingSetMB, [switch]$MemoryInfo) {
    if ($IdleSeconds -ge $PeriodicIdleSeconds) {
        New-Result "CPU at rest ($IdleSeconds s, periodic check)$Suffix" $IdleCpu $BudgetPeriodicIdleCpu '%'
    } else {
        New-Result "CPU at rest$Suffix" $IdleCpu $BudgetIdleCpu '%' -Inclusive
    }
    New-MemoryResults $Suffix $PrivateMB $PrivateWorkingSetMB -MemoryInfo:$MemoryInfo
}

function New-MemoryResults([string]$Suffix, [double]$PrivateMB, [double]$PrivateWorkingSetMB, [switch]$MemoryInfo) {
    New-Result "Private memory at rest$Suffix" $PrivateMB $BudgetPrivateMB 'MB' -Info:$MemoryInfo
    New-Result "Private working set at rest$Suffix" $PrivateWorkingSetMB $BudgetPrivateWorkingSetMB 'MB' -Info:$MemoryInfo
}

# -Info: shown with its budget, never OVER.
function New-Result([string]$Name, [double]$Value, [double]$Budget, [string]$Unit, [switch]$Inclusive, [switch]$Info) {
    $ok = if ($Inclusive) { $Value -le $Budget } else { $Value -lt $Budget }
    [pscustomobject]@{
        Measure = $Name
        Value   = "$Value $Unit"
        Budget  = "$(if ($Inclusive) { '<=' } else { '<' }) $Budget $Unit"
        Result  = if ($Info -or $Live) { 'info' } elseif ($ok) { 'OK' } else { 'OVER' }
    }
}

function Stop-Notch([System.Diagnostics.Process]$Process) {
    if ($Process -and -not $Process.HasExited) {
        Stop-Process -Id $Process.Id
        $Process.WaitForExit()
    }
}

function Invoke-Cargo([string[]]$Arguments) {
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) { throw "cargo $($Arguments -join ' ') failed" }
}

# The local server (examples/fixed_data): its process and port.
function Start-Server([string]$Path) {
    $info = New-Object System.Diagnostics.ProcessStartInfo $Path, "--scale=$Scale"
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $process = [System.Diagnostics.Process]::Start($info)
    # Read as it comes, so that the server never blocks on a full pipe.
    $output = $process.StandardError.ReadToEndAsync()
    $port = $process.StandardOutput.ReadLine()
    if (-not $port) { throw "The local server did not start: $($output.Result)" }
    return $process, [int]$port, $output
}

# The server's report, once its standard input is closed: what it answered and what it could not.
function Stop-Server($Server) {
    $process, $port, $output = $Server
    $process.StandardInput.Close()
    if (-not $process.WaitForExit(10000)) {
        # Killed before it could delete its key: deleted here, so that nothing is left (design D14).
        Stop-Process -Id $process.Id -Force
        $process.WaitForExit()
        [FixedDataKey]::Delete($process.Id)
    }
    return $output.Result
}

if ($Live) {
    if (-not $Exe) { $Exe = Join-Path $Root 'target\release\notch.exe' }
    if (-not (Test-Path $Exe)) { throw "Binary not found: $Exe (run 'cargo build --release')" }
    $arguments = @()
    # The user's settings are unknown here: measured as with a periodic check, the base of P2 shown.
    if ($IdleSeconds -eq 0) { $IdleSeconds = $PeriodicIdleSeconds }
    $budget = Get-MemoryBudget $Root @('clock')
} else {
    $Components = @($Components | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    $enabled = if ($Components.Count) { $Components } else { $Periodic }
    # Before building: an unknown component stops the script at once (AC64).
    $budget = Get-MemoryBudget $Root $enabled
    if (-not $Exe) { $Exe = Join-Path $Root 'target\measure\release\notch.exe' }
    $serverExe = Join-Path $Root 'target\release\examples\fixed_data.exe'
    if (-not $NoBuild) {
        Push-Location $Root
        try {
            # Its own target folder: the delivered target\release\notch.exe is never replaced (design D4).
            Invoke-Cargo @('build', '--release', '--features', 'fixed-data', '--target-dir', 'target/measure')
            Invoke-Cargo @('build', '--release', '--example', 'fixed_data')
        } finally {
            Pop-Location
        }
    }
    foreach ($path in $Exe, $serverExe) {
        if (-not (Test-Path $path)) { throw "Binary not found: $path" }
    }
    if ($IdleSeconds -eq 0) {
        $IdleSeconds = if (@($enabled | Where-Object { $Periodic -contains $_ }).Count) { $PeriodicIdleSeconds } else { 10 }
    }
}
$BudgetPrivateMB = $budget.PrivateMB
$BudgetPrivateWorkingSetMB = $budget.PrivateWorkingSetMB

if ($MemoryOnly) {
    $NoToggle = $true
    $NoTabs = $false
    $IdleSeconds = $MemoryOnlyIdleSeconds
}

$server = $null
$process = $null
$failed = $false
try {
    if (-not $Live) {
        $server = Start-Server $serverExe
        $fixed = if ($Components.Count) { "--fixed-data=$($Components -join ',')" } else { '--fixed-data' }
        $arguments = @($fixed, "--fixed-data-port=$($server[1])")
        Write-Host "Fixed data set: $(if ($Components.Count) { $Components -join ', ' } else { 'every component' }), merge requests x$Scale, at rest $IdleSeconds s"
    } else {
        Write-Host "Live: the user's own settings and accounts, at rest $IdleSeconds s, for information"
    }
    $start = { param([string[]]$Extra) [HiddenDesktop]::Start((Resolve-Path $Exe).Path, ((@($arguments) + @($Extra)) -join ' ')) }

    $process = & $start @()
    Start-Sleep -Seconds $SettleSeconds
    # Without the tab switches, the never-expanded memory is the only one: it is checked (AC63).
    if ($MemoryOnly) {
        Start-Sleep -Seconds $MemoryOnlyIdleSeconds
        $privateMB, $privateWorkingSetMB = Measure-Memory $process
        $results = @(New-MemoryResults ' (never expanded)' $privateMB $privateWorkingSetMB -MemoryInfo:(-not $NoTabs))
    } else {
        $idleCpu = Measure-Cpu $process $IdleSeconds
        $privateMB, $privateWorkingSetMB = Measure-Memory $process
        $results = @(New-IdleResults ' (never expanded)' $idleCpu $privateMB $privateWorkingSetMB -MemoryInfo:(-not $NoTabs))
    }

    if (-not $NoToggle) {
        Stop-Notch $process
        $process = & $start @('--measure-toggle')
        Start-Sleep -Seconds $ToggleSettleSeconds
        $runs = @(1..$ToggleRuns | ForEach-Object { Measure-Cpu $process $ToggleSeconds })
        $median = ($runs | Sort-Object)[[math]::Floor(($runs.Count - 1) / 2)]
        Write-Host "CPU expanding and collapsing, $ToggleRuns runs of $ToggleSeconds s: $($runs -join ' / ') %"
        $results += New-Result 'CPU expanding and collapsing (median)' $median $BudgetToggleCpu '%'
    }

    if (-not $NoTabs) {
        Stop-Notch $process
        $process = & $start @('--measure-tabs')
        Start-Sleep -Seconds $TabsSettleSeconds
        if ($MemoryOnly) {
            Start-Sleep -Seconds $MemoryOnlyTabsIdleSeconds
            $privateMB, $privateWorkingSetMB = Measure-Memory $process
            $results += New-MemoryResults ' after tab switches' $privateMB $privateWorkingSetMB
        } else {
            $idleCpu = Measure-Cpu $process $IdleSeconds
            $privateMB, $privateWorkingSetMB = Measure-Memory $process
            $results += New-IdleResults ' after tab switches' $idleCpu $privateMB $privateWorkingSetMB
        }
    }

    $results | Format-Table -AutoSize
    if ($results.Result -contains 'OVER') { $failed = $true }
} finally {
    Stop-Notch $process
    if ($server) {
        $report = Stop-Server $server
        if ($report -match 'NO ANSWER') {
            # A request the data set does not answer: the measurement is not on the full data set.
            Write-Host "The local server could not answer every request:`n$report"
            $failed = $true
        }
    }
}
if ($failed) { exit 1 }
