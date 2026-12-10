# GML — Gmail component

Depends on: CMP (components and settings panel), CLK (clock), MBX (mailbox display)

## Goal

Show the unread mail of the user's Gmail accounts, one or several, in the island, with the mailbox display of spec MBX: an unread counter in the collapsed island, the latest unread messages in the expanded island with a direct link to each one in Gmail on the web, and an island notification when a new message arrives.

## Expected behavior

### Component

- "Gmail" is a component of its own in the settings panel, independent of the Outlook 365 components: any of them can be enabled without the others.
- Disabled on first launch, like Outlook 365: enabling it signs in (CMP AC9).

### Account and access

- Each account is a Google account: a personal Gmail account or a Google Workspace account.
- Access is read-only on the user's own mailboxes.
- **The user configures nothing**: no step in a Google console, no file to edit, no key to copy. Checking "Gmail" in the settings panel is enough.
- The first time the component is enabled, Notch opens Google's sign-in and consent page in the default browser. The user picks the account there. Once the user has accepted, the page says the user can close it and go back to Notch. Afterwards, access is silent, including after a restart.
- Several accounts can be signed in at the same time, with no limit on their number. They are listed in the settings panel, where the user adds and removes them (CMP AC17 to AC19); "Add account" opens Google's sign-in page, where the user picks the account.
- Adding an account that is already signed in does not list it twice: its new sign-in replaces the previous one.
- Removing the last account leaves the component enabled, with no account: the expanded island shows the sign-in text, and clicking it opens Google's sign-in page.
- Notch is registered with Google once by its author, as an application usable by any Google account. Its application identifier is part of Notch.
- Notch stores no password.
- Message data (sender, subject, time, link) is kept in memory only, for the displayed messages.
- A Google Workspace organization may block applications it has not approved. Google's page then says so; once an administrator has approved Notch, the user's sign-in works. With no account signed in, the island then shows the approval text; with accounts already signed in, a blocked sign-in changes nothing for them and adds no row.

### Checking the mailbox

- While the component is enabled, the Inbox of every account is checked **every 60 seconds**.
- An immediate check also happens when the component is enabled, when the computer resumes from sleep and when the network comes back.
- Changes made elsewhere (message read in Gmail, deleted, archived) appear at the next check.
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Display

The counter, the list, the new mail notification, the "Notify on new mail" option and the error states are the mailbox display of spec MBX, including its "Several accounts" section, with:

- icon: a mail icon that tells Gmail apart from Outlook 365 at a glance;
- empty list: "No unread Gmail";
- sign-in needed, refused or withdrawn by the user in their Google account: "Sign in to see your Gmail";
- application blocked by the user's Google Workspace organization: "Your organization requires an administrator to approve Notch";
- signing in again opens Google's sign-in page;
- a message opens in Gmail on the web, in its own account; Gmail marks it as read when it opens.

### Disabled

- A disabled Gmail component makes no network request, holds no message data and runs no timer (CMP AC10).
- Disabling the component deletes the kept sign-in of every account: enabling it again opens Google's sign-in page, as the first time.

## Acceptance criteria

- **AC1** — Given the component is enabled for the first time, then Google's sign-in and consent page opens once in the default browser; given it was accepted, when the application restarts, then no page opens.
- **AC2** — Given a computer where Notch has never run, when the user checks "Gmail" and accepts on Google's page, then the unread counter appears, with no other step (no Google console action, no file edited).
- **AC3** — Given a personal Gmail account and a Google Workspace account, then each one works.
- **AC4** — Given no account signed in and a Google Workspace organization that blocks Notch, when the user signs in, then the expanded island shows the approval message; given an administrator approved Notch, when the user clicks it, then the counter appears.
- **AC5** — Given only "Gmail" is enabled, then it works without the Outlook 365 components, and the reverse holds.
- **AC6** — Given 3 unread messages in the Inbox, then the collapsed island shows the Gmail icon and `3`, and the expanded island lists them as spec MBX defines it.
- **AC7** — Given the expanded list, when a row is clicked, then that message opens in Gmail on the web in the default browser, in its own account.
- **AC8** — Given a message is read in Gmail on the web, then the counter and the list reflect it within 60 seconds.
- **AC9** — Given notifications are on, when a new message arrives, then the island shows its notification within 60 seconds.
- **AC10** — Given the user withdraws Notch's access in their Google account, then within 60 seconds the expanded island shows "Sign in to see your Gmail"; when the user clicks it and accepts again, then the counter comes back.
- **AC11** — Given the network is cut, then the last counter and list stay shown with a dimmed icon; when the network comes back, then they are up to date within 60 seconds, without waiting for the next periodic check.
- **AC12** — Given the computer resumes from sleep, then the counter is up to date within 10 seconds of the network being available.
- **AC13** — Given Gmail and Outlook 365 are both enabled, then their counters, lists and notifications have the same layout; only the icon and the texts differ (MBX AC12).
- **AC14** — Given the component is enabled and the island at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget.
- **AC15** — Given the component is disabled, then no network connection is opened for Gmail and CMP AC10 holds.
- **AC16** — Given the component was enabled and signed in to two accounts, when it is disabled then enabled again, then Google's sign-in page opens again and no account is listed until the user signs in.
- **AC17** — Given one account is signed in, when the user clicks "Add account" and picks another account on Google's page, then both accounts are listed in the settings panel and the island shows the mail of both (MBX AC16, AC17).
- **AC18** — Given two accounts, when one is removed in the settings panel, then the island shows only the other one's mail; when the application restarts, then the removed account is still signed out.
- **AC19** — Given an account is signed in, when the user adds it again, then it is listed once.
- **AC20** — Given one account is signed in, when it is removed, then "Gmail" stays checked and the expanded island shows "Sign in to see your Gmail"; when it is clicked, then Google's sign-in page opens.
- **AC21** — Given two accounts, one of which loses Notch's access in its Google account, then within 60 seconds the expanded island shows "Sign in to see your Gmail" with that account's address, and the other account's mail stays shown (MBX AC21).

## Impact on principles

- **P2 exception**: "React to system events rather than polling". Gmail push notifications go through a Cloud Pub/Sub topic; for installed applications, Google recommends checking the mailbox periodically instead (<https://developers.google.com/workspace/gmail/api/guides/push>). The mailbox is checked every 60 seconds, as in OTK. Each check is a small request: the unread counter and the latest unread messages.
- At-rest CPU is measured as P2 defines it for a component with an approved periodic check.
- Memory share (P2): private memory < 3 MB, private working set < 3 MB.
- **P6**: reading mail is a "restricted" Gmail access (<https://developers.google.com/workspace/gmail/api/auth/scopes>). Until Google has verified an application for it, Google shows an "unverified app" warning, caps its number of users and makes its sign-in expire after 7 days (<https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification>, <https://developers.google.com/identity/protocols/oauth2>). P6 holds once the author of Notch has had Notch verified by Google, a step of its registration (`docs/maintainer/`) that this spec does not cover. Until then, the component works only for the test users the author declared to Google.
- **P1**: Google forbids its sign-in page inside an application's own web view (<https://developers.google.com/identity/protocols/oauth2/policies>); it opens in the default browser, Notch has no web engine.

## Impact on existing specs

- **CMP**: AC9 also lists Gmail among the components disabled on first launch; the settings panel lists the accounts of a component that signs in to several (CMP AC17 to AC19).
- **REL**: continuous integration also decrypts Notch's Google application identifier before building, so that the released Notch can sign in to Gmail.
- **MBX**: a second mail component uses its display; with Outlook 365, the collapsed island shows two counters (known overlap with the clock: issue #27). The display of a component signed in to several accounts is added to MBX (section "Several accounts", MBX AC16 to AC21).
