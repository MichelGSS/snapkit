# Security policy

## Supported versions

Security fixes are released for the latest version of SnapKit. Please update before you report a problem.

## Report a vulnerability

Please don't report security problems in public issues.

Use GitHub's [private vulnerability reporting](https://github.com/MichelGSS/snapkit/security/advisories/new) instead. Include:

- The SnapKit version, and your operating system and its version.
- What an attacker could do, and the steps to reproduce it.
- Any proof of concept, logs, or screenshots. Hide private information first.

You can expect an acknowledgment within a week. When a fix is ready, it's released, and the release notes credit you unless you prefer to stay anonymous.

## Scope

SnapKit runs on Windows, macOS, and Linux, and all three are in scope.

SnapKit's only network connection is the optional update check (`src/update.rs`). It reads the latest release from GitHub over HTTPS. On Windows, it can also download the installer, and it verifies the file against its published SHA-256 before running it. Issues there are in scope.

Most other issues will involve local files, the third-party programs SnapKit uses (Tesseract, FFmpeg, and ONNX Runtime), or the way SnapKit starts them. Please also report vulnerabilities in those components to their own projects.
