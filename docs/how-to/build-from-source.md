# Build SnapKit from source

SnapKit is written in Rust and builds natively on **Windows**, **macOS**, and **Linux**.

## Prerequisites

- [Rust](https://rustup.rs) (stable toolchain) and [Git](https://git-scm.com).
- **Windows:** [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++**.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Debian and Ubuntu):** the development packages below.

  ```bash
  sudo apt install pkg-config libclang-dev libgtk-3-dev \
      libayatana-appindicator3-dev libasound2-dev libssl-dev \
      libfontconfig1-dev libpipewire-0.3-dev libspa-0.2-dev \
      libdrm-dev libgbm-dev libwayland-dev libxcb1-dev \
      libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
      libxrandr-dev libxkbcommon-dev libdbus-1-dev
  ```

## Build and run

```bash
git clone https://github.com/MichelGSS/snapkit.git
cd snapkit
cargo run
```

The first build takes a few minutes. Later builds are incremental.

## Add OCR and video

Text recognition and video recording use third-party programs that aren't stored in the repository.

### Windows

Each script downloads one program into `vendor\`:

| Feature | Script | The script needs |
|---|---|---|
| OCR (Tesseract) | `scripts\fetch-tesseract.ps1` | winget, 7-Zip, Python with `pefile` |
| Handwriting OCR (neural models) | `scripts\fetch-ocr-neural.ps1` | Python with pip |
| Handwriting OCR (ONNX Runtime) | `scripts\fetch-onnxruntime.ps1` | Nothing else |
| Video recording (FFmpeg) | `scripts\fetch-ffmpeg.ps1` | winget |

Run each one from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\fetch-tesseract.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-ocr-neural.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-onnxruntime.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-ffmpeg.ps1
```

### macOS

Text recognition is built into macOS. For video recording, download FFmpeg into `vendor/`:

```bash
sh scripts/fetch-ffmpeg-macos.sh
```

### Linux

Install `ffmpeg`, `tesseract-ocr`, `tesseract-ocr-eng`, and `tesseract-ocr-por` from your distribution.

Without these programs, SnapKit still runs. Only the matching features are unavailable.

## Run the tests

```bash
cargo test
```

Some tests use the real screen, Tesseract, the neural models, and FFmpeg. When the `CI` environment variable is set, as it is on GitHub Actions, those tests skip themselves.

## Build the packages

Each script builds a release version and puts the packages in `dist`:

| System | Command | Packages |
|---|---|---|
| Windows | `powershell -ExecutionPolicy Bypass -File scripts\package.ps1` | Portable zip, and the installer if [Inno Setup 6](https://jrsoftware.org/isinfo.php) is installed |
| macOS | `bash scripts/package-macos.sh` | `.dmg` and `.zip` |
| Linux | `bash scripts/package-linux.sh` | `.deb` and `.tar.gz` |

## Related

- [Contributing guidelines](../../CONTRIBUTING.md)
- [Command-line options](../reference/command-line.md)
