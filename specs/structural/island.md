# Island

The island displays the clock at the top of the main screen of Windows, from the start of the application until the user quits it. It relies on the [application](app.md), on the [options](options.md) and on the [design system](../../design-system/README.md).

## Life cycle

- **C1.** While none, when the application starts, the island shall be Displayed. Verification: T1.
- **C2.** While Displayed, when the user selects the item `Quit` of the context menu of the island, the island shall be none. Verification: T4.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Local time | The clock of Windows, in the time zone of Windows | A date and a time, to the second |
| Short time format | The regional settings of Windows | Any short time format that Windows accepts |
| Full-screen application | Windows | The application in the foreground, when its window covers a whole screen, in borderless or exclusive full screen, with this screen: the main screen or another one; none otherwise |
| Permanent reduction | The [options](options.md) | On, off |

### Rules

- **F1.** The island shall display in its clock the local time in the short time format of Windows, without its seconds. Verification: T1.
- **F2.** While the context menu of the island is closed, when the minute of the local time changes, the island shall display the new local time in its clock. Verification: T2.
- **F3.** The island shall stay in front of the windows of the other applications. Verification: T5.
- **F4.** The island shall not appear in the taskbar. Verification: Review.
- **F5.** The island shall not appear in the list of windows of Alt+Tab. Verification: Review.
- **F6.** When the island becomes none, the application shall stop. Verification: T4.
- **F7.** While the permanent reduction is on or a full-screen application is on the main screen, the island shall be reduced. Verification: T6, T8, T9, T10.
- **F8.** While the permanent reduction is off and no full-screen application is on the main screen, the island shall not be reduced. Verification: T7, T11, T12.

## Display

- **A1.** While Displayed, the island shall be the island of the design system, in the form of its reduced island when it is reduced. Verification: Review.
- **A2.** While Displayed, when the user right-clicks the island, the island shall open the context menu of the design system, with one item: `Quit`. Verification: T3.

## Tests

The test bench sets the data received, and stands in for the context menu and for the order of the windows of Windows.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F1 | Local time 2 March 2026 09:05:30; short time format `HH:mm` | Start the application | The island is Displayed; the clock displays `09:05` |
| T2 | F2 | Island Displayed; context menu closed; local time 2 March 2026 09:05:59; short time format `HH:mm` | The local time reaches 09:06:00 | The clock displays `09:06` |
| T3 | A2 | Island Displayed | The user right-clicks the island | The context menu is open, with the single item `Quit` |
| T4 | C2, F6 | Island Displayed; context menu open | The user selects `Quit` | The island is none and the application stops |
| T5 | F3 | Island Displayed; a topmost window `W` of another application, behind the island | `W` comes to the foreground | The island is in front of `W` |
| T6 | F7 | Island Displayed; panel none; permanent reduction off; no full-screen application | A full-screen application comes to the foreground on the main screen | The island is reduced |
| T7 | F8 | Island Displayed; panel none; permanent reduction off; full-screen application on the main screen | The full-screen application leaves the foreground | The island is not reduced |
| T8 | F7 | Island Displayed; panel none; permanent reduction on; full-screen application on the main screen | The full-screen application leaves the foreground | The island is reduced |
| T9 | F7 | Permanent reduction off; full-screen application on the main screen | Start the application | The island is reduced |
| T10 | F7 | Island Displayed; panel none; permanent reduction off; no full-screen application | The permanent reduction becomes on | The island is reduced |
| T11 | F8 | Island Displayed; panel none; permanent reduction on; no full-screen application | The permanent reduction becomes off | The island is not reduced |
| T12 | F8 | Island Displayed; panel none; permanent reduction off; no full-screen application | A full-screen application comes to the foreground on another screen | The island is not reduced |
