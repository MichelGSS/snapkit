//! Everything that talks to the operating system: cursor and keyboard state, the window list,
//! placement of our window, the single-instance signals, and where files live.
//!
//! The rest of SnapKit sees one API, implemented in `windows.rs`, `macos.rs`, and `linux.rs`. Every coordinate
//! is in "screen pixels" with the origin at the top-left corner of the main monitor:
//! - on Windows, the physical pixels of the virtual desktop (the process is per-monitor DPI aware);
//! - on macOS, the global display points multiplied by the largest Retina factor among the
//!   connected displays (see `macos::scale`), so a capture of a Retina screen keeps every pixel.

use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(windows)]
mod windows_parts;
#[cfg(windows)]
pub use windows_parts::Parts;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

/// Rectangle in pixels: (left, top, right, bottom).
pub type PxRect = (i32, i32, i32, i32);

/// Whether the point is inside the rectangle.
pub fn rect_contains(r: PxRect, (x, y): (i32, i32)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// Finding the parts of a window (panels, buttons) only exists on Windows for now.
#[cfg(not(windows))]
pub struct Parts;

#[cfg(not(windows))]
impl Parts {
    pub const AVAILABLE: bool = false;

    pub fn new(_skip: isize) -> Self {
        Self
    }

    pub fn at(&self, _window: PxRect, _point: (i32, i32)) -> Vec<PxRect> {
        Vec::new()
    }
}

/// Connects the output to the console that started the program. Only Windows needs it, because
/// there a program with windows starts without a console.
#[cfg(not(windows))]
pub fn attach_console() {}

/// What a second copy of SnapKit asks the one already running to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstanceRequest {
    /// Show its window.
    Show,
    /// Start a region capture.
    Select,
    /// Close cleanly (used by the installer and uninstaller).
    Quit,
}

/// The user's home folder.
pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    let var = "USERPROFILE";
    #[cfg(not(windows))]
    let var = "HOME";
    std::env::var_os(var).map(PathBuf::from).unwrap_or_default()
}

/// Folder of the per-user application data: `%APPDATA%` on Windows,
/// `~/Library/Application Support` on macOS, `$XDG_CONFIG_HOME` or `~/.config` on Linux.
pub fn app_data_root() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(xdg));
        }
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|h| PathBuf::from(h).join(".config"))
    }
}

/// SnapKit's own data folder (preferences, error log).
pub fn data_dir() -> Option<PathBuf> {
    app_data_root().map(|d| d.join("SnapKit"))
}

/// The user's pictures folder (the default library lives in `SnapKit` inside it).
pub fn pictures_dir() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        linux::xdg_pictures_dir()
    }
    #[cfg(not(target_os = "linux"))]
    {
        home_dir().join("Pictures")
    }
}

/// The user's videos folder: `Videos` on Windows, `Movies` on macOS, XDG videos on Linux.
pub fn movies_dir() -> PathBuf {
    #[cfg(windows)]
    {
        home_dir().join("Videos")
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Movies")
    }
    #[cfg(target_os = "linux")]
    {
        linux::xdg_videos_dir()
    }
}

/// File name of a bundled helper program (`ffmpeg` becomes `ffmpeg.exe` on Windows).
pub fn exe_name(base: &str) -> String {
    format!("{base}{}", std::env::consts::EXE_SUFFIX)
}

/// Candidate folders for a bundled helper (`ffmpeg`, `tesseract`, `onnxruntime`, `ocr-neural`):
/// next to the executable on all platforms, plus `Contents/Resources/<name>` inside a macOS
/// `.app` bundle so no symlinks are needed in `Contents/MacOS`.
pub fn bundled_helper_dirs(name: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)) {
        dirs.push(exe_dir.join(name));
        #[cfg(target_os = "macos")]
        if let Some(res) = exe_dir.parent().map(|p| p.join("Resources").join(name)) {
            dirs.push(res);
        }
    }
    dirs
}

/// A command for a helper program that runs in the background, without a console window.
pub fn background_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Opens a file, a folder or a web page with its default program.
pub fn open(target: impl AsRef<std::ffi::OsStr>) {
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    let _ = Command::new(opener).arg(target).spawn();
}

/// Shows the file selected in its folder (Explorer, Finder, or Linux file manager).
pub fn reveal(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = Command::new("explorer").arg("/select,").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(target_os = "linux")]
    linux::reveal_in_file_manager(path);
}

/// Text that identifies the preferences in use, for the single-instance key: `%APPDATA%` on
/// Windows, the home folder on macOS.
pub fn profile_id() -> String {
    app_data_root().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_names_and_folders() {
        assert!(exe_name("ffmpeg").starts_with("ffmpeg"));
        assert_eq!(cfg!(windows), exe_name("ffmpeg").ends_with(".exe"));
        assert!(movies_dir().starts_with(home_dir()));
        assert!(data_dir().is_none_or(|d| d.ends_with("SnapKit")));
    }
}
