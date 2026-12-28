# Files and folders

SnapKit keeps everything on your computer, in ordinary files and folders you can open, back up, or delete.

| What | Windows | macOS | Linux |
|---|---|---|---|
| Preferences and error log | `%APPDATA%\SnapKit` | `~/Library/Application Support/SnapKit` | `~/.config/SnapKit` |
| Library of captures and recordings | `Pictures\SnapKit` | `~/Pictures/SnapKit` | `~/Pictures/SnapKit` |
| Program | `%LOCALAPPDATA%\Programs\SnapKit` | `/Applications/SnapKit.app` | `/usr/lib/snapkit` (`.deb`) |

If an older version saved recordings in a `SnapKit` folder inside your Videos folder (Movies on macOS), they stay there.

## Capture library

| File | Contents |
|---|---|
| `<name>.png` | The final image, with annotations. This is the file you copy, export, or drag from the library. |
| `<name>.base.png` | The original capture, without annotations, covers, crops, or cuts. Present only for captures you annotated or edited. |
| `<name>.snap.json` | The annotations of that capture, so they stay editable. Present together with `.base.png`. |
| `<name>.mp4`, `<name>.gif` | Recordings, clips, and GIFs |
| `<name>.cursor.json` | Where the pointer was and where you clicked during that recording, inside the recorded area. The video editor uses it to suggest zooms and to highlight clicks. You can delete it; the video stays as it is. |
| `.miniaturas` | Thumbnails |
| `index.json` | Titles, dates, sizes, tags, and favorites |

> [!WARNING]
> A `.base.png` file shows everything you covered or removed in the editor. If you sync, zip, or share the whole library folder, those originals go with it. To share an image, copy or export it from SnapKit.

## File names

These are the default names. You can change them in [Preferences](preferences.md#file-name-placeholders).

| File | Name pattern | Example |
|---|---|---|
| Capture | `<year>-<month>-<day>_<hour>-<minute>-<second>.png` | `2026-11-10_14-05-32.png` |
| Second capture in the same second | Same, with a suffix | `2026-11-10_14-05-32_2.png` |
| Recording | `<year>-<month>-<day>_<hour>-<minute>-<second>.mp4` | `2026-11-10_14-10-03.mp4` |
| Clip saved to the library | Same as a recording, with the time you saved it | `2026-11-10_14-12-40.mp4` |
| GIF | Same, with `.gif` | `2026-11-10_14-13-05.gif` |

While a recording is in progress, SnapKit also writes temporary files next to it (`.video.mp4`, `.audio.wav`, `.part1.mp4`, and so on). They're removed when the recording is saved.

## Back up or move your library

Copy the whole `SnapKit` folder in your Pictures folder, including the `.miniaturas` folder and `index.json`. To restore it, copy it back while SnapKit is closed.

When SnapKit starts, it matches the index with the folder:

- Captures whose file is gone are removed from the list.
- PNG, MP4, and GIF files named like a capture, such as `2026-11-10_14-05-32.png`, are added to the list. Files you named another way in Preferences are added too, as long as their thumbnail is still in `.miniaturas`. Other files are ignored.
- An index that can't be read is kept as `index.json.bad`, and SnapKit creates a new one.

## Remove everything

1. [Uninstall SnapKit](../how-to/install.md#uninstall-snapkit).
2. Delete the preferences folder and the library folder listed at the top of this page.
3. If you used a version that saved recordings in your Videos or Movies folder, delete the `SnapKit` folder there too.

If SnapKit starts when you sign in, turn that option off before you uninstall. It's the only thing SnapKit saves outside these folders. See [Start at sign-in](preferences.md#start-at-sign-in).

## Related

- [Find, reopen, and delete captures in the library](../how-to/library.md)
- [Why SnapKit is 100% local](../explanation/local-first.md)
