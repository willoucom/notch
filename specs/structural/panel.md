# Panel

The panel is displayed while the pointer is over the island or over the panel. It relies on the [application](app.md), on the [island](island.md), on the [options](options.md) and on the [design system](../../design-system/README.md).

## Life cycle

- **C1.** While none, when the pointer enters the island, the panel shall be Displayed. Verification: T1.
- **C2.** While Displayed and while the context menu of the island is closed, when the pointer is over neither the island nor the panel, the panel shall be none. Verification: T2, T5.

## Display

The panel has the tab of the options, the tab `Home`, then the tabs that the domains add.

- **A1.** While Displayed, the panel shall be the panel of the design system, without icon button, with a tab widget whose tabs are, in this order: the tab of the options, with the icon `assets/options.svg`, at the root of the repository, and without title; the tab `Home`, with the title `Home` and the icon `assets/home.svg`, at the root of the repository; the tabs that the specs of the domains add. Verification: T1.
- **A2.** When the panel becomes Displayed, the panel shall select the tab `Home`. Verification: T1, T4.
- **A3.** The panel shall display the [options](options.md) in the tab of the options. Verification: T3.
- **A4.** The panel shall display in the tab `Home` only the home blocks of the design system that the specs of the domains add, in the order of the tabs of these domains. Verification: T1.
- **A5.** When the panel becomes none, the panel shall close the list of the combo box of the options. Verification: T6.
- **A6.** The panel shall display the icon of the tab `Home` as a house, drawn with strokes 1.5 epx thick with round ends, in a square of 16 epx. Verification: Review.

## Tests

The test bench sets the position of the pointer.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, A1, A2, A4 | Island Displayed; panel none; pointer over neither the island nor the panel; no domain adds a home block | The pointer enters the island | The panel is Displayed, without icon button, with a tab widget: its first tab has an icon and no title, its second tab has the title `Home` and an icon; `Home` is selected and without content |
| T2 | C2 | Island Displayed; context menu closed; panel Displayed; pointer over the panel, outside the island | The pointer leaves the panel | The panel is none |
| T3 | A3 | Panel Displayed; tab `Home` selected | The user clicks the tab of the options | The tab of the options is selected and contains the options |
| T4 | A2 | Panel Displayed; tab of the options selected | The pointer leaves the panel, then enters the island | The panel is Displayed; the tab `Home` is selected |
| T5 | C2 | Context menu closed; panel Displayed; tab of the options selected; list of the combo box open | The pointer moves over an item of the list | The panel is Displayed; the list is open |
| T6 | A5 | Context menu closed; panel Displayed; tab of the options selected; list of the combo box open; pointer over the list | The pointer leaves the panel, then enters the island; the user clicks the tab of the options | The panel is Displayed; the list of the combo box is closed |
