# REL — Continuous integration and GitHub releases

## Goal

Every change is checked automatically on Windows before it is merged, and publishing a version is a matter of pushing a tag: GitHub builds Notch and its installer (spec INS) and publishes them as a release users can download.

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

## Acceptance criteria

- **AC1** — Given a pull request to `main`, then a check runs on Windows and reports clippy, tests, release build and installer build.
- **AC2** — Given code with a clippy warning, when it is pushed to a pull request, then the check fails.
- **AC3** — Given a failing unit test, when it is pushed to a pull request, then the check fails.
- **AC4** — Given a successful run on a pull request or on `main`, then the release executable and the installer are downloadable from the run's artifacts.
- **AC5** — Given `Cargo.toml` says 0.1.0, when tag `v0.2.0` is pushed, then the executable and installer built by the run carry version 0.2.0.
- **AC6** — Given a successful tag run, then a GitHub Release `v0.2.0` exists with the installer, the executable and their SHA-256 checksums, and each checksum matches its downloaded file.
- **AC7** — Given the workflow, then only tags of the form `vX.Y.Z` start a run: any other tag (e.g. `test`) starts nothing and publishes nothing.
- **AC8** — Given the workflow, then publishing runs only on a tag run and only after every check and build step succeeded: a failed step publishes nothing.
- **AC9** — Given a release `v0.2.0` created by hand in GitHub's interface, when its run succeeds, then the installer, the executable and their SHA-256 checksums are attached to that release, and its title and notes are unchanged.
