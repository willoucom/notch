# Notch

Dynamic island / notch for Windows, in native Rust (Win32 + Direct2D through the `windows` crate). First goal: use as little CPU and RAM as possible.

## Language

Everything in the repository is in English: code, comments, specs, docs, scripts, commit messages. Only translation files contain other languages. Conversation with the user stays in French.

## Spec-driven workflow — mandatory

No feature code without a spec approved by the user.

1. Read `specs/principles.md`: these rules take precedence over everything else.
2. For a new feature, create `specs/CODE_name/` by copying `specs/_template/`: `name` is the feature's full id (for a component, its id) and `CODE` a code of 3 uppercase letters (e.g. `OTC_outlook365_calendar`), absent from `specs/` on `origin/main`. When two branches chose the same code, the one merged second renames its code.
3. Write `spec.md` (the *what*: observable behavior and acceptance criteria numbered AC1, AC2… in Given / When / Then form, no technical details), then **wait for approval**.
4. Write `design.md` (the *how*: modules, system APIs, impact on the P2 budgets, justification of every new dependency), then **wait for approval**.
5. Write `tasks.md`: ordered tasks, each linked to the ACs it covers.
6. Implement task by task, checking them off in `tasks.md`.
7. Check every AC; for budgets, run `scripts/measure.ps1` on a release build and record the figures in the "Verification results" section of `tasks.md`. Set the spec status to **delivered**.

Rules:

- A behavior change along the way first updates `spec.md` (and `design.md` if needed), with approval, before the code.
- A design that would break a principle says so explicitly and waits for a decision.
- Bug fixes that do not change the expected behavior need no new spec, but cite the AC concerned.
- Commit messages are prefixed with the spec code: `[OTC] …`.
- Specs and code comments refer to a spec by its code: `spec OTK`, `OTK AC2`.
- A component tied to a specific service is named after that service, not after the generic function (`outlook365`, not `mail`): the same id is used for the spec folder, the module, the settings keys and the docs.

## Branches and pull requests

Repository: <https://github.com/willoucom/notch>. `main` is protected on GitHub (ruleset): it only changes through pull requests, never by a direct or forced push.

- Never commit to `main` directly. Every change starts on its own branch from an up-to-date `main`; the branch name is free.
- The spec, its design and its implementation live on the same branch, in one pull request.
- Pull request title: the commit prefix and a summary (`[WTH] Weather component`). The description lists the ACs covered and, for a feature, links the spec folder and the verification results of `tasks.md`.

## Documentation

- `docs/installation.md`: only what is needed to build and run the project.
- `docs/maintainer/`: one-time tasks of the author of Notch (e.g. registering Notch with an online service).
- There is no user setup documentation: users configure nothing outside the settings panel (`specs/principles.md`, P6).

## Commands

Build prerequisites (Rust, MSVC Build Tools): `docs/installation.md`. Every build prerequisite added to the project is documented there.

```powershell
cargo build              # debug, with console
cargo build --release    # measurement and delivery binary, no console
cargo run
./scripts/measure.ps1    # CPU/RAM budgets (P2) on the release build
```

## Architecture

- `src/island.rs`: Win32 window, message loop, hover, single-frame shape switch.
- `src/render.rs`: software Direct2D rendering into a DIB, `UpdateLayeredWindow`.
- Details and the reasons for each choice live in the specs' `design.md` files.
