# 001 — Skeleton: design

## Modules

| File | Role |
|---|---|
| `src/main.rs` | Entry point; `windows` subsystem in release (no console). |
| `build.rs` + `app.manifest` | Per-Monitor V2 DPI awareness through the embedded manifest (spec 002). |
| `src/island.rs` | Win32 class and window, message loop, hover, animation timer, DPI placement. |
| `src/render.rs` | Direct2D rendering into a DIB, presented with `UpdateLayeredWindow`. |
| `src/anim.rs` | Damped spring (`Spring`) driving the collapsed → expanded progress (0 → 1). |

## Window

- Styles: `WS_POPUP` + `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` (AC5, AC7).
- `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` (AC5).
- The window has a fixed size: the expanded shape plus a 24 DIP margin to absorb the bounce. Only the content is redrawn; the window is never resized during an animation.
- Per-pixel alpha layered window: Windows ignores zero-alpha pixels when hit-testing, which gives click-through outside the shape with no code (AC6).
- `WM_MOUSELEAVE` comes from the `Win32_UI_Controls` feature. Without the import, the name would be a catch-all binding in the `match` and swallow every following message.

## Rendering

- `ID2D1DCRenderTarget` in **software** mode, bound to a top-down 32-bit premultiplied-alpha DIB. For a surface of about 500 × 150 px, CPU rendering costs less than waking the GPU and reading its memory back (P2).
- The shape is a rounded rectangle whose top extends `radius` above the surface: only the bottom corners stay visible.
- Presentation: `UpdateLayeredWindow` with `ULW_ALPHA`, which also sets the position.

## Animation

- Right click: opens the Settings / Quit menu (spec 002).
- Hover: `WM_MOUSEMOVE` arms `TrackMouseEvent(TME_LEAVE)` and targets 1; `WM_MOUSELEAVE` targets 0.
- Spring: stiffness 320, damping 26 (slightly underdamped), semi-implicit Euler integration, `dt` clamped to 1/30 s. Changing the target keeps the velocity, hence a jump-free restart (AC4).
- A 16 ms timer is created when an animation starts and destroyed as soon as the spring is at rest (P2).

## DPI and displays

- Per-Monitor V2 DPI awareness, declared in `app.manifest` (spec 002).
- Scale = `GetDpiForWindow / 96`; placement on the primary monitor's `rcMonitor`.
- `WM_DPICHANGED` and `WM_DISPLAYCHANGE` rerun placement and rendering (AC8).

## State

- A single `App` in a `thread_local` `RefCell`, borrowed with `try_borrow_mut`: a message received during a borrow is ignored instead of panicking.

## Budget impact

- At rest: no timer, no rendering, thread blocked in `GetMessageW`.
- Animation: about 60 software renders of a small surface per second, for about 0.5 s.
- Single dependency: `windows` (only the enabled features are linked).
