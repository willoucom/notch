# Island

The island is the surface displayed at the top of the main screen. It contains what the [Clock](../domain/clock.md) domain displays, the only domain of the application. The user quits the application from the island or from its icon in the notification area.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Main screen | Windows | its position and its size, in epx |

### Rules

- **F1.** When the application starts, the island is displayed on the main screen, and only there. It stays displayed as long as the application runs.
- **F2.** The top edge of the island touches the top edge of the main screen. The island is horizontally centered on this screen.
- **F3.** When a window other than the menu occupies the place of the island, the island is displayed above it. The menu is displayed above the island.
- **F4.** When the island appears, the active window keeps the focus.
- **F5.** As long as the application runs, the island has no button in the taskbar and does not appear in Alt+Tab.
- **F6.** When the user clicks the island, with the left or the right button, the window below the island does not receive the click.
- **F7.** When the user left-clicks the island, the active window keeps the focus.
- **F8.** When the application quits, the island and the notification icon disappear and the process of the application ends.
- **F9.** When the taskbar restarts, the notification icon is displayed again.

### Data produced

None

## Display

### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | The application runs | Island | What the Clock domain displays | None |
| A2 | The application runs | Notification icon | None | None |
| A3 | From its opening (A4, A5) until it closes, as a context menu of Windows does | Menu | A single item, `Quit` | None |

### Actions

| Rule | Condition | User action | Effect |
| --- | --- | --- | --- |
| A4 | The application runs | Right-clicks the island | The menu opens at the mouse pointer |
| A5 | The application runs | Right-clicks the notification icon | The menu opens at the mouse pointer |
| A6 | The menu is open | Chooses `Quit` | The application quits |

## Tests

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, F2 | Main screen of 1920 × 1080 epx, at position (0, 0); a second screen of 1920 × 1080 epx, to the right of the main screen | The application starts | A single island is displayed, on the main screen: its top edge is at 0, its left and right edges are at the same distance from the edges of the screen |
| T2 | F1, F3 | The application runs | Another window, always on top, is placed so as to cover the place of the island | The island is displayed in full, above this window |
| T3 | F4 | Another window is active | The application starts | The other window still has the focus |
| T4 | F6, F7 | The application runs; another window is below the island; a third window is active | The user left-clicks the island | The window below the island does not receive the click; the third window still has the focus |
| T5 | F5 | None | The application starts | The island has no button in the taskbar and is not in Alt+Tab |
| T6 | A1 | Light theme; local time 09:05 | The application starts | The island has the shape that the design system gives, in the light theme, and contains `09:05` |
| T7 | A1 | Dark theme; local time 09:05 | The application starts | The island has the shape that the design system gives, in the dark theme, and contains `09:05` |
| T8 | A2 | The notification area is the one of the test bench | The application starts | A single notification icon of the application is in the notification area |
| T9 | F3, F5, F6, A3, A4 | The application runs; another window is below the island | The user right-clicks the island | The menu is open at the mouse pointer, with the single item `Quit`; it is displayed in full, above the island; the window below the island does not receive the click; the island has no button in the taskbar and is not in Alt+Tab |
| T10 | A3, A5 | The notification area is the one of the test bench; the application runs | The user right-clicks the notification icon | The menu is open at the mouse pointer, with the single item `Quit` |
| T11 | F8, A6 | The notification area is the one of the test bench; the application runs; the menu is open, from the island | The user chooses `Quit` | The island and the notification icon are no longer displayed; the process of the application has ended |
| T12 | F8, A6 | The notification area is the one of the test bench; the application runs; the menu is open, from the notification icon | The user chooses `Quit` | The island and the notification icon are no longer displayed; the process of the application has ended |
| T13 | F9 | The notification area is the one of the test bench; the application runs | The taskbar restarts | A single notification icon of the application is in the notification area |

Rules that cannot be tested automatically: None

### Edge cases

None
