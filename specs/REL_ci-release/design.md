# REL — Continuous integration and GitHub releases: design

## Modules

- `.github/workflows/ci.yml` (new): one workflow, two jobs.
- `docs/installation.md`: a short "Publishing a release" section (push a `vX.Y.Z` tag).
- The clippy findings on the current code (collapsible `if`s, a complex type, a manual `div_ceil` and checked division) are fixed in the same pull request, without behavior change (AGENTS.md bug-fix rule).

## Triggers

- `pull_request` to `main`, `push` to `main` (AC1).
- `push` of tags matching `v[0-9]+.[0-9]+.[0-9]+` (GitHub filter pattern). Any other tag starts nothing, so it cannot publish (AC7).

## Job `build` (`windows-latest`)

1. `actions/checkout`.
2. Tag run only: version = tag without the `v`; the `version` line of `[package]` in `Cargo.toml` is rewritten with it (in the runner's checkout only, never committed), so the compiled package version, the installer and the file names all say X.Y.Z (AC5).
3. Toolchain: `rustup toolchain install stable --profile minimal --component clippy` (rustup is preinstalled on the runner).
4. `Swatinem/rust-cache`: caches `~/.cargo` and `target` between runs. The release build uses fat LTO and one codegen unit, so the cache saves several minutes per run.
5. `cargo clippy --all-targets -- -D warnings` (AC2).
6. `cargo test` (AC3).
7. Inno Setup: installed with `choco install innosetup` only if `ISCC.exe` is not already on the runner (the image's tool list changes over time).
8. `installer/build.ps1` (spec INS), with `-Version` on a tag run: release build and installer.
9. Copies `target\release\notch.exe` to `dist\notch-<version>.exe`, then `actions/upload-artifact` uploads `dist\` (AC4).

Any failing step fails the job and the pull request check.

Added for spec GML (design D6), so that the released `notch.exe` can sign in to Gmail:

- Before clippy, a step downloads `sops-v3.13.3.amd64.exe` from <https://github.com/getsops/sops/releases>, checks it against the checksums file of the same release, and puts it on the `PATH` as `sops.exe`.
- The job's environment holds `SOPS_AGE_KEY: ${{ secrets.SOPS_AGE_KEY }}`, so that `build.rs` decrypts `secrets/google.enc.env` for clippy, the tests and the release build.
- A run without the secret (for instance a pull request from a fork, if GitHub does not pass secrets to it) still succeeds: `build.rs` then builds with empty values and prints a warning.

## Job `release`

- `needs: build`, runs only on a tag (`if: github.ref_type == 'tag'`; only `vX.Y.Z` tags start a run, see Triggers), so a failed build publishes nothing (AC8).
- `permissions: contents: write` on this job only; the rest of the workflow is read-only.
- Runs on `ubuntu-latest` (no Windows tool needed, faster to start). `actions/download-artifact`, then one `<file>.sha256` per file written by `sha256sum` (so `sha256sum -c` works), then `gh release create vX.Y.Z` with the installer, the executable and both `.sha256` files, using `GITHUB_TOKEN` (AC6). If the release already exists (created by hand, AC9), `gh release upload --clobber` attaches the files to it instead, leaving its title and notes alone; `--clobber` also lets a re-run replace files from a previous attempt.

## Not done

- `scripts/measure.ps1` does not run in CI: CPU figures on a shared runner are too noisy to be a gate. Budgets stay checked by hand per spec, as today.
- `notch.exe` has no version resource (file properties): adding one needs a resource compiler in `build.rs`. The executable's version is in its file name and the installer's properties.
- The `assemblyIdentity` version of `app.manifest` (spec CMP), embedded in `notch.exe`, is fixed and does not follow the package version: Windows requires the element but does not use its version for an executable.

## Dependencies

SOPS (spec GML, design D6), downloaded by the `build` job, none shipped. GitHub Actions, none shipped: `actions/checkout`, `actions/upload-artifact`, `actions/download-artifact` (GitHub's own), `Swatinem/rust-cache` (third party, widely used, build speed only). Pinned to a major version.

## Budget impact

None: no change to the shipped binary.
