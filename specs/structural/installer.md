# Installer

The installer installs, updates and uninstalls the production version of the application. It relies on the [application](app.md) and on the [options](options.md).

## Decisions

- **D1.** The installer shall be made with Inno Setup. Verification: Review.
- **D2.** The script of the installer shall be `installer/notch.iss`, at the root of the repository. Verification: Review.
- **D3.** The installer shall have the version of the `notch` crate. Verification: Review.
- **D4.** The executable of the installer shall have the icon `assets/notch.ico`, at the root of the repository. Verification: Inno Setup.
- **D5.** The executable of the installer shall be named `notch-setup-<version>.exe`, where `<version>` is the version of the installer. Verification: Inno Setup.
- **D6.** The installer shall have the `AppId` `{078E982D-0EB8-4E3D-8203-856ECBB69E6C}` of Inno Setup. Verification: Review.

## Function

### Rules

- **F1.** The installer shall install the application for the current user, without administrator rights. Verification: Inno Setup.
- **F2.** The installer shall install the application in the folder `Notch` of the folder that Inno Setup gives to the programs of the current user. Verification: Inno Setup.
- **F3.** The installer shall not let the user choose the installation folder. Verification: Inno Setup.
- **F4.** If the production version of the application runs when the installer installs it, then the installer shall close it without asking the user. Verification: Review.
- **F5.** When the installation ends, the installer shall start the application without asking the user. Verification: Inno Setup.
- **F6.** If the production version of the application runs when the installer uninstalls it, then the installer shall close it without asking the user. Verification: Review.
- **F7.** When the installer uninstalls the application, the installer shall delete the settings file of the production version, with its folder. Verification: Inno Setup.
- **F8.** When the installer uninstalls the application, the installer shall delete the startup entry of the production version. Verification: Inno Setup.
- **F9.** When the installer uninstalls the application, the installer shall leave the credentials of the production version in the Credential Manager of Windows. Verification: Review.
- **F10.** If a window of the class `NotchIsland` exists when the installer installs the application, then the installer shall close the program of this window without asking the user. Verification: Review.
