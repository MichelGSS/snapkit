# SnapKit roadmap

SnapKit is a screen capture and annotation tool for Windows, macOS, and Linux, written in Rust with egui.

## Project principles

- **Local by default.** No accounts, servers, or telemetry. SnapKit goes online only to check for updates, when the user asks for it.
- **Original work.** No code, icons, texts, or layouts copied from other products.
- **Lightweight.** One native process, no background services.
- **Native on every platform.** SnapKit uses the system APIs of Windows (Win32), macOS (AppKit and Vision), and Linux (X11, Wayland, and GTK 3).

## Done

| Area | Delivered |
|---|---|
| Capture | Region, window, parts of a window (Windows), full screen, all screens, repeating the last region, captures from the command line, Per-Monitor V2 mixed-DPI accuracy, delay, mouse pointer, optional global shortcuts for every capture mode |
| Pin to screen | Floating always-on-top reference windows (25% to 400% zoom, 20% to 100% opacity, context menu, several at once) |
| Scrolling | Automatic scrolling (vertical, horizontal, both) and panoramic capture |
| Step by step | Click-driven guide capture with editable captions and markers |
| Editor | 20 tools, editable objects, multi-selection (`Ctrl+Click`, `Ctrl+A`, marquee) with alignment and distribution, pasted images as layers (`Ctrl+V`), rounded corners, rotation (45° snap), layer order, alignment guides, eyedropper (`I`), background mockups, styles, image menu, zoom, undo, and redo |
| Quick annotation | In-place annotation, Pin (`P`), eyedropper, move and resize with live preview |
| OCR and privacy | Tesseract (English and Portuguese), neural engine for handwriting, Apple Vision on macOS, and Auto-redact, which covers emails, API keys, passwords, cards, CPF/CNPJ, phone numbers, and IP addresses with a strong, irreversible blur. Blur, Pixelate, and the smart eraser use only the colors around the area |
| Export | PNG, JPEG, WebP, BMP, PDF with one or more pages, and images combined vertically or horizontally |
| Video | MP4 with system sound and microphone, configurable frame rate (15 to 60 FPS), quality presets, cursor toggle, click highlights, countdown, pause, video editor (live preview with audio and waveform, trim, crop, speed from 0.5× to 2×, automatic and manual zooms, click highlights, sped-up or removed stretches, backgrounds and formats, mute, resolution, frame to editor), and GIF export |
| Library | One library for images, MP4s, and GIFs, with file names from a template, with annotations that stay editable, favorites (★), titles, searchable tags, thumbnails, filters, multi-selection (`Ctrl+Click`, `Shift+Click`), batch PDF, export, delete, and copy, drag-and-drop, and Recycle Bin |
| Interface | English and Portuguese, nine themes, home screen with capture cards, tray, and autostart |
| Platforms | Windows 10 and 11 (x64), macOS 12 or later (Apple silicon and Intel), and Linux (x86_64, X11 and Wayland) |
| Distribution | Installers and portable packages, updates verified with SHA-256 (opt-in check), automated builds and checksums (`SHA256SUMS.txt`), MIT license, and third-party notices |

## Next

- Code-signed packages: Authenticode certificate (Windows) and Apple Developer ID notarization (macOS) to remove the operating system's security warnings.
- Optional webcam picture-in-picture overlay during screen recordings.

## Known limitations

See [System requirements and limits](docs/reference/requirements-and-limits.md#known-limitations).

Have an idea? [Open a feature request](https://github.com/MichelGSS/snapkit/issues/new/choose).
