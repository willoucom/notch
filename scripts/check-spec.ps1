# Checks that the spec folders a branch changes agree with the change (spec
# REL, "Spec conformance"): only the lines the branch adds to their spec.md,
# design.md and tasks.md are checked. Prints one line per failure,
# `<file>:<line>: <what is missing>`, and exits with 1; prints nothing and
# exits with 0 when every check passes.
param(
    # The ref the branch is compared with.
    [string]$Base = 'origin/main'
)

$ErrorActionPreference = 'Stop'

# Prefixes of the `windows` crate features a design may name.
$FeaturePattern = '^(Win32|Data|Foundation|Networking|Security|Graphics|UI|System)_[A-Za-z0-9_]+$'

function Invoke-Git {
    $output = & git @args
    if ($LASTEXITCODE -ne 0) { throw "git $args failed" }
    $output
}

# The line numbers a branch adds to `$Path`, from the hunk headers of a diff
# without context.
function Get-AddedLines([string]$Path) {
    $added = [System.Collections.Generic.HashSet[int]]::new()
    foreach ($line in Invoke-Git diff --unified=0 "$Base...HEAD" -- $Path) {
        if ($line -match '^@@ -\S+ \+(\d+)(?:,(\d+))? @@') {
            $start = [int]$Matches[1]
            $count = if ($Matches[2]) { [int]$Matches[2] } else { 1 }
            for ($n = $start; $n -lt $start + $count; $n++) { [void]$added.Add($n) }
        }
    }
    $added
}

# The file at HEAD, one entry per line, with the headings each line sits under.
function Read-Document([string]$Path) {
    $lines = @(Invoke-Git show "HEAD:$Path")
    $headings = @{}
    $current = @{}
    $fenced = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*(```|~~~)') { $fenced = -not $fenced }
        elseif (-not $fenced -and $lines[$i] -match '^(#+)\s+(.*)$') {
            $level = $Matches[1].Length
            $current[$level] = $Matches[2].Trim()
            foreach ($deeper in @($current.Keys | Where-Object { $_ -gt $level })) { $current.Remove($deeper) }
        }
        $headings[$i + 1] = @($current.Values)
    }
    [pscustomobject]@{ Lines = $lines; Headings = $headings }
}

function Test-Under($Document, [int]$Number, [string]$Pattern) {
    @($Document.Headings[$Number] | Where-Object { $_ -match $Pattern }).Count -gt 0
}

# Every `.rs` file under `app/src/`, together.
function Read-Code {
    (Get-ChildItem app/src -Recurse -Filter *.rs | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }) -join "`n"
}

function Get-Backticked([string]$Text) {
    [regex]::Matches($Text, '`([^`]+)`') | ForEach-Object { $_.Groups[1].Value }
}

$previousEncoding = [Console]::OutputEncoding
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
try {
    $changed = @(Invoke-Git diff --name-only --no-renames "$Base...HEAD")
    $folders = @($changed |
        Where-Object { $_ -match '^specs/[A-Z]{3}_[^/]+/' } |
        ForEach-Object { ($_ -split '/')[0..1] -join '/' } |
        Sort-Object -Unique)

    $failures = [System.Collections.Generic.List[string]]::new()
    # Read once, when a check first needs them.
    $code = $null
    $features = $null

    foreach ($folder in $folders) {
        $own = ($folder -split '/')[1].Substring(0, 3)
        foreach ($name in 'spec.md', 'design.md', 'tasks.md') {
            $path = "$folder/$name"
            if ($changed -notcontains $path) { continue }
            if (-not (Invoke-Git ls-tree --name-only HEAD -- $path)) { continue }
            $document = Read-Document $path
            $added = Get-AddedLines $path

            # REL AC24: no unchecked task, added or not.
            if ($name -eq 'tasks.md') {
                for ($n = 1; $n -le $document.Lines.Count; $n++) {
                    if ($document.Lines[$n - 1] -match '^\s*- \[ \]') { $failures.Add("${path}:${n}: unchecked task") }
                }
            }

            foreach ($n in $added) {
                $line = $document.Lines[$n - 1]
                if ($null -eq $line) { continue }
                switch ($name) {
                    'spec.md' {
                        # REL AC20: every spec impacted has its folder changed.
                        if ((Test-Under $document $n '^Impact on existing specs$') -and $line -match '^\s*-') {
                            $after = ($line -split ':', 2)[1]
                            if ($after -and $after.Trim() -match '^none\b') { break }
                            foreach ($match in [regex]::Matches($line, '\*\*([A-Z]{3})\*\*')) {
                                $other = $match.Groups[1].Value
                                if ($other -eq $own) { continue }
                                if (-not ($changed | Where-Object { $_ -like "specs/${other}_*" })) {
                                    $failures.Add("${path}:${n}: spec $other is impacted but its folder is not changed")
                                }
                            }
                        }
                    }
                    'design.md' {
                        # REL AC19: every file of a module table is changed.
                        if ((Test-Under $document $n 'Modules|Files') -and $line -match '^\s*\|' -and $line -notmatch '^\s*\|\s*:?-') {
                            $first = ($line -split '\|')[1]
                            foreach ($token in Get-Backticked $first) {
                                if ($token -notmatch '/' -and $token -notmatch '\.[A-Za-z0-9]+$') { continue }
                                $found = if ($token.EndsWith('/')) {
                                    $changed | Where-Object { $_.StartsWith($token) }
                                } else {
                                    $changed -contains $token
                                }
                                if (-not $found) { $failures.Add("${path}:${n}: $token is not changed") }
                            }
                        }
                        # REL AC21: every text the user sees is in the code.
                        if ((Test-Under $document $n '^Texts$') -and $line -match '^\s*-') {
                            if ($null -eq $code) { $code = Read-Code }
                            foreach ($match in [regex]::Matches($line, '"([^"]+)"')) {
                                $text = $match.Groups[1].Value
                                $fragments = $text -split '<[^>]+>' | ForEach-Object { $_.Trim() } | Where-Object { $_ }
                                if (@($fragments | Where-Object { -not $code.Contains($_) }).Count) {
                                    $failures.Add("${path}:${n}: text `"$text`" is not in the code")
                                }
                            }
                        }
                        # REL AC22: every `windows` feature named is enabled.
                        foreach ($token in Get-Backticked $line) {
                            if ($token -cnotmatch $FeaturePattern) { continue }
                            if ($null -eq $features) {
                                $cargo = (Invoke-Git show HEAD:app/Cargo.toml) -join "`n"
                                $list = if ($cargo -match '(?s)\[dependencies\.windows\].*?features\s*=\s*\[(.*?)\]') { $Matches[1] } else { '' }
                                $features = @([regex]::Matches($list, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
                            }
                            if ($features -cnotcontains $token) {
                                $failures.Add("${path}:${n}: windows feature $token is not enabled in Cargo.toml")
                            }
                        }
                    }
                    'tasks.md' {
                        if (-not (Test-Under $document $n '^Verification results$')) { break }
                        # REL AC23: every Rust test named exists.
                        $tokens = @(Get-Backticked $line)
                        $start = -1
                        for ($t = 0; $t -lt $tokens.Count -and $start -lt 0; $t++) {
                            if ($tokens[$t].Contains('::tests::')) { $start = $t }
                        }
                        if ($start -ge 0) {
                            if ($null -eq $code) { $code = Read-Code }
                            for ($t = $start; $t -lt $tokens.Count; $t++) {
                                $token = $tokens[$t]
                                if ($t -gt $start -and $token -cnotmatch '^[a-z_][a-z0-9_]*$') { continue }
                                $test = ($token -split '::')[-1]
                                if ($code -notmatch "\bfn\s+$([regex]::Escape($test))\s*\(") {
                                    $failures.Add("${path}:${n}: test $token does not exist")
                                }
                            }
                        }
                        # REL AC25: a result over a budget names its issue.
                        $cells = @($line -split '\|' | ForEach-Object { $_.Trim() })
                        $over = @($cells | Where-Object { $_ -cmatch '^(Over|OVER)\b' }).Count -or $line -match '\bover the\b.*\bbudget'
                        if ($over -and $line -notmatch '#\d+') {
                            $failures.Add("${path}:${n}: result over a budget names no issue")
                        }
                    }
                }
            }
        }
    }
} finally {
    [Console]::OutputEncoding = $previousEncoding
}

$failures
if ($failures.Count) { exit 1 }
