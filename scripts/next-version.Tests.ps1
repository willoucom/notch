BeforeAll {
    $script = Join-Path $PSScriptRoot 'next-version.ps1'
}

Describe 'next-version.ps1' {
    It 'starts the month at 0' {
        # REL AC12: earlier versions of another format do not count.
        & $script -Tags 'v0.1.0', 'v0.2.0' -Date ([datetime]'2026-12-06') | Should -Be 'v2026.12.0'
    }

    It 'starts at 0 without any tag' {
        # REL AC12.
        & $script -Date ([datetime]'2026-12-06') | Should -Be 'v2026.12.0'
    }

    It 'follows the first release of the month' {
        # REL AC13.
        & $script -Tags 'v2026.12.0' -Date ([datetime]'2026-12-06') | Should -Be 'v2026.12.1'
    }

    It 'counts as a number within the month' {
        # REL AC13: v2026.12.9 is followed by v2026.12.10, not by v2026.12.2.
        $tags = 'v2026.12.0', 'v2026.12.1', 'v2026.12.9', 'v2026.11.12', 'test'
        & $script -Tags $tags -Date ([datetime]'2026-12-31') | Should -Be 'v2026.12.10'
    }

    It 'starts a new month at 0 without a leading zero' {
        # REL AC14.
        & $script -Tags 'v2026.12.3' -Date ([datetime]'2027-01-01') | Should -Be 'v2027.1.0'
    }

    It 'ignores the same month of another year' {
        # REL AC14.
        & $script -Tags 'v2026.1.4' -Date ([datetime]'2027-01-15') | Should -Be 'v2027.1.0'
    }
}
