//! User preferences, saved to `%APPDATA%\SnapKit\config.json` (Windows) or
//! `~/Library/Application Support/SnapKit/config.json` (macOS).

use std::path::PathBuf;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use serde::{Deserialize, Serialize};

/// Keys accepted for the global shortcut, in the order they appear in the list.
pub const KEYS: [&str; 49] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "F1",
    "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "PrintScreen",
];

/// Keys offered in the shortcut list on this system. Mac keyboards have no Print Screen key.
pub fn keys() -> impl Iterator<Item = &'static str> {
    KEYS.into_iter().filter(|k| !cfg!(target_os = "macos") || *k != "PrintScreen")
}

/// Short names of the modifiers, in the order of the fields `ctrl`, `alt`, `shift`, `win`. On macOS
/// these are the symbols of the Mac menus (Control, Option, Shift, Command), which also come in
/// this order there.
#[cfg(not(target_os = "macos"))]
pub const MODIFIER_NAMES: [&str; 4] = ["Ctrl", "Alt", "Shift", "Win"];
#[cfg(target_os = "macos")]
pub const MODIFIER_NAMES: [&str; 4] = ["⌃", "⌥", "⇧", "⌘"];

/// Names of the modifiers for the shortcut checkboxes, same order as [`MODIFIER_NAMES`].
#[cfg(not(target_os = "macos"))]
pub const MODIFIER_LONG_NAMES: [&str; 4] = MODIFIER_NAMES;
#[cfg(target_os = "macos")]
pub const MODIFIER_LONG_NAMES: [&str; 4] = ["⌃ Control", "⌥ Option", "⇧ Shift", "⌘ Command"];

/// Between the parts of a shortcut label: "Alt+Shift+S" on Windows, "⌥⇧S" on macOS.
const LABEL_SEPARATOR: &str = if cfg!(target_os = "macos") { "" } else { "+" };

/// A global shortcut. The field names are those of the Windows keyboard and stay as they are in
/// `config.json`; on macOS `alt` is the Option key and `win` is the Command key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyCfg {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: String,
}

impl Default for HotkeyCfg {
    fn default() -> Self {
        Self { ctrl: false, alt: true, shift: true, win: false, key: "S".to_owned() }
    }
}

impl HotkeyCfg {
    /// Converts to the system hotkey. `None` if the key is unknown.
    pub fn to_hotkey(&self) -> Option<HotKey> {
        let mut mods = Modifiers::empty();
        mods.set(Modifiers::CONTROL, self.ctrl);
        mods.set(Modifiers::ALT, self.alt);
        mods.set(Modifiers::SHIFT, self.shift);
        // META is the Windows key on Windows and the Command key on macOS (global-hotkey treats
        // SUPER as META too).
        mods.set(Modifiers::META, self.win);
        Some(HotKey::new(Some(mods), key_code(&self.key)?))
    }

    /// Text to show the user, such as "Alt+Shift+S" (Windows) or "⌥⇧S" (macOS).
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        for (on, name) in [self.ctrl, self.alt, self.shift, self.win].into_iter().zip(MODIFIER_NAMES) {
            if on {
                parts.push(name);
            }
        }
        parts.push(&self.key);
        parts.join(LABEL_SEPARATOR)
    }

    /// A single letter or digit as a global shortcut would steal normal typing.
    pub fn is_safe(&self) -> bool {
        let has_modifier = self.ctrl || self.alt || self.win;
        has_modifier || self.key.starts_with('F') && self.key.len() > 1 || self.key == "PrintScreen"
    }

    /// Returns `true` if `self` and `other` bind the exact same modifier + key combination.
    pub fn conflicts_with(&self, other: &HotkeyCfg) -> bool {
        self.ctrl == other.ctrl
            && self.alt == other.alt
            && self.shift == other.shift
            && self.win == other.win
            && self.key == other.key
    }
}

/// Capture modes that can have their own optional global shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CaptureShortcutMode {
    FullScreen,
    AllScreens,
    Scrolling,
    Panoramic,
    Steps,
    Video,
    LastRegion,
}

/// Optional per-mode global shortcuts, in addition to the primary `hotkey`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeHotkeysCfg {
    pub full_screen: Option<HotkeyCfg>,
    pub all_screens: Option<HotkeyCfg>,
    pub scrolling: Option<HotkeyCfg>,
    pub panoramic: Option<HotkeyCfg>,
    pub steps: Option<HotkeyCfg>,
    pub video: Option<HotkeyCfg>,
    pub last_region: Option<HotkeyCfg>,
}

impl ModeHotkeysCfg {
    pub fn get(&self, mode: CaptureShortcutMode) -> Option<&HotkeyCfg> {
        match mode {
            CaptureShortcutMode::FullScreen => self.full_screen.as_ref(),
            CaptureShortcutMode::AllScreens => self.all_screens.as_ref(),
            CaptureShortcutMode::Scrolling => self.scrolling.as_ref(),
            CaptureShortcutMode::Panoramic => self.panoramic.as_ref(),
            CaptureShortcutMode::Steps => self.steps.as_ref(),
            CaptureShortcutMode::Video => self.video.as_ref(),
            CaptureShortcutMode::LastRegion => self.last_region.as_ref(),
        }
    }

    pub fn get_mut(&mut self, mode: CaptureShortcutMode) -> &mut Option<HotkeyCfg> {
        match mode {
            CaptureShortcutMode::FullScreen => &mut self.full_screen,
            CaptureShortcutMode::AllScreens => &mut self.all_screens,
            CaptureShortcutMode::Scrolling => &mut self.scrolling,
            CaptureShortcutMode::Panoramic => &mut self.panoramic,
            CaptureShortcutMode::Steps => &mut self.steps,
            CaptureShortcutMode::Video => &mut self.video,
            CaptureShortcutMode::LastRegion => &mut self.last_region,
        }
    }

    pub fn set(&mut self, mode: CaptureShortcutMode, val: Option<HotkeyCfg>) {
        *self.get_mut(mode) = val;
    }

    pub fn all(&self) -> [(CaptureShortcutMode, Option<&HotkeyCfg>); 7] {
        [
            (CaptureShortcutMode::FullScreen, self.full_screen.as_ref()),
            (CaptureShortcutMode::AllScreens, self.all_screens.as_ref()),
            (CaptureShortcutMode::Scrolling, self.scrolling.as_ref()),
            (CaptureShortcutMode::Panoramic, self.panoramic.as_ref()),
            (CaptureShortcutMode::Steps, self.steps.as_ref()),
            (CaptureShortcutMode::Video, self.video.as_ref()),
            (CaptureShortcutMode::LastRegion, self.last_region.as_ref()),
        ]
    }
}

fn key_code(key: &str) -> Option<Code> {
    use Code::*;
    const CODES: [Code; 49] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2,
        Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, F1, F2, F3, F4, F5, F6, F7, F8, F9,
        F10, F11, F12, PrintScreen,
    ];
    KEYS.iter().position(|k| *k == key).map(|i| CODES[i])
}

/// What a region capture does once the region is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterRegion {
    /// The capture stays on the screen, with the quick annotation tools.
    #[default]
    Annotate,
    /// The shot is taken right away: copied, kept in the library, and nothing opens.
    Copy,
    /// The region can still be moved and resized; the capture opens in the editor.
    Adjust,
}

/// Video encoding quality preset for screen recordings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoQuality {
    Standard,
    #[default]
    High,
    Ultra,
}

impl VideoQuality {
    pub fn bitrate_factor(self) -> f64 {
        match self {
            Self::Standard => 0.65,
            Self::High => 1.0,
            Self::Ultra => 1.6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hotkey: HotkeyCfg,
    #[serde(default)]
    pub mode_hotkeys: ModeHotkeysCfg,
    pub delay_secs: u32,
    pub include_cursor: bool,
    /// Closing the window only hides it; the program stays in the tray.
    pub close_to_tray: bool,
    /// Audio sources checked in the last video recording.
    pub record_system_audio: bool,
    pub record_microphone: bool,
    /// Video recording frame rate (`15`, `24`, `30`, or `60`).
    pub video_fps: u32,
    /// Video recording bitrate quality preset.
    pub video_quality: VideoQuality,
    /// Whether the mouse cursor is drawn in video recordings.
    pub video_cursor: bool,
    /// Whether mouse clicks are highlighted with animated ripples in video recordings.
    #[serde(default)]
    pub video_highlight_clicks: bool,
    /// Countdown in seconds before video recording begins (`0`, `3`, or `5`).
    pub video_countdown: u32,
    /// What happens after choosing the region.
    pub after_region: AfterRegion,
    /// How the choice above was stored up to 0.8.1: `false` opened the editor. Only read.
    #[serde(skip_serializing)]
    quick_annotate: Option<bool>,
    /// How new captures and recordings are named; see [`crate::naming`].
    pub file_name: String,
    /// Area of the last region capture, in screen pixels, to capture it again.
    pub last_region: Option<crate::platform::PxRect>,
    /// Styles saved in the editor (tool + options).
    pub styles: Vec<crate::editor::Style>,
    /// Name of the interface color theme; see `theme::THEMES`.
    pub theme: String,
    /// Interface language; with no choice, follows the Windows one.
    pub language: Option<crate::i18n::Lang>,
    /// Look for a new version on GitHub once a day. Off by default: SnapKit uses the internet
    /// only when the user asks.
    pub check_updates: bool,
    /// When updates were last checked (seconds since 1970), so the daily check really is daily.
    pub last_update_check: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: HotkeyCfg::default(),
            mode_hotkeys: ModeHotkeysCfg::default(),
            delay_secs: 0,
            include_cursor: false,
            close_to_tray: true,
            record_system_audio: true,
            record_microphone: false,
            video_fps: 30,
            video_quality: VideoQuality::High,
            video_cursor: true,
            video_highlight_clicks: false,
            video_countdown: 3,
            after_region: AfterRegion::default(),
            quick_annotate: None,
            file_name: crate::naming::DEFAULT_TEMPLATE.to_owned(),
            last_region: None,
            styles: Vec::new(),
            theme: "Padrão".to_owned(),
            language: None,
            check_updates: false,
            last_update_check: 0,
        }
    }
}

impl Config {
    fn path() -> Option<PathBuf> {
        Some(crate::platform::data_dir()?.join("config.json"))
    }

    /// Loads the preferences; a missing file becomes the default. A file that can't be read is
    /// moved aside to `config.json.bad` first, so the next save doesn't destroy the styles in it.
    pub fn load() -> Self {
        let Some(path) = Self::path() else { return Self::default() };
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Self {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                let _ = std::fs::rename(path, path.with_extension("json.bad"));
                crate::log_error(&format!("config.json could not be read ({e}); it was kept as config.json.bad"));
                return Self::default();
            }
        };
        match std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|text| Self::try_parse(text).map_err(|e| e.to_string()))
        {
            Ok(cfg) => cfg,
            Err(e) => {
                let _ = std::fs::rename(path, path.with_extension("json.bad"));
                crate::log_error(&format!("config.json could not be read ({e}); it was kept as config.json.bad"));
                Self::default()
            }
        }
    }

    fn try_parse(text: &str) -> Result<Self, serde_json::Error> {
        // Notepad and PowerShell may save with a byte order mark, which JSON doesn't allow.
        let mut cfg: Self = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        if cfg.quick_annotate.take() == Some(false) && cfg.after_region == AfterRegion::default() {
            cfg.after_region = AfterRegion::Adjust;
        }
        Ok(cfg)
    }

    #[cfg(test)]
    fn parse(text: &str) -> Self {
        Self::try_parse(text).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        #[cfg(windows)]
        let missing = t!("pasta APPDATA não encontrada", "APPDATA folder not found");
        #[cfg(not(windows))]
        let missing = t!("pasta pessoal não encontrada", "home folder not found");
        let path = Self::path().ok_or(missing)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
    }
}

/// Writes the whole file or nothing: first to a temporary file beside it, flushed to disk, then
/// renamed over the old one. A write cut short (SnapKit closed or the computer turned off in the
/// middle) leaves the old file intact instead of half a file. On any failure the temporary file is
/// removed and the old file is left as it was.
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut file = std::fs::File::create(&tmp)?;
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| rename_over(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Pauses between rename attempts on Windows, where an antivirus, the search indexer or a cloud
/// sync client often holds a just-written file open for a few milliseconds.
#[cfg(windows)]
const RENAME_RETRY_DELAYS_MS: [u64; 5] = [10, 20, 40, 80, 100];

/// Most time spent waiting between rename attempts, because `Config::save` runs on the UI thread.
#[cfg(windows)]
const RENAME_RETRY_BUDGET_MS: u64 = 250;

/// Renames `from` over `to`. On Windows a rename refused because another program has `to` (or
/// `from`) open is tried again a few times; any other error is returned at once.
fn rename_over(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let started = std::time::Instant::now();
        let budget = std::time::Duration::from_millis(RENAME_RETRY_BUDGET_MS);
        for delay in RENAME_RETRY_DELAYS_MS {
            match std::fs::rename(from, to) {
                Err(e) if is_transient_rename_error(&e, to) => {
                    let left = budget.saturating_sub(started.elapsed());
                    if left.is_zero() {
                        return Err(e);
                    }
                    std::thread::sleep(left.min(std::time::Duration::from_millis(delay)));
                }
                other => return other,
            }
        }
    }
    std::fs::rename(from, to)
}

/// Whether a failed rename on Windows may succeed shortly: access denied, sharing or lock
/// violation, unless the target is a folder or a read-only file, which waiting won't change.
#[cfg(windows)]
fn is_transient_rename_error(e: &std::io::Error, to: &std::path::Path) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    let busy = e.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(e.raw_os_error(), Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION));
    busy && !std::fs::metadata(to).is_ok_and(|m| m.is_dir() || m.permissions().readonly())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_key_maps_to_a_code() {
        for key in KEYS {
            assert!(key_code(key).is_some(), "{key}");
        }
        assert!(key_code("Ç").is_none());
    }

    #[test]
    fn label_lists_modifiers_in_order() {
        let h = HotkeyCfg { ctrl: true, alt: false, shift: true, win: true, key: "F5".into() };
        if cfg!(target_os = "macos") {
            assert_eq!(h.label(), "⌃⇧⌘F5");
            assert_eq!(HotkeyCfg::default().label(), "⌥⇧S");
        } else {
            assert_eq!(h.label(), "Ctrl+Shift+Win+F5");
            assert_eq!(HotkeyCfg::default().label(), "Alt+Shift+S");
        }
    }

    #[test]
    fn the_key_list_fits_the_keyboard() {
        assert_eq!(keys().any(|k| k == "PrintScreen"), !cfg!(target_os = "macos"));
        assert!(keys().all(|k| key_code(k).is_some()));
    }

    #[test]
    fn bare_letters_are_rejected_as_unsafe() {
        let mut h = HotkeyCfg { ctrl: false, alt: false, shift: false, win: false, key: "F".into() };
        assert!(!h.is_safe(), "letra F sozinha");
        h.shift = true;
        assert!(!h.is_safe(), "Shift+F is normal typing");
        h.key = "F9".into();
        assert!(h.is_safe());
        h.key = "PrintScreen".into();
        h.shift = false;
        assert!(h.is_safe());
    }

    #[test]
    fn parse_tolerates_garbage_and_missing_fields() {
        assert_eq!(Config::parse("this is not json"), Config::default());
        let partial = Config::parse(r#"{"delay_secs": 5, "hotkey": {"key": "X"}}"#);
        assert_eq!(partial.delay_secs, 5);
        assert_eq!(partial.hotkey.key, "X");
        assert!(partial.hotkey.alt, "missing fields use the default");
        assert!(partial.close_to_tray);
    }

    #[test]
    fn the_update_check_is_off_unless_turned_on() {
        assert!(!Config::default().check_updates);
        assert!(!Config::parse("{}").check_updates, "an older config.json leaves it off");
    }

    #[test]
    fn the_older_quick_annotation_choice_is_kept() {
        let after = |text: &str| Config::parse(text).after_region;
        assert_eq!(after("{}"), AfterRegion::Annotate);
        assert_eq!(after(r#"{"quick_annotate": true}"#), AfterRegion::Annotate);
        assert_eq!(after(r#"{"quick_annotate": false}"#), AfterRegion::Adjust);
        assert_eq!(after(r#"{"after_region": "copy"}"#), AfterRegion::Copy);
        let saved = serde_json::to_string(&Config::parse(r#"{"quick_annotate": false}"#)).unwrap();
        assert!(!saved.contains("quick_annotate"), "the older field isn't written again");
        assert_eq!(after(&saved), AfterRegion::Adjust);
    }

    #[test]
    fn a_byte_order_mark_doesnt_reset_the_preferences() {
        let c = Config { include_cursor: true, ..Config::default() };
        let text = format!("\u{feff}{}", serde_json::to_string(&c).unwrap());
        assert_eq!(Config::try_parse(&text).unwrap(), c);
    }

    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("snapkit-atomic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.json");
        write_atomic(&file, b"one").unwrap();
        write_atomic(&file, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        assert!(!dir.join("a.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("snapkit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn atomic_write_that_cannot_rename_fails_and_leaves_no_temporary() {
        let dir = scratch_dir("atomic-dir-target");
        // The target is a folder with something in it: no rename can replace it.
        let target = dir.join("a.json");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"keep").unwrap();
        assert!(write_atomic(&target, b"new").is_err());
        assert!(!dir.join("a.json.tmp").exists());
        assert_eq!(std::fs::read(target.join("keep.txt")).unwrap(), b"keep");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Opens `file` the way an antivirus or indexer might: readable, but not deletable or
    /// replaceable while the handle is open.
    #[cfg(windows)]
    fn open_without_delete_sharing(file: &std::path::Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(file).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn atomic_write_waits_out_a_target_held_open_briefly() {
        let dir = scratch_dir("atomic-held-briefly");
        let file = dir.join("a.json");
        std::fs::write(&file, b"old").unwrap();
        let (opened_tx, opened_rx) = std::sync::mpsc::channel();
        let holder = {
            let file = file.clone();
            std::thread::spawn(move || {
                let handle = open_without_delete_sharing(&file);
                opened_tx.send(()).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(100));
                drop(handle);
            })
        };
        opened_rx.recv().unwrap();
        let result = write_atomic(&file, b"new");
        holder.join().unwrap();
        result.unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert!(!dir.join("a.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn atomic_write_gives_up_on_a_target_that_stays_locked() {
        let dir = scratch_dir("atomic-held-long");
        let file = dir.join("a.json");
        std::fs::write(&file, b"old").unwrap();
        let handle = open_without_delete_sharing(&file);
        let started = std::time::Instant::now();
        let result = write_atomic(&file, b"new");
        let elapsed = started.elapsed();
        drop(handle);
        assert!(result.is_err());
        // About 250 ms of waiting; the loose bound only catches a wait that never ends, since a
        // busy test machine can stretch the flush and the pauses.
        assert!(elapsed < std::time::Duration::from_secs(2), "took {elapsed:?}");
        assert_eq!(std::fs::read(&file).unwrap(), b"old", "the old file stays intact");
        assert!(!dir.join("a.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn only_a_busy_target_is_worth_another_rename() {
        let dir = scratch_dir("atomic-transient");
        let file = dir.join("a.json");
        std::fs::write(&file, b"old").unwrap();
        let denied = std::io::Error::from_raw_os_error(5);
        let sharing = std::io::Error::from_raw_os_error(32);
        let lock = std::io::Error::from_raw_os_error(33);
        let not_found = std::io::Error::from_raw_os_error(2);
        assert!(is_transient_rename_error(&denied, &file));
        assert!(is_transient_rename_error(&sharing, &file));
        assert!(is_transient_rename_error(&lock, &file));
        assert!(is_transient_rename_error(&denied, &dir.join("new.json")), "first save");
        assert!(!is_transient_rename_error(&not_found, &file));
        assert!(!is_transient_rename_error(&denied, &dir), "a folder never becomes a file");
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&file, perms.clone()).unwrap();
        assert!(!is_transient_rename_error(&denied, &file), "a read-only file stays read-only");
        perms.set_readonly(false);
        std::fs::set_permissions(&file, perms).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_utf8_config_is_backed_up_to_bad() {
        let dir = std::env::temp_dir().join(format!("snapkit-cfg-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.json");
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(Config::load_from(&file), Config::default());
        assert!(dir.join("config.json.bad").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_round_trips_through_json() {
        let c = Config {
            hotkey: HotkeyCfg { key: "PrintScreen".into(), ..HotkeyCfg::default() },
            include_cursor: true,
            ..Config::default()
        };
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(Config::parse(&text), c);
    }

    #[test]
    fn parse_without_mode_hotkeys_defaults_to_none() {
        let cfg = Config::parse(r#"{"delay_secs": 3, "hotkey": {"key": "A"}}"#);
        assert_eq!(cfg.delay_secs, 3);
        assert_eq!(cfg.mode_hotkeys, ModeHotkeysCfg::default());
        for (_, hk) in cfg.mode_hotkeys.all() {
            assert!(hk.is_none());
        }
    }

    #[test]
    fn mode_hotkeys_round_trip_and_helpers() {
        let mut modes = ModeHotkeysCfg::default();
        let fs = HotkeyCfg { ctrl: true, alt: true, shift: false, win: false, key: "F1".into() };
        let vid = HotkeyCfg { ctrl: true, alt: false, shift: true, win: false, key: "R".into() };
        modes.set(CaptureShortcutMode::FullScreen, Some(fs.clone()));
        *modes.get_mut(CaptureShortcutMode::Video) = Some(vid.clone());

        assert_eq!(modes.get(CaptureShortcutMode::FullScreen), Some(&fs));
        assert_eq!(modes.get(CaptureShortcutMode::Video), Some(&vid));
        assert_eq!(modes.get(CaptureShortcutMode::Scrolling), None);

        let cfg = Config { mode_hotkeys: modes, ..Config::default() };
        let text = serde_json::to_string(&cfg).unwrap();
        let parsed = Config::try_parse(&text).unwrap();
        assert_eq!(parsed, cfg);
        assert_eq!(parsed.mode_hotkeys.all().len(), 7);
    }

    #[test]
    fn hotkey_conflicts_with_checks_all_fields() {
        let base = HotkeyCfg { ctrl: true, alt: true, shift: false, win: false, key: "S".into() };
        let same = HotkeyCfg { ctrl: true, alt: true, shift: false, win: false, key: "S".into() };
        let diff_key = HotkeyCfg { key: "X".into(), ..base.clone() };
        let diff_shift = HotkeyCfg { shift: true, ..base.clone() };
        let diff_win = HotkeyCfg { win: true, ..base.clone() };
        assert!(base.conflicts_with(&same));
        assert!(!base.conflicts_with(&diff_key));
        assert!(!base.conflicts_with(&diff_shift));
        assert!(!base.conflicts_with(&diff_win));
    }

    #[test]
    fn video_preferences_default_and_round_trip() {
        assert!(!Config::default().video_highlight_clicks);
        let def = Config::parse("{}");
        assert_eq!(def.video_fps, 30);
        assert_eq!(def.video_quality, VideoQuality::High);
        assert!(def.video_cursor);
        assert!(!def.video_highlight_clicks);
        assert_eq!(def.video_countdown, 3);
        assert_eq!(VideoQuality::Standard.bitrate_factor(), 0.65);
        assert_eq!(VideoQuality::High.bitrate_factor(), 1.0);
        assert_eq!(VideoQuality::Ultra.bitrate_factor(), 1.6);

        let custom = Config {
            video_fps: 60,
            video_quality: VideoQuality::Ultra,
            video_cursor: false,
            video_highlight_clicks: true,
            video_countdown: 5,
            ..Config::default()
        };
        let text = serde_json::to_string(&custom).unwrap();
        assert_eq!(Config::parse(&text), custom);
    }
}
