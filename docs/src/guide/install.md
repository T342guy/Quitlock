---
title: "Installing"
description: Put QuitLock's desktop app or command-line tool on your computer, with adb.
---

> [!TIP]
> **In short:** download the QuitLock desktop app for your computer, and install Google's free adb tool. You do not install anything on the phone yourself: setup does that.

New to QuitLock? [Getting started](getting-started.md) walks through installing and setting up, step by step.

QuitLock comes in two programs for your computer. They do the same job and use the same keys, so you can switch between them at any time:

- **The desktop app** (`quitlock-gui`): a normal window with buttons. Choose this if you are not used to a terminal.
- **The command-line tool, or CLI** (`quitlock`): typed commands in a terminal. It also does a few extra things, such as a live view of the phone and writing a change to a file instead of sending it ([What needs the CLI](desktop-app.md#what-needs-the-cli)).

## With the desktop app

1. **Download it** from the [releases page](https://github.com/T342guy/Quitlock/releases):
   - Windows: `quitlock-gui-<version>-windows-x86_64.exe`
   - Linux: `quitlock-gui-<version>-linux-x86_64`
2. **Install adb**, Google's tool for talking to Android phones over USB:
   - **Windows:** open a terminal (search the Start menu for *Terminal* or *PowerShell*) and run `winget install Google.PlatformTools`. Or download **SDK Platform-Tools for Windows** from [developer.android.com](https://developer.android.com/tools/releases/platform-tools), unzip it, and add the `platform-tools` folder to your `Path` (search the Start menu for *Edit the system environment variables*).
   - **Linux:** install your distribution's package: `android-tools` on Fedora and Arch, `adb` on Debian and Ubuntu.
3. **Start the desktop app.** On Windows, double-click the file; Windows may warn that it is from an unknown publisher (choose **More info**, then **Run anyway**). On Linux, make it runnable first (in a terminal, `chmod +x quitlock-gui-*`, or tick "Allow executing as program" in its file properties), then open it.

Then go on to [Setting up a phone](setup.md).

> [!NOTE]
> **Linux:** an armed phone is reached over the USB accessory, which needs a one-off permission rule. When a connection fails for want of it, the desktop app's Phone page shows the rule and offers **Allow USB access…**, which asks for your password in a window and writes it ([USB access on Linux](desktop-app.md#usb-access-on-linux)). The CLI's `quitlock setup --udev` does the same in a terminal.

## With the command line

Releases are on the project's [GitHub releases page](https://github.com/T342guy/Quitlock/releases):

| File | What it is |
|---|---|
| `quitlock-<version>.apk` | The phone app |
| `quitlock-<version>-linux-x86_64` | The command-line tool for Linux |
| `quitlock-<version>-windows-x86_64.exe` | The command-line tool for Windows |
| `quitlock-gui-<version>-linux-x86_64` | The desktop app for Linux |
| `quitlock-gui-<version>-windows-x86_64.exe` | The desktop app for Windows |
| `SHA256SUMS` | Checksums of all of them |

1. **Check the downloads:** `sha256sum -c SHA256SUMS --ignore-missing`. [Releasing](../dev/releasing.md) shows how to check further, down to rebuilding a release from the source.
2. **Put the CLI on your path,** named `quitlock` (`quitlock.exe` on Windows). On Linux: `chmod +x` it and move it to `~/.local/bin/quitlock`.
3. **Get adb** (Android's platform tools) for setting the phone up. Both programs find it on your path; the CLI also takes `--adb <path>`. After setup, Linux needs no adb at all.
4. **Linux only:** let your user open the phone over USB. `quitlock setup` offers this when it is needed; on its own, run `quitlock setup --udev`. It shows a udev rule for `/etc/udev/rules.d/70-quitlock.rules` and, if you agree, writes it with `sudo`. Unplug the phone and plug it in again afterwards.

You do not need to install the APK yourself: `quitlock setup` (or `quitlock provision`, or the desktop app's Set up page) installs it, and refuses a QuitLock APK that is not signed with the release key. It can also download the app itself: the release of the same version as the program, checked against its `SHA256SUMS` (the latest release, with a warning, if there is no release of that version).

Then: [Setting up a phone](setup.md).
