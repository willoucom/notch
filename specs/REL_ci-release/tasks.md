# REL — Continuous integration and GitHub releases: tasks

- [x] T1 — `ci.yml` job `build`: clippy, tests, release build, installer, artifacts (AC1, AC2, AC3, AC4)
- [x] T2 — Version from the tag on tag runs (AC5)
- [x] T3 — Job `release`: checksums and GitHub Release, tag only (AC6, AC7, AC8)
- [x] T4 — Fix clippy findings revealed by the first run, if any
- [x] T5 — `docs/installation.md`: publishing a release
- [x] T7 — Release created by hand: attach the files to it (AC9)
- [ ] T6 — Verification: a pull request run, a run with a deliberate clippy warning and a failing test (then reverted), a `v0.1.0` tag after merge (AC1–AC8)

## Verification results

2026-12-05:

- AC1, AC4: pull request runs of #15 report clippy, tests, release build and installer build; the run uploads `notch-<version>.exe` and `notch-setup-<version>.exe` as artifacts.
- AC2: the first run of #15 failed on a clippy warning (`chunks_exact_to_as_chunks`), fixed in the next commit.
- AC6: release v0.1.0 holds `notch-0.1.0.exe`, `notch-setup-0.1.0.exe` and their `.sha256` files; `sha256sum -c` passes on the downloaded files.
- AC8: the first v0.1.0 run failed in the `release` job (release already created by hand), and published no files. That case is now handled (AC9, #18).
- Still to check: a failing unit test (AC3); a tag whose version differs from `Cargo.toml` (AC5, v0.1.0 matched it); a non-`vX.Y.Z` tag (AC7); a release created by hand after #18 (AC9).
