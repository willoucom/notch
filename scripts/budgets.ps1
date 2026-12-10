# Memory budget of the enabled components (spec SKL, design D11): the base of P2
# plus the share each component spec declares. Read from the specs, never copied.

function Get-MemoryBudget([string]$Root, [string[]]$Components) {
    $principles = Get-Content -Raw (Join-Path $Root 'specs\principles.md')
    if ($principles -notmatch '(?m)^\| Base \| < ([\d.]+) MB \| < ([\d.]+) MB \|') {
        throw 'specs/principles.md: no "Base" row in the "Memory base" table of P2'
    }
    $budget = @{ PrivateMB = [double]$Matches[1]; PrivateWorkingSetMB = [double]$Matches[2] }

    foreach ($id in $Components | Where-Object { $_ -ne 'clock' }) {
        $folder = Get-ChildItem (Join-Path $Root 'specs') -Directory | Where-Object { $_.Name -cmatch "^[A-Z]{3}_$([regex]::Escape($id))$" }
        if (-not $folder) { throw "Unknown component: $id (no spec folder specs/CODE_$id)" }
        $spec = Get-Content -Raw (Join-Path $folder.FullName 'spec.md')
        if ($spec -notmatch '(?m)^- Memory share \(P2\): private memory < ([\d.]+) MB, private working set < ([\d.]+) MB\.') {
            throw "No memory share in specs/$($folder.Name)/spec.md"
        }
        $budget.PrivateMB += [double]$Matches[1]
        $budget.PrivateWorkingSetMB += [double]$Matches[2]
    }
    return $budget
}
