# Island

The island is the surface displayed at the top of the main screen. It contains what the [Clock](../domain/clock.md) domain displays, the only domain of the application.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Main screen | Windows | its position and its size, in epx |

### Rules

- **F1.** When the application starts, the island is displayed on the main screen, and only there. It stays displayed as long as the application runs.
- **F2.** The top edge of the island touches the top edge of the main screen. The island is horizontally centered on this screen.
- **F3.** When another window occupies the place of the island, the island is displayed above it.
- **F4.** When the island is displayed or receives a click, the active window keeps the focus.
- **F5.** As long as the application runs, the island appears neither in the taskbar nor in Alt+Tab.

### Data produced

None

## Display

### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | The application runs | Island | What the Clock domain displays | None |

### Actions

None

## Tests

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, F2 | Main screen of 1920 × 1080 epx; a second screen | The application starts | A single island is displayed, on the main screen: its top edge is at 0, its left and right edges are at the same distance from the edges of the screen |
| T2 | F1, F3 | The application runs | Another window is placed so as to cover the place of the island | The island is displayed in full, above this window |
| T3 | F4 | Another window is active | The application starts | The other window still has the focus |
| T4 | F4 | The application runs; another window is active | The island receives a click | The other window still has the focus |
| T5 | F5 | The application runs | The island receives a click | The island is neither in the taskbar nor in Alt+Tab |
| T6 | A1 | Light theme; local time 09:05 | The application starts | The island has the shape that the design system gives, in the light theme, and contains `09:05` |
| T7 | A1 | Dark theme; local time 09:05 | The application starts | The island has the shape that the design system gives, in the dark theme, and contains `09:05` |

Rules that cannot be tested automatically: None

### Edge cases

None
