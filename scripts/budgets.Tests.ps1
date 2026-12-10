BeforeAll {
    . (Join-Path $PSScriptRoot 'budgets.ps1')

    function New-Spec([string]$Folder, [string]$Content) {
        New-Item -ItemType Directory -Force (Join-Path $TestDrive "specs\$Folder") | Out-Null
        Set-Content -Encoding utf8 (Join-Path $TestDrive "specs\$Folder\spec.md") $Content
    }

    New-Item -ItemType Directory -Force (Join-Path $TestDrive 'specs') | Out-Null
    Set-Content -Encoding utf8 (Join-Path $TestDrive 'specs\principles.md') @'
| Memory base: the island, the clock and the update checks | Private memory | Private working set |
| --- | --- | --- |
| Base | < 10 MB | < 7 MB |
'@
    New-Spec 'CLK_clock' '# CLK'
    New-Spec 'GLB_gitlab' "- Memory share (P2): private memory < 4.5 MB, private working set < 5 MB."
    New-Spec 'OTK_outlook365' "- Memory share (P2): private memory < 2 MB, private working set < 1.5 MB."
    New-Spec 'OTC_outlook365_calendar' "- Memory share (P2): private memory < 1 MB, private working set < 1 MB."
    New-Spec 'GML_gmail' '# GML, no share'
}

Describe 'Get-MemoryBudget' {
    It 'is the base for the clock alone' {
        $budget = Get-MemoryBudget $TestDrive @('clock')
        $budget.PrivateMB | Should -Be 10
        $budget.PrivateWorkingSetMB | Should -Be 7
    }

    It 'adds the share of an enabled component' {
        # SKL AC61: the clock and GitLab, the base plus the share of GitLab.
        $budget = Get-MemoryBudget $TestDrive @('clock', 'gitlab')
        $budget.PrivateMB | Should -Be 14.5
        $budget.PrivateWorkingSetMB | Should -Be 12
    }

    It 'adds the shares of every enabled component' {
        # SKL AC62: the shares add up.
        $budget = Get-MemoryBudget $TestDrive @('clock', 'outlook365', 'outlook365_calendar', 'gitlab')
        $budget.PrivateMB | Should -Be 17.5
        $budget.PrivateWorkingSetMB | Should -Be 14.5
    }

    It 'tells apart a component whose id starts another one' {
        $budget = Get-MemoryBudget $TestDrive @('outlook365')
        $budget.PrivateMB | Should -Be 12
    }

    It 'stops on an unknown component' {
        # SKL AC64: the unknown id is named.
        { Get-MemoryBudget $TestDrive @('clock', 'unknown') } | Should -Throw '*Unknown component: unknown*'
    }

    It 'stops on a component spec with no share' {
        { Get-MemoryBudget $TestDrive @('gmail') } | Should -Throw '*No memory share in specs/GML_gmail/spec.md*'
    }
}
