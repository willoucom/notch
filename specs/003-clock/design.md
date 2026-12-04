# 003 — Clock component: design

## Modules

| File | Role |
|---|---|
| `src/components/clock.rs` | `Clock` component: text rendering and minute timer. |
| `src/components/mod.rs` | Adds the `clock` / "Clock" descriptor to the registry. |

## Text rendering

- DirectWrite factory created with `DWRITE_FACTORY_TYPE_ISOLATED`, owned by the component: its caches are freed when the clock is disabled. The shared factory would keep process-wide caches alive after the clock is gone.
- `IDWriteTextFormat`: "Segoe UI Variable Text" (DirectWrite falls back to the system UI font when missing), semibold, 14 DIP × scale. The render target works in physical pixels (96 dpi), so the size is scaled by hand. Recreated on `ScaleChanged` (AC6).
- Centered horizontally and vertically: `DWRITE_TEXT_ALIGNMENT_CENTER` and `DWRITE_PARAGRAPH_ALIGNMENT_CENTER`, layout rectangle = `frame.pill` with its off-screen top part removed (from 0 to `pill.bottom`). The text follows the shape during animations (AC5).
- White `ID2D1SolidColorBrush`, created on the first `draw` from the render target and kept (the DC render target is never recreated).
- Text: `GetLocalTime`, formatted as `HH:MM` into a fixed `[u16; 5]` buffer, with no allocation per frame (AC1).

## Minute timer

- On creation and after each tick: delay = time to the next minute boundary + 20 ms, from `GetLocalTime` (seconds and milliseconds).
- `SetCoalescableTimer(hwnd, host.timer_id, delay, None, 100)`: the 100 ms tolerance lets Windows group the wake-up with other timers to save power, and stays well within the one-second criterion (AC2). The timer can only fire after its due time, so the minute has always changed when it fires.
- `on_timer`: reschedules, returns true (redraw).
- `on_event(TimeChanged | Resumed)`: reschedules, returns true (AC3, AC4). Windows sends `WM_TIMECHANGE` for manual time changes, time zone changes and daylight saving switches; the DST switch also falls on a minute boundary, where the timer fires anyway.
- `Drop`: `KillTimer`.

## Budget impact

- Enabled: one wake-up per minute (plus system time events), one text render of a small surface, the isolated DirectWrite factory and one font face (expected below 2 MB of private memory). At-rest CPU stays at 0.0 % in a 10 s average (AC7).
- Disabled: nothing; `dwrite.dll` stays mapped once it has been loaded (shared image, not private memory). 002 AC10 is measured from a cold start with the clock disabled, where the DLL is never loaded (AC8).
- Extra `windows` features: `Win32_Graphics_DirectWrite`, `Win32_System_SystemInformation` (`GetLocalTime`).
