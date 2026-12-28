# Troubleshoot common problems

## Windows shows "Windows protected your PC"

The installer isn't digitally signed yet. Select **More info**, and then select **Run anyway**. If you prefer, [build SnapKit from source](build-from-source.md).

## The shortcut doesn't start a capture

- Another app may use the same combination. SnapKit shows **Shortcut … unavailable** in the status bar when it starts. Choose another shortcut in [Preferences](customize.md#change-the-capture-shortcut).
- If you closed SnapKit completely, the shortcut stops working. To keep it always available, turn on **Closing the window keeps SnapKit in the tray** and [start SnapKit when you sign in](customize.md#start-snapkit-when-you-sign-in).
- If you chose **PrintScreen** and the Windows Snipping Tool opens instead, turn off **Use the Print screen key to open screen capture** in **Settings** > **Accessibility** > **Keyboard**.

## SnapKit doesn't open, or opens with a black window

If SnapKit can't start, it shows a **SnapKit could not start** message with the reason, and writes it to the `error.log` file in the [preferences folder](../reference/files-and-folders.md). Include that file when you [report a bug](https://github.com/MichelGSS/snapkit/issues/new/choose).

SnapKit draws its window with OpenGL, which it needs for the transparent capture overlay. Some remote desktop sessions and virtual machines don't provide OpenGL.

- Update your graphics driver.
- In a virtual machine, turn on 3D acceleration.
- In a remote session, run SnapKit on the local computer instead.

If Windows reports that `MSVCP140.dll` or `VCRUNTIME140.dll` is missing, files are missing from the SnapKit folder. Reinstall SnapKit or extract the full zip again, or install the latest [Microsoft Visual C++ Redistributable (x64)](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist).

## Text recognition isn't available

If **Read text** reports that no OCR engine was found, SnapKit can't find Tesseract.

- **Windows:** the `tesseract` and `ocr-neural` folders are missing next to `snapkit.exe`. Reinstall SnapKit, or extract the full zip again.
- **Linux:** [install the Tesseract packages](install.md#optional-packages).

 If you built SnapKit yourself, run the scripts in [Build SnapKit from source](build-from-source.md#add-ocr-and-video).

If **Read as handwriting** reports that the **neural engine** wasn't found, the `onnxruntime` folder is missing. The same fix applies.

## Video recording isn't available

If recording reports that **FFmpeg was not found**, SnapKit can't find FFmpeg.

- **Windows:** the `ffmpeg` folder is missing next to `snapkit.exe`. Reinstall SnapKit, or extract the full zip again.
- **macOS:** drag `SnapKit.app` from the disk image into **Applications** again.
- **Linux:** [install the `ffmpeg` package](install.md#optional-packages).

## A recording has no sound

- Check that **System sound** or **Microphone** was selected in the panel before you selected **Record**.
- If a source fails, SnapKit records without it and shows a warning such as **no microphone found**. Check the device in the system sound settings.
- On macOS, recording the system sound needs version 14.6 or later.

## Scrolling capture stops early or the image looks broken

- Pause videos and animations in the page before you start.
- Don't move the mouse during the capture.
- Select only the part of the window that scrolls.
- Use [panoramic capture](capture-panoramic.md) and scroll by hand.
- On macOS, allow SnapKit in **System Settings** > **Privacy & Security** > **Accessibility**. On Linux, install the `xdotool` package.

The editor's status bar shows why the capture stopped, for example **stopped: the content changed in a way that could not be stitched**.

## The captured area is shifted on a high-DPI monitor

Versions before 0.7.0 could shift the area when monitors use different scaling. [Update SnapKit](install.md#update-snapkit). If it still happens in the latest version, set the same scaling on all monitors in **Settings** > **System** > **Display**, and report the bug with your monitor setup.

## macOS captures show only the wallpaper

SnapKit doesn't have the **Screen Recording** permission. Allow it in **System Settings** > **Privacy & Security**, and then open SnapKit again.

## Still stuck?

[Open an issue](https://github.com/MichelGSS/snapkit/issues/new/choose) on GitHub. Describe what you were doing, what you expected, and what happened, and attach a screenshot. Taking one with SnapKit is encouraged.
