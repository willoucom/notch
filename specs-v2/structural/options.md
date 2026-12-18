# Options

The options are the settings of the application, displayed in the [panel](panel.md). The user opens and closes them with the options button, which the panel always contains.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Start at sign-in | Windows | on: Windows starts the application when the user signs in; off: Windows does not start it, including when the user turned it off in the startup settings of Windows |

### Rules

- **F1.** When the panel appears, the options are closed.
- **F2.** When the options open, the checkbox is checked if start at sign-in is on, and unchecked if it is off.
- **F3.** Whether the options are open or closed, the panel has the shape that the design system gives.

### Data produced

| Data | Possible values |
| --- | --- |
| Start at sign-in | on, off |

## Display

### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | The panel is displayed | Icon button: the options button | The icon `Settings` (E713) of Segoe Fluent Icons | None |
| A2 | The options are open | Checkbox | `Start at sign-in` | Checked or unchecked, as F2, A5 and A6 set it |

### Actions

| Rule | Condition | User action | Effect |
| --- | --- | --- | --- |
| A3 | The panel is displayed; the options are closed | Left-clicks the options button | The options open |
| A4 | The options are open | Left-clicks the options button | The options close; the panel stays displayed |
| A5 | The options are open; the checkbox is unchecked | Left-clicks the checkbox | The checkbox is checked; start at sign-in becomes on |
| A6 | The options are open; the checkbox is checked | Left-clicks the checkbox | The checkbox is unchecked; start at sign-in becomes off |

## Tests

In the tests, start at sign-in is the one of the test bench, which holds both what the application sets and what the user sets in the startup settings of Windows.

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, A1 | Light theme; the application runs; the panel is not displayed | The mouse pointer moves over the island | The panel contains the options button, with the appearance and at the place that the design system gives, in the light theme, and no checkbox |
| T2 | A1 | Dark theme; the application runs; the panel is not displayed | The mouse pointer moves over the island | The panel contains the options button, with the appearance and at the place that the design system gives, in the dark theme |
| T3 | F2, F3, A1, A2, A3 | Light theme; start at sign-in is off; the panel is displayed; the options are closed | The user left-clicks the options button | The panel has the shape that the design system gives; it contains the options button and the checkbox `Start at sign-in`, unchecked, with the appearance and at the place that the design system gives, in the light theme |
| T4 | F2, A2, A3 | Dark theme; start at sign-in is on; the panel is displayed; the options are closed | The user left-clicks the options button | The panel contains the checkbox `Start at sign-in`, checked, with the appearance and at the place that the design system gives, in the dark theme |
| T5 | F3, A4 | The options are open | The user left-clicks the options button | The panel is displayed, with the shape that the design system gives, the options button and no checkbox |
| T6 | A2, A5 | Start at sign-in is off; the options are open | The user left-clicks the checkbox | The checkbox is checked; start at sign-in is on |
| T7 | A2, A6 | Start at sign-in is on; the options are open | The user left-clicks the checkbox | The checkbox is unchecked; start at sign-in is off |
| T8 | F1 | The options are open; the mouse pointer is over the panel | The mouse pointer moves outside the island and the panel; once the panel is no longer displayed, it moves over the island | The panel is displayed, with the options button and no checkbox |
| T9 | F2, A2, A5 | Start at sign-in was turned on by the application, then turned off in the startup settings of Windows; the panel is displayed; the options are closed | The user left-clicks the options button, then the checkbox | The checkbox is unchecked after the first click and checked after the second one; start at sign-in is then on |

Rules that cannot be tested automatically: the part of A5 and A6 that takes place when the user signs in, that Windows then starts the application or does not start it

### Edge cases

None
