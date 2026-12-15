# REL — Continuous integration and GitHub releases: design

## Modules

- `.github/workflows/ci.yml` (new): one workflow, two jobs. The sign-in check adds one variable to the `build` job's environment (see "Sign-ins").
- `.github/workflows/daily-release.yml` (new with the daily release): tags `main` once a day and starts `ci.yml` on the tag (AC10, AC11). Gains a `workflow_dispatch` trigger so it can be started by hand (AC16 to AC18).
- `scripts/next-version.ps1` (new with the daily release): computes the next tag from the existing tags and a UTC date (AC12 to AC14). `scripts/next-version.Tests.ps1` holds its Pester tests.
- `scripts/check-spec.ps1` (new with the spec conformance check): checks the spec folders a branch changes against the change (AC19 to AC27). `scripts/check-spec.Tests.ps1` holds its Pester tests.
- `.markdownlint-cli2.jsonc` (new with the Markdown check): the markdownlint configuration of the repository (AC28 to AC30, see "Markdown").
- `build.rs` (changed with the sign-in check): fails instead of warning when the CI asks for every sign-in, without printing any value (AC31 to AC33, see "Sign-ins").
- `specs/_template/design.md`: "Modules" as a table, and a "Texts" section (see "Template").
- `app/src/github_updates/release.rs`: no code change. `Version` already orders `X.Y.Z` as three `u32`s; `versions_compare_as_numbers` gains calendar versions (`2026.12.0 > 0.2.0`, `2026.12.0 > 2026.9.0`) to pin the UPD impact.
- `docs/installation.md`: the "Publishing a release" section describes the daily release and how to start the release run by hand on a tag; pushing a `vX.Y.Z` tag by hand still works. It also says how to start the daily release by hand (`gh workflow run daily-release.yml`). A "Markdown" section (added with the Markdown check) gives the command that runs the check on a computer and its prerequisite, Node.js (AC30).
- The clippy findings on the current code (collapsible `if`s, a complex type, a manual `div_ceil` and checked division) are fixed in the same pull request, without behavior change (AGENTS.md bug-fix rule).

## Triggers

- `pull_request` to `main`, `push` to `main` (AC1).
- `push` of tags matching `v[0-9]+.[0-9]+.[0-9]+` (GitHub filter pattern). Any other pushed tag starts nothing, so it cannot publish (AC7).
- `workflow_dispatch` (added with the daily release): a tag pushed with `GITHUB_TOKEN` starts no workflow, `workflow_dispatch` being one of the two exceptions (GitHub Actions documentation, "Triggering a workflow from a workflow"). The daily release therefore starts `ci.yml` on its tag with `gh workflow run ci.yml --ref <tag>`. Such a run has `github.ref_type == 'tag'` and `GITHUB_REF_NAME == '<tag>'` (checked in a throwaway repository, issue #35), so the tag logic below applies unchanged. The same trigger lets a maintainer start the run by hand on an existing tag, for instance after a failed release run.

## Job `build` (`windows-latest`)

1. `actions/checkout`.
2. Tag run only: the step fails unless the tag matches `^v[0-9]+\.[0-9]+\.[0-9]+$`. With `workflow_dispatch`, any tag can start a run, so the push filter no longer guarantees the form; failing here means the `release` job, which needs `build`, publishes nothing (AC15), and no malformed version is written to `app/Cargo.toml`. The check sits in `build` rather than in `release` for that second reason. Then version = tag without the `v`; the `version` line of `[package]` in `app/Cargo.toml` is rewritten with it (in the runner's checkout only, never committed), so the compiled package version, the installer and the file names all say X.Y.Z (AC5).
3. Toolchain: `rustup toolchain install stable --profile minimal --component clippy` (rustup is preinstalled on the runner).
4. `Swatinem/rust-cache`: caches `~/.cargo` and `app/target` between runs (`workspaces: app`). The release build uses fat LTO and one codegen unit, so the cache saves several minutes per run.
5. `cargo clippy --all-targets -- -D warnings`, in `app/` (AC2).
6. `cargo test`, in `app/` (AC3), then `Invoke-Pester scripts -CI` (added with the daily release) for the tests of `scripts/next-version.ps1`.
7. Inno Setup: installed with `choco install innosetup` only if `ISCC.exe` is not already on the runner (the image's tool list changes over time).
8. `installer/build.ps1` (spec INS), with `-Version` on a tag run: release build and installer.
9. Copies `app\target\release\notch.exe` to `dist\notch-<version>.exe`, then `actions/upload-artifact` uploads `dist\` (AC4).

Any failing step fails the job and the pull request check.

Added for spec GML (design D6), so that the released `notch.exe` can sign in to Gmail:

- Before clippy, a step downloads `sops-v3.13.3.amd64.exe` from <https://github.com/getsops/sops/releases>, checks it against the checksums file of the same release, and puts it on the `PATH` as `sops.exe`.
- The job's environment holds `SOPS_AGE_KEY: ${{ secrets.SOPS_AGE_KEY }}`, so that `build.rs` decrypts `secrets/google.enc.env` for clippy, the tests and the release build.
- A run without the secret (for instance a pull request from a fork, if GitHub does not pass secrets to it) still succeeds: `build.rs` then builds with empty values and prints a warning. A run with the secret fails when a sign-in is missing (see "Sign-ins").

Added for spec GLB (design D7), so that the released `notch.exe` can sign in to GitLab.com: `build.rs` also decrypts `secrets/gitlab.enc.env` with the same SOPS and the same `SOPS_AGE_KEY`; the workflow is unchanged.

Added for spec OTK (design D2), so that the released `notch.exe` can sign in to Outlook 365: `build.rs` also decrypts `secrets/microsoft.enc.env` with the same SOPS and the same `SOPS_AGE_KEY`; the workflow is unchanged.

Added for the spec conformance check (AC19 to AC27):

- `actions/checkout` gets `fetch-depth: 0`, so that the pull request's base is in the history and `git diff origin/<base>...HEAD` works. On a pull request, the checked-out ref is GitHub's merge commit, whose first parent is the base.
- A `Spec conformance` step, pull requests only (`if: github.event_name == 'pull_request'`), right after the checkout and before the toolchain, so that a drift fails fast: `./scripts/check-spec.ps1 -Base origin/${{ github.base_ref }}`. On `main` and on tags there is no base to compare with: the check already ran on the pull request.

Added for the Markdown check (AC28 to AC30): a `Markdown` step right after `Spec conformance` and before the toolchain, so that a Markdown issue fails fast, on every run (pull request, `main`, tag): `npx --yes markdownlint-cli2@0.24.2 "**/*.md"`. Without `--fix`, the linter changes nothing; it prints one line per issue, `<file>:<line> error <rule> <description>`, and exits with 1 (AC28).

## Sign-ins

Added with the sign-in check (AC31 to AC33).

- `ci.yml`: the `build` job's environment gains `NOTCH_REQUIRE_SIGN_INS: ${{ secrets.SOPS_AGE_KEY != '' }}`. GitHub gives an empty string for a secret the run does not have, so the variable is `true` only when `SOPS_AGE_KEY` is available (a secret that does not exist gave `false` in a run of a throwaway branch, issue #49). The comment above `SOPS_AGE_KEY` names every encrypted file, no longer Google's only.
- `build.rs`, `secrets()`: decrypts every file of `SECRETS` before printing any value or warning. If one fails and `NOTCH_REQUIRE_SIGN_INS` is `true`, it writes one line per missing sign-in to stderr, `<sign-in> disabled in this build: <reason>`, and exits with code 1: cargo fails the step and shows those lines (AC31). Otherwise it prints the warnings, then the `cargo:rustc-env` lines, as before (AC32). `cargo:rerun-if-env-changed=NOTCH_REQUIRE_SIGN_INS`, so that a change of the variable runs the script again.
- No value in the log (AC33): when a build script fails, cargo prints its whole stdout, `cargo:rustc-env` lines included, and GitHub does not mask them, since they are not GitHub secrets. So `build.rs` exits before printing any value, and `main` calls `secrets()` last, after the manifest and icon resources, so that no other failure of the script happens once values are printed. A first try that panicked on the first missing file, after printing the values of the files before it, put the Google values in a run's log (run deleted).
- The check is in `build.rs`, not in the workflow: a step searching the build output for the warning would depend on its wording and on capturing the output of clippy, the tests and the release build. `build.rs` runs on every CI run: `Swatinem/rust-cache` restores no build directory of `notch` itself (checked in the runs of issue #49), and `NOTCH_REQUIRE_SIGN_INS` and the secret files are watched by `rerun-if-*` lines.
- The first step that builds, clippy, fails, so the run stops before the tests and the release build.

## Markdown: `.markdownlint-cli2.jsonc`

- `config`: `default: true` (every rule with its default settings) and `MD013: false` (no line length, AC29).
- `gitignore: true`: the files `.gitignore` excludes are not linted, so a computer with a build (`app/target/`), an installer (`dist/`) or worktrees (`.claude/worktrees/`) checks the same files as the run (AC30).
- The linter reads this file by itself from the repository root, in the run and on a computer: the same command gives the same result (AC30).
- The version of `markdownlint-cli2` is pinned in the command, in the workflow and in `docs/installation.md`, so that a new release of the linter, which may add rules, does not fail a run on unchanged files. Upgrading it is a change of its own, which fixes what the new version reports.

## Spec conformance: `scripts/check-spec.ps1`

- Parameters: `-Base` (default `origin/main`), the ref the branch is compared with. Run from the repository root, in the CI and on a computer (AC27): same script, same inputs (the Git history and the files), same output.
- Output: one line per failure, `<spec folder>/<file>:<line>: <what is missing>` (AC19), then exit code 1; `git` output is read as UTF-8, so that texts with non-ASCII characters (e.g. `…`) compare right; nothing and exit code 0 when every check passes.
- **Lines checked**: for each `specs/<CODE>_<name>/` folder changed by `git diff --name-only <Base>...HEAD` (`specs/_template/` excluded), the line numbers that `git diff --unified=0 <Base>...HEAD` adds to its `spec.md`, `design.md` and `tasks.md` (hunk headers `@@ -a,b +c,d @@`). Each file is read whole at `HEAD` to know the heading every added line sits under (a `#` line inside a fenced code block is not a heading); only added lines are checked (AC26). No changed spec folder: nothing to check (AC26).
- **Files** (AC19): in `design.md`, under a heading containing "Modules" or "Files", a table row whose first cell holds backticked paths (a token with a `/` or a file extension, e.g. `` `app/src/oauth.rs` ``, `` `app/build.rs` ``): each path is in `git diff --name-only --no-renames <Base>...HEAD`, which also lists deleted files, and a renamed file under both its old and its new path.
- **Specs impacted** (AC20): in `spec.md`, a bullet under the "Impact on existing specs" heading: each bold three-letter code (`**CMP**`) other than the folder's own has a `specs/<CODE>_*` file changed, unless the text after the colon starts with "none".
- **Texts** (AC21): in `design.md`, a bullet under a "Texts" heading holding a double-quoted text. Placeholders written `<name>` split it into literal fragments; each fragment appears in a `.rs` file under `app/src/`.
- **Dependencies** (AC22): in `design.md`, a backticked token of the form of a `windows` crate feature (`Win32_…`, `Data_…`, `Foundation_…`, `Networking_…`, `Security_…`, `Graphics_…`, `UI_…`, `System_…`) is listed in the `features` of `[dependencies.windows]` in `app/Cargo.toml`. A design that names a feature it does not enable writes it without backticks.
- **Tests** (AC23): in `tasks.md`, a line under the "Verification results" heading: a backticked token containing `::tests::` names a Rust test, whose last segment must exist as `fn <name>` in a `.rs` file under `app/src/`; bare snake_case tokens on the same line after it name tests of the same module and are checked the same way. Pester tests (named in sentences) are not checked.
- **Tasks** (AC24): in every changed `tasks.md`, any `- [ ]` line fails, added or not.
- **Over budget** (AC25): in `tasks.md`, an added line under "Verification results" with a table cell starting with "Over", or the words "over the" followed by "budget", holds an issue reference `#<number>`.
- PowerShell, as `scripts/next-version.ps1`: the workflows already use `pwsh`, and the checks are text matching over Git output. Its tests, `scripts/check-spec.Tests.ps1`, are Pester tests citing `REL AC19` to `REL AC26` (AC27 is checked by hand): each builds a throwaway Git repository in Pester's `TestDrive` with a base commit and a branch commit, then runs the script on it. They run with the other script tests in the `Script tests` step.
- Only what the documents announce is checked: a spec and code that disagree in meaning are found by the conformance review of AGENTS.md, done by an agent other than the author before the pull request.

## Template

`specs/_template/design.md`: the "Modules" section becomes a table (`| File | Role |`) and a "Texts" section lists the user-visible texts, one double-quoted text per bullet, placeholders written `<name>`. Existing specs are not rewritten (spec, "Impact on existing specs").

## Job `release`

- `needs: build`, runs only on a tag (`if: github.ref_type == 'tag'`; the `build` job fails on any tag not of the form `vX.Y.Z`, see Triggers and step 2), so a failed build publishes nothing (AC8, AC15).
- `permissions: contents: write` on this job only; the rest of the workflow is read-only.
- Runs on `ubuntu-latest` (no Windows tool needed, faster to start). `actions/download-artifact`, then one `<file>.sha256` per file written by `sha256sum` (so `sha256sum -c` works), then `gh release create vX.Y.Z` with the installer, the executable and both `.sha256` files, using `GITHUB_TOKEN` (AC6). If the release already exists (created by hand, AC9), `gh release upload --clobber` attaches the files to it instead, leaving its title and notes alone; `--clobber` also lets a re-run replace files from a previous attempt.

## Next version: `scripts/next-version.ps1`

- Parameters: the list of existing tags and a UTC date (the current one by default). Output: the next tag.
- Keeps the tags matching `^v(\d+)\.(\d+)\.(\d+)$` whose year and month equal the date's, takes the highest third part compared as a number, and returns `v<year>.<month>.<N + 1>`; with no tag for that month, `v<year>.<month>.0` (AC12 to AC14). Year and month are written as integers, so no part has a leading zero.
- A PowerShell script, because the workflows already use `pwsh` and the logic is a few lines. Its logic runs without network, so it has unit tests (AGENTS.md), written with Pester and citing `REL AC12` to `REL AC14`.

## Workflow `daily-release.yml`

- `on: schedule`, once a day, at a minute other than `:00`: GitHub may delay or drop scheduled runs at the start of an hour (GitHub Actions documentation, `schedule` event). A scheduled run uses the latest commit of `main`.
- `on: workflow_dispatch` (AC16, AC17), so that a scheduled run that GitHub dropped can be replaced by hand. Several events under `on:` trigger the workflow when any one of them occurs (GitHub Actions documentation, "Using multiple events"), so the schedule keeps running (AC18); `ci.yml` already combines `push` and `workflow_dispatch` this way.
- A run started by hand can be started on any branch, whose latest commit is not the latest commit of `main`. The step fails, before tagging anything, unless `GITHUB_REF` is `refs/heads/main`: a run on another branch tags nothing and shows as failed, so the mistake is visible rather than looking like a release with nothing to do. A scheduled run always has that ref.
- One job on `ubuntu-latest` (PowerShell 7 is on the image, per the Ubuntu readmes of `actions/runner-images`), `permissions: contents: write` (push the tag) and `actions: write` (dispatch `ci.yml`; without it the dispatch fails with HTTP 403, checked in issue #35).
- Steps:
  1. `actions/checkout` with `fetch-depth: 0`, so every tag is present.
  2. If `git tag --points-at HEAD` lists a tag matching `^v\d+\.\d+\.\d+$`, the job ends with nothing done (AC11).
  3. Otherwise `scripts/next-version.ps1` with `git tag --list 'v*'`, then `git tag <tag>` and `git push origin <tag>` with the checkout's `GITHUB_TOKEN`, then `gh workflow run ci.yml --ref <tag>` (AC10).
- A failed release run leaves its tag; the next day sees the tag and does nothing (AC11). The maintainer starts `ci.yml` again on that tag by hand (spec, "started by hand").
- GitHub disables scheduled workflows of a public repository after 60 days without activity; they are re-enabled by hand in the Actions tab. With no commit to `main` for 60 days, there is nothing to release anyway.

## Not done

- `scripts/measure.ps1` does not run in CI: CPU figures on a shared runner are too noisy to be a gate. Budgets stay checked by hand per spec, as today.
- `notch.exe` has no version resource (file properties): adding one needs a resource compiler in `build.rs`. The executable's version is in its file name and the installer's properties.
- The `assemblyIdentity` version of `app.manifest` (spec CMP), embedded in `notch.exe`, is fixed and does not follow the package version: Windows requires the element but does not use its version for an executable.

## Dependencies

SOPS (spec GML, design D6), downloaded by the `build` job, none shipped. GitHub Actions, none shipped: `actions/checkout`, `actions/upload-artifact`, `actions/download-artifact` (GitHub's own), `Swatinem/rust-cache` (third party, widely used, build speed only). Pinned to a major version.

Pester 5 (added with the daily release), test only, none shipped: preinstalled on `windows-latest`, where the `build` job runs it (the Windows readmes of `actions/runner-images` list Pester 5). Windows itself ships Pester 3.4, so running the script tests locally needs `Install-Module -Name Pester -Force -SkipPublisherCheck` (Pester's installation guide: the built-in 3.4 is signed with another certificate), documented in `docs/installation.md`.

markdownlint-cli2 (added with the Markdown check), check only, none shipped: the command-line tool of markdownlint, by the author of markdownlint, run with `npx` at a pinned version (see "Markdown"). Node.js and npm are preinstalled on `windows-latest` (the Windows Server 2025 readme of `actions/runner-images` lists Node 22 and npm 10; `npx` comes with npm), so the job needs no setup step and no third-party action. On a computer, it needs Node.js, documented in `docs/installation.md`.

## Budget impact

None: no change to the shipped binary.
