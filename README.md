<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img alt="SnapKit: capture, annotate, and document your screen. 100% local, free, and open source." src="assets/banner-light.svg" width="100%">
  </picture>
</p>

<p align="center">
  <b>The screen capture tool for people who write documentation.</b><br>
  Powerful, free, and lightweight. Runs 100% on your computer: no account, no cloud, no telemetry.
</p>

<p align="center">
  <a href="https://github.com/MichelGSS/snapkit/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/MichelGSS/snapkit?style=flat-square&color=FF8A4C&label=release"></a>
  <a href="https://github.com/MichelGSS/snapkit/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/MichelGSS/snapkit/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-2F81F7?style=flat-square"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square">
  <img alt="macOS 12+ Universal" src="https://img.shields.io/badge/macOS-12%2B%20Universal-000000?style=flat-square">
  <img alt="Linux x86_64" src="https://img.shields.io/badge/Linux-x86__64-FCC624?style=flat-square&logoColor=000">
  <img alt="Written in Rust" src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/MichelGSS/snapkit/releases/latest"><b>⬇️ Download</b></a>
  &nbsp;·&nbsp;
  <a href="https://snapkitapp.xyz/"><b>🌐 Website</b></a>
  &nbsp;·&nbsp;
  <a href="docs/README.md"><b>📖 User guide</b></a>
  &nbsp;·&nbsp;
  <a href="#-features"><b>✨ Features</b></a>
  &nbsp;·&nbsp;
  <a href="#-faq"><b>❓ FAQ</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/MichelGSS/snapkit/issues/new/choose"><b>🐞 Report a problem</b></a>
</p>

<br>

<p align="center">
  <img src="assets/readme/editor.png" alt="The redesigned SnapKit editor with its compact left icon rail, top capture bar, library sidebar, and an annotated settings page featuring numbered steps, a highlighted toggle, a blue callout, and a blurred API key." width="100%">
</p>

---

## 🧭 Why SnapKit

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🔒 100% local</h3>
      Capture, annotation, text recognition, and video encoding all run on your machine. SnapKit only goes online to check for updates, and only when you ask it to, so it suits internal tools, customer data, and air-gapped networks.
    </td>
    <td width="50%" valign="top">
      <h3>💸 Free, for real</h3>
      MIT licensed and open source. No sign-up, no subscription, no "Pro" tier, no watermark, no ads. Use it at home and at work.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🪶 Lightweight</h3>
      One native app written in Rust for Windows, macOS, and Linux. Around 100 MB of memory while idle, no Electron runtime, no background services, and no updater running behind your back.
    </td>
    <td width="50%" valign="top">
      <h3>📝 Made for documentation</h3>
      Quick annotation, numbered steps, step-by-step guides, scrolling capture, OCR that keeps code indentation, and GIFs for pull requests. The things you do every day, one shortcut away.
    </td>
  </tr>
</table>

## ⚡ See it in action

Press **Alt+Shift+S**, drag over what you need, annotate it right where it is, and press **Enter**. The editor never opens: the image is already on your clipboard.

<p align="center">
  <img src="assets/readme/quick-annotation.gif" alt="Animated demo: selecting an area of a settings page, adding an arrow, blurring an API key, adding a label, and copying the result." width="100%">
</p>

<details>
<summary><b>And this is what lands on your clipboard</b></summary>
<br>
<p align="center">
  <img src="assets/readme/quick-result.png" alt="The copied image: the Profile card with an arrow, the label 'Use your work email', and the API key blurred." width="85%">
</p>
</details>

## 🎨 Clean, modern interface

Built with crisp **Inter** typography, custom vector icons, a collapsible tool rail, elevated library cards, and nine color themes (with a matching title bar on Windows).

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/readme/home.png" alt="SnapKit home screen with capture mode cards and the library sidebar showing images and GIFs." width="100%">
      <p align="center"><sub><b>Home and library:</b> capture cards next to a searchable history with favorites (★), tags, and GIF badges.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="assets/readme/themes.png" alt="SnapKit Preferences window displaying the 3x3 color theme swatches and language settings." width="100%">
      <p align="center"><sub><b>Preferences and themes:</b> switch between nine themes right away, in English or Portuguese.</sub></p>
    </td>
  </tr>
</table>

## ✨ Features

<table>
  <tr>
    <th width="33%">📸 Capture</th>
    <th width="33%">🖍️ Annotate</th>
    <th width="33%">📤 Text, video, and library</th>
  </tr>
  <tr>
    <td valign="top">

- **Region, window, full screen** and **all screens**, each with its own optional global shortcut
- **Repeat**: capture the last region again, in the same place
- **Parts of a window** (Windows): turn the mouse wheel to pick a panel or a button
- **Pin to screen**: float any capture always on top (25% to 400% zoom, adjustable opacity)
- **Live overlay** (Windows and macOS): nothing freezes, windows are detected, and a magnifier helps you hit the pixel across mixed-DPI monitors
- **Scrolling capture**: vertical, horizontal, or both, with fixed headers detected
- **Panoramic capture**: scroll by hand in any direction
- **Step by step**: every click becomes a numbered, captioned shot of one guide
- **Delay** of 3, 5, or 10 s for menus and tooltips

</td>
    <td valign="top">

- **Quick annotation** right on the screen, or a direct shot that copies the region as soon as you release the mouse
- **20 tools**: arrows, shapes, pen, text, callouts, numbered steps, 16 stamps, highlighter, spotlight, magnifier, pixelate, blur, smart eraser, eraser, crop, cut out
- **Auto-redact**: local OCR finds emails, API keys, passwords, cards, CPF/CNPJ, phone numbers, and IP addresses, and covers each one with a strong, irreversible blur for you to review
- **Safe covers**: Blur, Pixelate, and the smart eraser use only the colors around the area, never what's under it
- **Everything stays editable**, even after you reopen a capture from the library: multi-select, align and distribute, rotate, reorder (`[` / `]`), or paste clipboard images as layers (`Ctrl+V`)
- **Styles**, eyedropper (`I`), rounded corners, frames, drop shadows, and background mockups

</td>
    <td valign="top">

- **OCR**: Tesseract (English and Portuguese) and a neural engine for handwriting, or Apple's built-in **Vision** framework on macOS, with code indentation kept
- **File names** you choose, such as `login-01.png`, and [screenshots from scripts](docs/how-to/keep-screenshots-up-to-date.md)
- **Export** to **PNG, JPEG, WebP, BMP**, or **PDF**, including multi-page PDFs and combined images
- **Screen recording** to MP4 (15 to 60 FPS) with system sound, microphone, and optional click highlights
- **Video editor**: visual filmstrip, live audio preview with waveform, trim, crop, speed (0.5× to 2×), **automatic zooms**, click highlights, backgrounds in 16:9, 1:1, and 9:16, and **GIF** export
- **Library** of images, MP4s, and GIFs with editable annotations, favorites (★), tags, search, and drag-and-drop
- **Interface** in English and Portuguese, with **nine themes** and a tray or menu bar icon

</td>
  </tr>
</table>

## 👥 Who it's for

| If you're a… | SnapKit helps you… |
|---|---|
| **Technical writer** | Build step-by-step guides, number UI elements, and keep every screenshot consistent with saved styles. |
| **Support agent** | Answer tickets with an annotated screenshot in seconds, and cover customer data before you send it. |
| **QA engineer** | Report bugs with a clear capture, a scrolling capture of the whole page, or a short recording with sound. |
| **Developer** | Drop GIFs into pull requests and copy code, logs, or YAML out of a screenshot with its indentation intact. |
| **Trainer** | Turn a task into a numbered guide while you do it, then polish the captions in the editor. |

## 🔐 What you won't find in SnapKit

| | |
|---|---|
| ❌ Accounts or sign-in | ❌ Cloud uploads or share links |
| ❌ Telemetry, analytics, or tracking | ❌ Subscriptions, trials, or paid tiers |
| ❌ Watermarks or ads | ❌ Background services or auto-updaters |

Your captures and recordings are plain PNG, MP4, and GIF files in your **Pictures** folder. Read more in [Why SnapKit is 100% local](docs/explanation/local-first.md).

## 🚀 Get started

Download the package for your system from the [latest release](https://github.com/MichelGSS/snapkit/releases/latest) or [snapkitapp.xyz](https://snapkitapp.xyz/):

### Windows

1. **Download** `SnapKit-<version>-setup.exe` (or the portable `SnapKit-<version>-windows-x64.zip`).
2. **Install** it. It installs for your user only and doesn't ask for administrator rights.
3. **Press Alt+Shift+S** and drag over anything on your screen.

> [!NOTE]
> The installer isn't code-signed yet, so Windows SmartScreen may show **Windows protected your PC**. Select **More info** > **Run anyway**, verify the `SHA256SUMS.txt` checksums on the release page, or [build SnapKit from source](docs/how-to/build-from-source.md).

### macOS

1. **Download** `SnapKit-<version>-macos.dmg` (or `SnapKit-<version>-macos.zip`). It runs on Apple silicon and Intel.
2. **Drag** `SnapKit.app` into **Applications**.
3. **Open it.** If macOS blocks the app because it isn't notarized by Apple yet, go to **System Settings** > **Privacy & Security** and select **Open Anyway**.

macOS asks for each permission when it's needed:

| Permission | Needed for |
|---|---|
| **Screen Recording** | Every capture and recording |
| **Accessibility** | Scrolling capture |
| **Input Monitoring** | Counting **Enter** as a step, and stopping a scrolling capture with **Esc** |
| **Microphone** | Recording your voice |

### Linux

- **Debian and Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./SnapKit-<version>-linux-amd64.deb
  ```
- **Portable archive (`.tar.gz`):** extract `SnapKit-<version>-linux-x86_64.tar.gz` and run `./snapkit` (or `./install-desktop.sh` to add a launcher entry).

For video recording and OCR on Linux, make sure `ffmpeg` and `tesseract-ocr` (`tesseract-ocr-eng`, `tesseract-ocr-por`) are installed on your system. Scrolling capture also needs `xdotool`.

See [System requirements and limits](docs/reference/requirements-and-limits.md) for details on all platforms.

### Shortcuts to remember

| Shortcut | What it does |
|---|---|
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | Start a region capture from any app |
| <kbd>Enter</kbd> | Copy the annotated capture and close |
| <kbd>P</kbd> | Pin the capture on top of your screen |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Save as PNG, JPEG, WebP, BMP, or PDF |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Continue in the full editor |
| <kbd>Ctrl</kbd>+<kbd>V</kbd> | Paste an image from the clipboard as a layer |
| <kbd>I</kbd> | Pick a color from the image (eyedropper) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Undo / redo |
| <kbd>Esc</kbd> | Cancel |

All shortcuts are in the [keyboard shortcuts reference](docs/reference/keyboard-shortcuts.md).

## 📖 Documentation

The [user guide](docs/README.md) covers everything SnapKit does. It's organized with the [Diátaxis](https://diataxis.fr) framework and written following the Microsoft Writing Style Guide.

| | Section | Start with |
|---|---|---|
| 🎓 | **Tutorials**: learn by doing | [Take, annotate, and share your first screenshot](docs/tutorials/first-screenshot.md) |
| 🛠️ | **How-to guides**: get a task done | [Capture a long page with scrolling capture](docs/how-to/capture-scrolling.md) |
| 📚 | **Reference**: look up a detail | [Editor tools and options](docs/reference/editor-tools.md) |
| 💡 | **Explanation**: understand how it works | [How text recognition works](docs/explanation/text-recognition.md) |

## ❓ FAQ

<details>
<summary><b>Is SnapKit really free?</b></summary>
<br>
Yes. SnapKit is released under the MIT License. There's no paid version, no trial, and no feature held back. You can use it at work, share it with your team, and modify it.
</details>

<details>
<summary><b>Does SnapKit send anything over the internet?</b></summary>
<br>
Not your data. SnapKit has no telemetry, no account, and no cloud feature, and your captures never leave your computer. Text recognition and video encoding run locally.

The only connection SnapKit can make is the update check: it asks GitHub for the latest version number, sending only SnapKit's name and version. It happens when you select **Check for updates** in **Preferences**, or once a day if you turn on **Check automatically**, which is off by default.
</details>

<details>
<summary><b>Where are my screenshots saved?</b></summary>
<br>
Every capture and recording is saved in <code>Pictures/SnapKit</code>. For captures you edit, that folder also keeps the original image, without your annotations or covers, so share the image you copy or export, not the folder. Preferences live in <code>%APPDATA%\SnapKit</code> on Windows, <code>~/Library/Application Support/SnapKit</code> on macOS, and <code>~/.config/SnapKit</code> on Linux. See <a href="docs/reference/files-and-folders.md">Files and folders</a>.
</details>

<details>
<summary><b>Can I change an arrow after I've drawn it?</b></summary>
<br>
Yes. In SnapKit, every annotation stays a separate object, even after you close the capture and reopen it from the library. Select it to move, resize, recolor, retype, duplicate, or delete it. The images you copy or export are flat. See <a href="docs/explanation/annotations.md">How annotations work</a>.
</details>

<details>
<summary><b>Can I use the Print Screen key?</b></summary>
<br>
Yes, on Windows and Linux. In <b>Preferences</b>, set the global shortcut to <b>PrintScreen</b> with no modifiers. See <a href="docs/how-to/customize.md#change-the-capture-shortcut">Change the capture shortcut</a>.
</details>

<details>
<summary><b>Does it work on macOS or Linux?</b></summary>
<br>
Yes. Besides Windows 10 and 11, SnapKit has packages for macOS 12 or later (Apple silicon and Intel) and for Linux on x86_64 (X11 and Wayland).
</details>

<details>
<summary><b>Which languages does the interface support?</b></summary>
<br>
English and Portuguese. SnapKit follows your system language the first time, and you can switch it anytime in <b>Preferences</b>.
</details>

## 🧑‍💻 Build from source

```bash
git clone https://github.com/MichelGSS/snapkit.git
cd snapkit
cargo run
```

You need [Rust](https://rustup.rs) (stable) plus the build tools and libraries for your system. See [Build SnapKit from source](docs/how-to/build-from-source.md).

<details>
<summary><b>Code map</b></summary>
<br>

| Path | Contents |
|---|---|
| `src/main.rs` | Main window, selection overlay, floating panels, preferences |
| `src/capture.rs` | Monitor capture and window list |
| `src/pin.rs`, `src/pin_macos.rs`, `src/pin_linux.rs` | Pin to screen: floating always-on-top reference windows (Win32, AppKit, GTK3) |
| `src/editor.rs`, `src/render.rs` | Annotation editor, multi-selection, alignment, and image rendering |
| `src/export.rs` | PNG, JPEG, WebP, BMP, and multi-page PDF export |
| `src/scroll.rs` | Scrolling and panoramic capture: motion detection and stitching |
| `src/steps.rs` | Step-by-step capture |
| `src/ocr.rs`, `src/neural.rs`, `src/ocr_vision.rs` | Text recognition: Tesseract, neural engine, Apple Vision (macOS), layout, and Auto-redact |
| `src/record.rs`, `src/video_editor.rs`, `src/audio.rs` | Video recording (FFmpeg), video editor, and audio |
| `src/library.rs` | Capture library, persistent annotation layers, favorites, and tags |
| `src/i18n.rs` | English and Portuguese interface texts |
| `src/platform/` | Operating system layer: `windows.rs` (Win32/Per-Monitor V2 DPI), `macos.rs` (AppKit/CoreGraphics), and `linux.rs` (X11/Wayland/GTK3) |
| `src/icons.rs`, `src/ui.rs`, `src/theme.rs` | Rasterized vector icon set, reusable UI components, and color themes |
| `src/tray.rs`, `src/config.rs`, `src/autostart.rs`, `src/update.rs` | Tray icon, preferences, autostart, and updates |

</details>

## 🤝 Contributing

Bug reports, ideas, documentation fixes, and pull requests are all welcome.

- Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started.
- See the [roadmap](ROADMAP.md) for what's planned.
- Report security problems privately, as described in [SECURITY.md](SECURITY.md).

If SnapKit saves you time, a ⭐ on GitHub helps other people find it.

## 🙏 Built with

SnapKit stands on the shoulders of great open-source projects: [egui](https://github.com/emilk/egui), [Tesseract](https://github.com/tesseract-ocr/tesseract), [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) models on [ONNX Runtime](https://www.nuget.org/packages/Microsoft.ML.OnnxRuntime), [FFmpeg](https://ffmpeg.org), [tiny-skia](https://github.com/RazrFalcon/tiny-skia), [xcap](https://github.com/nashaofu/xcap), plus Apple Vision on macOS, and GTK 3 and x11rb on Linux. The full list is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## 📄 License

SnapKit is released under the [MIT License](LICENSE). The packages also include third-party programs under their own open-source licenses, listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

<br>

<p align="center">
  <img src="assets/logo.svg" alt="" width="56"><br>
  <sub>Made with Rust for people who explain things with screenshots.</sub>
</p>
