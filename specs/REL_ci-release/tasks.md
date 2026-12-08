# REL — Continuous integration and GitHub releases: tasks

- [x] T1 — `ci.yml` job `build`: clippy, tests, release build, installer, artifacts (AC1, AC2, AC3, AC4)
- [x] T2 — Version from the tag on tag runs (AC5)
- [x] T3 — Job `release`: checksums and GitHub Release, tag only (AC6, AC7, AC8)
- [x] T4 — Fix clippy findings revealed by the first run, if any
- [x] T5 — `docs/installation.md`: publishing a release
- [x] T6 — Verification on pull requests: a normal run, a run with a deliberate clippy warning, a run with a deliberately failing unit test; verification of the workflow file (AC1–AC4, AC7, AC8)
- [x] T7 — Release created by hand: attach the files to it (AC9)
- [x] T8 — Verification on the `v0.1.0` tag (AC6)
- [x] T9 — Verification on test releases, deleted afterwards: a tag whose version differs from `Cargo.toml` (AC5), a release created by hand (AC9)
- [x] T10 — `ci.yml`, for spec GML (design D6): download and check SOPS v3.13.3, `SOPS_AGE_KEY` in the `build` job's environment (AC1, AC4)
- [x] T11 — Verification on the pull request of spec GML: the run decrypts `secrets/google.enc.env` (no `build.rs` warning) and stays green; record the result below (AC1, AC4)
- [x] T12 — `scripts/next-version.ps1` and its Pester tests `scripts/next-version.Tests.ps1` (AC12, AC13, AC14)
- [x] T13 — `ci.yml`: `workflow_dispatch` trigger, tag format check in the `Version` step, Pester step after `cargo test` (AC12–AC15)
- [x] T14 — `.github/workflows/daily-release.yml` (AC10, AC11)
- [x] T15 — `src/github_updates/release.rs`: calendar versions in `versions_compare_as_numbers` (impact on UPD)
- [x] T16 — `docs/installation.md`: daily release, starting the release run by hand on a tag, installing Pester 5 to run the script tests
- [x] T17 — Verification on the pull request: the run is green and runs the Pester tests; `ci.yml` started by hand on a tag `test` publishes nothing, tag deleted afterwards (AC12–AC15)
- [x] T18 — Verification of `daily-release.yml` in a throwaway repository: a run on an untagged commit tags it and dispatches `ci.yml`, a second run on the same commit does nothing (AC10, AC11)
- [x] T19 — `daily-release.yml`: `workflow_dispatch` trigger, failure before tagging on any ref other than `main` (AC16, AC17, AC18)
- [x] T20 — `docs/installation.md`: starting the daily release by hand
- [x] T21 — Verification of `daily-release.yml` in a throwaway repository: a run started by hand on an untagged `main` tags it and dispatches `ci.yml`, a second one does nothing, a run started by hand on another branch fails and tags nothing, the schedule still triggers runs (AC16, AC17, AC18)
- [x] T22 — `scripts/check-spec.ps1` and its Pester tests `scripts/check-spec.Tests.ps1` (AC19 to AC26)
- [x] T23 — `ci.yml`: `fetch-depth: 0` and the `Spec conformance` step on pull requests (AC19 to AC27)
- [x] T24 — `specs/_template/design.md`: "Modules" as a table, "Texts" section (AC19, AC21)
- [x] T25 — `docs/installation.md`: running the check before a pull request (AC27)
- [x] T26 — Outside the CI: AGENTS.md workflow step 9, skills `spec-conformance-review` and `open-pr`
- [x] T27 — Verification: Pester tests, `scripts/check-spec.ps1` on this branch, and on a throwaway repository with a failing branch; record the results below (AC19 to AC27)

## Verification results

- AC1, AC4: pull request runs of #15 report clippy, tests, release build and installer build; the run uploads `notch-<version>.exe` and `notch-setup-<version>.exe` as artifacts.
- AC2: the first run of #15 failed on a clippy warning (`chunks_exact_to_as_chunks`).
- AC3: draft pull request #23, closed without merging, added a deliberately failing unit test; the `Unit tests` step failed (`12 passed; 1 failed`) and so did the check.
- AC6: release v0.1.0 held `notch-0.1.0.exe`, `notch-setup-0.1.0.exe` and their `.sha256` files; `sha256sum -c` passed on the downloaded files.
- AC7, checked in `.github/workflows/ci.yml`: the only `push` triggers are the `main` branch and tags matching `v[0-9]+.[0-9]+.[0-9]+`; no other tag starts a run.
- AC8, checked in `.github/workflows/ci.yml`: the `release` job, the only one that publishes, has `needs: build` and `if: github.ref_type == 'tag'`; any failed step of `build` (clippy, tests, release build, installer) skips it.
- AC5, AC6: tag `v0.0.1` pushed while `Cargo.toml` said 0.1.0; the run succeeded and published release `v0.0.1` with `notch-0.0.1.exe`, `notch-setup-0.0.1.exe` and their `.sha256` files; `sha256sum -c` passed; the installer's ProductVersion and FileVersion were 0.0.1. Release and tag deleted afterwards.
- AC9: release `v0.0.2` created through the GitHub API with a test title and notes, which created its tag and started the run; once it succeeded, `notch-0.0.2.exe`, `notch-setup-0.0.2.exe` and their `.sha256` files were attached, `sha256sum -c` passed, and the title and notes were unchanged. Release and tag deleted afterwards.
- AC1, AC4, spec GML: the pull request run of the Gmail component downloaded SOPS, matched it against the release checksum, decrypted `secrets/google.enc.env` (no `build.rs` warning in clippy, tests or release build) and succeeded; the uploaded `notch-<version>.exe` holds the Google client ID.
- AC10, AC11, verified in a throwaway private repository holding `daily-release.yml` (with a `workflow_dispatch` trigger added to start it on demand), `scripts/next-version.ps1` and a `ci.yml` that prints its ref, with `v2026.12.0` on the first commit and an untagged second commit on `main`: the first run tagged the second commit `v2026.12.1` and started `ci.yml`, whose run had `ref_type` `tag` and `GITHUB_REF_NAME` `v2026.12.1`; a second run printed `The latest commit of main is already released`, created no tag and started no run. Repository deleted afterwards.
- AC12, AC13, AC14: Pester tests of `scripts/next-version.Tests.ps1` (`starts the month at 0`, `starts at 0 without any tag`, `follows the first release of the month`, `counts as a number within the month`, `starts a new month at 0 without a leading zero`, `ignores the same month of another year`), run by the `Script tests` step of the pull request run.
- AC7, AC15: tag `test` pushed on the branch head started no run; `ci.yml` started by hand on it failed at the `Version` step (`test is not a vX.Y.Z tag`), the `release` job was skipped and no release `test` exists. Tag deleted afterwards.
- Impact on UPD: `versions_compare_as_numbers` in `src/github_updates/release.rs`.
- AC16, AC17, verified in a throwaway private repository holding this branch's `daily-release.yml`, `scripts/next-version.ps1` and a `ci.yml` that prints its ref, with `v2026.12.0` on the first commit, an untagged second commit on `main` and a branch `other`: started by hand on `other`, the run failed with `refs/heads/other is not main: the daily release only tags main` and created no tag; started by hand on `main`, it tagged the second commit `v2026.12.1` and started `ci.yml`, whose run printed `ref_type=tag ref_name=v2026.12.1`; started by hand on `main` again, it printed `The latest commit of main is already released`, created no tag and started no run. Repository deleted afterwards.
- AC18, checked in `.github/workflows/daily-release.yml`: the `schedule` trigger stays next to `workflow_dispatch`; GitHub runs a workflow when any one of the events under `on:` occurs (GitHub Actions documentation, "Using multiple events").
- AC19 to AC26: Pester tests of `scripts/check-spec.Tests.ps1` (`fails on a module table file the branch does not change`, `passes on a module table file the branch adds`, `passes on a module table file the branch renames`, `does not take a comment in a code block for a heading`, `fails on an impacted spec whose folder is not changed`, `passes on an impact that says none, or whose spec is changed`, `checks the texts the user sees against the code`, `checks the windows features named against Cargo.toml`, `checks the tests named in the verification results`, `fails on an unchecked task`, `asks a result over a budget for its issue`, `leaves earlier deliveries and branches without spec alone`), each on a throwaway Git repository; they pass in Windows PowerShell 5.1 with Pester 6.3.0, and run in the `Script tests` step of the pull request run.
- AC19, AC21 to AC25, by hand in Windows PowerShell 5.1 on a throwaway repository whose branch named a file it did not change, a text with an accent absent from the code, `Win32_System_Ole`, a test that does not exist, a result marked `Over` without an issue and an unchecked task: the script printed one line per failure, each with its file and line, and exited with 1.
- AC24, AC27: `scripts/check-spec.ps1` on this branch, committed with T27 still unchecked, printed `specs/REL_ci-release/tasks.md:29: unchecked task` and exited with 1; once T27 was checked, it printed nothing and exited with 0. The `Spec conformance` step of the pull request run runs the same script on the same commits.
