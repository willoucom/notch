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
