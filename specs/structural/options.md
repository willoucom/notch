# Options

The options are the settings of the application that the user chooses, and the settings file that keeps them. There are three options: the theme; the automatic start, which starts the application when the user opens their Windows session; the permanent reduction, which keeps the [island](island.md) reduced. The specs of the domains add the settings of the domains, and the [update](update.md) adds its group box. They rely on the [application](app.md), on the [island](island.md), on the [panel](panel.md), on the update and on the [design system](../../design-system/README.md).

## Decisions

- **D1.** The settings file of the production version shall be `%APPDATA%\Notch\settings.json`. Verification: Review.
- **D2.** The settings file shall be a JSON object, encoded in UTF-8, with these keys: `theme`, whose value is the chosen theme, `"auto"`, `"light"`, `"dark"` or `"black"`; `startup`, whose value is the automatic start, `true` for on or `false` for off; `reduced`, whose value is the permanent reduction, `true` for on or `false` for off; the keys that the specs of the domains add. Verification: T1, T2, T3, T4, T5, T8, T9, T10, T11, T12, T13, T14, T15.
- **D3.** The settings file of the development version shall be `%APPDATA%\Notch-dev\settings.json`. Verification: Review.
- **D4.** The startup entry of the production version shall be the value `Notch` of the registry key `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. Verification: Review.
- **D5.** The startup entry of the development version shall be the value `Notch-dev` of the same registry key. Verification: Review.
- **D6.** The startup entry shall contain the path of the executable of the application that writes it, in quotation marks. Verification: Review.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Content of the settings file | The settings file, when the application starts | Any content, or none when the file is absent or cannot be read |
| App mode | The personalization settings of Windows | Light, dark |

### Rules

- **F1.** When the application starts, the options shall take as chosen theme the one that the settings file gives: Auto, Light, Dark or Black. Verification: T1, T2, T3, T4.
- **F2.** If the settings file is absent, cannot be read or does not give one of the four themes when the application starts, then the options shall take Auto as chosen theme. Verification: L1, L2, L3, L4.
- **F3.** When the user selects an item of the combo box, the options shall take the theme of this item as chosen theme. Verification: T5.
- **F4.** When the user selects an item of the combo box, when the user changes the switch `Start with Windows` or the switch `Reduced island`, or when a domain changes the value of a key that it adds, the options shall write the chosen theme, the automatic start, the permanent reduction and the values of the keys that the domains add in the settings file, which they create with its folder when it is absent. Verification: T5, T10, T11, T14, T15, L5.
- **F5.** While the chosen theme is Auto, the options shall display the island and the panel in the theme of the app mode, light or dark. Verification: T1, T6.
- **F6.** While the chosen theme is Light, Dark or Black, the options shall display the island and the panel in this theme, whatever the app mode. Verification: T2, T3, T4, T5, T7.
- **F7.** If the settings file cannot be written, then the options shall keep the chosen theme, the automatic start, the permanent reduction and the values of the keys that the domains add until the application stops, without displaying any message. Verification: L6, L8, L10.
- **F8.** When the application starts, the options shall take the automatic start that the settings file gives: on or off. Verification: T8, T9.
- **F9.** If the settings file is absent, cannot be read or gives neither `true` nor `false` for the automatic start when the application starts, then the options shall take the automatic start as on. Verification: L1, L2, L3, L7.
- **F10.** When the user changes the switch `Start with Windows`, the options shall take its state as automatic start. Verification: T10, T11.
- **F11.** While the automatic start is on, when the application starts or the user changes the switch `Start with Windows`, the options shall write the startup entry. Verification: T8, T11.
- **F12.** While the automatic start is off, when the application starts or the user changes the switch `Start with Windows`, the options shall delete the startup entry. Verification: T9, T10.
- **F13.** When the application starts, the options shall take the permanent reduction that the settings file gives: on or off. Verification: T12, T13.
- **F14.** If the settings file is absent, cannot be read or gives neither `true` nor `false` for the permanent reduction when the application starts, then the options shall take the permanent reduction as off. Verification: L1, L2, L3, L9.
- **F15.** When the user changes the switch `Reduced island`, the options shall take its state as permanent reduction. Verification: T14, T15.

## Display

- **A1.** The options shall be group boxes of the design system, in this order: `Theme`, which contains one combo box; `Startup`, which contains one switch, with the text `Start with Windows`; `Island`, which contains one switch, with the text `Reduced island`; the group boxes that the specs of the domains add; the group box that the update adds. Verification: T1.
- **A2.** The combo box shall have four items, in this order: `Auto`, `Light`, `Dark`, `Black`. Verification: T1.
- **A3.** The combo box shall have the item of the chosen theme selected. Verification: T1, T2, T3, T4, T5.
- **A4.** The switch `Start with Windows` shall have the state of the automatic start: on or off. Verification: T8, T9, T10, T11.
- **A5.** The switch `Reduced island` shall have the state of the permanent reduction: on or off. Verification: T12, T13, T14, T15.

## Tests

The test bench sets the data received, and stands in for the settings file and for the startup entry. In the tests and the edge cases about the start of the application, the options are observed in the panel, displayed with its tab of the options selected.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | D2, F1, F5, A1, A2, A3 | Settings file `{"theme": "auto", "startup": true}`; app mode dark | Start the application | The first three group boxes of the options are the group box `Theme`, with one combo box, whose items are `Auto`, `Light`, `Dark`, `Black`, then the group box `Startup`, with one switch, whose text is `Start with Windows`, then the group box `Island`, with one switch, whose text is `Reduced island`; `Auto` is selected; the island and the panel are in the dark theme |
| T2 | D2, F1, F6, A3 | Settings file `{"theme": "light"}`; app mode dark | Start the application | `Light` is selected; the island and the panel are in the light theme |
| T3 | D2, F1, F6, A3 | Settings file `{"theme": "dark"}`; app mode light | Start the application | `Dark` is selected; the island and the panel are in the dark theme |
| T4 | D2, F1, F6, A3 | Settings file `{"theme": "black"}`; app mode light | Start the application | `Black` is selected; the island and the panel are in the black theme |
| T5 | D2, F3, F4, F6, A3 | Application started; settings file `{"theme": "auto", "startup": false}`; app mode light | The user selects `Black` in the combo box | `Black` is selected; the island and the panel are in the black theme; in the settings file, the key `theme` has the value `"black"` and the key `startup` the value `false` |
| T6 | F5 | Application started; chosen theme Auto; app mode light | The app mode becomes dark | The island and the panel are in the dark theme |
| T7 | F6 | Application started; chosen theme Light; app mode light | The app mode becomes dark | The island and the panel are in the light theme |
| T8 | D2, F8, F11, A4 | Settings file `{"theme": "auto", "startup": true}`; startup entry absent | Start the application | The switch `Start with Windows` is on; the startup entry is present |
| T9 | D2, F8, F12, A4 | Settings file `{"theme": "auto", "startup": false}`; startup entry present | Start the application | The switch `Start with Windows` is off; the startup entry is absent |
| T10 | D2, F4, F10, F12, A4 | Application started; settings file `{"theme": "dark", "startup": true}`; startup entry present | The user turns the switch `Start with Windows` off | The switch `Start with Windows` is off; the startup entry is absent; in the settings file, the key `theme` has the value `"dark"` and the key `startup` the value `false` |
| T11 | D2, F4, F10, F11, A4 | Application started; settings file `{"theme": "dark", "startup": false}`; startup entry absent | The user turns the switch `Start with Windows` on | The switch `Start with Windows` is on; the startup entry is present; in the settings file, the key `theme` has the value `"dark"` and the key `startup` the value `true` |
| T12 | D2, F13, A5 | Settings file `{"theme": "auto", "startup": false, "reduced": true}` | Start the application | The switch `Reduced island` is on |
| T13 | D2, F13, A5 | Settings file `{"theme": "auto", "startup": false, "reduced": false}` | Start the application | The switch `Reduced island` is off |
| T14 | D2, F4, F15, A5 | Application started; settings file `{"theme": "dark", "startup": false, "reduced": false}` | The user turns the switch `Reduced island` on | The switch `Reduced island` is on; in the settings file, the key `theme` has the value `"dark"`, the key `startup` the value `false` and the key `reduced` the value `true` |
| T15 | D2, F4, F15, A5 | Application started; settings file `{"theme": "dark", "startup": false, "reduced": true}` | The user turns the switch `Reduced island` off | The switch `Reduced island` is off; in the settings file, the key `theme` has the value `"dark"`, the key `startup` the value `false` and the key `reduced` the value `false` |

## Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F2, F9, F14 | Settings file absent; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme; the switch `Start with Windows` is on; the switch `Reduced island` is off |
| L2 | F2, F9, F14 | Settings file that cannot be read; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme; the switch `Start with Windows` is on; the switch `Reduced island` is off |
| L3 | F2, F9, F14 | Settings file `{"theme":`; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme; the switch `Start with Windows` is on; the switch `Reduced island` is off |
| L4 | F2 | Settings file `{"theme": "blue"}`; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme |
| L5 | F4 | Application started; settings file and its folder absent | The user selects `Dark` in the combo box | The settings file exists; its key `theme` has the value `"dark"` |
| L6 | F7 | Application started; settings file `{"theme": "light"}`, which cannot be written; app mode light | The user selects `Dark` in the combo box | `Dark` is selected; the island and the panel are in the dark theme; no message is displayed |
| L7 | F9 | Settings file `{"theme": "dark", "startup": "no"}` | Start the application | The switch `Start with Windows` is on |
| L8 | F7 | Application started; settings file `{"theme": "light", "startup": true}`, which cannot be written | The user turns the switch `Start with Windows` off | The switch `Start with Windows` is off; no message is displayed |
| L9 | F14 | Settings file `{"theme": "dark", "startup": false, "reduced": "no"}` | Start the application | The switch `Reduced island` is off |
| L10 | F7 | Application started; settings file `{"theme": "light", "startup": false, "reduced": false}`, which cannot be written | The user turns the switch `Reduced island` on | The switch `Reduced island` is on; no message is displayed |
