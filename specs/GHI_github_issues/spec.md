# GHI — GitHub issues component

Depends on: CMP (components and settings panel), SKL (island skeleton, tabs), NTF (notifications), ISS (issues display), GHB (GitHub accounts)

## Goal

Show in the island the open GitHub issues that concern the user, apart from their pull requests: a counter of the issues waiting for the user in the collapsed island, and a "GitHub issues" tab in the expanded island, as the issues display (spec ISS) describes, with the accounts already signed in under GitHub.

## Expected behavior

### Component

- "GitHub issues" is a component of its own in the settings panel, just after "GitHub".
- Disabled on first launch, like the other components that read an online service (CMP AC9).
- It is a source of the issues display (spec ISS): its counter, tab, columns, notifications, issue settings and errors are those of spec ISS.

### Accounts

- GitHub issues has no account of its own: it reads the issues of every account signed in under the GitHub component (spec GHB, "Accounts and access"), and lists none in the settings panel.
- An account added under GitHub is read at once; an account removed under GitHub leaves the "GitHub issues" tab and counter at once.
- With no account signed in under GitHub, including while GitHub is disabled, the "GitHub issues" tab shows a row "Sign in to see your issues". Clicking it opens the settings panel and starts GitHub's "Add account"; while GitHub is disabled, it checks "GitHub" first, which starts "Add account" (spec GHB).
- An account that needs a sign-in shows the row of spec ISS, "Errors"; clicking it starts GitHub's "Add account", where the account signs in again.
- Notch only reads: it changes nothing on GitHub.
- Issue data is kept in memory only.

### Issues

- The issues of spec ISS are read for every account: the open issues the account's user opened, is assigned to, commented on or is mentioned in, on GitHub.com.
- An issue's project is its repository (`owner/name`), its owner shown as the group path; its reference is its number (`#123`); with several accounts, the account shown is the GitHub username.
- A mention is the user's GitHub username written after `@` in the issue's text or in one of its comments.

### Checking

- While the component is enabled, the issues of every account are checked **every 60 seconds**.
- An immediate check also happens when the component is enabled, when an account is added under GitHub, when the computer resumes from sleep and when the network comes back.
- Changes made on GitHub (new issue, comment, mention, assignment, close) appear at the next check.

### Collapsed island and tab

- The counter is the GitHub icon with the issue mark of spec ISS.
- The tab is named "GitHub issues".

### Disabled

- A disabled GitHub issues component makes no network request, holds no issue data and runs no timer (CMP AC10). The accounts stay signed in under GitHub.

## Acceptance criteria

- **AC1** — Given a computer where Notch has never run, then "GitHub issues" is listed just after "GitHub" in the settings panel, unchecked.
- **AC2** — Given an account signed in under GitHub, when "GitHub issues" is checked, then no sign-in is asked, and the "GitHub issues" tab shows that account's issues as spec ISS describes, each with its repository as project and its number as `#123`.
- **AC3** — Given "GitHub issues" enabled, when an account is added under GitHub, then its issues show within 60 seconds; when it is removed, then its issues leave the tab and the counter at once.
- **AC4** — Given "GitHub issues" enabled, when "GitHub" is disabled, then the "GitHub issues" tab shows "Sign in to see your issues"; when the row is clicked, then the settings panel opens with "GitHub" checked and its "Add account" started.
- **AC5** — Given an issue of someone else, when they mention me with `@` followed by my GitHub username in a comment, then within 60 seconds the issue is in "Reply expected".
- **AC6** — Given the component is enabled with GitHub and the island at rest, then `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120` meets every P2 budget with the memory shares of GHB and GHI.
- **AC7** — Given the component is disabled, then no network connection is opened for GitHub issues, the accounts stay listed under GitHub, and CMP AC10 holds.
- **AC8** — Given any use of the component, then nothing changes on GitHub: no comment, no reaction, no label, no notification marked as read.

## Impact on principles

- **P2 exception**: "React to system events rather than polling", for the reason given in spec GHB: issues are checked every 60 seconds. At-rest CPU is measured as P2 defines it for a component with an approved periodic check (AC6).
- **P6**: holds; the accounts are those of spec GHB.
- Memory share (P2): private memory < 5 MB, private working set < 3 MB.

## Impact on existing specs

- **GHB**: the accounts signed in under GitHub also serve GitHub issues; removing one, or disabling GitHub, removes it from GitHub issues too. GitHub issues also stay in the "GitHub" tab, its counter and its notifications: what GitHub shows is unchanged.
- **CMP**: AC9 also lists GitHub issues among the components disabled on first launch.
- **SKL**: the measurement's fixed data set also holds GitHub issues, enough for `99+` on the counter and an "N more" row at the bottom of every column of the "GitHub issues" tab; GHI's memory share is added to the budget of SKL AC61 and AC62 when GitHub issues is enabled.
- **ISS**: GitHub issues is its first source.
