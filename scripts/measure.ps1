<#
.SYNOPSIS
    Measures the island's CPU and memory and checks them against the budgets of specs/principles.md (P2).

.DESCRIPTION
    Starts the binary, lets the application settle, measures at rest, then
    (unless -NoAnimation) moves the cursor in and out of the island to measure
    the cost of animations. The cursor is put back and the application closed at the end.
    Do not touch the mouse during the animation measurement.

.EXAMPLE
    cargo build --release; ./scripts/measure.ps1

.EXAMPLE
    ./scripts/measure.ps1 -IdleSeconds 120   # a component with a periodic check is enabled
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\release\notch.exe'),
    [int]$IdleSeconds = 10,
    [int]$AnimationSeconds = 10,
    [switch]$NoAnimation
)

$ErrorActionPreference = 'Stop'

# Budgets (specs/principles.md, P2)
$BudgetIdleCpu = 0.0          # % of one core
# A component with an approved periodic check is measured over 120 s or more, with its own budget.
$PeriodicIdleSeconds = 120
$BudgetPeriodicIdleCpu = 0.1  # % of one core, strict
$BudgetAnimationCpu = 2.0     # % of one core
$BudgetPrivateMB = 10
$BudgetPrivateWorkingSetMB = 8

Add-Type -Namespace Measure -Name Native -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
'@
[void][Measure.Native]::SetProcessDPIAware()

function Measure-Cpu([System.Diagnostics.Process]$Process, [int]$Seconds, [scriptblock]$During) {
    $Process.Refresh()
    $cpuStart = $Process.TotalProcessorTime
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    if ($During) { & $During $Seconds } else { Start-Sleep -Seconds $Seconds }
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

if (-not (Test-Path $Exe)) { throw "Binary not found: $Exe (run 'cargo build --release')" }

$process = Start-Process -FilePath $Exe -PassThru
try {
    Start-Sleep -Seconds 3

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

    if (-not $NoAnimation) {
        $origin = New-Object Measure.Native+POINT
        [void][Measure.Native]::GetCursorPos([ref]$origin)
        $centerX = [int]([Measure.Native]::GetSystemMetrics(0) / 2)  # SM_CXSCREEN, primary monitor at (0,0)
        try {
            $animationCpu = Measure-Cpu $process $AnimationSeconds {
                param($s)
                $end = (Get-Date).AddSeconds($s)
                $inside = $false
                while ((Get-Date) -lt $end) {
                    $inside = -not $inside
                    if ($inside) { [void][Measure.Native]::SetCursorPos($centerX, 10) }
                    else { [void][Measure.Native]::SetCursorPos($centerX, 400) }
                    Start-Sleep -Milliseconds 700
                }
            }
        } finally {
            [void][Measure.Native]::SetCursorPos($origin.X, $origin.Y)
        }
        $results += New-Result 'CPU during animations' $animationCpu $BudgetAnimationCpu '%'
    }

    $results | Format-Table -AutoSize
    if ($results.Result -contains 'OVER') { exit 1 }
} finally {
    if (-not $process.HasExited) { Stop-Process -Id $process.Id }
}
