# AST — Start at sign-in: design

## Modules

- `src/autostart.rs` (new): the only place that knows how start at sign-in is stored.
  - `is_enabled() -> bool`: true when the `Run` value exists and Windows does not mark it as disabled (see below).
  - `set_enabled(bool) -> windows::core::Result<()>`: writes or deletes the values.
  - `const VALUE_NAME: &str = "Notch"`, shared with the installer script (spec INS), which writes the same value.
- `src/settings/window.rs`: a "Start at sign-in" checkbox below the component list, separated from it by one empty row. Its state is read with `autostart::is_enabled()` each time the panel opens (so a change made by the installer or by Windows Settings shows up, AC5, AC6), and `BN_CLICKED` calls `autostart::set_enabled`. If the write fails, the box is set back to the real state.
- `src/main.rs`: `mod autostart;`.

The state is not stored in `settings.ini`: Windows' own registry values are the only source of truth, so the panel, the installer and Windows Settings can never disagree.

## System APIs

- `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, value `Notch` (`REG_SZ`): the quoted full path of the running executable, from `GetModuleFileNameW(None)`. Windows starts every program listed there at the user's sign-in. Per-user key: no elevation (AC7).
- `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, value `Notch` (`REG_BINARY`): written by Windows Settings > Apps > Startup and Task Manager when the user turns a startup app off or on. An odd first byte (`03`, `07`) means disabled, an even one (`02`, `06`) means enabled; an absent value means enabled.
  - `is_enabled`: `Run\Notch` exists and (`StartupApproved\Run\Notch` is absent or its first byte is even) (AC6).
  - `set_enabled(true)`: writes `Run\Notch` with the current path and deletes `StartupApproved\Run\Notch`, so a previous "off" from Windows Settings does not silently override the box (AC3).
  - `set_enabled(false)`: deletes both values (AC4).
- `RegGetValueW`, `RegSetKeyValueW`, `RegDeleteKeyValueW`: one call each, no key handle kept open. New `windows` crate feature: `Win32_System_Registry` (no new crate).

Checking the box rewrites the path with the running executable: if a build launched by hand turns the option on, that build starts at sign-in (spec: "the copy of Notch that turned the option on").

## Budget impact

- At rest: nothing. No registry watch, no timer: the state is read only when the panel opens (AC8).
- Panel open: two registry reads; one or two writes per click. Negligible.
- Binary size: the three registry functions only (a few hundred bytes).
