# Code review

The code review domain displays the open pull requests that the user has written, and the ones of other people on which the user acts, sorted by what they wait for. It relies on the [application](../structural/app.md), on the [panel](../structural/panel.md), on the [options](../structural/options.md) and on the [design system](../../design-system/README.md).

## Use cases

- The user sees what each of their pull requests waits for.
- The user sees which pull requests of other people wait for their review.
- The user opens a pull request on the site of its data source.
- The user adds and removes accounts.

## Data sources

| Data source | Data provided, in the terms of the domain |
| --- | --- |
| GitHub | The sign-ins and the pull requests of the accounts of GitHub.com |
| GitLab | The sign-ins and the merge requests, which are the pull requests of the domain, of the accounts of GitLab.com and of the self-managed instances of GitLab |

## Feature: Account

### Definition

An account is an account of a data source, identified by this data source and by its address, that the user has added to the code review domain. The feature covers its sign-in, from its addition to its removal.

### Life cycle

- **C1.** While none, when its data source provides an accepted sign-in for its address, the account shall be Connected. Verification: T1.
- **C2.** While none, when the application starts and a kept sign-in of its data source exists for its address, the account shall be Connected. Verification: T2.
- **C3.** While Connected, when its data source provides a refusal of its kept sign-in, the account shall be Disconnected. Verification: T3.
- **C4.** While Disconnected, when its data source provides an accepted sign-in for its address, the account shall be Connected. Verification: T4.
- **C5.** While Connected, when the user clicks the button that removes the account, the account shall be none. Verification: T5.
- **C6.** While Disconnected, when the user clicks the button that removes the account, the account shall be none. Verification: T6.
- **C14.** While none, when its data source provides an accepted token for its address, the account shall be Connected. Verification: T39.
- **C15.** While Disconnected, when its data source provides an accepted token for its address, the account shall be Connected. Verification: T40.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Accepted sign-in | The data source, when the user accepts on its sign-in page, with the Pending sign-in code | The address of the account, and what gives access to its pull requests |
| Declined sign-in | The data source, when the user declines on its sign-in page, with the Pending sign-in code | None |
| Refusal of a kept sign-in | The data source, during a check, when the kept sign-in has expired or is revoked | The address of the account |
| Kept sign-ins | The Credential Manager of Windows, when the application starts | One per account, with the date and the time of the addition of the account, or none |
| Entered address | The user, in the text field `Address of the GitLab instance` | A text |
| Entered secret | The user, in the text field `Personal access token or application ID` | A text |
| Accepted token | GitLab, when the code review domain gives it a personal access token that is valid and that has the scope `read_api` or `api` | The address of the account of this token |
| Refusal of an addition | The instance of GitLab, when the code review domain asks it for a sign-in code or gives it a personal access token | Refused application ID, refused token, or token without the scope `read_api` nor `api` |

#### Rules

The [sign-in code](#feature-sign-in-code) is described by its own feature.

The entered instance is the instance of GitLab whose address is the entered address, without the spaces around it nor the `/` at its end, and preceded by `https://` when it does not contain `://`. The entry is complete when the address of the entered instance is a URL that starts with `https://` and when the entered secret, without the spaces around it, is not empty.

An addition to GitLab is a click of the user on the button `Add a GitLab.com account`, `Add with a personal access token` or `Add with an application ID`, or on a button `Sign in again to GitLab as` of an account whose kept sign-in is not a personal access token. An addition fails only at its click, or at the answer of the instance to its request for a sign-in code or to its personal access token; what follows the reception of a sign-in code is not a failure. Until then, it has not failed. It fails for the first of these causes that applies, and has the failure text of this cause:

| Cause | Failure text |
| --- | --- |
| The address of the entered instance is not a URL that starts with `https://`, for the last two buttons that add an account | `Enter an address that starts with https://` |
| The entered secret, without the spaces around it, is empty, for the same buttons | `Enter a token or an application ID` |
| The instance refuses the application ID | `GitLab refuses this application ID` |
| The instance refuses the token | `GitLab refuses this token` |
| The token has neither the scope `read_api` nor the scope `api` | `This token does not have the scope read_api` |
| The instance gives no answer, or an answer that is neither the expected one nor one of these refusals | `No GitLab answers at this address` |

- **F1.** When the user clicks the button `Add a GitHub account` or `Add a GitLab.com account`, the code review domain shall ask GitHub or GitLab.com, respectively, for a sign-in code. Verification: T7, T41.
- **F2.** If the data source does not provide the sign-in code that it is asked for, then the code review domain shall change nothing, without displaying any message other than the failure text of A21. Verification: L6, L7.
- **F3.** When the data source provides an accepted sign-in or an accepted token, the code review domain shall keep it in place of the kept sign-in of the same data source and of the same address, without changing the date and the time of the addition of an account that is not none. Verification: T1, T4, T39, T40, L1.
- **F4.** If the data source provides a declined sign-in, then the code review domain shall change neither the accounts nor the kept sign-ins. Verification: T8.
- **F5.** When an account becomes none, the code review domain shall delete its kept sign-in. Verification: T5, T6.
- **F6.** The code review domain shall ask GitHub, with each sign-in code, for the scopes `repo`, `read:org` and `offline_access`, and for no other one. Verification: Review.
- **F7.** The code review domain shall change nothing in the data source. Verification: Review.
- **F8.** When the data source provides a sign-in code, the code review domain shall open the sign-in page of this data source in the default browser. Verification: T7, T11, T30, T41, T42, T44.
- **F9.** The code review domain shall order the accounts by the date and the time of their addition, from the oldest to the most recent. Verification: T2, T10, L1.
- **F29.** While the entry is complete, when the user clicks the button `Add with a personal access token`, the code review domain shall give the entered secret, without the spaces around it, to the entered instance as a personal access token. Verification: T39, T40, L10.
- **F30.** While the entry is complete, when the user clicks the button `Add with an application ID`, the code review domain shall ask the entered instance for a sign-in code, with the entered secret, without the spaces around it, as the identifier of the OAuth client. Verification: T42.
- **F31.** If the user clicks the button `Add with a personal access token` or `Add with an application ID` while the entry is not complete, then the code review domain shall change nothing, without displaying any message other than the failure text of A21. Verification: L8, L9.
- **F32.** If GitLab does not provide an accepted token for the personal access token that it is given, then the code review domain shall change nothing, without displaying any message other than the failure text of A21. Verification: L11, L12, L13.
- **F33.** When GitLab provides an accepted sign-in or an accepted token, the code review domain shall empty the two text fields of the group box `GitLab`. Verification: T39, T43.
- **F34.** The code review domain shall ask GitLab, with each sign-in code, for the scope `read_api`, and for no other one. Verification: Review.

### Display

- **A1.** The code review domain shall add to the options one group box of the design system, `Code review`, which contains, in this order: for each account of GitHub, in their order, one button, with the text `Remove` followed by a space, the address of the account, a space and the name of its data source in parentheses, then, while the account is Disconnected, one button, with the text `Sign in again to GitHub as` followed by a space and the address of the account; one button, with the text `Add a GitHub account`, which adds an account of GitHub. Verification: T2, T3, T4, T9, T45.
- **A2.** While an account of GitHub is Disconnected, the code review domain shall display in the tab `GitHub PR`, above the kanbans, one button of the design system, with the text `Sign in again to GitHub as` followed by a space and the address of the account. Verification: T3, T46.
- **A3.** The code review domain shall display the buttons of the Disconnected accounts of a tab in the order of the accounts. Verification: T10.
- **A4.** When the user clicks a button `Sign in again to GitHub as` of a Disconnected account, in the tab `GitHub PR` or in the options, the code review domain shall ask its data source for a sign-in code. Verification: T11, T30.
- **A13.** The code review domain shall add to the options, after the group box `Code review`, one group box of the design system, `GitLab`, which contains, in this order: for each account of GitLab, in their order, one button, with the text `Remove` followed by a space, the address of the account, a space and the name of its data source in parentheses, then, while the account is Disconnected, one button, with the text `Sign in again to GitLab as` followed by a space and the address of the account; one button, with the text `Add a GitLab.com account`; one text field, with the placeholder text `Address of the GitLab instance` and with its text displayed; one text field, with the placeholder text `Personal access token or application ID` and with its text hidden; one button, with the text `Add with a personal access token`; one button, with the text `Add with an application ID`. Verification: T39, T45, T46.
- **A14.** While an account of GitLab is Disconnected, the code review domain shall display in the tab `GitLab MR`, above the kanbans, one button of the design system, with the text `Sign in again to GitLab as` followed by a space and the address of the account. Verification: T46.
- **A15.** When the user clicks a button `Sign in again to GitLab as` of an account whose kept sign-in is not a personal access token, in the tab `GitLab MR` or in the options, the code review domain shall ask the instance of this account for a sign-in code, with the identifier of the OAuth client of the kept sign-in. Verification: T44.
- **A16.** When the user clicks a button `Sign in again to GitLab as` of an account whose kept sign-in is a personal access token, in the tab `GitLab MR` or in the options, the code review domain shall open in the default browser the address of the instance of this account followed by `/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api`. Verification: T47.
- **A17.** When the user clicks a button `Sign in again to GitLab as` of an account whose kept sign-in is a personal access token, in the tab `GitLab MR` or in the options, the code review domain shall put the address of the instance of this account in the text field `Address of the GitLab instance`. Verification: T47.
- **A21.** While the last addition to GitLab since the start of the application has failed, the code review domain shall display in the group box `GitLab`, after the button `Add with an application ID`, its failure text. Verification: T52, L7, L8, L9, L11, L12, L13.

### Tests

The test bench sets the data received, and stands in for the data source, for the kept sign-ins, for the default browser and for the clipboard of Windows. Each time the data source is asked for a sign-in code, it provides `WDJB-MJHT` at once, unless stated otherwise. An accepted or a declined sign-in that a test provides answers a Pending sign-in code. The options and the tab `GitHub PR` are observed in the panel, displayed with the corresponding tab selected. An account is given by its address; its data source is GitLab when its address contains `@`, and GitHub otherwise. The instance of an account of GitLab is the one of its address, preceded by `https://`. The kept sign-in of an account of GitLab is not a personal access token, unless stated otherwise. The data source provides for an account what the tests say of this account. In the fixed data, the accounts and the kept sign-ins are in the order of the addition of the accounts, every kept sign-in is accepted by the data source, and the accounts have no pull request, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F3 | Application started; no account | The data source provides an accepted sign-in for `ada` | `ada` is Connected; its kept sign-in is the provided one |
| T2 | C2, F9, A1 | Kept sign-ins of `bob` and `ada` | Start the application | Both accounts are Connected; the group box `Code review` contains the buttons `Remove bob (GitHub)`, `Remove ada (GitHub)`, `Add a GitHub account`, in this order |
| T3 | C3, A1, A2, A5 | Application started; `ada` Connected | The data source provides a refusal of the kept sign-in of `ada` | `ada` is Disconnected; the tab `GitHub PR` contains the button `Sign in again to GitHub as ada`, then the two kanbans, without ticket; the group box `Code review` contains the buttons `Remove ada (GitHub)`, `Sign in again to GitHub as ada`, `Add a GitHub account`, in this order |
| T4 | C4, F3, A1 | Application started; `ada` Disconnected | The data source provides an accepted sign-in for `ada` | `ada` is Connected; its kept sign-in is the provided one; the tab `GitHub PR` contains no button; the group box `Code review` contains only the buttons `Remove ada (GitHub)` and `Add a GitHub account` |
| T5 | C5, F5, A5 | Application started; `ada` Connected | The user clicks `Remove ada (GitHub)` | The account is none; its kept sign-in no longer exists; the group box `Code review` contains only the button `Add a GitHub account`; the panel has no tab `GitHub PR` |
| T6 | C6, F5, A5 | Application started; `ada` Disconnected | The user clicks `Remove ada (GitHub)` | The account is none; its kept sign-in no longer exists; the panel has no tab `GitHub PR` |
| T7 | F1, F8 | Application started; no account | The user clicks `Add a GitHub account` | The sign-in page of GitHub is opened in the default browser |
| T8 | F4 | Application started; `ada` Connected; sign-in code asked for by `Add a GitHub account` | The data source provides a declined sign-in | `ada` is the only account, Connected; its kept sign-in has not changed |
| T9 | A1, A5 | No kept sign-in | Start the application | The options contain the group box `Code review`, with only the button `Add a GitHub account`; the panel has no tab `GitHub PR` |
| T10 | F9, A3 | Application started; `ada` and `bob` Connected | The data source provides a refusal of the kept sign-in of `bob`, then of the one of `ada` | The tab `GitHub PR` contains the button `Sign in again to GitHub as ada`, then the button `Sign in again to GitHub as bob` |
| T11 | F8, A4 | Application started; `ada` Disconnected | The user clicks `Sign in again to GitHub as ada` in the tab `GitHub PR` | The sign-in page of GitHub is opened in the default browser |
| T30 | F8, A4 | Application started; `ada` Disconnected | The user clicks `Sign in again to GitHub as ada` in the options | The sign-in page of GitHub is opened in the default browser |
| T39 | C14, F3, F29, F33, A13 | Application started; no account; entered address `git.example.com`; entered secret `token-1`, a personal access token that GitLab accepts for `ada@git.example.com` | The user clicks `Add with a personal access token` | `ada@git.example.com` is Connected; its kept sign-in is the personal access token `token-1` of `https://git.example.com`; the group box `GitLab` contains the button `Remove ada@git.example.com (GitLab)`, the button `Add a GitLab.com account`, the text field `Address of the GitLab instance`, the text field `Personal access token or application ID`, the buttons `Add with a personal access token`, `Add with an application ID`, in this order; the two text fields are empty |
| T40 | C15, F3, F29 | Application started; `ada@git.example.com` Disconnected, whose kept sign-in is the personal access token `token-1`; entered address `git.example.com`; entered secret `token-2`, a personal access token that GitLab accepts for `ada@git.example.com` | The user clicks `Add with a personal access token` | `ada@git.example.com` is the only account, Connected; its only kept sign-in is the personal access token `token-2` |
| T41 | F1, F8 | Application started; no account | The user clicks `Add a GitLab.com account` | The sign-in page of `https://gitlab.com` is opened in the default browser |
| T42 | F8, F30 | Application started; no account; entered address `git.example.com`; entered secret `app-1` | The user clicks `Add with an application ID` | `https://git.example.com` is asked for a sign-in code with the identifier `app-1`; its sign-in page is opened in the default browser |
| T43 | F33 | Application started; no account; entered address `git.example.com`; entered secret `app-1`; sign-in code asked for by `Add with an application ID` | GitLab provides an accepted sign-in for `ada@git.example.com` | `ada@git.example.com` is Connected; the two text fields of the group box `GitLab` are empty |
| T44 | F8, A15 | Application started; `ada@git.example.com` Disconnected, whose kept sign-in has the identifier `app-1` | The user clicks `Sign in again to GitLab as ada@git.example.com` in the tab `GitLab MR` | `https://git.example.com` is asked for a sign-in code with the identifier `app-1`; its sign-in page is opened in the default browser |
| T45 | A1, A13, A18 | Kept sign-ins of `ada` and `ada@gitlab.com` | Start the application | The group box `Code review` contains only the buttons `Remove ada (GitHub)` and `Add a GitHub account`; the next group box of the options is `GitLab`, which contains the button `Remove ada@gitlab.com (GitLab)`, then the button `Add a GitLab.com account`, the text field `Address of the GitLab instance`, the text field `Personal access token or application ID`, the buttons `Add with a personal access token`, `Add with an application ID`, in this order; the panel has the tab `GitHub PR`, then the tab `GitLab MR` |
| T46 | A2, A13, A14 | Application started; `ada` and `ada@gitlab.com` Connected | GitLab provides a refusal of the kept sign-in of `ada@gitlab.com` | `ada@gitlab.com` is Disconnected; the tab `GitLab MR` contains the button `Sign in again to GitLab as ada@gitlab.com`, then the two kanbans; the tab `GitHub PR` contains no button; in the group box `GitLab`, the button `Sign in again to GitLab as ada@gitlab.com` follows the button `Remove ada@gitlab.com (GitLab)` |
| T47 | A16, A17 | Application started; `ada@git.example.com` Disconnected, whose kept sign-in is a personal access token | The user clicks `Sign in again to GitLab as ada@git.example.com` in the options | `https://git.example.com/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api` is opened in the default browser; the text field `Address of the GitLab instance` contains `https://git.example.com` |
| T52 | A21 | Application started; no account; the group box `GitLab` contains the text `GitLab refuses this token`; entered address `git.example.com`; entered secret `token-2`, a personal access token that GitLab accepts for `ada@git.example.com` | The user clicks `Add with a personal access token` | `ada@git.example.com` is Connected; the group box `GitLab` contains no failure text |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F3, F9 | Application started; `ada` and `bob` Connected | The data source provides another accepted sign-in for `ada` | The accounts are `ada`, then `bob`, both Connected; the only kept sign-in of `ada` is the last one provided |
| L6 | F2 | Application started; no account; the data source does not answer | The user clicks `Add a GitHub account` | Nothing is opened in the default browser; the group box `Code review` contains only the button `Add a GitHub account`; no message is displayed |
| L7 | F2, A21 | Application started; no account; entered address `git.example.com`; entered secret `app-1`; `https://git.example.com` refuses the identifier `app-1` | The user clicks `Add with an application ID` | Nothing is opened in the default browser; there is no account; the entered address and the entered secret have not changed; the group box `GitLab` contains the text `GitLab refuses this application ID`, after the button `Add with an application ID` |
| L8 | F31, A21 | Application started; no account; entered address `http://git.example.com`; entered secret `token-1` | The user clicks `Add with a personal access token` | GitLab is not given `token-1`; there is no account; the group box `GitLab` contains the text `Enter an address that starts with https://` |
| L9 | F31, A21 | Application started; no account; entered address `git.example.com`; entered secret empty | The user clicks `Add with an application ID` | GitLab is not asked for a sign-in code; the group box `GitLab` contains the text `Enter a token or an application ID` |
| L10 | F29 | Application started; no account; entered address `https://git.example.com/` preceded and followed by a space; entered secret `token-1` preceded and followed by a space; `token-1` is a personal access token that GitLab accepts for `ada@git.example.com` | The user clicks `Add with a personal access token` | `ada@git.example.com` is Connected; its kept sign-in is the personal access token `token-1` of `https://git.example.com` |
| L11 | F32, A21 | Application started; no account; entered address `git.example.com`; entered secret `token-1`, which GitLab refuses | The user clicks `Add with a personal access token` | There is no account and no kept sign-in; the entered address and the entered secret have not changed; the group box `GitLab` contains the text `GitLab refuses this token` |
| L12 | F32, A21 | Application started; no account; entered address `git.example.com`, which does not answer; entered secret `token-1` | The user clicks `Add with a personal access token` | There is no account; the group box `GitLab` contains the text `No GitLab answers at this address` |
| L13 | F32, A21 | Application started; no account; entered address `git.example.com`; entered secret `token-1`, a personal access token without the scope `read_api` nor `api` | The user clicks `Add with a personal access token` | There is no account; the group box `GitLab` contains the text `This token does not have the scope read_api` |

## Feature: Pull request

### Definition

A pull request is an open pull request that the data source provides for an account. The same pull request provided for two accounts is two pull requests. The feature covers the check of the accounts, the sorting of the pull requests and their display.

### Life cycle

The known pull requests are the ones that the last successful check of each Connected account, since it became Connected, provided, and that F16 does not exclude.

- **C7.** While none, when the pull request becomes one of the known pull requests, the pull request shall be Displayed. Verification: T12, T13, T14, L5.
- **C8.** While Displayed, when the pull request is no longer one of the known pull requests, the pull request shall be none. Verification: T13, T17, T18.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Pull requests of an account | The data source, at each check | The open pull requests that the user of the account has written, and the open pull requests on which a review is requested from this user, directly or through one of their teams, or on which this user has commented or submitted a review; for GitLab, the open merge requests that the user of the account has written, and the ones that have this user among their reviewers; each one once |
| Title | The pull request | A text |
| Number | The pull request | An integer greater than 0 |
| Repository | The pull request | The owner and the name of the repository, separated by `/`; for GitLab, the full path of the project |
| Link | The pull request | The URL that opens the pull request on the site of the data source |
| Author | The pull request | A user of the data source |
| Creation time | The pull request | A date and a time |
| Draft | The pull request | Yes, no |
| Last push | The pull request | A date and a time: the most recent of the commit date of its last commit and, when its branch has been force-pushed, of the time of the last force push; for GitLab, the creation time of its last diff version |
| Approvers | The pull request | The users of the data source whose last review that approves or requests changes is an approval that has not been dismissed; for GitLab, the users who approve the merge request; or none |
| Direct request | The pull request | Yes when a review is requested from the user of the account directly, not through a team; for GitLab, yes when the user of the account is a reviewer whose review is awaited or started; no otherwise |
| Approved | The pull request | Yes, no. When the repository requires a review, the decision of the data source; otherwise, yes when the pull request has at least one approver and no user whose last review that approves or requests changes is a request for changes that has not been dismissed; for GitLab, yes when the merge request has all the required approvals, at least one approver and no reviewer who has requested changes |
| Comments | The pull request | The comments of its conversation, the texts of its submitted reviews and the comments of the threads of its submitted reviews; for GitLab, the comments of the merge request, without the system notes; or none |
| Author of a comment | The comment | A user of the data source |
| Time of a comment | The comment | The date and the time of its submission; for a comment of a review of GitHub, the ones of the submission of the review |
| Thread of a comment | The comment | Resolved, unresolved, or none for a comment of the conversation and for the text of a review; for GitLab, none for a comment that cannot be resolved |
| End of sleep | Windows | None |
| Return of the network | Windows, when the computer gets access to the Internet back | None |

#### Rules

A check asks the data source of every Connected account for the pull requests of this account. The check of an account succeeds when its data source provides all of them, with all their data; otherwise it fails.

The user of a pull request is the user of the account for which the data source provides it. An own pull request is a pull request whose author is its user; any other one is a pull request of someone else.

The last action on an own pull request is the most recent of its last push and of the last comment of its user, whatever the thread of this comment. A feedback is a comment of an own pull request that has these three properties:

- its author is not the user of the pull request;
- its time is later than the last action;
- its thread is unresolved, or it has no thread and its author is not one of the approvers.

- **F10.** When the application starts, the code review domain shall run a check. Verification: T12.
- **F11.** When 60 seconds have passed since the last check, the code review domain shall run a check. Verification: T13.
- **F12.** When an account becomes Connected, the code review domain shall run a check. Verification: T14.
- **F13.** When the computer resumes from sleep, the code review domain shall run a check. Verification: T15.
- **F14.** When the network returns, the code review domain shall run a check. Verification: T16.
- **F15.** If the check of an account fails without a refusal of its kept sign-in, then the code review domain shall keep the known pull requests of this account, without displaying any message. Verification: T19.
- **F16.** The code review domain shall exclude from the known pull requests the pull requests of someone else that are drafts, and the ones that have their user among their approvers and no direct request. Verification: T21, T31.
- **F17.** The code review domain shall keep the pull requests in memory only. Verification: Review.
- **F18.** While an own pull request has at least one feedback, the code review domain shall sort it into the column `Feedback to address`. Verification: T22, T23, L2.
- **F19.** While an own pull request has no feedback, is approved and is not a draft, the code review domain shall sort it into the column `Approved, ready to merge`. Verification: T24, L4.
- **F20.** While an own pull request has no feedback, and is not approved or is a draft, the code review domain shall sort it into the column `Waiting`. Verification: T12, T23, T25, L3, L5.
- **F21.** While a pull request of someone else has a comment of its user and its last push is later than the last of these comments, the code review domain shall sort it into the column `Updated since your feedback`. Verification: T26.
- **F22.** While a pull request of someone else has no comment of its user, the code review domain shall sort it into the column `To review`. Verification: T12, T31, L5.
- **F23.** While a pull request of someone else has a comment of its user, its last push is not later than the last of these comments and it has no direct request, the code review domain shall sort it into the column `Waiting for author`. Verification: T27.
- **F27.** While a pull request of someone else has a comment of its user, its last push is not later than the last of these comments and it has a direct request, the code review domain shall sort it into the column `To review`. Verification: T32.
- **F24.** The code review domain shall order the pull requests of a column by the alphabetical order of their repositories, without distinction between uppercase and lowercase. Verification: T28, T29.
- **F25.** The code review domain shall order the pull requests of the same repository in the column `Feedback to address` by the time of their last feedback, from the most recent to the oldest. Verification: T29.
- **F26.** The code review domain shall order the pull requests of the same repository in every other column by their creation time, from the oldest to the most recent. Verification: T28.

### Display

- **A5.** While at least one account of GitHub is Connected or Disconnected, the code review domain shall add to the panel one tab, with the title `GitHub PR` and the icon `assets/kanban.svg`, at the root of the repository. Verification: T3, T5, T6, T9, T12.
- **A6.** The code review domain shall display in the tab `GitHub PR` two kanbans of the design system, for the pull requests of the accounts of GitHub, in this order: `My pull requests`, with the columns `Feedback to address`, `Approved, ready to merge` and `Waiting`; `Others' pull requests`, with the columns `Updated since your feedback`, `To review` and `Waiting for author`. Verification: T12, T48.
- **A7.** The empty text of every column of the tab `GitHub PR` shall be `No pull request`. Verification: T12.
- **A8.** While a pull request is Displayed, the code review domain shall display it in its column as a ticket of the design system, with its title, with its number preceded by `#` for GitHub and by `!` for GitLab, and with its repository as board. Verification: T12, T48.
- **A9.** The code review domain shall display the tickets of a column in the order of its pull requests. Verification: T28, T29.
- **A10.** When the user clicks the ticket of a pull request, the code review domain shall open its link in the default browser. Verification: T20, T49.
- **A18.** While at least one account of GitLab is Connected or Disconnected, the code review domain shall add to the panel, after the tab `GitHub PR` when it is there, one tab, with the title `GitLab MR` and the icon `assets/kanban.svg`, at the root of the repository. Verification: T45, T48, T50.
- **A19.** The code review domain shall display in the tab `GitLab MR` two kanbans of the design system, for the pull requests of the accounts of GitLab, in this order: `My merge requests`, with the columns `Feedback to address`, `Approved, ready to merge` and `Waiting`; `Others' merge requests`, with the columns `Updated since your feedback`, `To review` and `Waiting for author`. Verification: T48.
- **A20.** The empty text of every column of the tab `GitLab MR` shall be `No merge request`. Verification: T48.

### Tests

The tests of this feature follow the rules of the tests of the feature Account. A given pull request that is Displayed was provided by the last check, which succeeded. The pull requests are provided for `ada`, except P6 and P7, which are provided for `ada@gitlab.com`; they are not drafts, are not approved, and have neither approver, nor direct request, nor comment, unless stated otherwise. Every time is on 2 March 2026. The pull requests of the fixed data are:

| Pull request | Title | Number | Repository | Author | Creation time | Last push | Link |
| --- | --- | --- | --- | --- | --- | --- | --- |
| P1 | `Fix the login page` | 101 | `acme/website` | `ada` | 08:00:00 | 09:00:00 | `https://example.com/1` |
| P2 | `Speed up the search` | 102 | `acme/website` | `ada` | 08:10:00 | 09:00:00 | `https://example.com/2` |
| P3 | `Add the export of the invoices` | 103 | `Acme/billing` | `ada` | 08:20:00 | 09:00:00 | `https://example.com/3` |
| P4 | `Translate the emails` | 104 | `acme/website` | `carol` | 08:00:00 | 09:00:00 | `https://example.com/4` |
| P5 | `Renew the certificate` | 105 | `acme/website` | `carol` | 08:10:00 | 09:00:00 | `https://example.com/5` |
| P6 | `Check the backups` | 106 | `acme/tools/infra` | `ada@gitlab.com` | 08:00:00 | 09:00:00 | `https://example.com/6` |
| P7 | `Add a contact form` | 107 | `acme/tools/site` | `carol@gitlab.com` | 08:10:00 | 09:00:00 | `https://example.com/7` |

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T12 | C7, F10, F20, F22, A5, A6, A7, A8 | Kept sign-in of `ada`; P1 and P4 | Start the application | The panel has a tab with the title `GitHub PR` and an icon; it contains two kanbans, in this order: `My pull requests`, with the columns `Feedback to address`, `Approved, ready to merge` and `Waiting`; `Others' pull requests`, with the columns `Updated since your feedback`, `To review` and `Waiting for author`; `Waiting` contains one ticket, `Fix the login page`, `#101`, `acme/website`; `To review` contains one ticket, `Translate the emails`, `#104`, `acme/website`; the four other columns contain the text `No pull request` |
| T13 | C7, C8, F11 | Application started; `ada` Connected; P1 Displayed; since the last check, P1 merged and P4 submitted to the review of `ada` | 60 seconds pass since the last check | The kanbans contain only P4 |
| T14 | C7, F12 | Application started; no account; P1 | The data source provides an accepted sign-in for `ada` | The kanbans contain only P1 |
| T15 | F13 | Application started; `ada` Connected; no pull request Displayed; P1 created since the last check | The computer resumes from sleep | The kanbans contain only P1 |
| T16 | F14 | Application started; `ada` Connected; no pull request Displayed; P1 created since the last check | The network returns | The kanbans contain only P1 |
| T17 | C8 | Application started; `ada` and `bob` Connected; P1 Displayed, provided for `ada`; P4 Displayed, provided for `bob` | The user clicks `Remove ada (GitHub)` | The kanbans contain only P4 |
| T18 | C8 | Application started; `ada` and `bob` Connected; P1 Displayed, provided for `ada`; P4 Displayed, provided for `bob` | The data source provides a refusal of the kept sign-in of `ada` | The kanbans contain only P4 |
| T19 | F15 | Application started; `ada` Connected; P1 Displayed; the data source does not answer | 60 seconds pass since the last check | `ada` is Connected; the kanbans contain only P1 |
| T20 | A10 | Application started; `ada` Connected; P1 Displayed | The user clicks the ticket of P1 | `https://example.com/1` is opened in the default browser |
| T21 | F16 | Kept sign-in of `ada`; P1, which is a draft; P4, which is a draft; P5, whose only approver is `ada` | Start the application | The kanbans contain only P1 |
| T31 | F16, F22 | Kept sign-in of `ada`; P5, whose only approver is `ada`, with a direct request | Start the application | P5 is in the column `To review` |
| T22 | F18 | Kept sign-in of `ada`; P1, approved, whose only approver is `bob`, with a comment of `carol` at 10:00:00, without thread | Start the application | P1 is in the column `Feedback to address` |
| T23 | F18, F20 | Application started; `ada` Connected; P1 Displayed, with a comment of `carol` at 10:00:00, in an unresolved thread, in the column `Feedback to address`; since the last check, a commit was pushed: the last push of P1 is now at 10:30:00 | 60 seconds pass since the last check | P1 is in the column `Waiting` |
| T24 | F19 | Kept sign-in of `ada`; P1, approved, whose only approver is `bob` | Start the application | P1 is in the column `Approved, ready to merge` |
| T25 | F20 | Kept sign-in of `ada`; P1, approved, which is a draft | Start the application | P1 is in the column `Waiting` |
| T26 | F21 | Kept sign-in of `ada`; P4, with a comment of `ada` at 08:30:00 | Start the application | P4 is in the column `Updated since your feedback` |
| T27 | F23 | Kept sign-in of `ada`; P4, with a comment of `ada` at 08:30:00 and another one at 10:00:00 | Start the application | P4 is in the column `Waiting for author` |
| T32 | F27 | Kept sign-in of `ada`; P4, with a comment of `ada` at 10:00:00 and with a direct request | Start the application | P4 is in the column `To review` |
| T28 | F24, F26, A9 | Kept sign-in of `ada`; P2, P1 and P3 | Start the application | The column `Waiting` contains P3, P1, P2, in this order |
| T29 | F24, F25, A9 | Kept sign-in of `ada`; P1, P2 and P3, each one with a comment of `carol` in an unresolved thread: at 10:00:00 for P1, at 11:00:00 for P2, at 09:30:00 for P3 | Start the application | The column `Feedback to address` contains P3, P2, P1, in this order |
| T48 | A6, A8, A18, A19, A20 | Kept sign-ins of `ada` and `ada@gitlab.com`; P1, P6 and P7 | Start the application | The tab `GitLab MR` has an icon and contains two kanbans, in this order: `My merge requests`, with the columns `Feedback to address`, `Approved, ready to merge` and `Waiting`; `Others' merge requests`, with the columns `Updated since your feedback`, `To review` and `Waiting for author`; `Waiting` contains one ticket, `Check the backups`, `!106`, `acme/tools/infra`; `To review` contains one ticket, `Add a contact form`, `!107`, `acme/tools/site`; the four other columns contain the text `No merge request`; the kanbans of the tab `GitHub PR` contain only P1 |
| T49 | A10 | Application started; `ada@gitlab.com` Connected; P6 Displayed | The user clicks the ticket of P6 | `https://example.com/6` is opened in the default browser |
| T50 | A18 | Application started; `ada` and `ada@gitlab.com` Connected | The user clicks `Remove ada@gitlab.com (GitLab)` | The panel has the tab `GitHub PR` and no tab `GitLab MR` |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L2 | F18 | Kept sign-in of `ada`; P1, approved, whose only approver is `bob`, with a comment of `bob` at 10:00:00, in an unresolved thread | Start the application | P1 is in the column `Feedback to address` |
| L3 | F20 | Kept sign-in of `ada`; P1, with a comment of `carol` at 10:00:00, in an unresolved thread, then a comment of `ada` at 10:10:00, without thread, then a comment of `carol` at 10:20:00, in a resolved thread | Start the application | P1 is in the column `Waiting` |
| L4 | F19 | Kept sign-in of `ada`; P1, approved, whose only approver is `bob`, with a comment of `bob` at 10:00:00, without thread | Start the application | P1 is in the column `Approved, ready to merge` |
| L5 | C7, F20, F22 | Kept sign-ins of `ada` and `bob`; P1, provided for `ada` and for `bob` | Start the application | The column `Waiting` contains one ticket, P1; the column `To review` contains one ticket, P1 |

## Feature: Sign-in code

### Definition

A sign-in code is the text that the data source gives for one sign-in, and that the user enters on its sign-in page. The feature covers it from its reception to the end of this sign-in.

### Life cycle

- **C9.** While none, when the data source provides the sign-in code, the sign-in code shall be Pending. Verification: T33.
- **C10.** While Pending, when the data source provides an accepted sign-in, the sign-in code shall be none. Verification: T34.
- **C11.** While Pending, when the data source provides a declined sign-in, the sign-in code shall be none. Verification: T35.
- **C12.** While Pending, when the validity of the sign-in code ends, the sign-in code shall be none. Verification: T36.
- **C13.** While Pending, when any data source of the domain provides another sign-in code, the sign-in code shall be none. Verification: T37, T53.

### Function

#### Data received

The data received are the ones of the feature Account, and the following ones.

| Data | Origin | Possible values |
| --- | --- | --- |
| Sign-in code | The data source, when the code review domain asks for it | A text |
| Validity of a sign-in code | The data source, with the sign-in code | A duration, from the reception of the sign-in code |
| Address of the sign-in page | The data source, with the sign-in code | A URL |

#### Rules

- **F28.** When a sign-in code becomes Pending, the code review domain shall put it in the clipboard of Windows. Verification: T33, T37.

### Display

- **A11.** While a sign-in code is Pending, the code review domain shall display at the end of the group box `Code review` when GitHub has provided it, or `GitLab` when GitLab has provided it, one button of the design system, with the text `Copy the code` followed by a space and the sign-in code. Verification: T33, T34, T35, T36, T37, T51, T53.
- **A12.** When the user clicks the button of the sign-in code, the code review domain shall put the sign-in code in the clipboard of Windows. Verification: T38.

### Tests

The tests of this feature follow the rules of the tests of the feature Account. The application is started and there is no account, unless stated otherwise. The group box `Code review` is observed in the options.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T33 | C9, F28, A11 | No sign-in code Pending | The user clicks `Add a GitHub account` | The sign-in code is Pending; the clipboard contains `WDJB-MJHT`; the group box contains the buttons `Add a GitHub account`, then `Copy the code WDJB-MJHT` |
| T34 | C10, A11 | `WDJB-MJHT` Pending | The data source provides an accepted sign-in for `ada` | The sign-in code is none; the group box contains only the buttons `Remove ada (GitHub)` and `Add a GitHub account` |
| T35 | C11, A11 | `WDJB-MJHT` Pending | The data source provides a declined sign-in | The sign-in code is none; the group box contains only the button `Add a GitHub account` |
| T36 | C12, A11 | `WDJB-MJHT` Pending, whose validity is 15 minutes | 15 minutes pass since its reception | The sign-in code is none; the group box contains only the button `Add a GitHub account` |
| T37 | C13, F28, A11 | `WDJB-MJHT` Pending; the next sign-in code of the data source is `ABCD-EFGH` | The user clicks `Add a GitHub account` | `ABCD-EFGH` is the only sign-in code Pending; the clipboard contains `ABCD-EFGH`; the group box contains the buttons `Add a GitHub account`, then `Copy the code ABCD-EFGH` |
| T38 | A12 | `WDJB-MJHT` Pending; the clipboard contains `Hello` | The user clicks `Copy the code WDJB-MJHT` | The clipboard contains `WDJB-MJHT` |
| T51 | A11 | No sign-in code Pending | The user clicks `Add a GitLab.com account` | The last element of the group box `GitLab` is the button `Copy the code WDJB-MJHT`; the group box `Code review` contains only the button `Add a GitHub account` |
| T53 | C13, A11 | `WDJB-MJHT` Pending, provided by GitHub; the next sign-in code of GitLab is `ABCD-EFGH` | The user clicks `Add a GitLab.com account` | `ABCD-EFGH` is the only sign-in code Pending; the group box `Code review` contains only the button `Add a GitHub account`; the last element of the group box `GitLab` is the button `Copy the code ABCD-EFGH` |
