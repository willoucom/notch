# CMP — Components and settings panel: design

## Modules

| File | Role |
| --- | --- |
| `src/components/mod.rs` | `Component` trait, static registry of descriptors, `Components` manager (slots, enable / disable, event dispatch, drawing). |
| `src/settings/store.rs` | Loads and saves the enabled state of each component. |
| `src/settings/window.rs` | Settings panel window, created on demand and destroyed on close. |
| `src/tray.rs` | Notification area icon and the access menu (Settings…, Open log, Quit). |
| `src/island.rs` | Owns the `Components` manager, routes messages to it, draws components after the shape, opens the menu on right click. |
| `build.rs` + `app.manifest` | Embeds the application manifest in the binary. |

## Component model

```rust
pub trait Component {
    /// Draws into the island. Called after the shape, on every island frame.
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame);
    /// The component's own timer fired. Returns true when a redraw is needed.
    fn on_timer(&mut self) -> bool { false }
    /// A system event occurred. Returns true when a redraw is needed.
    fn on_event(&mut self, event: SystemEvent) -> bool { false }
}

pub enum SystemEvent { TimeChanged, Resumed, ScaleChanged(f32) }

pub struct Frame { pub pill: D2D_RECT_F }

pub struct Descriptor {
    pub id: &'static str,    // stable key in the settings file, e.g. "clock"
    pub name: &'static str,  // label in the settings panel, e.g. "Clock"
    pub create: fn(&Host) -> Result<Box<dyn Component>>,
}

pub struct Host { pub hwnd: HWND, pub timer_id: usize, pub scale: f32 }
```

- `REGISTRY: &[Descriptor]` is a `static` slice: it lives in the binary's read-only data and costs no heap.
- The manager holds one `Option<Box<dyn Component>>` per descriptor. **Enabled = `Some`, disabled = `None`.**
- Disabling drops the box. Each component releases everything it owns in `Drop` (timer with `KillTimer`, COM objects, buffers). A disabled component therefore holds no state, no timer and no subscription (spec AC6, AC10).
- Enabling calls `create` and requests a redraw (AC7).
- Each slot gets a fixed timer id (`COMPONENT_TIMER_BASE + index`), passed through `Host`. `WM_TIMER` with that id is routed to the slot's `on_timer`; the island's own timers use ids below 100.
- System events: the island window already receives `WM_TIMECHANGE` and `WM_POWERBROADCAST` (`PBT_APMRESUMEAUTOMATIC`), as a top-level window. The manager forwards them only to enabled components. With no component enabled, the cost is nothing beyond what the window already receives. `WM_DPICHANGED` / `WM_DISPLAYCHANGE` become `ScaleChanged`.
- Redraw: when a handler returns true, the island redraws once.

## Drawing

- `Renderer::draw` takes a closure drawing the content after the shape, inside the same `BeginDraw` / `EndDraw`; `Renderer::present` then only calls `UpdateLayeredWindow`. The closure receives the render target as `ID2D1RenderTarget` (the DC render target's base interface).
- Content is clipped to the shape with `PushAxisAlignedClip(pill)`.
- Text antialiasing is set to grayscale on the render target: ClearType needs an opaque background and does not work on a per-pixel alpha surface.

## Settings persistence

- File: `%APPDATA%\Notch\settings.ini`, one `id=0|1` line per component, UTF-8.
- Parsed by hand: no dependency for a key/value file.
- Missing file, missing key or unreadable value → component enabled (AC9). Unknown keys are ignored.
- Written on every toggle, through a temporary file renamed over the old one (`std::fs::rename`, which is `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`), so that a crash never leaves a half-written file.

## Tray icon and menu

- `Shell_NotifyIconW` with `NOTIFYICON_VERSION_4`, owner = island window, callback message `WM_APP + 1`.
  - `NIN_SELECT` / `NIN_KEYSELECT` (left click, keyboard) → open the settings panel (AC4).
  - `WM_CONTEXTMENU` → menu (AC2).
- The icon is drawn at startup by the software Direct2D renderer: a white pill on a transparent background at the small-icon size for the current DPI (`GetSystemMetricsForDpi(SM_CXSMICON)`), turned into an `HICON` with `CreateIconIndirect`. No icon file and no resource compiler.
- The registered message `TaskbarCreated` re-adds the icon when Explorer restarts.
- `NIM_DELETE` on exit removes the icon (AC3).
- Menu: `CreatePopupMenu` with "Settings…", "Open log" (spec LOG, design D7: opens the log with `log::open`) and "Quit", shown with `TrackPopupMenuEx(TPM_RETURNCMD)` at the cursor, from the tray icon and from a right click on the island (AC2). `SetForegroundWindow` on the island window before showing it, so the menu closes when clicking elsewhere; checked at implementation that this does not break SKL AC5 (the island keeps not taking focus on a normal click).
- "Quit" → `DestroyWindow` on the island → `WM_DESTROY` removes the icon and posts the quit message.

## Settings panel

- Standard Win32 window ("Notch settings", `WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU`, not resizable) with one `BS_AUTOCHECKBOX` button per descriptor, labeled with `name` and checked from the manager state.
- `BN_CLICKED` → manager enable / disable + settings file write (AC6, AC7, AC8).
- Font: the system message font (`SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS)`), recreated on `WM_DPICHANGED`, where the window moves to the suggested rectangle's top-left corner and `layout` gives it its size for the new font.
- Single instance: `settings::window` keeps the panel's `HWND` (or none) in a thread-local. A new request on an existing panel calls `SetForegroundWindow` on it (AC5).
- `WM_CLOSE` → `DestroyWindow`; the font and the panel state are released in `WM_NCDESTROY`. The window class stays registered (a process-wide atom, no per-instance cost) (AC11).
- The panel lives on the UI thread; it shares the island's message loop.
- "Start at sign-in" (AC12 to AC16): a `BS_AUTOCHECKBOX` below the component list, separated from it by one empty row. Its state is read with `autostart::is_enabled()` (spec SKL) each time the panel opens, so a change made by the installer or by Windows Settings shows up (AC14, AC15). `BN_CLICKED` calls `autostart::set_enabled`; if the write fails, the box is set back to the real state. Two registry reads on opening, one or two writes per click; nothing while the panel is closed.

## Accounts in the settings panel (AC17 to AC19)

Added for spec GML, whose component signs in to several accounts.

- `Descriptor` gains `accounts: bool`: the component signs in to several accounts. Only Gmail sets it.
- `Component` gains three methods, with empty defaults: `accounts(&self) -> Vec<String>` (addresses, in the component's order), `add_account(&mut self) -> Response`, `remove_account(&mut self, address: &str) -> Response`. `Components` routes them by index, as `set_option`.
- `Response` gains `accounts: bool`: the component's account list changed (a sign-in ended, an account was removed). The island then calls `settings::window::set_accounts` with the accounts of every component (`Components::accounts`); it does nothing when the panel is closed.
- Panel, under the component's checkbox and options, while the component is checked: one row per account, a static text (`STATIC`, `SS_CENTERIMAGE | SS_NOPREFIX | SS_ENDELLIPSIS`, local constants: the `windows` crate puts them in `Win32_System_SystemServices`, a feature Notch does not otherwise need) with the address and a `BS_PUSHBUTTON` "Remove" on the right; then a `BS_PUSHBUTTON` "Add account". Rows are indented like options. Every "Add account" button has the id `ADD_ID`, every "Remove" button `REMOVE_ID`, below the component ids; the panel finds the component and the address from the button's window handle, so the number of accounts has no limit.
- `settings::window::open` also receives the accounts of every component, read when the panel opens.
- `set_accounts` destroys the account rows of each checked component whose list changed and creates them again, then calls `layout`, which resizes the window to its new number of rows (AC18). Unchecking the component removes its rows the same way; checking it adds the "Add account" button, and its accounts follow once the component has read them.
- "Add account" → `island::add_account(index)`; "Remove" → `island::remove_account(index, address)`, which applies the component's `Response`. A component whose accounts live on a worker thread (Gmail, Google Calendar, GitLab) drops the account's data from the island as soon as its worker posts the new account list, before any network check (AC19).
- `layout` lays out lines of one or two controls: a checkbox (indented for an option), an account (address and "Remove"), an "Add account" button.

## Application manifest

- `app.manifest` declares Common Controls v6 (themed checkboxes) and `PerMonitorV2` DPI awareness.
- `build.rs` embeds it with linker arguments (`/MANIFEST:EMBED`, `/MANIFESTINPUT:app.manifest`): no build dependency.
- The `SetProcessDpiAwarenessContext` call in `island.rs` becomes redundant and is removed.

## Updates to spec SKL

- `spec.md`: AC11 now points to CMP AC2 / AC3.
- `design.md`: right click opens the menu instead of quitting.

## Budget impact

- At rest, all components disabled, panel closed: no timer, no thread, no polling; nothing beyond the tray icon and menu infrastructure, which a build without components also has (AC10).
- Panel open: a few child windows and one font; released on close. Two child windows per account and one "Add account" button per checked component with accounts. The first opening loads Common Controls once; it stays loaded, so later openings cost nothing more (AC11).
- No new crate. Extra `windows` features: `Win32_UI_Shell`, `Win32_UI_Controls` (which also exports `WM_MOUSELEAVE`: the local constant of SKL is removed).
