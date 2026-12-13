# GHB — GitHub component

Depends on: CMP (components and settings panel), SKL (island skeleton), NTF (notifications)

## Goal

Show in the island the GitHub activity that concerns the user: new issues in the repositories they watch from Notch, and new issues, pull requests and comments on the ones they wrote, are assigned to or are asked to review. A counter of new items in the collapsed island, a "GitHub" tab in the expanded island with the tracked items in three columns, each opening on GitHub, and an island notification when one arrives.

## Expected behavior

### Component

- "GitHub" is a component of its own in the settings panel, independent of the other components.
- Disabled on first launch, like the other components that sign in to an online service (CMP AC9).

### Accounts and access

- Each account is a GitHub.com account. GitHub Enterprise Server is not supported.
- Several accounts can be signed in at the same time, with no limit on their number. They are listed in the settings panel, where the user adds and removes them (CMP AC17 to AC19). Each account is listed by its GitHub username (e.g. `octocat`).
- **Add account** opens GitHub's device sign-in page in the default browser and shows, in the settings panel, the short code GitHub asks for, with a **Copy** button. Once the user has typed the code and accepted on GitHub, the account appears in the list.
- Afterwards, access is silent, including after a restart.
- Checking "GitHub" when no account is signed in starts "Add account".
- Adding an account that is already signed in does not list it twice: its new sign-in replaces the previous one.
- Removing the last account leaves the component enabled, with no account: the GitHub tab shows the sign-in text, and clicking it starts "Add account".
- Notch only reads: it changes nothing on GitHub (no comment, no label, nothing marked as read).
- Notch stores no password. The sign-in is kept encrypted for the current Windows user.
- Issue and pull request data is kept in memory only. Only which issues of watched repositories the user has opened from Notch is kept on disk (see "New items").
- The accounts signed in under GitHub also serve the GitHub issues component (spec GHI), which has none of its own: removing an account, or disabling GitHub, removes it from GitHub issues too. GitHub keeps them signed in while GitHub issues is disabled.

### Tracked items

An **item** is an open issue or an open pull request on GitHub. For each account, the component tracks:

- **Watched repositories**: the issues opened in the repositories the user picks in the settings panel (see "Settings").
- **Mine**: the issues and pull requests the account's user opened, or is assigned to.
- **Review requested**: the pull requests on which the account's user's review is requested, directly or through one of their teams.

An item that matches several of these is tracked once. An item that is closed or merged is no longer tracked.

### New items

- An item in "Mine" or "Review requested" is **new** when it entered one of them, or when someone other than the user commented on it or reviewed it, since the user's last action on it.
- The user's **action** on an item is a comment, a review or a commit pushed to it, on GitHub. Only an action ends "new": reading the item, from Notch or on GitHub, does not, so that a pull request read but not yet reviewed stays new.
- In a watched repository, an issue is new when it was opened, until the user acts on it or opens it from Notch: such an issue may need no action from the user. Later comments make it new again only when it is also in "Mine" or "Review requested".
- Items that already exist when an account is added, or when the component is enabled, are not new: only what happens afterwards is.
- Which watched-repository issues were opened from Notch persists across restarts; it is forgotten when the account is removed or the component disabled.
- In the rules below, "the user" is the user of the account the item belongs to.

### Checking

- While the component is enabled, the items of every account are checked **every 60 seconds**.
- An immediate check also happens when the component is enabled, when an account is added, when the computer resumes from sleep and when the network comes back.
- Changes made on GitHub (new issue, comment, review, close, merge) appear at the next check.

### Collapsed island

- The GitHub icon followed by the number of new items of every account, on the right of the collapsed island, with the other components' counters, in the settings panel order; the clock stays centered.
- More than 99 show as `99+`.
- No new item: nothing is shown for the component.

### GitHub tab

- The component adds a "GitHub" tab to the expanded island (spec SKL, "Tabs"). Its header shows the same number as the collapsed counter, when it is not 0.
- On the GitHub tab, the island widens to show three columns side by side: **Review requested**, **Mine** and **Watched repositories**. The island is never wider than its monitor.
- Every tracked item is in exactly one column: "Review requested" when the user's review is requested on it, else "Mine" when the user opened it or is assigned to it, else "Watched repositories".
- Each column has a header with its name and the number of new items in it, when it is not 0.
- In a column, new items come first, the most recently made new first, then the other items, the most recently updated first.
- A column shows at most 10 items; the next ones are summed up in a last row, "N more".
- An empty column shows "Nothing open".
- Each item takes two lines: its number (`#123`) and its title, cut with an ellipsis when too long; below, dimmed, an issue or pull request mark, the repository (`owner/name`) and how long ago it was updated. A new item is highlighted, and its second line says what made it new ("opened", "3 comments", "review requested", "reviewed") and how long ago.
- With several accounts, each item's second line ends with its account, dimmed.
- Clicking an item opens it on GitHub in the default browser, on its latest new comment when it is new and has one. It stays new, except an issue only in a watched repository (see "New items").

### Notifications

- When a check finds items that became new since the previous check, the component sends an island notification (spec NTF): the repository as note, the item's number and title as text, and what made it new as title.
- Several items becoming new at the same check: the most recent one is shown, followed by "and N more".
- The first check after launch, after enabling the component or after adding an account does not notify.
- Clicking a notification opens its item on GitHub in the default browser, with the same effect on "new" as clicking it in the GitHub tab.
- A "Notify" option, under the component in the settings panel, turns its notifications on or off; on by default; its state persists across restarts.

### Settings

Under the component, while it is checked, besides its accounts and the "Notify" option:

- **Watched repositories**: a text field where the user types a repository (`owner/name`, or its GitHub address) and an **Add** button; the watched repositories are listed below it, each with a **Remove** button. A repository that does not exist, or that no signed-in account can read, is refused with a message saying so.
- The list persists across restarts, including while the component is disabled.
- A watched repository is checked with the first signed-in account that can read it.

### Errors

- An account that needs a sign-in (access withdrawn by the user on GitHub, sign-in expired): the icon is dimmed; the counter sums the other accounts; at the top of the GitHub tab, a row "Sign in to see your GitHub activity" followed by the account. Clicking it starts "Add account" for it. The other accounts are not affected.
- A watched repository that can no longer be read (deleted, made private, access lost): it stays in the settings, marked as unreadable; the other items are not affected.
- Network unavailable, GitHub error or GitHub rate limit reached: the last known counter and tab stay shown, the icon dimmed; normal display resumes at the next successful check.
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Disabled

- A disabled GitHub component makes no network request, holds no item data and runs no timer (CMP AC10).
- Disabling the component deletes the kept sign-in of every account and which issues were opened from Notch: enabling it again starts "Add account", as the first time. The watched repositories are kept.

## Acceptance criteria

- **AC1** — Given a computer where Notch has never run, when the user checks "GitHub", types the code shown on GitHub's page and accepts, then the account is listed and the component shows, with no other step (no token created, nothing configured on GitHub).
- **AC2** — Given an account was signed in, when the application restarts, then no page opens and the items show.
- **AC3** — Given an account is signed in, when the user adds it again, then it is listed once.
- **AC4** — Given one account is signed in, when it is removed, then "GitHub" stays checked and the GitHub tab shows "Sign in to see your GitHub activity"; when it is clicked, then "Add account" starts.
- **AC5** — Given a watched repository, when someone opens an issue in it, then within 60 seconds it is a new item; when someone comments on that issue, and it is neither mine nor a review request, then nothing changes.
- **AC6** — Given an issue I opened or am assigned to, when someone else comments on it, then within 60 seconds it is a new item; when I comment on it myself, then it is no longer new and does not become new.
- **AC7** — Given a pull request, when my review is requested on it, directly or through my team, then within 60 seconds it is a new item, "review requested".
- **AC8** — Given a pull request I opened, when someone else reviews it or comments on it, then within 60 seconds it is a new item.
- **AC9** — Given a pull request whose review is requested from me, when I open it from Notch or read it on GitHub without reviewing, commenting or pushing, then it stays new; when I submit a review, then at the next check it is no longer new.
- **AC10** — Given an issue that matches "Mine" and a watched repository, then it is listed and counted once.
- **AC11** — Given a new item, when it is closed or merged, then at the next check it leaves the GitHub tab and the counter.
- **AC12** — Given issues and pull requests that exist when an account is added, then none of them is new and no notification is shown.
- **AC13** — Given 3 new items, then the collapsed island shows the GitHub icon and `3` on the right, the clock stays centered, and the GitHub tab header shows `3`; given none, then nothing is shown for GitHub in the collapsed island.
- **AC14** — Given 120 new items, then the counter shows `99+`.
- **AC15** — Given the expanded island, when the GitHub tab is clicked, then the island widens and shows the three columns, each with its name and its number of new items; an item whose review is requested from me and that I opened is in "Review requested" only; in a column, the new items come first, highlighted, with what made them new; a column with 13 items shows 10 of them followed by "3 more".
- **AC16** — Given the GitHub tab, when a new item with new comments is clicked, then it opens on GitHub in the default browser, on its latest new comment.
- **AC17** — Given notifications are on, when an item becomes new, then at the next check the island shows a notification (NTF AC1) with what made it new, the repository, its number and title; when it is clicked, then the item opens on GitHub.
- **AC18** — Given 2 items become new at the same check, then the notification shows the most recent one and "and 1 more".
- **AC19** — Given new items exist when the application starts, then no notification is shown for them.
- **AC20** — Given "Notify" is unchecked, when an item becomes new, then the counter and the GitHub tab update but the island does not expand; the option state survives a restart.
- **AC21** — Given the settings panel, when the user adds `owner/name` or `https://github.com/owner/name` of a readable repository, then it is listed; when they add one that does not exist or that no account can read, then the panel says so and it is not listed; the list survives a restart.
- **AC22** — Given two accounts, then the GitHub tab holds the items of both, each with its account, and the counter sums both.
- **AC23** — Given two accounts, one of which loses Notch's access, then within 60 seconds the GitHub tab shows at its top "Sign in to see your GitHub activity" with that account, the icon is dimmed and the counter sums the other account; when the row is clicked, then "Add account" starts for it.
- **AC24** — Given the network is cut, then the last counter and GitHub tab stay shown with a dimmed icon; when the network comes back, then they are up to date within 60 seconds, without waiting for the next periodic check.
- **AC25** — Given the component is enabled and the island at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget.
- **AC26** — Given the component is disabled, then no network connection is opened for GitHub and CMP AC10 holds.
- **AC27** — Given the component was enabled and signed in to two accounts, when it is disabled then enabled again, then "Add account" starts, no account is listed until the user signs in, and the watched repositories are still listed.
- **AC28** — Given any use of the component, then nothing changes on GitHub: no comment, no reaction, no label, no notification marked as read.
- **AC29** — Given a new issue of a watched repository that is neither mine nor a review request, when I open it from Notch, then it is no longer new, and after a restart it is still not new.
- **AC30** — Given GitHub and GitHub issues enabled with one signed-in account, when the account is removed under GitHub, then it leaves GitHub issues too; when GitHub issues is disabled then enabled again, then the account is still signed in under GitHub and no sign-in is asked.

## Impact on principles

- **P2 exception**: "React to system events rather than polling". GitHub tells an application of changes only through webhooks, which call a public web address that a desktop application does not have. Items are checked every 60 seconds, as GitLab's merge requests are (spec GLB). At-rest CPU is measured as P2 defines it for a component with an approved periodic check (AC25).
- **P6**: holds. Notch relies on a registration with GitHub made once by its author (`docs/maintainer/`). Typing the short code on GitHub's page is part of GitHub's own sign-in.
- **P1**: the sign-in page opens in the default browser; Notch has no web engine.
- Memory share (P2): private memory < 4 MB, private working set < 4 MB.

## Impact on existing specs

- **CMP**: AC9 also lists GitHub among the components disabled on first launch. GitHub lists its accounts in the panel (AC17 to AC19). Its "Add account" shows a code with a Copy button while the browser sign-in is pending. A component's options may be an editable list of entries (watched repositories), besides checkboxes and text fields.
- **SKL**: GitHub is the second component to add a tab, after GitLab (SKL "Tabs"). The measurement's fixed data set also holds a GitHub account, so that the budgets are measured with GitHub enabled; its memory share is added to the budget of SKL AC61 and AC62 when GitHub is enabled.
- **NTF**: none; GitHub sends NTF notifications as the other components do.
- **REL**: continuous integration also provides Notch's GitHub application identifier to the release build, so that the released Notch can sign in to GitHub.
