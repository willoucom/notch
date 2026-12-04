# SKL — Skeleton: design

## Modules

| File | Role |
| --- | --- |
| `src/main.rs` | Entry point; `windows` subsystem in release (no console). |
| `build.rs` + `app.manifest` | Per-Monitor V2 DPI awareness through the embedded manifest (spec CMP). |
| `src/island.rs` | Win32 class and window, message loop, hover, shape switch, DPI placement. |
| `src/render.rs` | Direct2D rendering into a DIB, presented with `UpdateLayeredWindow`. |

## Window

- Styles: `WS_POPUP` + `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` (AC5, AC7).
- `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` (AC5).
- The window has a fixed size: the largest expanded shape. Only the content is redrawn; the window is never resized when the shape switches.
- Per-pixel alpha layered window: Windows ignores zero-alpha pixels when hit-testing, which gives click-through outside the shape with no code (AC6).
- `WM_MOUSELEAVE` comes from the `Win32_UI_Controls` feature. Without the import, the name would be a catch-all binding in the `match` and swallow every following message.

## Rendering

- `ID2D1DCRenderTarget` in **software** mode, bound to a top-down 32-bit premultiplied-alpha DIB. For a surface of about 500 × 150 px, CPU rendering costs less than waking the GPU and reading its memory back (P2).
- The shape is a rounded rectangle whose top extends `radius` above the surface: only the bottom corners stay visible.
- Presentation: `UpdateLayeredWindow` with `ULW_ALPHA`, which also sets the position.

## Hover

- Right click: opens the Settings / Quit menu (spec CMP).
- Hover: `WM_MOUSEMOVE` arms `TrackMouseEvent(TME_LEAVE)` and expands; `WM_MOUSELEAVE` collapses. Each switch draws a single frame: no animation, no frame timer (AC2, AC3, AC4).
- The spring animation was removed on 2026-12-04: a software Direct2D frame costs 1.5 to 2.5 ms of CPU whatever its size and content (mostly `EndDraw`), so its 15 frames per transition went over the P2 budget (`specs/OTC_outlook365_calendar/tasks.md`).
- `notch.exe --measure-toggle` switches the shape every 700 ms by itself, for `scripts/measure.ps1` (AC10), which therefore never moves the mouse.

## DPI and displays

- Per-Monitor V2 DPI awareness, declared in `app.manifest` (spec CMP).
- Scale = `GetDpiForWindow / 96`; placement on the primary monitor's `rcMonitor`.
- `WM_DPICHANGED` and `WM_DISPLAYCHANGE` rerun placement and rendering (AC8).

## State

- A single `App` in a `thread_local` `RefCell`, borrowed with `try_borrow_mut`: a message received during a borrow is ignored instead of panicking.

## Budget impact

- At rest: no timer, no rendering, thread blocked in `GetMessageW`.
- Shape switch: one software render per hover in or out.
- Single dependency: `windows` (only the enabled features are linked).
