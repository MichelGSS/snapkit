# Install, update, or uninstall SnapKit

SnapKit ships packages for **Windows**, **macOS**, and **Linux** on the [Releases page](https://github.com/MichelGSS/snapkit/releases) and at [snapkitapp.xyz](https://snapkitapp.xyz/):

| Platform | Package | Best for |
|---|---|---|
| Windows | `SnapKit-<version>-setup.exe` | Most Windows users. Adds SnapKit to the Start menu and keeps your settings between updates. |
| Windows | `SnapKit-<version>-windows-x64.zip` | Portable use on Windows, or computers where you can't run installers. |
| macOS | `SnapKit-<version>-macos.dmg` | Most Mac users. Runs on Apple silicon and Intel, and includes FFmpeg for video recording. |
| macOS | `SnapKit-<version>-macos.zip` | The same `SnapKit.app` without the disk image. |
| Linux | `SnapKit-<version>-linux-amd64.deb` | Debian, Ubuntu, and distributions based on them. |
| Linux | `SnapKit-<version>-linux-x86_64.tar.gz` | Other x86_64 distributions, or use without installing. |

Before you start, check the [system requirements](../reference/requirements-and-limits.md).

## Windows

### Install with the installer

1. Download `SnapKit-<version>-setup.exe` from the [Releases page](https://github.com/MichelGSS/snapkit/releases).
2. Open the file.
3. If Windows shows **Windows protected your PC**, select **More info**, and then select **Run anyway**.

   This message appears because the installer isn't digitally signed yet. You can check `SHA256SUMS.txt` or [build from source](build-from-source.md).

4. Choose the installer language and follow the steps. To add a desktop icon, select **Create a desktop shortcut**.
5. On the last page, keep **Launch SnapKit** selected and select **Finish**.

SnapKit installs to `%LOCALAPPDATA%\Programs\SnapKit`, for your user account only.

### Use the portable zip

1. Download `SnapKit-<version>-windows-x64.zip`.
2. Right-click the file, select **Extract All**, and choose a folder.
3. Open the `SnapKit` folder and run `snapkit.exe`.

Keep the `tesseract`, `ocr-neural`, `onnxruntime`, and `ffmpeg` folders and the `.dll` files next to `snapkit.exe`.

## macOS

The same app runs on Apple silicon and Intel Macs.

1. Download `SnapKit-<version>-macos.dmg`.
2. Open the file and drag `SnapKit.app` into **Applications**.
3. Open SnapKit.
4. If macOS blocks the app, open **System Settings** > **Privacy & Security** and select **Open Anyway**.

   This happens because the app isn't notarized by Apple yet.

5. When macOS asks, allow **Screen Recording**.

SnapKit uses these permissions. macOS asks for the last three the first time a feature needs them:

| Permission | Needed for |
|---|---|
| **Screen Recording** | Every capture and recording |
| **Accessibility** | Scrolling capture |
| **Input Monitoring** | Counting **Enter** as a step in step-by-step capture, and stopping a scrolling capture with **Esc** |
| **Microphone** | Recording your voice |

To change them later, open **System Settings** > **Privacy & Security**.

Text recognition uses the Vision framework built into macOS, so there's nothing else to install.

## Linux (x86_64)

### Debian and Ubuntu

In the folder with the downloaded file, run:

```bash
sudo apt install ./SnapKit-<version>-linux-amd64.deb
```

### Other distributions

Extract the archive and run SnapKit:

```bash
tar -xzf SnapKit-<version>-linux-x86_64.tar.gz
cd SnapKit-<version>-linux-x86_64
./snapkit
```

To add SnapKit to your applications menu, run `./install-desktop.sh` in the extracted folder.

### Optional packages

Some features use programs from your distribution:

| Feature | Packages on Debian and Ubuntu |
|---|---|
| Video recording | `ffmpeg` |
| Text recognition | `tesseract-ocr`, `tesseract-ocr-eng`, `tesseract-ocr-por` |
| Scrolling capture | `xdotool` |

## Update SnapKit

1. Open **Preferences**.
2. Select **Check for updates**.
3. If there's a new version, select **Update now** or **Open the download page**.

**Update now** appears when SnapKit was installed with the Windows installer. SnapKit downloads the new installer, checks it, installs it, and opens again. On macOS, on Linux, and with the portable zip, you download the new package yourself.

To be told about new versions, turn on **Check automatically (once a day)**.

To update by hand:

- **Windows installer:** download the new `setup.exe` and run it. If SnapKit is running in the tray, the installer closes it first.
- **Windows zip or Linux archive:** quit SnapKit, and then extract the new package over the old folder or into a new one.
- **macOS:** quit SnapKit, and then drag the new `SnapKit.app` into **Applications**. macOS may ask for the permissions again.
- **Debian and Ubuntu:** install the new `.deb` the same way as the first one.

Updating keeps your preferences, styles, and library.

## Uninstall SnapKit

### Windows

1. Open **Settings** > **Apps** > **Installed apps**.
2. Find **SnapKit**, select **More options** (**…**), and then select **Uninstall**.

If you used the portable zip, turn off **Start with Windows (in the tray)** in **Preferences**, quit SnapKit, and delete its folder.

### macOS

1. In **Preferences**, turn off **Start at login (in the menu bar)**.
2. Quit SnapKit.
3. Move `SnapKit.app` from **Applications** to the Trash.

### Linux

Turn off **Start with system (in the tray)** in **Preferences** and quit SnapKit. Then run `sudo apt remove snapkit`, or delete the extracted folder.

### Remove your data

Uninstalling doesn't delete your captures, recordings, or preferences. To remove them too, see [Remove everything](../reference/files-and-folders.md#remove-everything).

## Related

- [Customize SnapKit](customize.md)
- [Build SnapKit from source](build-from-source.md)
