# KBN — Kanban board

Depends on: SKL (island skeleton, tabs)

## Goal

One way to show a board of items in a component's tab, shared by every component that shows one, so that their tabs work, look and read the same. The GitLab tab (spec GLB) is the first to use it; its look does not change.

## Expected behavior

### What a component gives

A component that shows a board in its tab gives, for each round of its data:

- its lanes, in order, each with a title, and the columns of each lane, in order, each with a name;
- the items of each column, each with its project, its account, a reference (e.g. `!123`), a title, the parts of its second line and its address;
- the order of the items within a project;
- the text of an empty column;
- for each item, optionally, a text to copy;
- the rows of accounts in error, each with a text, its account and what clicking it does.

Everything else in this section is the board's own behavior, the same for every component.

### Layout

- The island widens to show the lanes, one above the other; each lane shows its title, dimmed, then its columns side by side. The island is never wider than its monitor: on a narrower monitor, the columns shrink and texts are cut with an ellipsis.
- Each column has a header with its name and, dimmed, the number of items in it.
- In a column, items are grouped by project, projects in alphabetical order, under a header with the project's name; the project's group path is shown dimmed before the name. With several accounts, each project header ends with the account, dimmed.
- Within a project, items are in the order the component gives.
- A column shows at most 10 items; the next ones are summed up in a last row, "N more", dimmed. When the board is higher than the monitor allows, each column shows fewer items, at least one, the rest summed up in "N more".
- An empty column shows the component's text, dimmed.

### Items

- Each item takes two lines: its reference, dimmed, and its title on one line, cut with an ellipsis when too long; below, its second line, dimmed except the parts the component highlights.
- Clicking an item, outside its Copy button, opens its address in the default browser.
- When the item has a text to copy, a **Copy** button shows on its right. Clicking it puts that text in the clipboard; the button shows "Copied" for a moment.

### Accounts in error

- Above the lanes, one row per account in error: its text, then its account, dimmed. Clicking it does what the component says.

### Cost

- The board holds nothing while its tab is not shown, beyond the component's own data (P2, SKL "Tabs").

## Acceptance criteria

- **AC1** — Given a component with two lanes of three columns, when its tab is shown, then the lanes show one above the other, each with its title, its columns side by side in the component's order, each column with its name and its number of items.
- **AC2** — Given items of three projects in a column, then they are grouped under one header per project, projects in alphabetical order, each header with the group path dimmed before the name, and within each project in the component's order.
- **AC3** — Given two accounts, then each project header ends with its account, dimmed; given one account, then no account is shown in the headers.
- **AC4** — Given a column with 13 items, then it shows 10 of them followed by "3 more".
- **AC5** — Given a monitor too short for 10 items per column, then each column shows as many items as fit, at least one, the rest in "N more".
- **AC6** — Given a monitor narrower than the board, then the island is no wider than the monitor, the columns shrink and the texts are cut with an ellipsis.
- **AC7** — Given an empty column, then it shows the component's empty text.
- **AC8** — Given an item, then it shows its reference and title on its first line and its second line dimmed, with the parts the component highlights; when it is clicked outside its Copy button, then its address opens in the default browser.
- **AC9** — Given an item with a text to copy, when Copy is clicked, then the clipboard holds that text and the button shows "Copied" for a moment; given an item with no text to copy, then no Copy button is shown.
- **AC10** — Given an account in error, then a row with its text and its account shows above the lanes; when it is clicked, then the component's action for it runs.
- **AC11** — Given the measurement build with the fixed data set (spec SKL), when the GitLab tab is shown before and after this change, then both look the same.
- **AC12** — Given `scripts/measure.ps1 -Components clock,gitlab -IdleSeconds 120`, when it runs, then it meets every P2 budget, with the memory share of GitLab declared in spec GLB unchanged.

## Impact on principles

None. The board adds no memory share of its own: it is counted in the share of each component that uses it.

## Impact on existing specs

- **GLB**: the "GitLab tab" section keeps only what is GitLab's own (its lanes, columns, item contents, order within a project, empty text, Copy text) and refers to KBN for the rest; the "Errors" rows are shown as KBN describes. No behavior change: every GLB criterion still holds.
- **SKL**: none; the board is shown in a tab as SKL "Tabs" describes.
