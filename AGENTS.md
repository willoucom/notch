# Notch

A Windows application that displays the clock in an island at the top of the main screen.

## Language

English: code, comments, specs, documentation and commit messages.

## Spec-driven workflow — mandatory

`specs/guide.md` is the only reference for the specs: how they are written, reviewed and validated, and how they lead to the code. Read it first, with `specs/glossary.md`.

## Commands

```text
cargo test --manifest-path app/Cargo.toml    # test bench
cargo run --manifest-path design-system/Cargo.toml    # showcase of the design system
cargo fmt --manifest-path app/Cargo.toml    # format of the application
cargo fmt --manifest-path design-system/Cargo.toml    # format of the design system
```

## Architecture

- `app/`: the `notch` crate, the application.
- `design-system/`: the design system (`README.md`) and the `design-system` crate that draws its elements, with the showcase.
- `docs/maintainer/`: the procedures of the maintainer outside the repository, such as the registrations with Google, with Microsoft, with GitHub and with GitLab.
- `installer/`: the script of the installer, made with Inno Setup.
- `secrets/`: the OAuth clients of the application, encrypted with SOPS, which the compilation of `app/` decrypts.
- `specs/`: the guide, the glossary, the templates and the specs.
- `.github/workflows/`: the checks that GitHub Actions runs on each pull request and on `main`, and the daily release.
- `.github/actions/`: the steps that the workflows share.
- `.claude/rules/`: the rules of the project for agents.
- `.claude/skills/`: the skills that run the steps of `specs/guide.md`.
