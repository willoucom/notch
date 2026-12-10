# REL — Continuous integration and GitHub releases

## Goal

Every change is checked automatically on Windows before it is merged, and every change merged to `main` is published without anyone pushing a tag: once a day, GitHub tags the latest version of `main`, builds Notch and its installer (spec INS) and publishes them as a release users can download.

## Expected behavior

### Checks

- On every pull request and every push to `main`, a GitHub Actions run on a Windows runner:
  - runs clippy with warnings treated as errors;
  - runs the unit tests;
  - builds the release executable;
  - builds the installer (spec INS);
  - checks every Markdown file of the repository (see "Markdown").
- On every pull request, the run also checks that the specs it changes agree with the change (see "Spec conformance").
- The run checks that what it builds has every sign-in (see "Sign-ins").
- The run fails if any of these steps fails, and the pull request shows it.
- The executable and the installer built by the run are downloadable as artifacts of the run.

### Spec conformance

A pull request delivers a spec (or an extension of one) together with its code. Before it is merged, the run checks that what the spec folders it changes announce is in the change. Only the lines the pull request adds to `design.md` and `tasks.md` are checked, so that an extension is not held to the files and tests of earlier deliveries; a pull request that changes no spec folder is not checked.

- **Files**: every file named in a row the pull request adds to a module table of a `design.md` is changed by the pull request (added, modified or deleted).
- **Specs impacted**: every spec named in an entry the pull request adds to an "Impact on existing specs" section has its folder changed by the pull request, unless the entry says "none".
- **Texts**: every text listed in a "Texts" section the pull request adds to a `design.md` appears in the code.
- **Dependencies**: every `windows` feature named in a line the pull request adds to a `design.md` is enabled in `Cargo.toml`.
- **Tests**: every Rust test named by its path (`module::tests::name`) in a line the pull request adds to the "Verification results" of a `tasks.md` exists in the code.
- **Tasks**: every task of a `tasks.md` the pull request changes is checked.
- **Over budget**: every result the pull request adds to the "Verification results" of a `tasks.md` and reports as over a budget names the issue that tracks it.
- Each failure names the spec folder, the file and the line that announce what is missing.
- The same check can be run on a computer before the pull request is opened, with the same result.

### Sign-ins

Notch's identifiers for the Gmail and Google Calendar, GitLab.com, GitHub and Outlook 365 sign-ins are stored encrypted in the repository (specs GML, GLB, GHB, OTK). A build that cannot decrypt one of them still succeeds, without that sign-in, so that anyone can build Notch.

- When the run has the key that decrypts them, it fails if one sign-in is missing from what it builds. The failure names each missing sign-in.
- When the run does not have the key, for instance on a pull request from a fork, it builds without the sign-ins and succeeds, as before.
- The run's log never shows a decrypted identifier, whether the run succeeds or fails.

### Markdown

- The repository holds one markdownlint configuration, at its root: every rule with its default settings, except the line length.
- The run checks every Markdown file of the repository against that configuration, without fixing anything. Each issue fails the run and names the file, the line and the rule.
- The same check can be run on a computer, with the same configuration and the same result.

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
- **AC19** — Given a pull request whose `design.md` adds a module table row naming a file the pull request does not change, then the check fails and names that file, its spec folder and the design line.
- **AC20** — Given a pull request whose spec adds an "Impact on existing specs" entry for another spec whose folder the pull request does not change, then the check fails; given the entry says "none", then it passes.
- **AC21** — Given a pull request whose `design.md` adds a "Texts" section with a text the code does not contain, then the check fails and names the text.
- **AC22** — Given a pull request whose `design.md` names a `windows` feature that `Cargo.toml` does not enable, then the check fails.
- **AC23** — Given a pull request whose `tasks.md` adds a verification result naming a test that does not exist in the code, then the check fails and names the test.
- **AC24** — Given a pull request whose `tasks.md` has an unchecked task, then the check fails.
- **AC25** — Given a pull request whose `tasks.md` adds a result over a budget without naming an issue, then the check fails; given it names one (e.g. `#46`), then it passes.
- **AC26** — Given a pull request that extends a spec, then the files, texts and tests of its earlier deliveries are not checked again; given a pull request that changes no spec folder, then the check passes.
- **AC27** — Given a branch that fails the check, when the check is run on the computer before the pull request is opened, then it reports the same failures as the run.
- **AC28** — Given a pull request adding a Markdown file with two headings of the same text, then the check fails and names the file, the line and the rule.
- **AC29** — Given a Markdown file whose only issue would be a line longer than 80 characters, then the check passes.
- **AC30** — Given a branch with a Markdown issue, when the check is run on the computer, then it reports the same issue as the run.
- **AC31** — Given a run that has the decryption key, when the encrypted GitLab.com identifier is missing from the branch, then the check fails and names the GitLab.com sign-in.
- **AC32** — Given a run that does not have the decryption key, then the check builds without the sign-ins and passes.
- **AC33** — Given a run that has the decryption key, whether the check passes or fails for a missing sign-in, then its log contains no decrypted identifier.

## Impact on existing specs

- **UPD**: release versions move from `0.2.0` to `2026.12.0`; an installed Notch must see `2026.12.0` as newer than `0.2.0`, comparing versions part by part as numbers (UPD AC1, AC5).
- **INS**: unchanged; the installer carries the version taken from the tag (AC5), so its name becomes `notch-setup-2026.12.0.exe` (INS AC8).
- Spec conformance (AC19 to AC27): every spec's `design.md` lists the texts the user sees in a "Texts" section (`specs/_template/`), so that they can be checked (AC21). Existing specs are not rewritten: only the lines a pull request adds are checked (AC26).
- Sign-ins (AC31 to AC33): none; specs GML, GLB and OTK keep their behavior, a build without the key still lacks their sign-ins.
- Amended by **GHB**: the GitHub sign-in's identifier is one more encrypted identifier, checked as the others (AC31 to AC33).

## Changes

- Spec conformance check on pull requests (section "Spec conformance", AC19 to AC27), so that a spec and its code cannot drift apart unnoticed before a merge (found in the review of the GitLab component, spec GLB).
- Markdown check on pull requests and pushes to `main` (section "Markdown", AC28 to AC30), so that Markdown issues are caught before a merge instead of piling up on `main`.
- Sign-in check (section "Sign-ins", AC31 to AC33), so that a release cannot ship without a sign-in unnoticed: a pull request once lacked the encrypted GitLab.com identifier, and its run still succeeded.
