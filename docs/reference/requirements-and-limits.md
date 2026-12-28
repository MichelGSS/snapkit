# System requirements and limits

## Requirements

| System | Version | Processor |
|---|---|---|
| Windows | Windows 10 version 2004 (build 19041) or later, or Windows 11 | 64-bit (x86_64). AVX2 isn't needed. |
| macOS | macOS 12 Monterey or later | Apple silicon or Intel |
| Linux | A desktop with GTK 3 and AppIndicator, on X11 or Wayland | 64-bit (x86_64) |

| Item | Requirement |
|---|---|
| Graphics | OpenGL, which the transparent capture overlay needs |
| Disk space | About 200 MB on Windows, plus your captures and recordings |
| Permissions | A standard user account. On macOS, see also the [permissions SnapKit asks for](../how-to/install.md#macos). |
| Other programs | None on Windows and macOS. On Linux, see the [optional packages](../how-to/install.md#optional-packages). |
| Network | None. SnapKit works fully offline. It connects to GitHub only to check for updates, when you ask it to. |

## Size and resource use

| Item | Typical value |
|---|---|
| Windows installer download | About 75 MB |
| Windows portable zip download | About 97 MB |
| macOS disk image download | About 84 MB |
| Linux `.deb` download | About 11 MB |
| Linux `.tar.gz` download | About 15 MB |
| `snapkit.exe` | About 28 MB |
| Memory while idle in the tray | About 100 MB |
| Background services | None. SnapKit runs only while its own process is open. |

On Windows, most of the installed size comes from bundled programs: FFmpeg (about 110 MB), Tesseract (about 29 MB), ONNX Runtime (about 17 MB), and the neural OCR models (about 13 MB).

## Capture limits

| Feature | Limit |
|---|---|
| Region | At least 4 × 4 pixels |
| Scrolling capture | 32,000 pixels in the scrolling direction, or 300 scroll steps |
| Step-by-step capture | 40 steps per session |
| Image resize | Up to 20,000 pixels per side |
| Export formats | PNG, JPEG (up to 65,500 pixels per side), WebP (up to 16,383 pixels per side), BMP, and PDF with one or more pages |
| Pin to screen | Zoom from 25% to 400%, opacity from 20% to 100%, multiple simultaneous pins |
| Text recognition languages | English and Portuguese, plus Spanish on macOS. The handwriting engine reads Latin script. |
| Video | MP4 with H.264 video at 15, 24, 30, or 60 frames per second and AAC audio at 48 kHz stereo. Playback speed from 0.5× to 2.0×, and from 0.5× to 4× for a stretch. |
| GIF | 8, 12, 15, 24, or 30 frames per second. Up to 320, 480, 720, or 960 pixels wide, or the original width. |

## Known limitations

- Scrolling capture needs the content to stay still between shots. Videos and animations on the page can stop it.
- When a capture spans monitors of different heights, the empty space comes out black.
- Video recording doesn't support a webcam overlay.
- Trimming keeps one clip, from a start to an end time.
- On macOS, a recording covers one display. Recording the system sound needs macOS 14.6 or later.
- **Auto-redact** depends on text recognition and can miss sensitive data. Review every image before you share it.
- In remote sessions or virtual machines without OpenGL, SnapKit may not open.
- Over Remote Desktop, the area around the selection can show black instead of the darkened screen. The capture itself isn't affected.

## Related

- [Install, update, or uninstall SnapKit](../how-to/install.md)
- [Troubleshoot common problems](../how-to/troubleshoot.md)
