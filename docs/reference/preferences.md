# Preferences

The **Preferences** icon at the right end of the top bar opens the **Preferences** window. Changes are saved immediately to [`config.json`](#configjson). Shortcuts are saved when you select **Apply shortcuts**.

| Section | Setting | Values | Default |
|---|---|---|---|
| **Appearance** | **Language:** | **English**, **Português** | The system language |
| | **Interface theme (updates colors right away):** | See [Interface themes](#interface-themes) | **Default** |
| **Shortcuts** | **Global capture shortcut (region)** | See [Global capture shortcut](#global-capture-shortcut) | **Alt+Shift+S** |
| | **Shortcuts for other modes** | One shortcut for each mode | Off |
| **Capture** | **After choosing the region:** | See [After choosing the region](#after-choosing-the-region) | **Annotate right there (Enter copies)** |
| | **Name of new files:** | Text and [placeholders](#file-name-placeholders) | `{date}_{time}` |
| **System** | **Closing the window keeps SnapKit in the tray** | On or off | On |
| | **Start with Windows (in the tray)** | On or off | Off |
| **Updates** | **Check automatically (once a day)** | On or off | Off |

The labels of the **System** options change with the operating system. See [Start at sign-in](#start-at-sign-in).

## Global capture shortcut

Starts a region capture from any app.

- **Modifiers:** **Ctrl**, **Alt**, **Shift**, and **Win**, in any combination. On macOS: **Control**, **Option**, **Shift**, and **Command**.
- **Keys:** **A** to **Z**, **0** to **9**, **F1** to **F12**, and **PrintScreen** (not on macOS).
- A letter or digit needs at least one of **Ctrl**, **Alt**, or **Win**, so it doesn't block normal typing. Function keys and **PrintScreen** can be used alone.

**Apply shortcuts** registers the new combination. If the system or another app already uses it, SnapKit keeps the previous shortcut and shows a message.

**Shortcuts for other modes** follows the same rules for **Full screen**, **All screens**, **Scrolling**, **Panoramic**, **Step by step**, **Video**, and **Repeat last region**.

## After choosing the region

This setting applies to region captures and to **Repeat**.

| Option | When you release the mouse | Where the capture goes |
|---|---|---|
| **Annotate right there (Enter copies)** | The capture stays on the screen with the quick annotation toolbar | Clipboard and library when you press **Enter** |
| **Capture right away (copies immediately)** | The shot is taken | Clipboard and library. Nothing opens. |
| **Adjust the area first (opens in the editor)** | You can move and resize the area, and confirm with **Enter** | Clipboard, library, and editor |

With a capture delay, the capture always opens in the editor. **Repeat** never asks you to adjust the area.

## File name placeholders

**Name of new files:** sets the names of new captures, recordings, and GIFs in the library, and the name that **Save…** suggests. It doesn't rename existing files.

| Placeholder | Becomes | Example |
|---|---|---|
| `{date}` | The date | `2026-11-10` |
| `{time}` | The time | `14-05-32` |
| `{title}` | The title of the window that was in use, up to 60 characters | `Sign in` |
| `{n}`, `{nn}`, `{nnn}` | The next number, with at least one, two, or three digits | `1`, `01`, `001` |

- The number is one more than the highest number among the files with the same name in the folder.
- If a name without a number is already taken, SnapKit adds `_2`, `_3`, and so on.
- Characters that a file name can't have, such as `:` and `/`, become spaces.
- **Reset** goes back to `{date}_{time}`.

## Start at sign-in

| System | Label | Where it's stored |
|---|---|---|
| Windows | **Start with Windows (in the tray)** | An entry named `SnapKit` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` |
| macOS | **Start at login (in the menu bar)** | `~/Library/LaunchAgents/io.github.michelgss.snapkit.plist` |
| Linux | **Start with system (in the tray)** | `~/.config/autostart/snapkit.desktop` |

This setting isn't stored in `config.json`.

## Updates

The **Updates** section shows the installed version.

- **Check for updates** asks GitHub for the latest version. Only SnapKit's name and version are sent.
- When a newer version is out, this section shows **Version x.y.z is available.**, and a **Version x.y.z** button appears in the top bar.
- **Update now** downloads the installer, checks it against the SHA-256 checksum published with the release, installs it, and opens SnapKit again. Your preferences, styles, and library are kept. It appears only when SnapKit was installed with the Windows installer.
- **Open the download page** appears instead on macOS, on Linux, and in portable copies.
- **What's new** opens the release notes.
- **Check automatically (once a day)** does the same check in the background, at most once a day. It only tells you about a new version. Nothing is installed without a click from you.

See [Why SnapKit is 100% local](../explanation/local-first.md#updates).

## Interface themes

| Theme | Look |
|---|---|
| **Default** | Dark graphite with an orange accent |
| **Dracula** | Dark purple background, lilac accent |
| **Nord** | Steel blue background, ice blue accent |
| **One Dark** | Dark gray background, blue accent |
| **Monokai** | Greenish black background, pink accent |
| **Gruvbox Dark** | Warm gray background, orange accent |
| **Tokyo Night** | Night blue background, light blue accent |
| **Catppuccin Mocha** | Purplish blue background, light lilac accent |
| **Solarized Light** | The only light theme: beige background, blue accent |

The accent color is used for selections, links, the capture frame, and the handles in the editor.

## Settings saved outside the Preferences window

SnapKit also remembers these choices in the same file:

| Setting | Where you change it | Default |
|---|---|---|
| Capture delay | **Options** > **Wait before capturing** | No delay |
| Include the mouse cursor | **Options** > **Include the mouse cursor** | Off |
| Record system sound | Video panel > **System sound** | On |
| Record microphone | Video panel > **Microphone** | Off |
| Show the pointer in recordings | Video panel > **Cursor** | On |
| Highlight clicks in recordings | Video panel > **Clicks** | Off |
| Frame rate | Video panel | 30 fps |
| Quality | Video panel | **High** |
| Countdown | Video panel | **Countdown 3s** |
| Styles | Editor > **Styles** | None |

## config.json

`config.json` is a plain JSON file in the [preferences folder](files-and-folders.md). You can back it up or copy it to another computer. If it's missing, SnapKit starts with the defaults. If it can't be read, SnapKit also keeps the old file as `config.json.bad`. Missing fields take their defaults.

```json
{
  "hotkey": { "ctrl": false, "alt": true, "shift": true, "win": false, "key": "S" },
  "mode_hotkeys": {
    "full_screen": null,
    "all_screens": null,
    "scrolling": null,
    "panoramic": null,
    "steps": null,
    "video": null,
    "last_region": null
  },
  "delay_secs": 0,
  "include_cursor": false,
  "close_to_tray": true,
  "record_system_audio": true,
  "record_microphone": false,
  "video_fps": 30,
  "video_quality": "High",
  "video_cursor": true,
  "video_highlight_clicks": false,
  "video_countdown": 3,
  "after_region": "annotate",
  "file_name": "{date}_{time}",
  "last_region": null,
  "styles": [],
  "theme": "Padrão",
  "language": "en",
  "check_updates": false,
  "last_update_check": 0
}
```

| Field | Type | Description |
|---|---|---|
| `hotkey` | object | Modifier flags and the key name, as listed in [Global capture shortcut](#global-capture-shortcut) |
| `mode_hotkeys` | object | One shortcut for each of the other modes, in the same format as `hotkey`, or `null` when it's off |
| `delay_secs` | number | Capture delay in seconds: `0`, `3`, `5`, or `10` |
| `include_cursor` | boolean | Draw the mouse pointer in captures |
| `close_to_tray` | boolean | Closing the window hides SnapKit instead of quitting |
| `record_system_audio` | boolean | Record system sound in videos |
| `record_microphone` | boolean | Record the microphone in videos |
| `video_fps` | number | Frames per second: `15`, `24`, `30`, or `60` |
| `video_quality` | string | `Standard`, `High`, or `Ultra` |
| `video_cursor` | boolean | Show the mouse pointer in recordings |
| `video_highlight_clicks` | boolean | Highlight mouse clicks in recordings |
| `video_countdown` | number | Countdown before a recording, in seconds: `0`, `3`, or `5` |
| `after_region` | string | What happens after you choose the region: `annotate`, `copy`, or `adjust`. It replaces `quick_annotate`, which SnapKit still reads from older files. |
| `file_name` | string | The name of new files, with [placeholders](#file-name-placeholders) |
| `last_region` | array or `null` | The area of the last region capture, in screen pixels: left, top, right, and bottom |
| `styles` | array | Saved editor styles |
| `theme` | string | Theme identifier. The identifiers are the Portuguese names, so a choice holds in both languages: `Padrão` (Default), `Dracula`, `Nord`, `One Dark`, `Monokai`, `Gruvbox Escuro`, `Tokyo Noite`, `Catppuccin Mocha`, `Solarized Claro`. |
| `language` | string or `null` | `pt` or `en`. `null` means "follow the system language". |
| `check_updates` | boolean | Check for a new version once a day |
| `last_update_check` | number | When updates were last checked, in seconds since 1970 |

## Related

- [Customize SnapKit](../how-to/customize.md)
- [Files and folders](files-and-folders.md)
