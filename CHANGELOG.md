# Changelog

All notable changes to SnapKit are listed here. The project follows [Semantic Versioning](https://semver.org).

## [Unreleased]

## [0.9.0] - 2026-12-28

### Added

- **Automatic zooms** in the video editor: **Auto zoom** gets closer where you clicked and follows the pointer. Zooms can also be added, moved, and resized by hand above the filmstrip.
- **Background** for recordings: a colored background with a margin, rounded corners, and a shadow, in the original shape, 16:9, 1:1, or 9:16.
- **Highlight clicks** after recording, and **+ Speed up** and **+ Cut out** for a single stretch of the video.
- Videos recorded from this version on have a small `.cursor.json` file next to them, with the path of the pointer and the clicks inside the recorded area. It stays on the computer and is deleted with the video.
- **Direct region capture**: **Preferences** > **Capture** now has three choices for what happens after choosing the region: annotate right there (as before), capture right away (copied and kept in the library, nothing opens), or adjust the area first and open it in the editor. The earlier choice is kept: with quick annotation off, it is the last one.
- **Repeat last region**: captures the area of the last region capture again, in the same place. It's a button in the top bar and an item in the tray menu, with an optional global shortcut. The region is kept after SnapKit closes.
- **Parts of a window** (Windows): during a region capture, the mouse wheel outlines a panel, a button, or another part of the window under the pointer, and a click captures it.
- **Smart eraser**: covers an area and continues the background over it, including gradients and straight lines.
- **File names**: new captures and recordings can be named with the date, the time, the window title, and an automatic number, such as `login-01.png`. Set it in **Preferences** > **Capture**.
- **`snapkit --capture`**: takes a screenshot from a script without opening a window, with options for the area, delay, pointer, folder, and file name.

### Changed

- **Screen recording** on Windows is smoother: areas inside one monitor reach 60 frames per second, where the earlier method got about half with a lot of movement. Colors are also closer to the screen.
- Edited videos are saved with more detail.
- **Auto-redact** covers what it finds with a very strong blur, whatever the active tool. The covered areas can still be moved, resized or deleted, and one undo removes them all.
- **Blur** and **Pixelate** are now safe for private data. They are drawn from the colors around the area and not from what is underneath, so nothing of the original stays in the copied or saved image. Images exported with earlier versions don't change; to replace one, open the capture from the library and save it again.

### Fixed

- **Create GIF** applies the crop and the speed chosen in the video editor. It used to ignore them.
- Sound and picture are aligned by the computer's clock. They could be up to about a tenth of a second apart.
- **Auto-redact** finds values written right after their label with no space, such as `CPF:123.456.789-09`, and addresses separated only by a comma or semicolon.
- **Auto-redact** finds email addresses whose `@` the text recognition reads as `O` or `©`, which happens in small text such as window titles.
- Annotations drawn by dragging start exactly where the mouse button went down. They used to start a few pixels later, so a cover could leave the first letter showing.
- Annotating a **GIF** from the library no longer replaces the animation with a still image. The GIF opens as its first frame, as before, and the annotations are saved as a new PNG capture.
- Two library files created in the same second no longer share a thumbnail and annotation layers when their formats differ (a PNG and a GIF, for example).
- A thumbnail that can't be written no longer prevents the editable annotations of a capture from being saved. The error is still reported.
- The suggested file name for an exported video is now in English when the interface is in English (`-edited.mp4`).

## [0.8.1] - 2026-12-03

### Changed

- **Scrolling capture** is more reliable: the scroll step adapts to each page, slow pages get a few more tries before the capture gives up, and the end of the page is detected more accurately. Pieces line up at 125% and 150% display scale (fractional scroll steps no longer drift or leave seams), and fixed headers, footers and sidebars still appear only once. Floating buttons (chat bubbles, "back to top") still repeat along the capture, as before.

### Fixed

- **Auto-redact** now covers sensitive data it used to miss: whole multi-word values after labels such as `Senha:`/`Password:` (not just the first word), tokens after `Bearer`, CPF/CNPJ numbers without punctuation, partially masked or split by OCR (check digits validated), labeled phone numbers without separators, e-mail addresses split into several pieces, and free-form values after `CPF`, `CNPJ`, `RG`, `E-mail` and `Tel` labels. Words read with low OCR confidence are no longer dropped before the scan. Labels stay visible and plain text (dates, versions, prices) is left alone.
- **Save and export** (PNG, JPEG, WebP, BMP, PDF) write the whole file or nothing: a failure while overwriting no longer destroys the existing file or leaves a truncated one.
- **Very tall captures saved as PDF** (scrolling captures over 65,500 px) now work and open in Chrome, Edge and other common viewers; the image is split into stacked strips on a single page.
- JPEG (over 65,500 px) and WebP (over 16,383 px) captures that exceed the format limit now show a clear error suggesting PNG or PDF instead of an encoder error, and nothing is written.
- Exporting several images to one PDF now says how many files could not be read and were skipped.
- Saving settings, the library index and exports on Windows no longer fails when another program (antivirus, indexer, cloud sync, an image viewer) holds the file for a moment; it retries briefly. A failed save no longer leaves a `.tmp` file behind.
- **Library captures** are flushed to disk before they replace the final file, so a power loss or crash right after a capture can no longer leave an empty or corrupt image in the library.

## [0.8.0] - 2026-11-23

### Added

- **macOS universal release (`SnapKit-0.8.0-macos.dmg` and `.zip`)**: native Apple Silicon (`arm64`) and Intel (`x86_64`) app bundle with bundled universal FFmpeg, Apple Vision built-in OCR (printed text, handwriting, and Auto-redact), AppKit floating pins (`Cmd+C`, Retina scaling, natural scrolling), menu bar tray, and automated bundle verification (`scripts/verify-macos-package.sh`).
- **Linux x86_64 release (`SnapKit-0.8.0-linux-amd64.deb` and `.tar.gz`)**: X11 and Wayland desktop integration (`xcap`, `x11rb` + XFixes cursor, GTK3 floating pins and recording frame, AppIndicator tray, `.desktop` entry and hicolor icons, `flock` single-instance lock, clipboard persistence, and `--self-check`).
- **Multi-platform CI and release pipeline**: automated builds, tests, and packaging for Windows, macOS, and Linux publishing a unified `SHA256SUMS.txt`.

### Changed

- Unified OS-specific code under `src/platform/` (`windows.rs`, `macos.rs`, `linux.rs`).
- Switched Windows ONNX Runtime fetcher (`scripts/fetch-onnxruntime.ps1`) to Microsoft's official NuGet package (`Microsoft.ML.OnnxRuntime` 1.31.1) and added retries to `scripts/fetch-ffmpeg.ps1`.

## [0.7.0] - 2026-11-19

### Added

- **Pin to screen**: float any capture as an always-on-top reference window (**📌 Pin** in the editor and library, or **P** in quick annotation) with cursor-anchored mouse-wheel zoom (`25%` to `400%`), **Ctrl** + wheel opacity (`20%` to `100%`), a right-click context menu, **Ctrl+C** copy, and multiple simultaneous pins.
- **Smart sensitive-data Auto-redact**: one-click local OCR detection (**🔒 Auto-redact**) of emails, API keys and tokens, passwords, credit cards (Luhn-checked), CPF/CNPJ numbers, phone numbers and IP addresses, covering matches with editable Blur or Pixelate boxes in a single undo step.
- **Editor**:
  - Multi-selection (**Ctrl+Click**, **Shift+Click**, **Ctrl+A** and rubber-band marquee drag) with an alignment and distribution toolbar (left, horizontal center, right, top, vertical middle, bottom, distribute horizontally and distribute vertically) plus group move, recolor, duplicate and delete.
  - Paste any clipboard image onto the canvas as a movable, resizable and rotatable layer (**Ctrl+V** or **Image** > **Paste image as layer**).
  - Adjustable corner radius (`0` to `64 px`) for rectangles, annotation rotation with **Shift** 45° snap, Z-order layer reordering (**[** / **]**, **Shift+[** / **Shift+]**), canvas eyedropper (**I**), smart alignment guides, and **Beautifier** gradient background mockups.
- **Multi-format and multi-page PDF export**: save captures as **PNG**, **JPEG**, **WebP**, **BMP** or **PDF** (**Ctrl+S**), plus batch multi-page PDF export and vertical or horizontal image stitching in the library.
- **Integrated video editor and recording**: visual filmstrip timeline, 60 FPS raw-RGBA preview with synchronized live audio playback and an audio waveform overlay, area crop, playback speed (`0.5×` to `2.0×`), resolution scaling, frame-to-editor capture, configurable recording FPS (`15` to `60`), quality presets and countdown, optional animated mouse-click highlights, and native Per-Monitor V2 DPI accuracy across mixed-scaling monitors.
- **Library and global shortcuts**: unified image, MP4 and GIF library with persistent editable annotation layers when reopening captures, favorites (**★**), custom titles and searchable tags, multi-selection (**Ctrl+Click** / **Shift+Click**), native OLE file drag-and-drop (`CF_HDROP`) into other apps, and optional global shortcuts for every capture mode.
- **Release CI**: automated GitHub Actions release workflow (`.github/workflows/release.yml`) that fetches vendor binaries, runs the locked test suite, builds the portable zip and Inno Setup installer, generates `SHA256SUMS.txt`, and publishes GitHub Releases on version tags.

### Changed

- **Redesigned desktop UI**: embedded **Inter** typography (`Regular` and `SemiBold`), custom rasterized vector icons (`src/icons.rs`), a 4-surface color palette across all 9 themes with automatic Windows DWM title bar tinting, a collapsible compact 50 px tool rail, elevated library cards with hover actions, a redesigned home empty state, and sectioned **Preferences** with live `3×3` theme swatches.
- **New app icon and brand assets**: new sunset-lens squircle application icon across the Windows executable, taskbar, system tray, SVG logo, and dark/light README banners.

## [0.6.0] - 2026-11-13

### Added

- **Preferences** > **Updates**: the installed version, a **Check for updates** button and **Update now**, which downloads the new installer from GitHub, checks its SHA-256 checksum, installs it and opens SnapKit again. A portable copy opens the download page instead.
- **Check automatically (once a day)**, off by default. It only tells you about a new version, with a **⬆ Version** button in the top bar; nothing is installed without a click.

### Changed

- SnapKit can now go online, only to check for updates, and only when you ask it to. Nothing but its name and version is sent.

## [0.5.3] - 2026-11-13

### Fixed

- SnapKit didn't open on computers whose processor has no AVX2 (older processors, and many Pentium and Celeron models). The neural OCR runtime, ONNX Runtime, was built into `snapkit.exe` in a variant that needs AVX2. It's now Microsoft's official `onnxruntime.dll`, which works on any 64-bit processor and is loaded only when the neural engine is used: **Read as handwriting**, or **Read text** when Tesseract isn't available.
- SnapKit didn't open on a Windows without the Visual C++ runtime. The packages now include it.
- If SnapKit closed during a recording (**Quit** in the tray, or a crash), FFmpeg went on recording the screen in the background. It now ends together with SnapKit.
- Opening a very tall image, such as a long scrolling capture, closed SnapKit when the image was taller than the graphics card's texture limit (16,384 or 32,768 pixels, depending on the card). The editor now shows it reduced; copies and saved files keep the full size.
- Videos in Chrome, Edge and Firefox paused while a region was being selected: the browser took the selection layer for a window covering it. The layer no longer counts as one.
- Opening SnapKit while it was already running (from the Start menu while it was in the tray, for example) started a second copy, with a second tray icon, no shortcut, and a library index that each copy saved over the other's. The second launch now brings up the copy already running, or starts a capture there with `--select`.
- With **Start with Windows** (`--minimized`), the window opened instead of staying in the tray.
- A capture taken before the window was ever shown left the window the size of every monitor afterwards.
- A damaged or hand-edited `config.json` or `index.json` (cut short, or saved with a byte order mark) silently reset the preferences or emptied the library, and the next save made it permanent. Both files are now written in one step, a byte order mark is accepted, a file that can't be read is kept aside as `.bad`, and the library finds again the captures in its folder that its index lost.
- A failure inside a background job (text recognition, scrolling capture, GIF) could leave SnapKit busy until restarted: no more captures from the shortcut, or **Read text** disabled. It's now reported as an error.
- Captures that couldn't be saved to the library (a full disk, for example) failed without a word. The status bar now says so.
- If SnapKit can't start, it now shows a message with the reason and writes it to `%APPDATA%\SnapKit\error.log`, instead of closing without a word. An error while it's running gets its own message.

### Changed

- `snapkit.exe` went from 46 MB to 25 MB, and it no longer depends on DirectML.

## [0.5.2] - 2026-11-12

First public release.

### Capture

- Region, window, full screen and all-screens capture with a live, non-freezing overlay, window detection and a pixel magnifier.
- Adjustable region: move it, resize it with eight handles and confirm with **Enter**, **Ctrl+C**, a double-click or **Capture**.
- Automatic scrolling capture (vertical, horizontal or both) with fixed header and footer detection.
- Panoramic capture: scroll by hand in any direction and SnapKit stitches the result.
- Step-by-step capture: each click and **Enter** becomes a numbered, captioned shot in a single guide.
- Capture delay (3, 5 or 10 seconds) and an option to include the mouse pointer.

### Annotate

- Quick annotation right on the screen: annotate the capture in place and press **Enter** to copy it. The capture can be moved and resized while keeping its annotations.
- Editor with 19 tools: select, eraser, arrow, line, rectangle, ellipse, pen, text, callout, step, stamp, highlighter, spotlight, magnifier, pixelate, blur, crop, cut out and grab text.
- Every annotation stays editable until the image is copied or saved.
- Styles, plus rotate, flip, resize, border and drop shadow.

### Text, video and library

- Text recognition with Tesseract (English and Portuguese), layout-preserving output and a neural engine for handwriting.
- Screen recording to MP4 with system sound and microphone, pause and resume, frame-accurate trimming and GIF export.
- Capture library with thumbnails, search by window title or date, and deletion to the Recycle Bin.

### Interface

- English and Portuguese interface, following the Windows language by default.
- Nine color themes, a configurable global shortcut, tray icon and start with Windows.
- Windows no longer flash on the screen when a capture starts or ends.

[Unreleased]: https://github.com/MichelGSS/snapkit/compare/v0.9.0...HEAD
[0.9.0]: https://github.com/MichelGSS/snapkit/releases/tag/v0.9.0
[0.8.1]: https://github.com/MichelGSS/snapkit/releases/tag/v0.8.1
[0.8.0]: https://github.com/MichelGSS/snapkit/releases/tag/v0.8.0
[0.7.0]: https://github.com/MichelGSS/snapkit/releases/tag/v0.7.0
[0.6.0]: https://github.com/MichelGSS/snapkit/releases/tag/v0.6.0
[0.5.3]: https://github.com/MichelGSS/snapkit/releases/tag/v0.5.3
[0.5.2]: https://github.com/MichelGSS/snapkit/releases/tag/v0.5.2
