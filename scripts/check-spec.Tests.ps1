BeforeAll {
    $script = Join-Path $PSScriptRoot 'check-spec.ps1'

    # A spec folder and the code it describes, as on the base branch.
    $base = @{
        'app/Cargo.toml'          = @'
[dependencies.windows]
version = "0.62"
features = [
    "Win32_Foundation",
]
'@
        'app/src/main.rs'         = @'
fn main() {}

mod tests {
    fn exists() {}
}
'@
        'specs/ABC_one/spec.md'   = @'
# ABC - One

## Impact on existing specs

- **DEF**: none.
'@
        'specs/ABC_one/design.md' = @'
# ABC - One: design

## Modules

| File | Role |
| --- | --- |
| `app/src/main.rs` | Entry point. |
'@
        'specs/ABC_one/tasks.md'  = @'
# ABC - One: tasks

- [x] T1 - One (AC1)

## Verification results
'@
        'specs/DEF_two/spec.md'   = @'
# DEF - Two
'@
    }

    function Write-Files([hashtable]$Files) {
        foreach ($path in $Files.Keys) {
            $full = Join-Path (Get-Location) $path
            New-Item -ItemType Directory -Force (Split-Path $full) | Out-Null
            [System.IO.File]::WriteAllText($full, $Files[$path] + "`n", [System.Text.UTF8Encoding]::new($false))
        }
    }

    # A throwaway repository: `$base` committed and tagged `base`, then
    # `$Remove` deleted, `$Branch` written over it and committed; the script
    # compares the two.
    function Invoke-Check([hashtable]$Branch, [string[]]$Remove = @()) {
        $repo = Join-Path $TestDrive ([guid]::NewGuid())
        New-Item -ItemType Directory $repo | Out-Null
        Push-Location $repo
        try {
            git init --quiet
            git config user.email test@example.com
            git config user.name Test
            git config core.autocrlf false
            Write-Files $base
            git add -A
            git commit --quiet -m base
            git tag base
            foreach ($path in $Remove) { Remove-Item $path }
            Write-Files $Branch
            git add -A
            git commit --quiet --allow-empty -m branch
            $output = @(& $script -Base base)
            [pscustomobject]@{ Output = $output; ExitCode = $LASTEXITCODE }
        } finally {
            Pop-Location
        }
    }

    # `$base`'s design.md, followed by `$Text`.
    function Add-Design([string]$Text) {
        @{ 'specs/ABC_one/design.md' = $base['specs/ABC_one/design.md'] + "`n" + $Text }
    }

    function Add-Tasks([string]$Text) {
        @{ 'specs/ABC_one/tasks.md' = $base['specs/ABC_one/tasks.md'] + "`n" + $Text }
    }
}

Describe 'check-spec.ps1' {
    It 'fails on a module table file the branch does not change' {
        # REL AC19: the failure names the file, its spec folder and the design line.
        $result = Invoke-Check (Add-Design '| `app/src/new.rs` | New module. |')
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/design.md:8: app/src/new.rs is not changed'
    }

    It 'passes on a module table file the branch adds' {
        # REL AC19.
        $branch = Add-Design '| `app/src/new.rs` | New module. |'
        $branch['app/src/new.rs'] = '// New.'
        $result = Invoke-Check $branch
        $result.ExitCode | Should -Be 0
        $result.Output | Should -BeNullOrEmpty
    }

    It 'passes on a module table file the branch renames' {
        # REL AC19: the old path of a renamed file counts as deleted.
        $branch = Add-Design '| `app/src/main.rs` | Moved to `app/src/entry.rs`. |'
        $branch['app/src/entry.rs'] = $base['app/src/main.rs']
        $result = Invoke-Check $branch -Remove 'app/src/main.rs'
        $result.ExitCode | Should -Be 0
        $result.Output | Should -BeNullOrEmpty
    }

    It 'does not take a comment in a code block for a heading' {
        # REL AC19: the row after the block is still under "Modules".
        $result = Invoke-Check (Add-Design "``````powershell`n# A comment`n```````n| ``app/src/new.rs`` | New module. |")
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/design.md:11: app/src/new.rs is not changed'
    }

    It 'fails on an impacted spec whose folder is not changed' {
        # REL AC20.
        $spec = $base['specs/ABC_one/spec.md'] + "`n- **DEF**: its list gets a new entry."
        $result = Invoke-Check @{ 'specs/ABC_one/spec.md' = $spec }
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/spec.md:6: spec DEF is impacted but its folder is not changed'
    }

    It 'passes on an impact that says none, or whose spec is changed' {
        # REL AC20.
        $spec = $base['specs/ABC_one/spec.md'] + "`n- **GHI**: none."
        (Invoke-Check @{ 'specs/ABC_one/spec.md' = $spec }).ExitCode | Should -Be 0
        $spec = $base['specs/ABC_one/spec.md'] + "`n- **DEF**: its list gets a new entry."
        (Invoke-Check @{ 'specs/ABC_one/spec.md' = $spec; 'specs/DEF_two/spec.md' = "# DEF - Two`n`nNew entry." }).ExitCode | Should -Be 0
    }

    It 'checks the texts the user sees against the code' {
        # REL AC21: placeholders split a text into fragments, each in the code.
        $branch = Add-Design "## Texts`n`n- `"Hello <name>, welcome`"`n- `"Missing text`""
        $branch['app/src/main.rs'] = $base['app/src/main.rs'] + "`nconst HELLO: &str = `"Hello {name}, welcome`";"
        $result = Invoke-Check $branch
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/design.md:11: text "Missing text" is not in the code'
    }

    It 'checks the windows features named against Cargo.toml' {
        # REL AC22: a feature written without backticks is not checked.
        $result = Invoke-Check (Add-Design "Uses ``Win32_Foundation`` and ``Win32_System_Ole``; not Win32_UI_Shell.")
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/design.md:8: windows feature Win32_System_Ole is not enabled in Cargo.toml'
    }

    It 'checks the tests named in the verification results' {
        # REL AC23: bare names after a full path are tests of the same module.
        $result = Invoke-Check (Add-Tasks '| AC1 | `main::tests::exists`, `missing_one`, `app/src/main.rs` |')
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/tasks.md:6: test missing_one does not exist'
    }

    It 'fails on an unchecked task' {
        # REL AC24.
        $tasks = $base['specs/ABC_one/tasks.md'].Replace('- [x] T1 - One (AC1)', "- [x] T1 - One (AC1)`n- [ ] T2 - Two (AC2)")
        $result = Invoke-Check @{ 'specs/ABC_one/tasks.md' = $tasks }
        $result.ExitCode | Should -Be 1
        $result.Output | Should -Be 'specs/ABC_one/tasks.md:4: unchecked task'
    }

    It 'asks a result over a budget for its issue' {
        # REL AC25.
        $result = Invoke-Check (Add-Tasks "| Private memory | 12 MB | < 10 MB | Over |`n- Private memory is over the 10 MB budget.")
        $result.ExitCode | Should -Be 1
        $result.Output -join "`n" | Should -Be (@(
            'specs/ABC_one/tasks.md:6: result over a budget names no issue',
            'specs/ABC_one/tasks.md:7: result over a budget names no issue'
        ) -join "`n")
        (Invoke-Check (Add-Tasks '| Private memory | 12 MB | < 10 MB | Over (#46) |')).ExitCode | Should -Be 0
    }

    It 'leaves earlier deliveries and branches without spec alone' {
        # REL AC26: app/src/main.rs, named by a line of the base design, is not
        # changed by the branch, which only adds a line to that design.
        (Invoke-Check (Add-Design 'A note on the design.')).ExitCode | Should -Be 0
        $result = Invoke-Check @{ 'app/src/other.rs' = '// No spec.' }
        $result.ExitCode | Should -Be 0
        $result.Output | Should -BeNullOrEmpty
    }
}
