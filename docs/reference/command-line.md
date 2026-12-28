# Command-line options

SnapKit accepts a few options. They're useful for shortcuts, scripts, and testing. The program is `snapkit.exe` on Windows and `snapkit` on macOS and Linux.

| Option | What it does |
|---|---|
| *(none)* | Opens the SnapKit window. |
| `--minimized` | Starts hidden in the system tray, or in the menu bar on macOS. SnapKit uses this option when it starts at sign-in. |
| `--select` | Opens straight into a region capture. |
| `--capture` | Takes a screenshot and exits without opening a window. See [Capture without opening a window](#capture-without-opening-a-window). |
| `--test-capture <file.png>` | Captures the monitor under the pointer, including the pointer, saves it to `<file.png>`, and exits without opening a window. The exit code is `0` on success and `1` on error. |
| `--self-check` | Prints the version, the FFmpeg and H.264 encoder in use, and the available OCR engines, and then exits. |
| `--quit` | Asks the running copy of SnapKit to quit. |

Only one SnapKit runs at a time. Starting it again affects the copy that's already running:

- With no options, its window opens.
- With `--select`, it starts a region capture.
- With `--minimized`, nothing happens.

Copies with different [preferences folders](files-and-folders.md) count as different.

## Capture without opening a window

`--capture` saves a screenshot and prints the full path of the file. It works whether SnapKit is running or not, and it doesn't add the image to the library. With no other options, it captures the monitor the pointer is on and saves it in the current folder.

| Option | What it does |
|---|---|
| `--region <x,y,width,height>` | Captures this area, in screen pixels. The top-left corner of the main monitor is `0,0`, and monitors to the left of it or above it have negative values. The minimum size is 4 × 4 pixels. |
| `--region last` | Captures the area of the last region capture made in SnapKit. |
| `--all-screens` | Captures every monitor in one image. |
| `--delay <seconds>` | Waits before the capture, up to 3,600 seconds. |
| `--cursor` | Includes the mouse pointer. |
| `--output <file>` | Saves to this file and replaces it if it exists. |
| `--folder <folder>` | Saves a new file in this folder, which is created if needed. It never replaces a file. |
| `--name <name>` | The name of the new file, with the same [placeholders](preferences.md#file-name-placeholders) as in Preferences. Without it, SnapKit uses the name set in Preferences. |

The extension sets the format: `.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp`, or `.pdf`. In `--name`, the extension is optional and the default is PNG. Use either `--output`, or `--folder` and `--name`.

| Exit code | Meaning |
|---|---|
| `0` | The file was saved. |
| `1` | The capture failed, or the file couldn't be saved. |
| `2` | An option is missing a value or isn't valid. |

> [!NOTE]
> On Windows, PowerShell doesn't wait for programs that have a window, and SnapKit is one of them. To make a script wait, read the path, and get the exit code in `$LASTEXITCODE`, add `| Write-Output` to the command.

## Examples

Capture an area 1280 × 720 pixels in size into numbered files, `login-01.png`, `login-02.png`, and so on:

```powershell
$snapkit = "$env:LOCALAPPDATA\Programs\SnapKit\snapkit.exe"
$file = & $snapkit --capture --region 0,0,1280,720 --folder shots --name "login-{nn}" | Write-Output
```

Start a region capture from a desktop shortcut or a launcher:

```powershell
& "$env:LOCALAPPDATA\Programs\SnapKit\snapkit.exe" --select
```

Check that screen capture works on a machine, for example after a driver update:

```powershell
& "$env:LOCALAPPDATA\Programs\SnapKit\snapkit.exe" --test-capture "$env:TEMP\snapkit-test.png"
```

## Environment variables

| Variable | Effect |
|---|---|
| `SNAPKIT_DEBUG_VISIBLE` | When set, SnapKit's own windows aren't excluded from screen captures. Used to photograph the capture overlay while developing. |
| `SNAPKIT_FFMPEG_DIR` | A folder where SnapKit looks for FFmpeg. |
| `CI` | When set, tests that need the real screen, OCR engines, or FFmpeg are skipped. Only affects `cargo test`. |

## Related

- [Keep documentation screenshots up to date](../how-to/keep-screenshots-up-to-date.md)
- [Build SnapKit from source](../how-to/build-from-source.md)
