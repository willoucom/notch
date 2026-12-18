# Panel

The panel is the surface, larger than the [island](island.md), displayed behind it when the user moves the mouse pointer over the island. It contains what the [options](options.md) display.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Main screen | Windows | its position and its size, in epx |
| Mouse pointer | Windows | its position, in epx |

### Rules

- **F1.** When the mouse pointer is over the island, the panel is displayed.
- **F2.** Once displayed, the panel stays displayed as long as the mouse pointer is over the island or the panel, or the menu opened from the island or from the panel is open.
- **F3.** When neither F1 nor F2 applies, the panel is not displayed.
- **F4.** The top edge of the panel touches the top edge of the main screen. The panel is horizontally centered on this screen.
- **F5.** When a window other than the island and the menu occupies the place of the displayed panel, the panel is displayed above it. The island and the menu are displayed above the panel.
- **F6.** When the panel appears or disappears, the active window keeps the focus.
- **F7.** When the panel appears or disappears, the island keeps its place and its size.
- **F8.** As long as the application runs, the panel has no button in the taskbar and does not appear in Alt+Tab.
- **F9.** When the user clicks the panel, with the left or the right button, the window below the panel does not receive the click.
- **F10.** When the user left-clicks the panel, the active window keeps the focus.
- **F11.** When the application quits, the panel disappears.
- **F12.** A click on what the panel contains is also a click on the panel: F9, F10 and A3 apply to it.

### Data produced

None

## Display

### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | The panel is displayed (F1, F2) | Panel | What the options display | None |
| A2 | From its opening (A3) until it closes, as a context menu of Windows does | Menu | A single item, `Quit` | None |

### Actions

| Rule | Condition | User action | Effect |
| --- | --- | --- | --- |
| A3 | The panel is displayed | Right-clicks the panel | The menu opens at the mouse pointer |
| A4 | The menu is open | Chooses `Quit` | The application quits |

## Tests

In the tests, a point of the panel is a point that neither the island nor what the options display covers.

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, F4, F5, F6, F7, F8, A1 | Main screen of 1920 × 1080 epx, at position (0, 0); light theme; the application runs; the panel is not displayed; another window is active | The mouse pointer moves over the island | The panel has the shape that the design system gives, in the light theme, and contains the options button; its top edge is at 0, its left and right edges are at the same distance from the edges of the screen; the island is displayed in full, above the panel, at the same place and with the same size as before the action; the other window still has the focus; the panel has no button in the taskbar and is not in Alt+Tab |
| T2 | F1, A1 | Dark theme; the application runs; the panel is not displayed | The mouse pointer moves over the island | The panel has the shape that the design system gives, in the dark theme, and contains the options button |
| T3 | F2 | The application runs; the panel is displayed; the mouse pointer is over the island | The mouse pointer moves to a point of the panel | The panel is displayed |
| T4 | F3, F6, F7, F8 | The application runs; the panel is displayed; the mouse pointer is over a point of the panel; another window is active | The mouse pointer moves outside the island and the panel | The panel is not displayed; the island is displayed, at the same place and with the same size as before the action; the other window still has the focus; the panel has no button in the taskbar and is not in Alt+Tab |
| T5 | F3 | The application runs; the panel is not displayed | The mouse pointer moves, without passing over the island, to a point outside the island that the panel covers when it is displayed | The panel is not displayed |
| T6 | F2 | The application runs; the menu is open, from the island | The mouse pointer moves outside the island and the panel | The panel is displayed |
| T7 | F2 | The application runs; the menu is open, from the panel | The mouse pointer moves outside the island and the panel | The panel is displayed |
| T8 | F3, A2 | The application runs; the menu is open, from the panel; the mouse pointer is outside the island and the panel | The user presses Escape | The menu is closed; the panel is not displayed |
| T9 | F3 | The notification area is the one of the test bench; the application runs; the panel is not displayed | The user right-clicks the notification icon | The menu is open; the panel is not displayed |
| T10 | F5 | The application runs; the panel is displayed; the mouse pointer is over the island | Another window, always on top, is placed so as to cover the place of the panel | The panel is displayed above this window; the island is displayed in full, above the panel |
| T11 | F9, F10 | The application runs; the panel is displayed; another window is below the panel; a third window is active | The user left-clicks a point of the panel | The window below the panel does not receive the click; the third window still has the focus |
| T12 | F5, F9, A2, A3 | The application runs; the panel is displayed; another window is below the panel | The user right-clicks a point of the panel | The menu is open at the mouse pointer, with the single item `Quit`; it is displayed in full, above the panel; the window below the panel does not receive the click |
| T13 | F11, A4 | The application runs; the menu is open, from the panel | The user chooses `Quit` | The panel is no longer displayed; the process of the application has ended |
| T14 | F12 | The application runs; the panel is displayed; another window is below the panel; a third window is active | The user left-clicks the options button | The window below the panel does not receive the click; the third window still has the focus |
| T15 | F12 | The application runs; the panel is displayed; another window is below the panel | The user right-clicks the options button | The menu is open at the mouse pointer, with the single item `Quit`; the window below the panel does not receive the click |

Rules that cannot be tested automatically: None

### Edge cases

None
