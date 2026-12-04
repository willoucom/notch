# AST — Start at sign-in

Status: **approved**

## Goal

Notch can start by itself when the user signs in to Windows, so that the island is there without launching it by hand. The user turns this on or off from the settings panel; the installer (spec INS) can turn it on too, and both always agree.

## Expected behavior

- The settings panel has a **Start at sign-in** checkbox, separate from the component list.
- The option is off by default: a Notch that was never told otherwise does not start at sign-in.
- Checking the box makes Notch start at the next Windows sign-in of the same user; unchecking it stops that. The change takes effect at once, without restarting Notch, and needs no administrator rights.
- When Notch starts at sign-in, it starts the copy of Notch that turned the option on (the installed one, or the one the user launched).
- The checkbox always reflects whether Notch will actually start at sign-in, whatever set it: the panel, the installer, or the user turning it off in Windows' own startup apps settings.
- Starting at sign-in affects only the current Windows user.

## Acceptance criteria

- **AC1** — Given the settings panel is open, then it shows a "Start at sign-in" checkbox.
- **AC2** — Given Notch has never been set to start at sign-in (fresh install without the installer option, or a build launched by hand), when the settings panel opens, then the box is unchecked.
- **AC3** — Given the box is unchecked, when the user checks it and then signs out and back in to Windows, then Notch starts by itself.
- **AC4** — Given the box is checked, when the user unchecks it and then signs out and back in, then Notch does not start.
- **AC5** — Given the installer turned on "Start Notch at sign-in" (spec INS), when the settings panel opens, then the box is checked; and unchecking it stops Notch from starting at sign-in.
- **AC6** — Given the option was turned on, when the user disables Notch in Windows Settings > Apps > Startup, then the box shows unchecked the next time the panel opens.
- **AC7** — Given a standard (non-administrator) user account, when the box is checked or unchecked, then no elevation prompt appears.
- **AC8** — Given the option is on or off, then Notch at rest meets the P2 budgets unchanged (the option costs nothing while the panel is closed).
