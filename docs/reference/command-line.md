# Command-line options

SnapKit accepts a few options. They're useful for shortcuts, scripts, and testing. The program is `snapkit.exe` on Windows and `snapkit` on macOS and Linux.

| Option | What it does |
|---|---|
| *(none)* | Opens the SnapKit window. |
| `--minimized` | Starts hidden in the system tray, or in the menu bar on macOS. SnapKit uses this option when it starts at sign-in. |
| `--select` | Opens straight into a region capture. |
| `--test-capture <file.png>` | Captures the monitor under the pointer, including the pointer, saves it to `<file.png>`, and exits without opening a window. The exit code is `0` on success and `1` on error. |
| `--self-check` | Prints the version, the FFmpeg and H.264 encoder in use, and the available OCR engines, and then exits. |
| `--quit` | Asks the running copy of SnapKit to quit. |

Only one SnapKit runs at a time. Starting it again affects the copy that's already running:

- With no options, its window opens.
- With `--select`, it starts a region capture.
- With `--minimized`, nothing happens.

Copies with different [preferences folders](files-and-folders.md) count as different.

## Examples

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

- [Build SnapKit from source](../how-to/build-from-source.md)
