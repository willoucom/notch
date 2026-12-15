# Clock

## Use case

The user reads the time at the top of their screen.

## Data sources

| Data source | Data provided, in the terms of the domain |
| --- | --- |
| Windows | The local time |

## Feature: Time

### Definition

The local time, displayed in the [island](../structural/island.md).

### Life cycle

| State change | Initial state | Trigger | Final state |
| --- | --- | --- | --- |
| C1 | None | The local time is received from Windows | Displayed |

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Local time | Windows | from 00:00 to 23:59 |

#### Rules

- **F1.** When the local time is received, the displayed time is the local time in the `HH:MM` format, on 24 hours, with two digits for the hours and for the minutes.
- **F2.** When the local time changes, the displayed time becomes the new local time.

#### Data produced

| Data | Possible values |
| --- | --- |
| Displayed time | from `00:00` to `23:59` |

### Display

#### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | Displayed | Caption text, color `TextFillColorPrimary`, horizontally and vertically centered in the island | The displayed time | None |

#### Actions

None

### Tests

| Test | Rules and state changes | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F1, A1 | Local time 09:05; light theme | The application starts | The island displays `09:05`, in the style and the color that A1 names, in the light theme, horizontally and vertically centered |
| T2 | A1 | Local time 09:05; dark theme | The application starts | The island displays `09:05`, in the color that A1 names, in the dark theme |
| T3 | F1, F2 | Local time 14:32; the application runs | The local time changes to 14:33 | The island displays `14:33` |

Rules and state changes that cannot be tested automatically: None

#### Edge cases

None
