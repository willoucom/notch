# Email

The email domain displays the latest unread emails of the mailboxes of the user, the number of their unread emails, and a notification of the new emails. It relies on the [application](../structural/app.md), on the [island](../structural/island.md), on the [panel](../structural/panel.md), on the [options](../structural/options.md) and on the [design system](../../design-system/README.md).

## Use cases

- The user sees their latest unread emails, all mailboxes together.
- The user sees how many unread emails they have, all mailboxes together.
- The user is notified of the new emails.
- The user opens an email in the webmail of its data source.
- The user adds and removes mailboxes.

## Data sources

| Data source | Data provided, in the terms of the domain |
| --- | --- |
| Gmail | The sign-ins, the emails and the unread counts of the mailboxes of Google accounts |
| Outlook | The sign-ins, the emails and the unread counts of the mailboxes of Microsoft accounts, personal, work or school |

## Feature: Mailbox

### Definition

A mailbox is an account of a data source, identified by this data source and by its address, that the user has added to the application. The feature covers its sign-in, from its addition to its removal.

### Life cycle

- **C1.** While none, when its data source provides an accepted sign-in for its address, the mailbox shall be Connected. Verification: T1, L9.
- **C2.** While none, when the application starts and a kept sign-in of its data source exists for its address, the mailbox shall be Connected. Verification: T2.
- **C3.** While Connected, when its data source provides a refusal of its kept sign-in, the mailbox shall be Disconnected. Verification: T3.
- **C4.** While Disconnected, when its data source provides an accepted sign-in for its address, the mailbox shall be Connected. Verification: T4.
- **C5.** While Connected, when the user clicks the button that removes the mailbox, the mailbox shall be none. Verification: T5, L10.
- **C6.** While Disconnected, when the user clicks the button that removes the mailbox, the mailbox shall be none. Verification: T6.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Accepted sign-in | The data source, when the user accepts on its sign-in screen | The address of the account, and what gives access to its emails |
| Declined sign-in | The data source, when the user declines on its sign-in screen, or closes the sign-in window of Windows | None |
| Refusal of a kept sign-in | The data source, during a check, when the kept sign-in has expired or is revoked | The address of the mailbox |
| Kept sign-ins | The Credential Manager of Windows, when the application starts | One per mailbox, with the date and the time of the addition of the mailbox, or none |

#### Rules

The sign-in screen of Gmail is its sign-in page, opened in the default browser. The sign-in screen of Outlook is the sign-in window of Windows.

- **F1.** When the user clicks the button that adds an account of a data source, the email domain shall open the sign-in screen of this data source. Verification: T7, T46.
- **F2.** When the data source provides an accepted sign-in, the email domain shall keep it in place of the kept sign-in of the same data source and of the same address, without changing the date and the time of the addition of a mailbox that is not none. Verification: T1, T4, L1, L9.
- **F3.** If the data source provides a declined sign-in, then the email domain shall change neither the mailboxes nor the kept sign-ins. Verification: T8.
- **F4.** When a mailbox becomes none, the email domain shall delete its kept sign-in. Verification: T5, T6, L10.
- **F5.** The email domain shall ask the user, on the sign-in screen, for no other access to their emails than reading them without their body and without their attachments. Verification: Review.
- **F6.** When the user has accepted or declined on the sign-in page of Gmail, the email domain shall display in the browser a page with the text `You can close this page and go back to Notch.` Verification: Review.
- **F7.** The email domain shall order the mailboxes by the date and the time of their addition, from the oldest to the most recent. Verification: T2, L1.
- **F8.** The email domain shall give each mailbox an item color of the design system by its place in the order of the mailboxes: Blue, Red, Green, Yellow, Violet, then Blue again and so on. Verification: T9, L2.

### Display

- **A1.** The email domain shall add to the options one group box of the design system, `Email`, which contains, in this order: for each mailbox, in their order, one button, with the text `Remove` followed by a space, the address of the mailbox, a space and the name of its data source in parentheses; one button, with the text `Add a Gmail account`, which adds an account of Gmail; one button, with the text `Add an Outlook account`, which adds an account of Outlook. Verification: T2, T10.
- **A2.** While a mailbox is Disconnected, the email domain shall display in the tab `Email`, above the emails, one email item of the design system, with the subject `Sign in again to see the emails`, without date and without sender, with the address of the mailbox as mailbox and with the color of the mailbox. Verification: T3.
- **A3.** The email domain shall display the email items of the Disconnected mailboxes in the order of the mailboxes. Verification: T11.
- **A4.** When the user clicks the email item of a Disconnected mailbox, the email domain shall open the sign-in screen of its data source, for the address of this mailbox. Verification: T12, T47.

### Tests

The test bench sets the data received, and stands in for the data sources, for the kept sign-ins, for the default browser and for the sign-in window of Windows. The options and the tab `Email` are observed in the panel, displayed with the corresponding tab selected. A mailbox is given by its address; its data source is Gmail, unless stated otherwise. The data source of a mailbox provides what the tests say of this mailbox. In the fixed data, the mailboxes and the kept sign-ins are in the order of the addition of the mailboxes, every kept sign-in is accepted by its data source, and the mailboxes have no email, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F2 | Application started; no mailbox | The data source provides an accepted sign-in for `ada@example.com` | `ada@example.com` is Connected; its kept sign-in is the provided one |
| T2 | C2, F7, A1 | Kept sign-ins of `bob@example.com`, whose data source is Outlook, and `ada@example.com` | Start the application | Both mailboxes are Connected; the group box `Email` contains the buttons `Remove bob@example.com (Outlook)`, `Remove ada@example.com (Gmail)`, `Add a Gmail account`, `Add an Outlook account`, in this order |
| T3 | C3, A2, A5 | Application started; `ada@example.com` Connected | The data source provides a refusal of the kept sign-in of `ada@example.com` | `ada@example.com` is Disconnected; the tab `Email` contains one email item, with the subject `Sign in again to see the emails`, without date, without sender, with the mailbox `ada@example.com`, in Blue |
| T4 | C4, F2 | Application started; `ada@example.com` Disconnected | The data source provides an accepted sign-in for `ada@example.com` | `ada@example.com` is Connected; its kept sign-in is the provided one; the tab `Email` contains no email item |
| T5 | C5, F4 | Application started; `ada@example.com` Connected | The user clicks `Remove ada@example.com (Gmail)` | The mailbox is none; its kept sign-in no longer exists; the group box `Email` contains only the buttons `Add a Gmail account` and `Add an Outlook account` |
| T6 | C6, F4, A5 | Application started; `ada@example.com` Disconnected | The user clicks `Remove ada@example.com (Gmail)` | The mailbox is none; its kept sign-in no longer exists; the panel has no tab `Email` |
| T7 | F1 | Application started; no mailbox | The user clicks `Add a Gmail account` | The sign-in page of Gmail is opened in the default browser |
| T8 | F3 | Application started; `ada@example.com` Connected; sign-in page opened by `Add a Gmail account` | Gmail provides a declined sign-in | `ada@example.com` is the only mailbox, Connected; its kept sign-in has not changed |
| T9 | F8 | Application started; `ada@example.com` and `bob@example.com` Connected | The data source provides a refusal of the kept sign-in of `bob@example.com` | The email item of `bob@example.com` is in Red |
| T10 | A1, A5 | No kept sign-in | Start the application | The options contain the group box `Email`, with only the buttons `Add a Gmail account` and `Add an Outlook account`, in this order; the panel has no tab `Email` |
| T11 | A3 | Application started; `ada@example.com` and `bob@example.com` Connected | The data source provides a refusal of the kept sign-in of `bob@example.com`, then of the one of `ada@example.com` | The tab `Email` contains the email item of `ada@example.com`, then the one of `bob@example.com` |
| T12 | A4 | Application started; `ada@example.com` Disconnected | The user clicks the email item of `ada@example.com` | The sign-in page of Gmail, for the address `ada@example.com`, is opened in the default browser |
| T46 | F1 | Application started; no mailbox | The user clicks `Add an Outlook account` | The sign-in window of Windows is opened for Outlook |
| T47 | A4 | Application started; `ada@example.com`, whose data source is Outlook, Disconnected | The user clicks the email item of `ada@example.com` | The sign-in window of Windows is opened for Outlook, for the address `ada@example.com` |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F2, F7 | Application started; `ada@example.com` and `bob@example.com` Connected | The data source provides another accepted sign-in for `ada@example.com` | The mailboxes are `ada@example.com`, then `bob@example.com`, both Connected; the only kept sign-in of `ada@example.com` is the last one provided |
| L2 | F8 | Application started; `a@example.com`, `b@example.com`, `c@example.com`, `d@example.com`, `e@example.com` and `f@example.com` Connected | The data source provides a refusal of the kept sign-in of `f@example.com` | The email item of `f@example.com` is in Blue |
| L9 | C1, F2 | Application started; `ada@example.com` Connected | Outlook provides an accepted sign-in for `ada@example.com` | There are two mailboxes `ada@example.com`, in this order: the one of Gmail, then the one of Outlook, both Connected; the kept sign-in of the one of Gmail has not changed; the kept sign-in of the one of Outlook is the provided one |
| L10 | C5, F4 | Application started; two mailboxes `ada@example.com` Connected, in this order: the one of Gmail, then the one of Outlook | The user clicks `Remove ada@example.com (Gmail)` | The mailbox of Gmail is none and its kept sign-in no longer exists; the mailbox of Outlook is Connected and its kept sign-in has not changed |

## Feature: Email

### Definition

An email is an unread message of the inbox of a mailbox. The feature covers the check of the mailboxes and the display of the latest emails.

### Life cycle

The known emails are the ones that the last successful check of each Connected mailbox, since it became Connected, provided. The latest emails are the five most recent known emails, all mailboxes together.

- **C7.** While none, when the email becomes one of the latest emails, the email shall be Displayed. Verification: T13, T14, T22.
- **C8.** While Displayed, when the email is no longer one of the latest emails, the email shall be none. Verification: T14, T15, T16, L3.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Emails of a mailbox | The data source, at each check | The five most recent unread messages of the inbox, or fewer when it has fewer |
| Subject | The email | A text |
| Name of the sender | The email | A text, or none |
| Address of the sender | The email | An address |
| Reception time | The email | A date and a time |
| Link | The email | The URL that opens the email in the webmail of the data source. From Gmail, it opens the email in the account of its mailbox |
| Local time | The clock of Windows, in the time zone of Windows | A date and a time, to the second |
| Short time format, short date format | The regional settings of Windows | Any format that Windows accepts |
| End of sleep | Windows | None |
| Return of the network | Windows, when the computer gets access to the Internet back | None |

#### Rules

A check asks the data source of every Connected mailbox for the emails and the unread count of this mailbox. The check of a mailbox succeeds when its data source provides both; otherwise it fails.

- **F9.** When the application starts, the email domain shall run a check. Verification: T13.
- **F10.** When 15 seconds have passed since the last check, the email domain shall run a check. Verification: T14.
- **F11.** When a mailbox becomes Connected, the email domain shall run a check. Verification: T17.
- **F12.** When the computer resumes from sleep, the email domain shall run a check. Verification: T18.
- **F13.** When the network returns, the email domain shall run a check. Verification: T19.
- **F14.** If the check of a mailbox fails without a refusal of its kept sign-in, then the email domain shall keep the known emails of this mailbox, without displaying any message. Verification: T20.
- **F15.** The email domain shall keep the emails in memory only. Verification: Review.

### Display

- **A5.** While at least one mailbox is Connected or Disconnected, the email domain shall add to the panel one tab, with the title `Email` and the icon `assets/email.svg`, at the root of the repository. Verification: T3, T6, T10, T13.
- **A6.** While an email is Displayed, the email domain shall display it in the tab `Email` as an email item of the design system, with its subject, its date, the name of its sender, the address of its mailbox and the color of its mailbox. Verification: T13.
- **A7.** The email domain shall display the emails from the most recent to the oldest. Verification: T13, T14.
- **A8.** While the reception time of an email is on the current day of the local time, the email domain shall display as its date its reception time, in the time zone of Windows and in the short time format of Windows, without its seconds. Verification: T13.
- **A9.** While the reception time of an email is not on the current day of the local time, the email domain shall display as its date the day of its reception time, in the time zone of Windows and in the short date format of Windows. Verification: T13.
- **A10.** If an email has no name of the sender, then the email domain shall display the address of the sender in its place. Verification: T13, T24.
- **A11.** When the user clicks the email item of an email, the email domain shall open its link in the default browser. Verification: T21.

### Tests

The tests of this feature follow the rules of the tests of the feature Mailbox. The local time is 2 March 2026 10:00:00, the short time format `HH:mm`, the short date format `dd/MM/yyyy`. The emails of the fixed data are:

| Email | Mailbox | Subject | Sender | Reception time, in the time zone of Windows | Link |
| --- | --- | --- | --- | --- | --- |
| E1 | `ada@example.com` | `Lunch` | `Marie Dupont`, `marie@example.com` | 2 March 2026 09:05:30 | `https://example.com/1` |
| E2 | `bob@example.com` | `Invoice` | no name, `billing@example.com` | 2 March 2026 08:30:00 | `https://example.com/2` |
| E3 | `ada@example.com` | `Minutes` | `Paul Martin`, `paul@example.com` | 1 March 2026 18:00:00 | `https://example.com/3` |
| E4 | `ada@example.com` | `Report` | `Paul Martin`, `paul@example.com` | 28 February 2026 12:00:00 | `https://example.com/4` |
| E5 | `ada@example.com` | `Planning` | `Paul Martin`, `paul@example.com` | 27 February 2026 12:00:00 | `https://example.com/5` |
| E6 | `ada@example.com` | `Reminder` | `Tennis club`, `club@example.com` | 26 February 2026 12:00:00 | `https://example.com/6` |

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T13 | C7, F9, A5, A6, A7, A8, A9, A10 | Kept sign-ins of `ada@example.com` and `bob@example.com`; emails E1, E2, E3 | Start the application | The panel has a tab with the title `Email` and an icon; it contains three email items, in this order: `Lunch`, `09:05`, `Marie Dupont`, `ada@example.com`, in Blue; `Invoice`, `08:30`, `billing@example.com`, `bob@example.com`, in Red; `Minutes`, `01/03/2026`, `Paul Martin`, `ada@example.com`, in Blue |
| T14 | C7, C8, F10, A7 | Application started; `ada@example.com` and `bob@example.com` Connected; E2, E3, E4, E5 and E6 Displayed; E1 arrived in the mailbox since the last check | 15 seconds pass since the last check | The tab `Email` contains E1, E2, E3, E4, E5, in this order |
| T15 | C8 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The user clicks `Remove ada@example.com (Gmail)` | The tab `Email` contains only E2 |
| T16 | C8 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The data source provides a refusal of the kept sign-in of `ada@example.com` | The tab `Email` contains the email item of the Disconnected mailbox `ada@example.com`, then E2 |
| T17 | F11 | Application started; no mailbox; email E1 | The data source provides an accepted sign-in for `ada@example.com` | The tab `Email` contains E1 |
| T18 | F12 | Application started; `ada@example.com` Connected; no email Displayed; E1 arrived in the mailbox since the last check | The computer resumes from sleep | The tab `Email` contains E1 |
| T19 | F13 | Application started; `ada@example.com` Connected; no email Displayed; E1 arrived in the mailbox since the last check | The network returns | The tab `Email` contains E1 |
| T20 | F14 | Application started; `ada@example.com` Connected; E1 Displayed; the data source does not answer | 15 seconds pass since the last check | `ada@example.com` is Connected; the tab `Email` contains only E1 |
| T21 | A11 | Application started; `ada@example.com` Connected; E1 Displayed | The user clicks the email item of E1 | `https://example.com/1` is opened in the default browser |
| T22 | C7 | Application started; `ada@example.com` Disconnected; E1 provided by the last successful check, before the refusal; the data source does not answer the checks | The data source provides an accepted sign-in for `ada@example.com` | `ada@example.com` is Connected; the tab `Email` contains no email item |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L3 | C8 | Application started; `ada@example.com` Connected; E1 Displayed; E1 read in the webmail since the last check, no other email | 15 seconds pass since the last check | The tab `Email` contains no email item |

## Feature: Notification

### Definition

The notification announces to the user a new email of a Connected mailbox. The feature covers the choice of the announced email and the display of the notification.

### Life cycle

An email that a successful check of a mailbox provides is new when it was not one of the known emails just before the result of the check.

The states are:

- **C9.** While none, when a check of a mailbox provides at least one new email, the notification shall be Displayed. Verification: T23, T30, L4, L5, L6, L7.
- **C10.** While Displayed, when the closing that the design system describes ends, the notification shall be none. Verification: T25.

### Function

#### Data received

The data received are the ones of the feature Email.

#### Rules

The announced email is the email that the notification displays.

- **F16.** When the notification becomes Displayed, the email domain shall take as announced email the most recent of the new emails that the check of the mailbox provides. Verification: T23, T27.
- **F17.** While the notification is Displayed, when a check of a mailbox provides at least one new email more recent than the announced email, the email domain shall take the most recent of them as announced email. Verification: T28.
- **F18.** While the notification is Displayed, when a check of a mailbox provides no new email more recent than the announced email, the email domain shall keep the announced email. Verification: T29.
- **F19.** The notification shall stay in front of the windows of the other applications. Verification: T32.
- **F20.** The notification shall not appear in the taskbar. Verification: Review.
- **F21.** The notification shall not appear in the list of windows of Alt+Tab. Verification: Review.

### Display

- **A12.** While Displayed, the notification shall be the notification of the design system, with the name of the sender of the announced email as title and its subject as message. Verification: T23, T28.
- **A13.** When the user runs the action of the notification, the email domain shall open the link of the announced email in the default browser. Verification: T26.
- **A14.** The notification shall be in the theme in which the options display the island and the panel. Verification: T31.

### Tests

The tests of this feature follow the rules of the tests of the feature Email, and use its emails. Unless stated otherwise, the application is started, `ada@example.com` and `bob@example.com` are Connected, the last check of each of them succeeded, and there is no known email. The test bench also stands in for the order of the windows of Windows. The other emails of the fixed data are:

| Email | Mailbox | Subject | Sender | Reception time, in the time zone of Windows | Link |
| --- | --- | --- | --- | --- | --- |
| E7 | `ada@example.com` | `Contract` | `Paul Martin`, `paul@example.com` | 2 March 2026 09:59:20 | `https://example.com/7` |
| E8 | `ada@example.com` | `Meeting` | `Marie Dupont`, `marie@example.com` | 2 March 2026 09:59:30 | `https://example.com/8` |
| E9 | `bob@example.com` | `Delivery` | no name, `shop@example.com` | 2 March 2026 09:59:40 | `https://example.com/9` |
| E10 | `ada@example.com` | `Receipt` | `Tennis club`, `club@example.com` | 2 March 2026 09:59:00 | `https://example.com/10` |

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T23 | C9, F16, A12 | Notification none; E7 arrived in the mailbox since the last check | 15 seconds pass since the last check | The notification is Displayed, with the title `Paul Martin` and the message `Contract` |
| T24 | A10 | Notification none; E9 arrived in the mailbox since the last check | 15 seconds pass since the last check | The notification is Displayed, with the title `shop@example.com` and the message `Delivery` |
| T25 | C10 | Notification Displayed; announced email E7 | The user clicks the close button of the notification, and the closing ends | The notification is none; nothing is opened in the default browser |
| T26 | A13 | Notification Displayed; announced email E7 | The user clicks the notification, outside its close button | `https://example.com/7` is opened in the default browser |
| T27 | F16 | Notification none; E7 and E8 arrived in the mailbox since the last check | 15 seconds pass since the last check | The notification is Displayed, with the title `Marie Dupont` and the message `Meeting` |
| T28 | F17, A12 | Notification Displayed; announced email E7 | A check of `bob@example.com` provides E9 | The notification is Displayed, with the title `shop@example.com` and the message `Delivery` |
| T29 | F18 | Notification Displayed; announced email E9 | A check of `ada@example.com` provides E7 | The notification is Displayed, with the title `shop@example.com` and the message `Delivery` |
| T30 | C9 | Application not started; kept sign-ins of `ada@example.com` and `bob@example.com`; emails E1 and E2 | Start the application | The notification is Displayed, with the title `Marie Dupont` and the message `Lunch` |
| T31 | A14 | Chosen theme Black; notification none; E7 arrived in the mailbox since the last check | 15 seconds pass since the last check | The notification is Displayed, in the black theme |
| T32 | F19 | Notification Displayed; a topmost window `W` of another application, behind the notification | `W` comes to the foreground | The notification is in front of `W` |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L4 | C9 | Notification none; E3 set back to unread in the webmail since the last check | 15 seconds pass since the last check | The notification is Displayed, with the title `Paul Martin` and the message `Minutes` |
| L5 | C9 | Notification none; known email E10, still unread | 15 seconds pass since the last check | The notification is none |
| L6 | C9 | Notification none; known email E1; E1 read in the webmail since the last check; the next check of `ada@example.com` provides E3 | 15 seconds pass since the last check | The notification is Displayed, with the title `Paul Martin` and the message `Minutes`; the tab `Email` contains E3 |
| L7 | C9 | `ada@example.com` Disconnected; notification none; E7 arrived in the mailbox since the last check | The data source provides an accepted sign-in for `ada@example.com` | The notification is Displayed, with the title `Paul Martin` and the message `Contract`; the tab `Email` contains E7 |

## Feature: Counter

### Definition

The counter gives the number of unread emails of the Connected mailboxes, all mailboxes together. The feature covers the calculation of this number and its display in the island.

### Life cycle

The total is the sum of the unread counts of the Connected mailboxes. The unread count of each one is the one that its last successful check since it became Connected provided, or 0 without such a check.

- **C11.** While none, when the total becomes greater than 0, the counter shall be Displayed. Verification: T33, T39, L8.
- **C12.** While Displayed, when the total becomes 0, the counter shall be none. Verification: T35.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Unread count of a mailbox | The data source, at each check | The number of all the unread messages of the inbox, an integer equal to or greater than 0 |

### Display

- **A15.** While the counter is Displayed, the email domain shall add to the island one counter of the design system, with the icon `assets/email.svg`, at the root of the repository, and with the total as number. Verification: T33, T34, T36, T37, T38.

### Tests

The tests of this feature follow the rules of the tests of the feature Mailbox. They give the unread counts of the mailboxes, without their emails, and observe only the counter, in the island.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T33 | C11, A15 | Kept sign-ins of `ada@example.com` and `bob@example.com`; unread counts: 12 for `ada@example.com`, 7 for `bob@example.com` | Start the application | The counter is Displayed, with an icon and the number 19 |
| T34 | A15 | Application started; `ada@example.com` and `bob@example.com` Connected; unread counts provided by the last check: 3 for `ada@example.com`, 4 for `bob@example.com`; the unread count of `ada@example.com` is now 5 | 15 seconds pass since the last check | The counter is Displayed, with the number 9 |
| T35 | C12 | Application started; `ada@example.com` Connected; unread count provided by the last check: 1; the unread count is now 0 | 15 seconds pass since the last check | The counter is none |
| T36 | A15 | Application started; `ada@example.com` and `bob@example.com` Connected; unread counts provided by the last check: 3 for `ada@example.com`, 4 for `bob@example.com` | The data source provides a refusal of the kept sign-in of `ada@example.com` | The counter is Displayed, with the number 4 |
| T37 | A15 | Application started; `ada@example.com` and `bob@example.com` Connected; unread counts provided by the last check: 3 for `ada@example.com`, 4 for `bob@example.com` | The user clicks `Remove ada@example.com (Gmail)` | The counter is Displayed, with the number 4 |
| T38 | A15 | Application started; `ada@example.com` and `bob@example.com` Connected; unread counts provided by the last check: 3 for `ada@example.com`, 4 for `bob@example.com`; the data source does not answer for `ada@example.com`; the unread count of `bob@example.com` is now 6 | 15 seconds pass since the last check | The counter is Displayed, with the number 9 |
| T39 | C11 | Application started; `ada@example.com` Disconnected; unread count provided by the last successful check, before the refusal: 3; the data source does not answer the checks | The data source provides an accepted sign-in for `ada@example.com` | The counter is none |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L8 | C11 | Kept sign-in of `ada@example.com`; unread count: 0 | Start the application | The counter is none |

## Feature: Home block

### Definition

The home block is the summary of the tab `Email` in the tab `Home` of the panel. The feature covers its presence and its content.

### Life cycle

The number of mailboxes is the number of the mailboxes that are Connected or Disconnected.

- **C13.** While none, when the number of mailboxes becomes greater than 0, the home block shall be Displayed. Verification: T40, T41.
- **C14.** While Displayed, when the number of mailboxes becomes 0, the home block shall be none. Verification: T45.

### Display

- **A16.** While the home block is Displayed, the email domain shall add to the tab `Home` one home block of the design system, with the icon `assets/email.svg`, at the root of the repository, and with the title `Email`. Verification: T40.
- **A17.** While the tab `Email` contains at least one email item, the home block shall contain the first three email items of the tab `Email`, or all of them when there are fewer than three, in the same order, with the same texts and the same colors. Verification: T41, T42.
- **A18.** While the tab `Email` contains no email item, the home block shall display the empty text `No unread email`. Verification: T40.
- **A19.** When the user clicks an email item of the home block, the email domain shall do what a click on the same email item of the tab `Email` does. Verification: T43, T44.

### Tests

The tests of this feature follow the rules of the tests of the feature Email, and use its emails. The home block is observed in the panel, displayed with the tab `Home` selected.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T40 | C13, A16, A18 | Application started; no mailbox | The data source provides an accepted sign-in for `ada@example.com` | The tab `Home` contains one home block, with an icon, the title `Email` and the text `No unread email`, without email item |
| T41 | C13, A17 | Kept sign-ins of `ada@example.com` and `bob@example.com`; emails E1, E2, E3, E4 | Start the application | The home block contains three email items, in this order: `Lunch`, `09:05`, `Marie Dupont`, `ada@example.com`, in Blue; `Invoice`, `08:30`, `billing@example.com`, `bob@example.com`, in Red; `Minutes`, `01/03/2026`, `Paul Martin`, `ada@example.com`, in Blue |
| T42 | A17 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The data source provides a refusal of the kept sign-in of `ada@example.com` | The home block contains two email items: the one of the Disconnected mailbox `ada@example.com`, then E2 |
| T43 | A19 | Application started; `ada@example.com` Connected; E1 Displayed | The user clicks the email item of E1 in the home block | `https://example.com/1` is opened in the default browser |
| T44 | A19 | Application started; `ada@example.com` Disconnected | The user clicks the email item of `ada@example.com` in the home block | The sign-in page of Gmail, for the address `ada@example.com`, is opened in the default browser |
| T45 | C14 | Application started; `ada@example.com` Connected | The user clicks `Remove ada@example.com (Gmail)` | The tab `Home` contains no home block |
