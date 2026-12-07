# REL — Continuous integration and GitHub releases

## Goal

Every change is checked automatically on Windows before it is merged, and every change merged to `main` is published without anyone pushing a tag: once a day, GitHub tags the latest version of `main`, builds Notch and its installer (spec INS) and publishes them as a release users can download.

## Expected behavior

### Checks

- On every pull request and every push to `main`, a GitHub Actions run on a Windows runner:
  - runs clippy with warnings treated as errors;
  - runs the unit tests;
  - builds the release executable;
  - builds the installer (spec INS).
- The run fails if any of these steps fails, and the pull request shows it.
- The executable and the installer built by the run are downloadable as artifacts of the run.

### Releases

- Pushing a tag `vX.Y.Z` starts the same run, with version X.Y.Z taken from the tag instead of `Cargo.toml`: the executable and the installer carry X.Y.Z.
- When that run succeeds, a GitHub Release named `vX.Y.Z` is published with three kinds of files: the installer, the executable, and a SHA-256 checksum for each.
- A release can also be created by hand in GitHub's interface, which creates its tag and starts the same run: when the run succeeds, the files are attached to that release, whose title and notes are kept.
- A tag that is not of the form `vX.Y.Z` publishes nothing.
- If the run fails, no release is published.
- The same run can also be started by hand on an existing tag: it publishes a release only if the tag is of the form `vX.Y.Z`.

### Versions

- A version has the form `YYYY.M.N`: `YYYY` is the year and `M` the month of the release, in UTC, and `N` counts the releases within that month, starting at 0.
- No part has a leading zero: `2027.1.0`, never `2027.01.0`.
- Versions compare part by part as numbers: `2026.9.0` is older than `2026.12.0`, and `2026.12.0` is newer than the earlier `0.2.0`.
- The tag of a version is the version prefixed with `v`: `v2026.12.0`, then `v2026.12.1`, then `v2027.1.0`.

### Daily release

- Once a day, GitHub looks at the latest commit of `main`:
  - if it already carries a `vX.Y.Z` tag, nothing happens;
  - otherwise, it tags that commit with the next version and starts the release run on that tag, as if the tag had been pushed.
- The next version is `N + 1` of the latest tag of the current month, or `N = 0` if the month has no tag yet.
- The daily release can also be started by hand in GitHub's interface, for instance when the scheduled run did not happen; it then does exactly what the scheduled run does. Starting it by hand does not change the daily schedule.

## Acceptance criteria

- **AC1** — Given a pull request to `main`, then a check runs on Windows and reports clippy, tests, release build and installer build.
- **AC2** — Given code with a clippy warning, when it is pushed to a pull request, then the check fails.
- **AC3** — Given a failing unit test, when it is pushed to a pull request, then the check fails.
- **AC4** — Given a successful run on a pull request or on `main`, then the release executable and the installer are downloadable from the run's artifacts.
- **AC5** — Given `Cargo.toml` says 0.1.0, when tag `v0.2.0` is pushed, then the executable and installer built by the run carry version 0.2.0.
- **AC6** — Given a successful tag run, then a GitHub Release `v0.2.0` exists with the installer, the executable and their SHA-256 checksums, and each checksum matches its downloaded file.
- **AC7** — Given a pushed tag not of the form `vX.Y.Z` (e.g. `test`), then it starts nothing and publishes nothing.
- **AC8** — Given the workflow, then publishing runs only on a tag run and only after every check and build step succeeded: a failed step publishes nothing.
- **AC9** — Given a release `v0.2.0` created by hand in GitHub's interface, when its run succeeds, then the installer, the executable and their SHA-256 checksums are attached to that release, and its title and notes are unchanged.
- **AC10** — Given the latest commit of `main` carries no `vX.Y.Z` tag, when the daily release runs, then that commit is tagged with the next version, and the executable and installer carrying that version are published as a release, as in AC6.
- **AC11** — Given the latest commit of `main` already carries a `vX.Y.Z` tag, when the daily release runs, then no tag is created and no release is published.
- **AC12** — Given the date is in December 2026 (UTC) and the only tags are `v0.1.0` and `v0.2.0`, when the daily release tags a commit, then the tag is `v2026.12.0`.
- **AC13** — Given the latest tag of December 2026 is `v2026.12.9`, when the daily release tags a commit in December 2026, then the tag is `v2026.12.10`.
- **AC14** — Given the latest tag is `v2026.12.3` and the date is in January 2027 (UTC), when the daily release tags a commit, then the tag is `v2027.1.0`.
- **AC15** — Given a run started by hand on a tag not of the form `vX.Y.Z` (e.g. `test`), then nothing is published.
- **AC16** — Given the latest commit of `main` carries no `vX.Y.Z` tag, when the daily release is started by hand, then that commit is tagged with the next version and published as in AC10.
- **AC17** — Given the latest commit of `main` already carries a `vX.Y.Z` tag, when the daily release is started by hand, then no tag is created and no release is published.
- **AC18** — Given the daily release can be started by hand, then it still runs once a day on its own.

## Impact on existing specs

- **UPD**: release versions move from `0.2.0` to `2026.12.0`; an installed Notch must see `2026.12.0` as newer than `0.2.0`, comparing versions part by part as numbers (UPD AC1, AC5).
- **INS**: unchanged; the installer carries the version taken from the tag (AC5), so its name becomes `notch-setup-2026.12.0.exe` (INS AC8).
