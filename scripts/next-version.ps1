# Prints the tag of the next release: vYYYY.M.N, where N follows the latest
# tag of the date's month, or is 0 if that month has none (spec REL).
param(
    [string[]]$Tags = @(),
    [datetime]$Date = [datetime]::UtcNow
)

$counters = @(foreach ($tag in $Tags) {
    if ($tag -match '^v(\d+)\.(\d+)\.(\d+)$' -and [int]$Matches[1] -eq $Date.Year -and [int]$Matches[2] -eq $Date.Month) {
        [int]$Matches[3]
    }
})
$next = if ($counters.Count) { ($counters | Measure-Object -Maximum).Maximum + 1 } else { 0 }
"v$($Date.Year).$($Date.Month).$next"
