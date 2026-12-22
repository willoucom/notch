# Notch

A Windows application that displays the clock in an island at the top of the main screen.

## Build

```powershell
cargo build --manifest-path app/Cargo.toml
```

The executable is `app/target/debug/notch.exe`.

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
