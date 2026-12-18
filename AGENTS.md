# Notch

Dynamic island / notch for Windows, in Rust, on gpui-kit.

## Language

Everything in the repository is in English: code, comments, specs, docs, scripts, commit messages. Only translation files contain other languages.

## Spec-driven workflow — mandatory

No feature code without a spec validated by a contributor. A committed spec is validated.

- `specs-v2/guide.md`: how to write a spec. Read it first, with `specs-v2/glossary.md`.
- `specs-v2/_template/`: one template per family.
- `design-system/README.md`: the elements a spec names.

Never commit a new or changed spec before its validation, which is obtained in one way only:

- Ask a question that names the file of the spec and asks for nothing but its validation. One question per spec.
- Only an affirmative answer to that question validates the spec. No other message does, whatever it approves: code, a correction, another spec, a commit, the rest of the work. An approval given before the question never counts.
- The validation covers the spec as it stands when the question is asked. Any later change to the spec requires a new question.
- In doubt, the spec is not validated: ask.

One session does one step, except that steps 1 to 3 may share a session. The next step starts in a new session, from the documents of the repository alone.

1. **Writing.** Change the specs concerned directly, or create one from the template of its family. Check the draft against the guide before showing it. Ask the contributor about anything left open.
2. **Review.** Start one agent per spec, with the review prompt below. Then start a second agent per spec, with the feasibility prompt below. Show their findings to the contributor, each with a proposed correction. A blocked item is corrected in the spec before the validation.
3. **Validation** by a contributor, one spec at a time, as defined above. After it, no question is left open.
4. **Code**, with the tests the spec describes. Before any plan or code, start one agent per spec with the review prompt, and one with the feasibility prompt. Show every finding of both to the contributor, each with a proposed correction, and stop: the code waits until the spec is corrected and validated again, or the contributor says to go on. When the spec cannot be implemented without interpretation, stop and say what is missing: never work around it.

### Review prompt

> Review the spec `<path>`. It is the only document you get: open no other file, follow none of its links, change nothing.
>
> Report only defects in what is written:
>
> - a rule, a state change or a test that cannot be carried out without interpretation;
> - a contradiction between two passages;
> - a rule or a state change that no test validates, or a test whose expected result does not validate what it cites;
> - a test that cannot run automatically on fixed data, or that depends on real time;
> - a passage that does not describe the product.
>
> Propose no addition: no feature, no imagined case. A name defined in another document is not a defect, nor is the theme, which the design system defines. A word used in its usual meaning, or in its Windows meaning, is not a defect. List the most serious defects first. If there is none, say so.

### Feasibility prompt

> Check that the spec `<path>` can be implemented as it is written. Read it with `specs-v2/guide.md`, `specs-v2/glossary.md`, the specs it links to, the design system and the code. Change nothing.
>
> For each rule, each state change and each test, answer:
>
> - "feasible", when it can be implemented without interpretation;
> - "blocked", when the spec leaves something to interpret or relies on something that neither the documents nor the code define. Say what is missing.
>
> Prove each answer with a file and a line. What the code does not contain yet, but the spec defines, is feasible. Propose no solution and no workaround.

### Commits

Commit messages follow Conventional Commits 1.0.0 (<https://www.conventionalcommits.org/en/v1.0.0/>), with the file name of the spec as scope: `feat(clock): …`, `fix(island): …`. A change tied to no spec has no scope (`docs: …`).

One commit per spec: a commit never changes two specs.

## Branches and pull requests

`main` is protected on GitHub (ruleset): it only changes through pull requests, merged by rebase, never by a direct or forced push.

- Every change starts on its own branch from an up-to-date `main`; the branch name is free.
- The spec and its implementation live on the same branch, in one pull request.
- A pull request is a deliverable: it can hold several commits and several specs. Its title says what it delivers, without the format of a commit message. Its description links the specs the branch changes.

## Documentation

- `docs/installation.md`: what is needed to build, check and release the project. Every build prerequisite added to the project is documented there.
- `design-system/README.md`: the design system, how to open its showcase and how to run its tests.
- There is no user setup documentation: users configure nothing.

## Commands

```powershell
cargo build --manifest-path V2/Cargo.toml              # debug, with console
cargo build --release --manifest-path V2/Cargo.toml    # delivery binary, no console
cargo run --manifest-path V2/Cargo.toml
cargo test --manifest-path V2/Cargo.toml               # test bench
```

## Architecture

- `V2/`: the application and its test bench.
- `design-system/`: the design system and its showcase.
