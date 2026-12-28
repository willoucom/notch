---
paths:
  - "app/**"
---

# Run the app without disturbing the user

The island is topmost on the main screen: launched normally, it shows over what the user is doing, and a simulated click moves their pointer and takes the focus. To check it in the real app, run it on a desktop of its own, never switched to:

- Create the desktop with `CreateDesktopW`, then start `app\target\debug\notch.exe` with `CreateProcessW`, the name of that desktop in the `lpDesktop` field of its `STARTUPINFOW`.
- Find its windows with `EnumDesktopWindows` on that desktop and `GetWindowThreadProcessId`.
- See what the island draws with `PrintWindow`. Its image is opaque: to check the transparency, copy the device context of the window (`GetDC`) with `BitBlt` into a bitmap of 32 bits.
- Drive it with `PostMessageW` to its window (`WM_MOUSEMOVE`, then `WM_RBUTTONDOWN` and `WM_RBUTTONUP`; `WM_KEYDOWN` and `WM_KEYUP`), with client coordinates in device pixels: the pointer of the user is never moved.
- Read the exit code after `Quit`: the application has no console, and a panic (code 101) looks like a normal stop.
- Stop the process at the end of the check.

The mutex of each version, `Local\Notch-dev` for the development version and `Local\Notch` for the production version, is shared by every desktop of the session: an instance on the hidden desktop and one of the same version on the user's screen exclude each other.

Each start writes the startup entry of its version, or deletes it when the automatic start is off: after a check of the development version, delete the value `Notch-dev` of `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, unless it was there before.

A check of what the screen shows is done on the user's screen, with their agreement. T3 Code stops the programs that an agent has started, soon after the end of its turn: to leave the app open for the user, start it through the Windows Explorer, with `explorer.exe E:\path\to\app\target\debug\notch.exe`.
