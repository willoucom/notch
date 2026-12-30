# Design system

The appearance of the elements of the application, drawn with [Slint](https://slint.dev) and the Fluent style of its standard widgets. Sizes are in epx (effective pixels).

## Theme

- There are three themes: light, dark and black.
- The accent is the one that the Fluent style of Slint takes from Windows: the accent color chosen in the personalization settings.
- The theme is the one that the user chooses among the three. While none is chosen, it is the one that the Fluent style of Slint takes from Windows, light or dark: the app mode chosen in the personalization settings.
- The black theme is the dark theme, except the background of the island, of the panel and of the notification.
- Nothing is animated, except the controls and the notification.

## Colors

The colors of the `Palette` of the Fluent style of Slint, in the current theme, and the surface color. In the black theme, the `Palette` is the one of the dark theme.

| Color | Use |
| --- | --- |
| Surface color | the background of the island, of the panel and of the notification |
| `Palette.foreground` | every text outside the controls; the icon of a counter of the island; the icon of a home block; at the opacity 10 %, the background of the email item, of the event item and of the ticket under the pointer |
| `Palette.border` | the border of the notification |
| `Palette.accent-background` | the background of the selected tab |
| `Palette.accent-foreground` | the icon and the title of the selected tab |

### Surface color

| Theme | Value |
| --- | --- |
| Light | `Palette.background` |
| Dark | `Palette.background` |
| Black | `#000000` |

### Item colors

The colors of the bar of the email item and of the event item, by theme. The bar takes the value of the current theme.

| Color | Light | Dark and black |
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
| Body | Regular | the number of a counter of the island; the message of the notification; the date, the sender and the mailbox of the email item; the time left and the calendar of the event item; the count and the empty text of a column of the kanban; the number and the board of a ticket of the kanban; the empty text of a home block; a text of a group box |

## Island

| Property | Value |
| --- | --- |
| Width | the width of the clock, plus twice the width that the counters take on the wider side of the clock, their spacing included, plus the padding; at least 64 epx |
| Height | 24 epx |
| Corners | top 0, bottom 8 epx |
| Background | the surface color |
| Position | centered horizontally on the main screen, top edge on the top edge of the main screen |
| Padding | left and right: 8 epx |
| Content | the clock, centered; its counters on both sides of the clock, in one row, 12 epx between two neighbors, the clock included |

### Counter

A counter is an icon with a number on its right. The island has any number of counters, or none.

| Property | Value |
| --- | --- |
| Icon | 16 × 16 epx, centered vertically, drawn in `Palette.foreground` |
| Number | 4 epx to the right of the icon, centered vertically, never cut |

- The island displays the icons and the numbers it is given.
- A number greater than 99 is displayed as `99+`.
- A counter whose number is 0 is not displayed and takes no place in the row.
- The displayed counters alternate between the two sides of the clock, in the order they are given: the first one on the right, the second one on the left, the third one on the right, and so on. On each side, each new counter is placed farther from the clock than the previous ones.

### Reduced island

The reduced island is the form that the island takes when it is reduced, while the panel is not displayed. While the panel is displayed, the island has the size, the corners and the content of the table above.

| Property | Value |
| --- | --- |
| Size | 64 × 6 epx |
| Corners | top 0, bottom 6 epx |
| Background | the surface color |
| Position | centered horizontally on the main screen, top edge on the top edge of the main screen |
| Content | none |

## Panel

The panel is displayed in front of the island, behind the content of the island.

| Property | Value |
| --- | --- |
| Width | 940 epx |
| Minimum height | 96 epx |
| Corners | top 0, bottom 8 epx |
| Background | the surface color |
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
| Background | the surface color |
| Border | 1 epx, `Palette.border` |
| Position | centered horizontally on the island, top edge 32 epx below the top edge of the main screen, whether the island is reduced or not |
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

The email item is the summary of a received email, displayed in a tab of the panel. Outside a home block, the email items of a tab are in one or several grids of two columns, one below the other.

| Property | Value |
| --- | --- |
| Width | the width of its column; in a home block, the width of the home block |
| Height | 56 epx |
| Background | under the pointer: `Palette.foreground` at the opacity 10 %, over the whole email item, corners 0; otherwise: none |
| Pointer | over the whole email item: the hand of Windows for links |
| Bar | on the left edge, 4 epx wide, over the whole height, corners 0, in one of the item colors |
| Padding | top and bottom: 8 epx; left: 8 epx from the bar; right: 8 epx |
| First line | on the left, the subject, aligned to the left; on the right, the date, aligned to the right, displayed in full. The subject takes the width that the date leaves, 8 epx from it |
| Second line | two places of equal width, 8 epx apart: on the left, the name of the sender, aligned to the left; on the right, the mailbox that received the email, aligned to the right |
| Columns | two columns of equal width, 8 epx apart, which share the width of the content of the tab, even when the grid has a single email item |
| Order | from left to right, then from top to bottom |
| Rows | 8 epx between two rows |
| Spacing | 8 epx between two grids, one below the other |

- The email item displays the texts and the item color it is given.
- A click anywhere on the email item, its bar included, runs the action of the email item, and does nothing else.

## Event item

The event item is the summary of an event of a calendar, displayed in a tab of the panel.

| Property | Value |
| --- | --- |
| Width | the width of the content of the tab; in a home block, the width of the home block |
| Height | 56 epx |
| Background | under the pointer: `Palette.foreground` at the opacity 10 %, over the whole event item, corners 0; otherwise: none |
| Pointer | over the whole event item: the hand of Windows for links |
| Bar | on the left edge, 4 epx wide, over the whole height, corners 0, in one of the item colors |
| Padding | top and bottom: 8 epx; left: 8 epx from the bar; right: 8 epx |
| First line | on the left, the title, aligned to the left; on the right, the time left before the event, aligned to the right, displayed in full. The title takes the width that the time left leaves, 8 epx from it |
| Second line | the name of the calendar, aligned to the left, over the whole width |
| Spacing | 8 epx between two event items, one below the other |

- The event item displays the texts and the item color it is given.
- A click anywhere on the event item, its bar included, runs the action of the event item, and does nothing else.

## Kanban

The kanban is a group of tickets sorted into three columns, displayed in a tab of the panel. A tab can display several kanbans, one below the other, and buttons above them.

| Property | Value |
| --- | --- |
| Width | the width of the content of the tab |
| Height | the height of its content, at most a third of the height of the main screen |
| Background | none |
| Title | at the top, aligned to the left, over the whole width |
| Columns | 8 epx below the title, three columns of equal width, 16 epx apart, their top edges aligned |
| Spacing | 16 epx between two kanbans, one below the other |
| Buttons, optional | above the first kanban, one below the other, aligned to the left, 16 epx apart and 16 epx above the first kanban |

### Column

| Property | Value |
| --- | --- |
| Title | at the top, aligned to the left, cut when it and the count are wider than the column |
| Count | the number of tickets of the column, displayed in full, 8 epx to the right of the text of the title |
| Tickets | 8 epx below the title, one below the other, 8 epx apart, in a scroll view as wide as the column |
| Empty text | in a column without ticket, in the place of the tickets, aligned to the left |

- When the tickets of a column are higher than the place that the height of the kanban leaves them, they scroll in their column. The title of the kanban, the titles of the columns and the other columns do not move.

### Ticket

| Property | Value |
| --- | --- |
| Width | the width of the column, minus 14 epx on the right, the place of the scroll bar; in a home block, the width of the home block |
| Height | 56 epx |
| Background | under the pointer: `Palette.foreground` at the opacity 10 %, over the whole ticket, corners 0; otherwise: none |
| Pointer | over the whole ticket: the hand of Windows for links |
| Padding | 8 epx |
| First line | the title, aligned to the left, over the whole width |
| Second line | on the left, the number, aligned to the left, displayed in full; on the right, the name of the board, aligned to the right. The board takes the width that the number leaves, 8 epx from it |

- The kanban displays the texts it is given, and its tickets in the order it is given.
- A click anywhere on a ticket runs the action of the ticket, which opens the URL of the ticket in the default browser, and does nothing else.

## Home block

The home block is a group of items under a title, displayed in a tab of the panel. A tab displays one to three home blocks, side by side.

| Property | Value |
| --- | --- |
| Width | the home blocks of a tab have equal widths, 16 epx apart, and share the width of the content of the tab: a single home block takes the whole width |
| Height | the height of its content, the top edges of the home blocks aligned |
| Background | none |
| Icon | at the top, on the left edge, 16 × 16 epx, centered vertically on the title, drawn in `Palette.foreground` |
| Title | 8 epx to the right of the icon, aligned to the left, over the width that the icon leaves |
| Items | 8 epx below the title, one to three email items, event items or tickets of the kanban, all of the same kind, one below the other, 8 epx apart |
| Empty text | in a home block without item, in the place of the items, aligned to the left, over the whole width |

- The home block displays the icon, the texts and the items it is given, in the order it is given.
- A click on the home block, outside its items, does nothing.

## Controls

The controls are the standard widgets of Slint, with the appearance that its Fluent style gives them, except the context menu, which is a menu of Windows, and the tab widget, which is a component of the `design-system` crate.

| Control | Component | Settings |
| --- | --- | --- |
| Checkbox | `CheckBox` | a text |
| Switch | `Switch` | a text |
| Button | `Button` | a text |
| Icon button | `Button` | an icon, no text |
| Text field | `LineEdit` | a placeholder text, or none; its text displayed or hidden |
| Combo box | `ComboBox` | the title of each item of its list, the selected item |
| Tab widget | the one of the `design-system` crate | an icon, a title or both per tab, the content of each tab |
| Context menu | `ContextMenuArea`, `Menu` and `MenuItem` | opened by a right click, a title per item, no icon |
| Scroll view | `ScrollView` | a vertical scroll bar, displayed only when the content is higher than the scroll view; no horizontal scroll bar |
| Group box | `GroupBox` | a title, the controls it groups |

All controls have the default size, except the scroll view, which has the size of its place, the text field, which has the default height and the width of its place, the tab widget and the group box.

### Tab widget

The tab widget displays its tabs in a row, each one as a pill, above the content of the selected tab.

| Property | Value |
| --- | --- |
| Width | the width of its place |
| Tabs | at the top, in a row aligned to the left, 4 epx apart |
| Content | 12 epx below the tabs, the content of the selected tab, over the whole width |
| Height | the tabs, the 12 epx below them, and the height of the highest content of its tabs, whichever tab is selected |

Each tab:

| Property | Value |
| --- | --- |
| Height | 32 epx |
| Width | the width of its icon and of its title, padding included |
| Corners | 16 epx |
| Padding | left and right: 12 epx |
| Content | the icon, the title, or the icon on the left of the title, 8 epx apart; centered vertically |
| Icon | 16 × 16 epx, drawn in the color of the tab |
| Title | Segoe UI Variable Text, Regular, 14 epx, on one line, in the color of the tab |

| State of the tab | Background | Color |
| --- | --- | --- |
| Selected, under the pointer or not | `Palette.accent-background` | `Palette.accent-foreground` |
| Not selected, under the pointer | `Palette.foreground` at the opacity 10 % | `Palette.foreground` |
| Not selected, not under the pointer | none | `Palette.foreground` |

- One tab is always selected. A click anywhere on a tab selects it.
- The tabs do not take the keyboard focus.

### Group box

The group box groups controls under a title, displayed in a tab of the panel. The group boxes of a tab are in two columns.

| Property | Value |
| --- | --- |
| Width | the width of its column |
| Content | the controls it groups, and texts, one below the other, aligned to the left, 12 epx apart; the text fields and the texts take the whole width |
| Columns | two columns of equal width, 16 epx apart, which share the width of the content of the tab, even when the tab has a single group box |
| Order | the first group box in the left column, the second in the right column, and so on, alternately; in each column, from top to bottom |
| Place in the column | from the top of the column, one below the other, whatever the height of the group boxes of the other column; no space between two group boxes, besides the one that the Fluent style gives above and below each group box |

## Showcase

The showcase is the island, the panel and the notification of this document, working as in the application:

- The island displays the clock `14:00` and four counters, given in this order: the icon `assets/email.svg` with the number 3, `assets/calendar.svg` with 12, `assets/kanban.svg` with 120, then `assets/email.svg` again with 7.
- The panel is displayed while the pointer is over the island or the panel.
- The tab widget of the panel has seven tabs, `Options`, `Home`, `Controls`, `Email`, `Calendar`, `Kanban` then `Empty`. `Controls` is selected at start; a click selects a tab.
- Every tab has its name as title, except `Options`, which has an icon and no title. Five tabs have an icon, at the root of the repository, drawn with strokes 1.5 epx thick with round ends, in a square of 16 epx:
  - `Options`: `assets/options.svg`, a gear;
  - `Home`: `assets/home.svg`, a house;
  - `Email`: `assets/email.svg`, a closed envelope;
  - `Calendar`: `assets/calendar.svg`, a page of a calendar, with its two rings;
  - `Kanban`: `assets/kanban.svg`, three columns of different heights, their top edges aligned.
- `Options` shows one group box, `Showcase`, which contains one combo box, then the switch `Reduced island`, both enabled.
- `Home` shows three home blocks, in this order, each one with the icon of the tab of the same name:
  - `Email`, with the first three email items of the first table below;
  - `Calendar`, without item, with the empty text `No event`;
  - `Kanban`, with the tickets `#109` and `#110` of the third table below.
- `Controls` shows two group boxes, `Inputs` on the left and `Buttons` on the right, all their controls enabled:
  - `Inputs` contains one checkbox, one switch, one text field, without placeholder text and with its text displayed, then one combo box. The text of the checkbox and of the switch is `Label`. The items of the combo box are `Item 1`, `Item 2` and `Item 3`; `Item 1` is selected at start. These controls change nothing else in the showcase.
  - `Buttons` contains one button, one icon button, then the button `Send a notification`. The text of the first button is `Label`. The icon of the icon button is `assets/notch.svg`, at the root of the repository.
- The items of the combo box of `Options` are `Auto`, `Light`, `Dark` and `Black`; `Auto` is selected at start. The selected item gives the theme of the island, of the panel and of the notification, until the showcase is closed:
  - `Auto`: the one of Windows, light or dark, which it follows;
  - `Light`: light;
  - `Dark`: dark;
  - `Black`: black.
- The switch `Reduced island` is off at start. While it is on, the island is reduced.
- 10 seconds after a click on `Send a notification`, the notification opens, with the title `Test Cédric` and the message `merci Cédric...`. Its action opens `https://test-cedric.com/` in the default browser.
- `Email` shows the five email items of the first table below, in this order, in a single grid. The action of each one opens its URL in the default browser.
- `Calendar` shows the five event items of the second table below, in this order. The action of each one opens its URL in the default browser.
- `Kanban` shows two kanbans, `My tickets` then `Tickets of the team`, with the columns and the tickets of the third table below, in this order. The empty text of every column is `No ticket`.
- `Empty` shows nothing.
- A right click on the island opens the context menu, with one item, `Quit`, which closes the showcase.
- The island and the panel are one window of Windows, of the size and the position of the panel. Its window region is the rectangle of the size and the position of the island while the panel is not displayed, the whole window otherwise.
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

| Kanban | Column | Title | Number | Board | URL |
| --- | --- | --- | --- | --- | --- |
| `My tickets` | `To do` | `Fix the login page` | `#101` | `Website` | `https://example.com/11` |
| `My tickets` | `To do` | `Update the terms and conditions of use of the online account` | `#102` | `Website` | `https://example.com/12` |
| `My tickets` | `To do` | `Add the export of the invoices` | `#103` | `Billing` | `https://example.com/13` |
| `My tickets` | `To do` | `Translate the emails` | `#104` | `Customer relations` | `https://example.com/14` |
| `My tickets` | `To do` | `Remove the old logo` | `#105` | `Website` | `https://example.com/15` |
| `My tickets` | `To do` | `Check the backups` | `#106` | `Infrastructure` | `https://example.com/16` |
| `My tickets` | `To do` | `Renew the certificate` | `#107` | `Infrastructure` | `https://example.com/17` |
| `My tickets` | `To do` | `Prepare the demonstration` | `#108` | `Customer relations` | `https://example.com/18` |
| `My tickets` | `In progress` | `Speed up the search` | `#109` | `Website` | `https://example.com/19` |
| `My tickets` | `In progress` | `Correct the rounding of the taxes` | `#110` | `Billing` | `https://example.com/20` |
| `My tickets` | `Done` | none | | | |
| `Tickets of the team` | `Updated since the last meeting of the steering committee` | `Replace the mail server` | `#111` | `Infrastructure and security of the information systems` | `https://example.com/21` |
| `Tickets of the team` | `To review` | none | | | |
| `Tickets of the team` | `Waiting for the author` | `Add a contact form` | `#112` | `Website` | `https://example.com/22` |

```powershell
cargo run --manifest-path design-system/Cargo.toml
```

## Code

The `design-system` crate: its library provides the island, the panel, the notification, the email item, the event item, the kanban, the home block and the tab widget as components of Slint; its `showcase` binary is the showcase. It depends on Slint.
