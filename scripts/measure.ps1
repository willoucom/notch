<#
.SYNOPSIS
    Measures the island's CPU and memory and checks them against the budgets of specs/principles.md (P2).

.DESCRIPTION
    Starts the binary, lets the application settle and measures at rest. Then
    (unless -NoToggle) starts a second run with --measure-toggle, where the
    island expands and collapses by itself every 700 ms, and measures that
    cost 3 times, keeping the median. The mouse is never moved: the user can
    keep working during the measurement.

.EXAMPLE
    cargo build --release; ./scripts/measure.ps1

.EXAMPLE
    ./scripts/measure.ps1 -IdleSeconds 120   # a component with a periodic check is enabled
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\release\notch.exe'),
    [int]$IdleSeconds = 10,
    [int]$ToggleSeconds = 10,
    [int]$ToggleRuns = 3,
    [switch]$NoToggle
)

$ErrorActionPreference = 'Stop'

# Budgets (specs/principles.md, P2)
$BudgetIdleCpu = 0.0          # % of one core
# A component with an approved periodic check is measured over 120 s or more, with its own budget.
$PeriodicIdleSeconds = 120
$BudgetPeriodicIdleCpu = 0.1  # % of one core, strict
$BudgetToggleCpu = 2.0        # % of one core, expanding and collapsing every 700 ms
$BudgetPrivateMB = 10
$BudgetPrivateWorkingSetMB = 8

# Startup work (first checks of the enabled components) is over after this delay.
$SettleSeconds = 3
$ToggleSettleSeconds = 10

function Measure-Cpu([System.Diagnostics.Process]$Process, [int]$Seconds) {
    $Process.Refresh()
    $cpuStart = $Process.TotalProcessorTime
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $Process.Refresh()
    $cpu = ($Process.TotalProcessorTime - $cpuStart).TotalMilliseconds
    return [math]::Round(100 * $cpu / $clock.Elapsed.TotalMilliseconds, 2)
}

function New-Result([string]$Name, [double]$Value, [double]$Budget, [string]$Unit, [switch]$Inclusive) {
    $ok = if ($Inclusive) { $Value -le $Budget } else { $Value -lt $Budget }
    [pscustomobject]@{
        Measure = $Name
        Value   = "$Value $Unit"
        Budget  = "$(if ($Inclusive) { '<=' } else { '<' }) $Budget $Unit"
        Result  = if ($ok) { 'OK' } else { 'OVER' }
    }
}

function Stop-Notch([System.Diagnostics.Process]$Process) {
    if ($Process -and -not $Process.HasExited) {
        Stop-Process -Id $Process.Id
        $Process.WaitForExit()
    }
}

if (-not (Test-Path $Exe)) { throw "Binary not found: $Exe (run 'cargo build --release')" }

$process = Start-Process -FilePath $Exe -PassThru
try {
    Start-Sleep -Seconds $SettleSeconds

    $idleCpu = Measure-Cpu $process $IdleSeconds
    $process.Refresh()
    $privateMB = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
    # Private working set: resident pages that belong to this process only (not shared DLL pages).
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $($process.Id)"
    $privateWorkingSetMB = [math]::Round($perf.WorkingSetPrivate / 1MB, 2)

    $results = @(
        if ($IdleSeconds -ge $PeriodicIdleSeconds) {
            New-Result "CPU at rest ($IdleSeconds s, periodic check)" $idleCpu $BudgetPeriodicIdleCpu '%'
        } else {
            New-Result 'CPU at rest' $idleCpu $BudgetIdleCpu '%' -Inclusive
        }
        New-Result 'Private memory at rest' $privateMB $BudgetPrivateMB 'MB'
        New-Result 'Private working set at rest' $privateWorkingSetMB $BudgetPrivateWorkingSetMB 'MB'
    )

    if (-not $NoToggle) {
        Stop-Notch $process
        $process = Start-Process -FilePath $Exe -ArgumentList '--measure-toggle' -PassThru
        Start-Sleep -Seconds $ToggleSettleSeconds
        $runs = @(1..$ToggleRuns | ForEach-Object { Measure-Cpu $process $ToggleSeconds })
        $median = ($runs | Sort-Object)[[math]::Floor(($runs.Count - 1) / 2)]
        Write-Host "CPU expanding and collapsing, $ToggleRuns runs of $ToggleSeconds s: $($runs -join ' / ') %"
        $results += New-Result 'CPU expanding and collapsing (median)' $median $BudgetToggleCpu '%'
    }

    $results | Format-Table -AutoSize
    if ($results.Result -contains 'OVER') { exit 1 }
} finally {
    Stop-Notch $process
}
