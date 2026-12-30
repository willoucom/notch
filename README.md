# Notch

A Windows application that displays the clock in an island at the top of the main screen.

## Build

The compilation decrypts `secrets/google.enc.env`, `secrets/microsoft.enc.env`, `secrets/github.enc.env` and `secrets/gitlab.enc.env` with [SOPS](https://getsops.io): `sops` must be in the `PATH`, with access to the age key of `.sops.yaml`. `docs/maintainer/google-registration.md`, `docs/maintainer/microsoft-registration.md`, `docs/maintainer/github-registration.md` and `docs/maintainer/gitlab-registration.md` describe how these files are made, from the registration of the application with Google, with Microsoft, with GitHub and with GitLab.

```powershell
cargo build --manifest-path app/Cargo.toml
```

The executable is `app/target/debug/notch.exe`.

## Installer

The installer is made with [Inno Setup](https://jrsoftware.org/isinfo.php) 6, from the production version:

```powershell
cargo build --release --manifest-path app/Cargo.toml
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\notch.iss
```

The path of `ISCC.exe` is the one of an installation of Inno Setup for the current user. The installer is `installer/Output/notch-setup-0.1.0.exe`: `0.1.0` is the version of every compilation other than the one of a release.

## Releases

The workflow `.github/workflows/release.yml` publishes a [release](https://github.com/willoucom/notch/releases) every day when `main` has changed since the last one. It can also be started by hand:

```powershell
gh workflow run release.yml
```

A release holds the installer and its checksum. The installed application updates itself from the latest release.

## Tests

```powershell
cargo test --manifest-path app/Cargo.toml
```

## Design system

The design system is described in `design-system/README.md`. Its showcase runs with:

```powershell
cargo run --manifest-path design-system/Cargo.toml
```

## Specs

The application is built from its specs, in `specs/`. `specs/guide.md` describes how they are written and how they lead to the code.
