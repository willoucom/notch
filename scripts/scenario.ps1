<#
.SYNOPSIS
    Plays the scenario of the fixed data set and checks the issues display's changes from the log (spec SKL, AC67, AC68).

.DESCRIPTION
    Builds the check build, a debug build with the fixed data set (spec SKL, design D18), and the
    local server, starts the server with --scenario, then the island with GitHub issues on a desktop
    of its own. The server changes the scenario's issues at each round of GitHub issues (every 60 s).
    After the last round, or after $TimeoutSeconds s, reads the lines the log gained and checks each
    expected line, in the order of the rounds. The mouse is never moved.
#>
param(
    # Uses the binaries as they are, without building them first.
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$App = Join-Path $PSScriptRoot '..\app'
. (Join-Path $PSScriptRoot 'local-server.ps1')

$TimeoutSeconds = 360
$Exe = Join-Path $App 'target\check\debug\notch.exe'
$ServerExe = Join-Path $App 'target\release\examples\fixed_data.exe'
# The check build's log: the fixed data set keeps its own (spec SKL, design D18).
$Log = Join-Path $env:APPDATA 'NotchMeasure\notch.log'
$Prefix = 'GitHub issues, someone: '
# The lines of AC67, round by round; within a round, in any order.
$Expected = @(
    @{ Round = 1; Line = 'acme/app #1 enters Waiting' },
    @{ Round = 1; Line = 'acme/app #3 enters Waiting' },
    @{ Round = 2; Line = 'acme/app #1 moves from Waiting to Reply expected' },
    @{ Round = 2; Line = 'notification Reply expected, acme/app #1' },
    @{ Round = 3; Line = 'acme/app #2 enters Reply expected' },
    @{ Round = 3; Line = 'acme/app #3 moves from Waiting to Reply expected' },
    @{ Round = 3; Line = 'notification Reply expected, acme/app #2, and 1 more' },
    @{ Round = 4; Line = 'acme/app #1 moves from Reply expected to Waiting' },
    @{ Round = 5; Line = 'acme/app #3 leaves the tab' }
)
$Last = $Prefix + $Expected[-1].Line

if (-not $NoBuild) {
    Push-Location $App
    try {
        # Its own target folder: app\target\debug\notch.exe is never replaced (design D18).
        Invoke-Cargo @('build', '--features', 'fixed-data', '--target-dir', 'target/check')
        Invoke-Cargo @('build', '--release', '--example', 'fixed_data')
    } finally {
        Pop-Location
    }
}
foreach ($path in $Exe, $ServerExe) {
    if (-not (Test-Path $path)) { throw "Binary not found: $path" }
}

# The lines the log gained since $Offset; the whole log when it turned over meanwhile.
function Read-NewLines([long]$Offset) {
    if (-not (Test-Path $Log)) { return @() }
    $bytes = [IO.File]::ReadAllBytes($Log)
    if ($bytes.Length -lt $Offset) { $Offset = 0 }
    $text = [Text.Encoding]::UTF8.GetString($bytes, [int]$Offset, $bytes.Length - [int]$Offset)
    # Each line starts with its date and time (spec LOG): "2026-12-13 10:00:00 ".
    return @($text -split "`r?`n" | Where-Object { $_ } | ForEach-Object { if ($_.Length -gt 20) { $_.Substring(20) } else { $_ } })
}

$offset = if (Test-Path $Log) { (Get-Item $Log).Length } else { 0 }
$server = $null
$process = $null
$failed = $false
try {
    $server = Start-Server $ServerExe @('--scenario')
    $arguments = "--fixed-data=clock,github,github_issues --fixed-data-port=$($server[1])"
    Write-Host "Scenario: clock, github, github_issues, at most $TimeoutSeconds s"
    $process = [HiddenDesktop]::Start((Resolve-Path $Exe).Path, $arguments)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Seconds 5
        if ($process.HasExited) { throw "notch.exe quit with exit code $($process.ExitCode)" }
        $lines = Read-NewLines $offset
    } until ($lines -contains $Last -or $clock.Elapsed.TotalSeconds -ge $TimeoutSeconds)
} finally {
    Stop-Notch $process
    if ($server) {
        $report = Stop-Server $server
        if ($report -match 'NO ANSWER') {
            # A request the scenario does not answer, or one that would have left the computer (AC68).
            Write-Host "The local server could not answer every request:`n$report"
            $failed = $true
        }
    }
}

$lines = @(Read-NewLines $offset)
# Not `$expected`: PowerShell names ignore case, it would replace `$Expected`.
$results = foreach ($item in $Expected) {
    [pscustomobject]@{
        Round = $item.Round
        Line  = $item.Line
        Index = [array]::IndexOf($lines, $Prefix + $item.Line)
    }
}
foreach ($result in $results) {
    $later = @($results | Where-Object { $_.Round -lt $result.Round -and $_.Index -gt $result.Index -and $result.Index -ge 0 })
    $result | Add-Member Result $(if ($result.Index -lt 0) { 'MISSING' } elseif ($later.Count) { 'OUT OF ORDER' } else { 'OK' })
}
$results | Select-Object Round, Line, Result | Format-Table -AutoSize

# The pull request never reaches the log (ISS AC7); the first notification is round 2's (AC68).
$named = @($lines | Where-Object { $_.StartsWith($Prefix) -and $_ -match '#4\b' })
$notifications = @($lines | Where-Object { $_.StartsWith($Prefix + 'notification') })
$early = @($notifications | Select-Object -First 1 | Where-Object { $_ -ne $Prefix + $Expected[3].Line })
if ($named.Count) { Write-Host "The log names the pull request:`n$($named -join "`n")"; $failed = $true }
if ($early.Count) { Write-Host 'A notification is logged before round 2.'; $failed = $true }
if (@($results | Where-Object { $_.Result -ne 'OK' }).Count) { $failed = $true }
if ($failed) { exit 1 }
