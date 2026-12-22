# Design system

The appearance of the elements of the application, drawn with [Slint](https://slint.dev) and the Fluent style of its standard widgets. Sizes are in epx (effective pixels).

## Theme

- The theme, light or dark, and the accent are the ones that the Fluent style of Slint takes from Windows: the app mode and the accent color chosen in the personalization settings.
- Nothing is animated, except the controls and the notification.

## Colors

The colors of the `Palette` of the Fluent style of Slint, in the current theme.

| Color | Use |
| --- | --- |
| `Palette.background` | the background of the island, of the panel and of the notification |
| `Palette.foreground` | every text outside the controls |
| `Palette.border` | the border of the notification |

### Item colors

The colors of the bar of the email item and of the event item, one value per theme. The bar takes the value of the current theme.

| Color | Light | Dark |
| --- | --- | --- |
| Blue | `#3695DE` | `#4C97EE` |
| Red | `#CA0E03` | `#D11505` |
| Green | `#077151` | `#157757` |
| Yellow | `#B28A20` | `#B69004` |
| Violet | `#6B05B9` | `#9C30DF` |

## Text

Every text outside the controls is in Segoe UI Variable Text, 14 epx, in a box 20 epx high, color `Palette.foreground`, on one line, cut at its end with an ellipsis when it is longer than its place.

| Style | Weight | Use |
| --- | --- | --- |
| Body strong | Semibold | every text outside the controls, except the ones in Body |
| Body | Regular | the message of the notification; the date, the sender and the mailbox of the email item; the time left and the calendar of the event item |

## Island

| Property | Value |
| --- | --- |
| Size | 200 × 32 epx |
| Corners | top 0, bottom 8 epx |
| Background | `Palette.background` |
| Position | centered horizontally on the main screen, top edge on the top edge of the main screen |
| Content | the clock, centered |

## Panel

The panel is displayed in front of the island, behind the content of the island.

| Property | Value |
| --- | --- |
| Width | 400 epx |
| Minimum height | 96 epx |
| Corners | top 0, bottom 8 epx |
| Background | `Palette.background` |
| Position | centered horizontally on the island, top edge on the top edge of the main screen |
| Padding | top: 12 epx below the island; left, right and bottom: 16 epx |
| Content | a tab widget |
| Icon button, optional | top right corner, 4 epx from the top and right edges |

## Notification

The notification is a floating surface, detached from the island, displayed in front of the panel.

| Property | Value |
| --- | --- |
| Width | 400 epx, border included |
| Corners | 8 epx |
| Background | `Palette.background` |
| Border | 1 epx, `Palette.border` |
| Position | centered horizontally on the island, top edge 8 epx below the bottom edge of the island |
| Padding | 16 epx, border included |
| Content | on the left, the title above the message, both aligned to the left; on the right, the close button, centered vertically, 16 epx from the texts |
| Close button | an icon button, its icon `assets/close.svg`, at the root of the repository, in the color of the text of the button: a cross of two diagonal strokes with round ends, 1.5 epx thick, in a square of 10 epx centered in the 20 epx of the icon |
| Opening | the opacity goes from 0 to 100 % in 150 ms |
| Closing | the opacity goes from 100 % to 0 in 150 ms, then the notification is no longer displayed |

- The notification opens without taking the keyboard focus.
- The notification closes 5 seconds after the start of its opening.
- A click on the close button closes the notification, and does nothing else.
- A click on the notification, outside the close button, runs the action of the notification and closes the notification.
- During the closing, a click on the notification does nothing.
- A new notification that arrives while one is displayed, its closing included, replaces its title, its message and its action at once, at the opacity 100 %, without opening. It closes 5 seconds after its arrival.

## Email item

The email item is the summary of a received email, displayed in a tab of the panel.

| Property | Value |
| --- | --- |
| Width | the width of the content of the tab |
| Height | 56 epx |
| Background | none |
| Bar | on the left edge, 4 epx wide, over the whole height, corners 0, in one of the item colors |
| Padding | top and bottom: 8 epx; left: 8 epx from the bar; right: 8 epx |
| First line | on the left, the subject, aligned to the left; on the right, the date, aligned to the right, displayed in full. The subject takes the width that the date leaves, 8 epx from it |
| Second line | two places of equal width, 8 epx apart: on the left, the name of the sender, aligned to the left; on the right, the mailbox that received the email, aligned to the right |
| Spacing | 8 epx between two email items, one below the other |

- The email item displays the texts and the item color it is given.
- A click anywhere on the email item, its bar included, runs the action of the email item, and does nothing else.

## Event item

The event item is the summary of an event of a calendar, displayed in a tab of the panel.

| Property | Value |
| --- | --- |
| Width | the width of the content of the tab |
| Height | 56 epx |
| Background | none |
| Bar | on the left edge, 4 epx wide, over the whole height, corners 0, in one of the item colors |
| Padding | top and bottom: 8 epx; left: 8 epx from the bar; right: 8 epx |
| First line | on the left, the title, aligned to the left; on the right, the time left before the event, aligned to the right, displayed in full. The title takes the width that the time left leaves, 8 epx from it |
| Second line | the name of the calendar, aligned to the left, over the whole width |
| Spacing | 8 epx between two event items, one below the other |

- The event item displays the texts and the item color it is given.
- A click anywhere on the event item, its bar included, runs the action of the event item, and does nothing else.

## Controls

The controls are the standard widgets of Slint, with the appearance that its Fluent style gives them, except the context menu, which is a menu of Windows.

| Control | Component | Settings |
| --- | --- | --- |
| Checkbox | `CheckBox` | a text |
| Switch | `Switch` | a text |
| Button | `Button` | a text |
| Icon button | `Button` | an icon, no text |
| Text field | `LineEdit` | none |
| Tab widget | `TabWidget` and `Tab` | a title per tab, the content of each tab |
| Context menu | `ContextMenuArea`, `Menu` and `MenuItem` | opened by a right click, a title per item, no icon |

All controls have the default size.

## Showcase

The showcase is the island, the panel and the notification of this document, working as in the application:

- The island displays the clock `14:00`.
- The panel is displayed while the pointer is over the island or the panel.
- The tab widget of the panel has four tabs, `Controls`, `Email`, `Calendar` then `Empty`. `Controls` is selected at start; a click selects a tab.
- `Controls` shows one checkbox, one switch, one button, one icon button, one text field, then the button `Send a notification`, all enabled. The icon of the icon button is `assets/notch.svg`, at the root of the repository.
- 10 seconds after a click on `Send a notification`, the notification opens, with the title `Test Cédric` and the message `merci Cédric...`. Its action opens `https://test-cedric.com/` in the default browser.
- `Email` shows the five email items of the first table below, in this order. The action of each one opens its URL in the default browser.
- `Calendar` shows the five event items of the second table below, in this order. The action of each one opens its URL in the default browser.
- `Empty` shows nothing.
- A right click on the island opens the context menu, with one item, `Quit`, which closes the showcase.
- The island and the panel are one window of Windows, of the size and the position of the panel. Its window region is the island while the panel is not displayed, the whole window otherwise.
- The notification is a second window of Windows, of its size and its position, always on top.
- The windows are not in the taskbar.

| Subject | Date | Sender | Mailbox | Color | URL |
| --- | --- | --- | --- | --- | --- |
| `Lunch on Thursday` | `14:32` | `Marie Dupont` | `marc@example.com` | Blue | `https://example.com/1` |
| `Minutes of the steering committee and list of the actions to carry out` | `11:05` | `Paul Martin` | `work@example.com` | Red | `https://example.com/2` |
| `Your invoice` | `09:47` | `Customer service of the electricity company` | `home@example.com` | Green | `https://example.com/3` |
| `Registration confirmed` | `21/12/2026` | `Tennis club` | `association.treasurer@mail.example.com` | Yellow | `https://example.com/4` |
| `Update of the terms and conditions of use of your online account` | `20/12/2026` | `Department of customer relations` | `online.purchases@mail.example.com` | Violet | `https://example.com/5` |

| Title | Time left | Calendar | Color | URL |
| --- | --- | --- | --- | --- |
| `Dentist` | `in 15 min` | `Personal` | Blue | `https://example.com/6` |
| `Preparation of the steering committee with all the project managers` | `in 1 h 30 min` | `Work` | Red | `https://example.com/7` |
| `Tennis lesson` | `in 6 h` | `Tennis club` | Green | `https://example.com/8` |
| `Parent-teacher meeting` | `tomorrow` | `Shared calendar of the family, of the school and of the activities of the children` | Yellow | `https://example.com/9` |
| `General meeting of the association and election of its new treasurer` | `in 12 days` | `Association` | Violet | `https://example.com/10` |

```powershell
cargo run --manifest-path design-system/Cargo.toml
```

## Code

The `design-system` crate: its library provides the island, the panel, the notification, the email item and the event item as components of Slint; its `showcase` binary is the showcase. It depends on Slint.
