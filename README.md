# Notch

![Notch logo](app/assets/notch.svg)

A dynamic island for Windows, native and frugal: Rust + Win32 + Direct2D, no web engine, 0 % CPU at rest.

## Prerequisites

- [Rust](https://rustup.rs) (`stable-x86_64-pc-windows-msvc` toolchain)
- Visual Studio Build Tools with the "Desktop development with C++" workload

Install commands, checks and troubleshooting: [docs/installation.md](docs/installation.md).

## Run

```powershell
cd app
cargo run --release
```

Hover the island to expand it; right-click it (or the tray icon) for Settings and Quit.

## Development

The project is spec-driven: see [AGENTS.md](AGENTS.md) for the workflow and [specs/principles.md](specs/principles.md) for the rules and budgets.

## License

[MIT](LICENSE)
