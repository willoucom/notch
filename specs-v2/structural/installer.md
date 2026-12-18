# Installer

The installer is a standard Windows installer, made with Inno Setup, which installs and uninstalls the application under the name `Notch`; its windows are those of Inno Setup. This spec describes only what is specific to the application.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Installed application | Windows | none, or any version of Notch that the installer installed; it runs or does not run |

### Rules

- **F0.** The installer is made with Inno Setup.
- **F1.** The application is installed for the current user only, without administrator rights, in `%LOCALAPPDATA%\Programs\Notch`.
- **F2.** The installer has a checkbox `Start Notch at sign-in`, unchecked when no Notch is installed; otherwise, Inno Setup gives its state (F0). When the installation ends, start at sign-in, with the meaning that the [options](options.md) give, is on if the checkbox is checked, and off if it is unchecked.
- **F3.** At the end of the installation, the installer shows a checkbox `Launch Notch`, checked; the application starts if it is checked when the installer closes.
- **F4.** When the application runs, the installation and the uninstallation ask the user to close it.
- **F5.** When the uninstallation ends, start at sign-in is off.
- **F6.** As long as the application runs, the Windows mutex `Notch` exists: it tells the installation and the uninstallation that the application runs (F4).
- **F7.** The application is in the Start menu, under the name `Notch`.

### Data produced

| Data | Possible values |
| --- | --- |
| Start at sign-in | on, off |

## Display

### Elements

None: the windows of the installer, including the checkboxes of F2 and F3, are those of Inno Setup (F0).

### Actions

None: the windows of the installer are those of Inno Setup (F0).

## Tests

In the tests, the mutex of F6 is named `Notch test bench`: the test bench gives this name to the application, so that the tests do not depend on a Notch installed on the machine.

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F6 | The application does not run | The application starts | The mutex `Notch test bench` exists |
| T2 | F6 | The application runs | The user quits the application | The mutex `Notch test bench` does not exist |

Rules that Inno Setup carries out (F0), not tested: F1; F2; F3; F4; F5; F7

Rules that cannot be tested automatically, both checked at the review: F0; the name `Notch` of the mutex of F6

### Edge cases

None
