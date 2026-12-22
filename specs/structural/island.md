# Island

The island displays the clock at the top of the main screen of Windows, from the start of the application until the user quits it. It relies on the [application](app.md) and on the [design system](../../design-system/README.md).

## Life cycle

- **C1.** While none, when the application starts, the island shall be Displayed. Verification: T1.
- **C2.** While Displayed, when the user selects the item `Quit` of the context menu of the island, the island shall be none. Verification: T4.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Local time | The clock of Windows, in the time zone of Windows | A date and a time, to the second |
| Short time format | The regional settings of Windows | Any short time format that Windows accepts |

### Rules

- **F1.** The island shall display in its clock the local time in the short time format of Windows, without its seconds. Verification: T1.
- **F2.** While the context menu of the island is closed, when the minute of the local time changes, the island shall display the new local time in its clock. Verification: T2.
- **F3.** The island shall stay in front of the windows of the other applications. Verification: T5.
- **F4.** The island shall not appear in the taskbar. Verification: Review.
- **F5.** The island shall not appear in the list of windows of Alt+Tab. Verification: Review.
- **F6.** When the island becomes none, the application shall stop. Verification: T4.

## Display

- **A1.** While Displayed, the island shall be the island of the design system, with its clock. Verification: T1.
- **A2.** While Displayed, when the user right-clicks the island, the island shall open the context menu of the design system, with one item: `Quit`. Verification: T3.

## Tests

The test bench sets the data received, and stands in for the context menu and for the order of the windows of Windows.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F1, A1 | Local time 2 March 2026 09:05:30; short time format `HH:mm` | Start the application | The island is Displayed; the clock displays `09:05` |
| T2 | F2 | Island Displayed; context menu closed; local time 2 March 2026 09:05:59; short time format `HH:mm` | The local time reaches 09:06:00 | The clock displays `09:06` |
| T3 | A2 | Island Displayed | The user right-clicks the island | The context menu is open, with the single item `Quit` |
| T4 | C2, F6 | Island Displayed; context menu open | The user selects `Quit` | The island is none and the application stops |
| T5 | F3 | Island Displayed; a topmost window `W` of another application, behind the island | `W` comes to the foreground | The island is in front of `W` |
