# Options

The options are the settings of the application that the user chooses, and the settings file that keeps them. There is one option: the theme. They rely on the [application](app.md), on the [island](island.md), on the [panel](panel.md) and on the [design system](../../design-system/README.md).

## Decisions

- **D1.** The settings file of the production version shall be `%APPDATA%\Notch\settings.json`. Verification: Review.
- **D2.** The settings file shall be a JSON object, encoded in UTF-8, whose key `theme` has the chosen theme as value: `"auto"`, `"light"`, `"dark"` or `"black"`. Verification: T1, T2, T3, T4, T5.
- **D3.** The settings file of the development version shall be `%APPDATA%\Notch-dev\settings.json`. Verification: Review.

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
- **F4.** When the user selects an item of the combo box, the options shall write the chosen theme in the settings file, which they create with its folder when it is absent. Verification: T5, L5.
- **F5.** While the chosen theme is Auto, the options shall display the island and the panel in the theme of the app mode, light or dark. Verification: T1, T6.
- **F6.** While the chosen theme is Light, Dark or Black, the options shall display the island and the panel in this theme, whatever the app mode. Verification: T2, T3, T4, T5, T7.
- **F7.** If the settings file cannot be written, then the options shall keep the chosen theme until the application stops, without displaying any message. Verification: L6.

## Display

- **A1.** The options shall be one group box of the design system, `Theme`, which contains one combo box. Verification: T1.
- **A2.** The combo box shall have four items, in this order: `Auto`, `Light`, `Dark`, `Black`. Verification: T1.
- **A3.** The combo box shall have the item of the chosen theme selected. Verification: T1, T2, T3, T4, T5.

## Tests

The test bench sets the data received, and stands in for the settings file. In the tests and the edge cases about the start of the application, the options are observed in the panel, displayed with its tab of the options selected.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | D2, F1, F5, A1, A2, A3 | Settings file `{"theme": "auto"}`; app mode dark | Start the application | The options are the group box `Theme`, with one combo box, whose items are `Auto`, `Light`, `Dark`, `Black`; `Auto` is selected; the island and the panel are in the dark theme |
| T2 | D2, F1, F6, A3 | Settings file `{"theme": "light"}`; app mode dark | Start the application | `Light` is selected; the island and the panel are in the light theme |
| T3 | D2, F1, F6, A3 | Settings file `{"theme": "dark"}`; app mode light | Start the application | `Dark` is selected; the island and the panel are in the dark theme |
| T4 | D2, F1, F6, A3 | Settings file `{"theme": "black"}`; app mode light | Start the application | `Black` is selected; the island and the panel are in the black theme |
| T5 | D2, F3, F4, F6, A3 | Application started; settings file `{"theme": "auto"}`; app mode light | The user selects `Black` in the combo box | `Black` is selected; the island and the panel are in the black theme; the key `theme` of the settings file has the value `"black"` |
| T6 | F5 | Application started; chosen theme Auto; app mode light | The app mode becomes dark | The island and the panel are in the dark theme |
| T7 | F6 | Application started; chosen theme Light; app mode light | The app mode becomes dark | The island and the panel are in the light theme |

## Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F2 | Settings file absent; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme |
| L2 | F2 | Settings file that cannot be read; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme |
| L3 | F2 | Settings file `{"theme":`; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme |
| L4 | F2 | Settings file `{"theme": "blue"}`; app mode dark | Start the application | `Auto` is selected; the island and the panel are in the dark theme |
| L5 | F4 | Application started; settings file and its folder absent | The user selects `Dark` in the combo box | The settings file exists; its key `theme` has the value `"dark"` |
| L6 | F7 | Application started; settings file `{"theme": "light"}`, which cannot be written; app mode light | The user selects `Dark` in the combo box | `Dark` is selected; the island and the panel are in the dark theme; no message is displayed |
