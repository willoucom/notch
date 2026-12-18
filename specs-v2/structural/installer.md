# Installer

The installer is a standard Windows installer, made with Inno Setup, which installs and uninstalls the application under the name `Notch`; its windows are those of Inno Setup. This spec describes only what is specific to the application.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Installed application | Windows | none, or any version of Notch that the installer installed; it runs or does not run |
| Previous choice | Previous installation | the state of the checkbox `Start Notch at sign-in` when the previous installation ended without stopping: checked or unchecked; none when there was no installation, or when the application was uninstalled since |

### Rules

- **F1.** The application is installed for the current user only, without administrator rights. Its folder is the one of the installed application or, when there is none, `%LOCALAPPDATA%\Programs\Notch`.
- **F2.** When the installer starts, its checkbox `Start Notch at sign-in` has the state of the previous choice, and is unchecked when there is none. When the installation ends without stopping, start at sign-in, with the meaning that the [options](options.md) give, is on if the checkbox is checked, and off if it is unchecked.
- **F3.** When a version of Notch that the installer installed is already installed, the application of the installer replaces it.
- **F4.** When the installed application runs, the installation and the uninstallation ask the user to close it: they continue once it is closed, and stop if the user cancels.
- **F5.** When the uninstallation ends, start at sign-in is off.
- **F6.** The installation and the uninstallation leave the settings folder, `%APPDATA%\Notch`, unchanged.
- **F7.** As long as the application runs, the Windows mutex `Notch` exists. It tells the installation and the uninstallation that the application runs.

### Data produced

| Data | Possible values |
| --- | --- |
| Start at sign-in | on, off |
| Installed application | none, the application of the installer, or the installed application unchanged when the installation stops |

## Display

### Elements

None

### Actions

None

## Tests

In the tests, the Windows mutex `Notch` is the one of the test bench: a mutex whose name the test bench gives to the application, and that no other application creates.

| Test | Rules | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F7 | The application does not run | The application starts | The Windows mutex `Notch` exists |
| T2 | F7 | The application runs | The user quits the application | The Windows mutex `Notch` does not exist |

Rules that a third-party tool carries out: F1; F2; F3; F4; F5; F6; the second sentence of F7

Rules that cannot be tested automatically: None

### Edge cases

None
