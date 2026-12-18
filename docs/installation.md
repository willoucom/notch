# Development environment setup

Prerequisites to build Notch on Windows 10/11 x64. All commands run in PowerShell.

## 1. Rust

Install rustup, which installs the stable MSVC toolchain (`stable-x86_64-pc-windows-msvc`) by default:

```powershell
winget install Rustlang.Rustup
```

Reopen the terminal so `cargo` is on the `PATH`, then check:

```powershell
cargo --version
rustup default
```

`rustup default` must show a `...-x86_64-pc-windows-msvc` toolchain, and `cargo --version` at least the `rust-version` of `app/Cargo.toml`.

## 2. Visual Studio Build Tools (MSVC compiler and linker)

Rust uses the MSVC linker (`link.exe`) and the Windows SDK. The Build Tools are required with the **Desktop development with C++** workload (`Microsoft.VisualStudio.Workload.VCTools`); Visual Studio Code does not provide them.

Fresh install (several GB, accept the UAC elevation prompt):

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

### If the Build Tools are already installed

`winget install` does not modify an existing installation: it answers "No available upgrade found" without adding the C++ workload. In that case, complete the installation with the Visual Studio installer:

```powershell
& "C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe" modify --installPath "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools" --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --passive --norestart
```

The command returns immediately; the installation goes on in the installer's progress window.

### Check

```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property isComplete
```

The command must print `1`. No output means the C++ compiler is missing; `0` means an incomplete (interrupted) installation: run the `setup.exe modify` command above again.

## 3. Build and run

```powershell
cd app
cargo build --release
cargo run --release
```

### Gmail, GitLab.com and Outlook 365 sign-ins (optional)

Notch's Google client ID and secret are encrypted in `secrets/google.enc.env` (spec GML, design D6), its GitLab.com application ID in `secrets/gitlab.enc.env` (spec GLB, design D7), and its Microsoft application ID in `secrets/microsoft.enc.env` (spec OTK, design D2). `build.rs` decrypts them with [SOPS](https://getsops.io/) and the age key of the author of Notch (`docs/maintainer/gmail-registration.md`). Without SOPS or the key, the build succeeds and warns `Gmail sign-in disabled in this build`, `GitLab.com sign-in disabled in this build` and `Outlook 365 sign-in disabled in this build`: everything works except these sign-ins, the last one covering both Outlook 365 components.

To build with these sign-ins, install SOPS, for instance with [Scoop](https://scoop.sh/):

```powershell
scoop install sops --independent
```

or download `sops-<version>.amd64.exe` from <https://github.com/getsops/sops/releases> to a folder of the `PATH`, renamed `sops.exe`. Then put the key in `%AppData%\sops\age\keys.txt`, or its path in the environment variable `SOPS_AGE_KEY_FILE`.

### Application of `specs-v2`

The application that `specs-v2` describes is the `V2` crate, with its own `Cargo.toml`:

```powershell
cargo run --release --manifest-path V2/Cargo.toml
cargo test --manifest-path V2/Cargo.toml
```

To quit it, right-click the island or its icon in the notification area, then choose `Quit`. The tests run on a separate Windows desktop: they show nothing on the screen and take neither the focus nor the mouse.

Its installer (`specs-v2/structural/installer.md`) is built with Inno Setup 6 (`winget install JRSoftware.InnoSetup`). From the repository root:

```powershell
./V2/installer/build.ps1
```

The script builds the release executable, then writes `V2\target\installer\notch-setup-<version>.exe`, where `<version>` is the `version` of `V2/Cargo.toml`.

Every push to a branch that changes the code of this application, or of the design system it uses, builds it and its installer (`.github/workflows/v2.yml`). The executable is the `notch-v2` artifact of the run, the installer the `notch-v2-installer` artifact.

## 4. Build the installer

The installer (spec INS) is built with Inno Setup 6:

```powershell
winget install JRSoftware.InnoSetup
```

Then, from the repository root:

```powershell
./installer/build.ps1
```

The script builds the release executable, then writes `dist\notch-setup-<version>.exe`, where `<version>` is the `version` of `app/Cargo.toml`. `-Version X.Y.Z` overrides it.

## 5. Publishing a release

Continuous integration (`.github/workflows/ci.yml`, spec REL) checks every pull request and every push to `main`.

Releases are published without anyone pushing a tag: once a day, `.github/workflows/daily-release.yml` tags the latest commit of `main` with the next version `vYYYY.M.N` (year and month in UTC, `N` counting the releases of the month from 0), unless that commit is already tagged, and starts `ci.yml` on the tag. The run builds with that version (taken from the tag, not from `app/Cargo.toml`) and publishes a GitHub Release with the installer, the executable and their SHA-256 checksums.

When a release run fails, its tag stays and the next days do nothing for that commit. Start the run again on the tag:

```powershell
gh workflow run ci.yml --ref vYYYY.M.N
```

Pushing a `vX.Y.Z` tag by hand, or creating the release by hand in GitHub's interface (with a new `vX.Y.Z` tag), works too: in the second case the run attaches the files to the release and keeps its title and notes.

GitHub may delay or drop a scheduled run. Start the daily release by hand on `main`; it does what the scheduled run does, and the schedule keeps running:

```powershell
gh workflow run daily-release.yml --ref main
```

GitHub disables the scheduled workflow after 60 days without activity in the repository; enable it again in the repository's Actions tab.

### Script tests

`scripts/next-version.ps1` computes the next version and `scripts/check-spec.ps1` checks spec conformance; their tests use Pester 5 or later, while Windows ships Pester 3.4. Install it once (from Pester's installation guide): Windows PowerShell first needs the NuGet provider to install modules. Then, from the repository root, run the tests:

```powershell
Install-PackageProvider -Name NuGet -MinimumVersion 2.8.5.201 -Scope CurrentUser -Force
Install-Module -Name Pester -Scope CurrentUser -Force -SkipPublisherCheck
Invoke-Pester scripts
```

### Spec conformance

Every pull request runs `scripts/check-spec.ps1` (spec REL, "Spec conformance"): the spec folders a branch changes must agree with the change. Run it before opening a pull request, from the repository root, once the branch is committed and `origin` fetched:

```powershell
./scripts/check-spec.ps1
```

It prints one line per failure and exits with 1, or prints nothing. `-Base <ref>` compares with another ref than `origin/main`.

### Markdown

Every run checks the Markdown files of the repository against `.markdownlint-cli2.jsonc` (spec REL, "Markdown"). The check needs Node.js:

```powershell
winget install OpenJS.NodeJS.LTS
```

Then, from the repository root:

```powershell
npx --yes markdownlint-cli2@0.24.2 "**/*.md"
```

It prints one line per issue, with the file, the line and the rule, and exits with 1, or reports `0 issues`.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `error: linker 'link.exe' not found` | Build Tools missing or without the C++ workload | Section 2, then check with `vswhere` |
| `cargo` not found right after installing | `PATH` not reloaded | Reopen the terminal |
| `winget install` of the Build Tools does nothing | Existing installation | `setup.exe modify` (section 2) |
| `Inno Setup 6 (ISCC.exe) not found` | Inno Setup missing | `winget install JRSoftware.InnoSetup` (section 4) |
| `Gmail sign-in disabled in this build: sops was not found` | SOPS missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
| `Gmail sign-in disabled in this build: sops could not decrypt …` | Key missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
| `GitLab.com sign-in disabled in this build: sops was not found` | SOPS missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
| `GitLab.com sign-in disabled in this build: sops could not decrypt …` | Key missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
| `Outlook 365 sign-in disabled in this build: sops was not found` | SOPS missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
| `Outlook 365 sign-in disabled in this build: sops could not decrypt …` | Key missing | Section 3, "Gmail, GitLab.com and Outlook 365 sign-ins" |
