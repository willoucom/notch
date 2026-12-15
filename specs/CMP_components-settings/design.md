# CMP — Components and settings panel: design

## Modules

| File | Role |
| --- | --- |
| `app/src/components/mod.rs` | `Component` trait, static registry of descriptors, `Components` manager (slots, enable / disable, event dispatch, drawing). |
| `app/src/settings/store.rs` | Loads and saves the enabled state of each component. |
| `app/src/settings/panel.rs` | Settings panel drawn in the island (section "Settings in the island"); replaces `src/settings/window.rs`, the separate window, removed. |
| `app/src/tray.rs` | Notification area icon and the access menu (Settings…, Open log, Quit). |
| `app/src/island.rs` | Owns the `Components` manager and the settings panel, routes messages to them, draws components after the shape, opens the menu on right click. |
| `app/build.rs` + `app/app.manifest` | Embeds the application manifest in the binary. |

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

The first panel was a separate window, described below as it was built; section "Settings in the island" replaces it (issue #44). What the panel shows and does is unchanged; only where and how it is drawn changes.

- Standard Win32 window ("Notch settings", `WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU`, not resizable) with one `BS_AUTOCHECKBOX` button per descriptor, labeled with `name` and checked from the manager state.
- `BN_CLICKED` → manager enable / disable + settings file write (AC6, AC7, AC8).
- Font: the system message font (`SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS)`), recreated on `WM_DPICHANGED`, where the window moves to the suggested rectangle's top-left corner and `layout` gives it its size for the new font.
- Single instance: `settings::window` kept the panel's `HWND` (or none) in a thread-local. A new request on an existing panel calls `SetForegroundWindow` on it (AC5).
- `WM_CLOSE` → `DestroyWindow`; the font and the panel state are released in `WM_NCDESTROY`. The window class stays registered (a process-wide atom, no per-instance cost) (AC11).
- The panel lives on the UI thread; it shares the island's message loop.
- "Start at sign-in" (AC12 to AC16): a `BS_AUTOCHECKBOX` below the component list, separated from it by one empty row. Its state is read with `autostart::is_enabled()` (spec SKL) each time the panel opens, so a change made by the installer or by Windows Settings shows up (AC14, AC15). `BN_CLICKED` calls `autostart::set_enabled`; if the write fails, the box is set back to the real state. Two registry reads on opening, one or two writes per click; nothing while the panel is closed.

## Accounts in the settings panel (AC17 to AC19)

Added for spec GML, whose component signs in to several accounts.

- `Descriptor` gains `accounts: bool`: the component signs in to several accounts. Only Gmail sets it.
- `Component` gains three methods, with empty defaults: `accounts(&self) -> Vec<String>` (addresses, in the component's order), `add_account(&mut self) -> Response`, `remove_account(&mut self, address: &str) -> Response`. `Components` routes them by index, as `set_option`.
- `Response` gains `accounts: bool`: the component's account list changed (a sign-in ended, an account was removed). The island then calls `settings::window::set_accounts` with the accounts of every component (`Components::accounts`); it does nothing when the panel is closed. In the island (issue #44), the panel reads the accounts at each frame instead: `accounts` only asks for a new layout while it is shown.
- Panel, under the component's checkbox and options, while the component is checked: one row per account, a static text (`STATIC`, `SS_CENTERIMAGE | SS_NOPREFIX | SS_ENDELLIPSIS`, local constants: the `windows` crate puts them in `Win32_System_SystemServices`, a feature Notch does not otherwise need) with the address and a `BS_PUSHBUTTON` "Remove" on the right; then a `BS_PUSHBUTTON` "Add account". Rows are indented like options. Every "Add account" button has the id `ADD_ID`, every "Remove" button `REMOVE_ID`, below the component ids; the panel finds the component and the address from the button's window handle, so the number of accounts has no limit.
- `settings::window::open` also receives the accounts of every component, read when the panel opens.
- `set_accounts` destroys the account rows of each checked component whose list changed and creates them again, then calls `layout`, which resizes the window to its new number of rows (AC18). Unchecking the component removes its rows the same way; checking it adds the "Add account" button, and its accounts follow once the component has read them.
- "Add account" → `island::add_account(index)`; "Remove" → `island::remove_account(index, address)`, which applies the component's `Response`. A component whose accounts live on a worker thread (Gmail, Google Calendar, GitLab) drops the account's data from the island as soon as its worker posts the new account list, before any network check (AC19).
- `layout` lays out lines of one or two controls: a checkbox (indented for an option), an account (address and "Remove"), an "Add account" button.
- The controls of the three bullets above belonged to the separate window; in the island, the same rows are drawn (section "Settings in the island").

## Settings in the island (AC23 to AC34)

Added by issue #44. The panel is drawn by the island's own software Direct2D renderer, as the tabs are (spec SKL, "Tabs"), instead of a separate window of Win32 controls.

### Decisions

- **D1 — Drawn, not child controls**: the island is a layered window updated with `UpdateLayeredWindow`; Windows does not draw child windows into it. Every control of the panel is drawn with Direct2D and DirectWrite, and hit-tested from the rectangles of the last frame, as the tab headers and the pin are.
- **D2 — A panel in the place of a tab**: `App::panel: Option<settings::panel::Panel>`; `Some` while the panel is open. It is shown when the island is expanded, shows the headers (no notification) and the panel is open. `Components::set_settings(true)` closes the component tab shown (`on_tab_closed`), and while it is set the bodies and the tab are not drawn, no header is highlighted, and clicks and hover do not reach the components, except a notification shown in the panel's place.
- **D3 — The panel reads its data at each layout**: `Components::panel_data()` returns a `settings::panel::Data` (the states, options, accounts, text options, items, sign-in codes and editable list entries of every component, and "Check for updates"), built when the island lays the panel out. The `set_accounts`, `set_items`, `set_sign_in_codes`, `set_entries` of the window are gone: a `Response` with `accounts` relayouts the island while the panel is shown. The panel keeps only what the components do not: the scroll, the GitLab prompt, the text of the editable lists' fields, the lines that tell an "Add account" or "Add" result, the text option being typed, and the state of "Start at sign-in", read by the island when the panel opens and given to `Panel::new` (AC14, AC15), so that the panel itself makes no system call and its unit tests touch no registry. It also keeps a copy of the text options, edited in place while typed in and compared with the components' when the typing ends, and the last sign-in codes, so that a new sign-in clears the line of the previous one.
- **D4 — Calls stay on the island's state**: the panel's clicks return a `settings::panel::Command` (enable a component, set an option, add an account, turn "Start at sign-in" on or off…), applied by `App`, whose methods replace the `island::set_component`, `set_option`, `add_account`… functions the window called: the window ran outside the island's state, the panel runs inside it, where `with_app` would refuse a second borrow.
- **D5 — Text fields take the focus (P3 exception, spec "Impact on principles")**: a click on a field calls `SetForegroundWindow` on the island, after keeping `GetForegroundWindow()`; the island's `WS_EX_NOACTIVATE` and `MA_NOACTIVATE` stay, so every other click keeps not activating it (SKL AC66). The message loop now calls `TranslateMessage`, so that `WM_CHAR` arrives. `WM_CHAR` inserts printable characters, Backspace, Enter (the field's button) and Esc; Ctrl+V (`0x16`) pastes the clipboard's `CF_UNICODETEXT`, read up to its terminating zero but never past `GlobalSize`, control characters removed; `WM_KEYDOWN` handles `VK_DELETE`, `VK_LEFT`, `VK_RIGHT`, `VK_HOME`, `VK_END`. The caret is a steady 1 DIP line placed with `IDWriteTextLayout::HitTestTextPosition`: no blink, so no timer (P2). The typing ends on Esc, Enter, a click elsewhere in the island (a right click too, before the menu opens, so that "Quit" keeps a text option being typed), or `WM_ACTIVATE(WA_INACTIVE)`; after Esc, Enter or a click in the island, `SetForegroundWindow` gives the focus back to the kept window (AC30). While the island has the focus (a field typed in, after "Settings…" or the menu), Alt+F4 would close it and quit Notch: `WM_SYSCOMMAND(SC_CLOSE)` is ignored, quitting goes through the menu (AC3); `WM_CLOSE` itself still closes, for the installer (spec UPD, D5).
- **D6 — Staying expanded**: `App::menu_hold`, and the typing, read from the panel. `WM_MOUSELEAVE` clears the menu hold (the mouse entered and left, AC28), then collapses the island unless a field is typed in. `WM_ACTIVATE(WA_INACTIVE)` ends the typing and clears the hold, then collapses when the mouse is away. A notification waits while a hold is set, so that it never takes the place of the panel being typed in; it shows once the hold ends.
- **D7 — "Settings…" and the tray icon**: open the panel when closed, end a notification shown, expand the island and, with the mouse away, set the menu hold and call `SetForegroundWindow` on the island (the menu already did; the tray icon's click allows it), so that a click in another window deactivates it (AC28). Asking again while the panel is open only expands the island on it (AC32).
- **D8 — Sticky panel**: collapsing keeps `App::panel`, releases its DirectWrite resources and makes a new Direct2D factory (SKL design D10: the panel draws up to a few hundred texts). Expanding lays the island out again for the panel (AC27). The gear, or a header, closes it: `App::panel` becomes `None` and a text option being typed is kept first.
- **D9 — Scroll**: the content height is the sum of the rows' heights; the island's height follows it up to the work area (`tab_canvas`, SKL AC41). `WM_MOUSEWHEEL` scrolls by 3 rows per notch of 120, the scroll bounded by `[0, content − shown height]` (AC31); a 3 DIP bar right of the panel shows where the shown part is. The island does not have the focus while nothing is typed: Windows sends it `WM_MOUSEWHEEL` through "Scroll inactive windows when I hover over them" (Settings > Bluetooth & devices > Mouse), on by default; with it off, the wheel scrolls the panel only while a field is typed in.
- **D10 — The gear**: a glyph of the icon font, **Settings** (U+E713), drawn by the pin's `Pin` (same font and brush), in a 24 × 24 DIP target whose right edge is 28 DIP left of the island's center, mirroring the pin. Highlighted: drawn on the headers' dark grey pill. `Frame::gear: Option<bool>`, `Some(highlighted)` when the headers are shown (AC23). A click on it, asked first with `Components::gear_hit` after `pin_hit`, opens or closes the panel without taking focus (AC24, AC25).

### Rows

The panel lays out rows of 28 DIP, as the window did, across the island's width less 20 DIP on each side (380 DIP), top to bottom:

| Row | Drawn as | Click |
| --- | --- | --- |
| Component | Checkbox (14 DIP square, white when checked, with a black tick) and its name | `SetComponent` |
| Option | The same, indented 20 DIP; dimmed while the component is unchecked | `SetOption` |
| Account, entry | Its text (trimmed with an ellipsis), then a button on the right ("Remove") | `RemoveAccount`, `RemoveEntry` |
| Device code | `Code: <code>` and "Copy", dimmed while the code is asked for | copies the code |
| Button | "Add account", "Create a token": a 22 DIP high dark grey pill with its label | `AddAccount`, opens the token page |
| Field | A dark rounded rectangle with a grey outline and its text, then a button on the right when it has one ("Next", "Sign in", "Add") | focuses the field / runs the button |
| Radio | A circle, filled when chosen | GitLab's way |
| Label | Text, wrapped over its rows: white for a name, grey for a description or a result line (GitLab's description: 4 rows; a result line: 2 rows) | none |
| Item | A checkbox, indented 40 DIP: GitLab's projects, all listed (the window's list view showed 8 and scrolled) | `SetIgnored` |

Then an empty row, "Start at sign-in", and "Check for updates" in an installed copy. A component's groups follow the window's order: accounts, the prompt or "Add account", the device code, the result line, the text options, the items, the editable list.

- One text format (Segoe UI Variable Text, 12 DIP, no wrap, ellipsis), the same centered for the buttons, and one for the wrapped labels; one solid brush whose color changes per element. Made at the first frame of the panel, again on a scale change, released when the island collapses.
- Only the rows inside the shown part are drawn and get a click target.

### Prompt

The window's GitLab prompt (spec GLB, design "Settings") is kept step for step in `settings::panel::Prompt`: the address field and "Next", the two ways, the application's description, the token page button, the token field drawn as dots (AC33), the status line. Its steps (`PromptStep`) and their texts are those of the window; `way_checks` and `application_description` move with it, and their tests.

### Messages

| Message | Handling |
| --- | --- |
| `WM_LBUTTONUP` | Pin, then gear, then, while the panel is shown, a header (closes it and shows that tab) or the panel; otherwise the components, as before. |
| `WM_MOUSEWHEEL` | Scrolls the panel while it is shown. |
| `WM_CHAR`, `WM_KEYDOWN` | Edit the field being typed in (D5). |
| `WM_ACTIVATE` | `WA_INACTIVE`: ends the typing and the hold (D5, D6). |
| `WM_MOUSELEAVE` | Collapses unless a hold is set (D6). |
| `WM_RBUTTONUP` | Ends the typing, then opens the menu (D5). |
| `WM_SYSCOMMAND` | `SC_CLOSE` (Alt+F4) ignored (D5). |
| `WM_OPEN_PROMPT` | Removed: the prompt opens in the panel at once, the island's state being already borrowed by the caller that asks for it. |

### Files changed for the settings in the island

| File | Change |
| --- | --- |
| `app/src/settings/panel.rs` | New: rows, drawing, click targets, scroll, text fields, GitLab prompt. |
| `src/settings/window.rs` | Removed. |
| `app/src/settings/mod.rs` | `mod panel` instead of `mod window`. |
| `app/src/island.rs` | `App::panel`, holds, focus, keyboard, wheel, layout for the panel; `App` methods instead of the functions the window called. |
| `app/src/components/mod.rs` | `Frame::gear`, `Components::set_settings`, `gear_hit`, `header_hit`, `show_tab`, `panel_data`. |
| `app/src/components/pin.rs` | The gear, next to the pin. |
| `app/src/components/tabs.rs` | No header highlighted while the panel is shown. |
| `scripts/measure.ps1` | Waits for the longer `--measure-tabs` cycles (AC34). |

### Texts

- "Add account"
- "Remove"
- "Copy"
- `Code: <code>`
- "Next"
- "Application ID"
- "Personal access token"
- "Sign in"
- "Create a token"
- "Paste a token with the read_api scope:"
- "Add"
- "Start at sign-in"
- "Check for updates"

### System APIs

- `SetForegroundWindow`, `GetForegroundWindow`, `TranslateMessage`, `WM_CHAR`, `WM_KEYDOWN`, `WM_MOUSEWHEEL`, `WM_ACTIVATE`, `WM_SYSCOMMAND` (`SC_CLOSE`): `Win32_UI_WindowsAndMessaging`, `Win32_UI_Input_KeyboardAndMouse`, already enabled.
- Clipboard: `OpenClipboard`, `GetClipboardData`, `CloseClipboard`, `GlobalLock`, `GlobalSize`, `GlobalUnlock`: `Win32_System_DataExchange`, `Win32_System_Memory`, already enabled (spec GLB).
- `IDWriteTextLayout::HitTestTextPosition` for the caret: `Win32_Graphics_DirectWrite`, already enabled.

### Budget impact of the settings in the island

- Measured by `scripts/measure.ps1`: each `--measure-tabs` cycle also opens and closes the panel with the gear, then the memory is read at rest, the panel closed (AC34); the cycles last about 29 s, the script waits 33 s.

- At rest, panel closed: unchanged; the gear is one more glyph drawn with the pin's format and brush.
- Panel open and the island collapsed: the panel's state, a few strings; its DirectWrite resources are released and the Direct2D factory is made again (D8, SKL design D10), as after a tab.
- Panel shown: a surface of 420 DIP by the panel's height, at most the work area (about 3 MB at 100 %, 7 MB at 150 % on a 1080-pixel-high monitor), and one text layout per shown text and frame; one render per click, wheel notch or key. No timer: the caret does not blink.
- Compared with the window: no Common Controls classes, no child windows, no GDI font. `Win32_UI_Controls` stays enabled for `WM_MOUSELEAVE` and the tray icon.
- No new crate and no new `windows` feature.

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
