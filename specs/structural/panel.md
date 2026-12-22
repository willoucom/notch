# Panel

The panel is displayed while the pointer is over the island or over the panel. It relies on the [application](app.md), on the [island](island.md) and on the [design system](../../design-system/README.md).

## Life cycle

- **C1.** While none, when the pointer enters the island, the panel shall be Displayed. Verification: T1.
- **C2.** While Displayed and while the context menu of the island is closed, when the pointer is over neither the island nor the panel, the panel shall be none. Verification: T2.

## Display

- **A1.** While Displayed, the panel shall be the panel of the design system, without icon button, with a tab widget of a single tab, `Home`, selected and without content. Verification: T1.

## Tests

The test bench sets the position of the pointer.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, A1 | Island Displayed; panel none; pointer over neither the island nor the panel | The pointer enters the island | The panel is Displayed, without icon button, with a tab widget of the single tab `Home`, selected and without content |
| T2 | C2 | Island Displayed; context menu closed; panel Displayed; pointer over the panel, outside the island | The pointer leaves the panel | The panel is none |
