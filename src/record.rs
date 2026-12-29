//! Screen video recording, done by the FFmpeg bundled with the program (`ffmpeg` folder next to the
//! executable).
//!
//! During the recording FFmpeg captures only the image of the area (`ddagrab` on Windows, or `gdigrab`
//! where it doesn't work, and `avfoundation` on macOS), while SnapKit records the audio separately ([`crate::audio`]). When
//! it stops, the two are joined into an MP4 (H.264 + AAC). Recording everything live in the same process made the image drop frames.
//!
//! The alignment is done at the end: video and audio stop at the same moment, but the audio starts
//! a little earlier (FFmpeg takes a few tenths of a second to start). The excess at the start of
//! the audio is dropped when joining.

use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::audio::AudioRecording;
use crate::motion::{self, Crop, Effects, Renderer, Stopped, Track, Tracker};
use crate::platform::PxRect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub system_audio: bool,
    pub microphone: bool,
    pub fps: u32,
    pub quality: crate::config::VideoQuality,
    pub draw_mouse: bool,
    /// Marks the mouse clicks in the video. On Windows a window of SnapKit draws them
    /// (`platform::ClickHalo`); on macOS FFmpeg draws them into the frames.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub highlight_clicks: bool,
    /// Notes where the pointer goes, for the zooms of the video editor.
    pub track_pointer: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            system_audio: true,
            microphone: false,
            fps: 30,
            quality: crate::config::VideoQuality::High,
            draw_mouse: true,
            highlight_clicks: false,
            track_pointer: false,
        }
    }
}

/// Path of the bundled `ffmpeg` (`ffmpeg.exe` on Windows, or system `ffmpeg` on macOS/Linux), if it exists.
pub fn find_ffmpeg() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::var_os("SNAPKIT_FFMPEG_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    candidates.extend(crate::platform::bundled_helper_dirs("ffmpeg"));
    #[cfg(debug_assertions)]
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor").join("ffmpeg"));
    if let Some(found) = candidates.into_iter().map(|d| d.join(crate::platform::exe_name("ffmpeg"))).find(|p| p.is_file()) {
        return Some(found);
    }
    #[cfg(not(windows))]
    {
        if let Some(paths) = std::env::var_os("PATH")
            && let Some(found) = std::env::split_paths(&paths)
                .map(|p| p.join("ffmpeg"))
                .find(|p| p.is_file())
        {
            return Some(found);
        }
        #[cfg(target_os = "macos")]
        let system_bins = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"];
        #[cfg(target_os = "linux")]
        let system_bins = ["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg"];
        for p in system_bins {
            let path = Path::new(p);
            if path.is_file() {
                return Some(path.to_path_buf());
            }
        }
    }
    None
}

fn ffmpeg_command(ffmpeg: &Path) -> Command {
    let mut cmd = crate::platform::background_command(ffmpeg);
    // Bundled `ffmpeg.exe` embeds `<dpiAwareness>PerMonitorV2</dpiAwareness>` in its manifest;
    // clearing `__COMPAT_LAYER` ensures an inherited `HighDpiAware` AppCompat shim never downgrades
    // it to single-monitor System DPI on mixed-scaling multi-monitor setups.
    cmd.env_remove("__COMPAT_LAYER");
    cmd
}

/// Bit rate in kbit/s for a `w`×`h` video: proportional to the area (~8 Mbit/s at 1920×1080),
/// scaled by the quality preset.
fn bitrate_kbps(w: i32, h: i32, quality: crate::config::VideoQuality) -> i64 {
    let base_kbps = (w as i64 * h as i64) / 260;
    ((base_kbps as f64 * quality.bitrate_factor()).round() as i64).clamp(1000, 35_000)
}

#[cfg(target_os = "linux")]
const LINUX_ENCODERS: [&str; 2] = ["libx264", "libopenh264"];

#[cfg(target_os = "linux")]
fn pick_from_list(listing: &str, candidates: &[&'static str]) -> &'static str {
    candidates
        .iter()
        .copied()
        .find(|name| listing.lines().any(|l| l.split_whitespace().nth(1) == Some(*name)))
        .unwrap_or(candidates[0])
}

#[cfg(target_os = "linux")]
fn pick_linux_encoder(listing: &str) -> &'static str {
    pick_from_list(listing, &LINUX_ENCODERS)
}

/// Preferred H.264 encoder for the current platform and FFmpeg binary, probed once per run.
pub fn preferred_h264_encoder(ffmpeg: &Path) -> &'static str {
    #[cfg(windows)]
    {
        let _ = ffmpeg;
        "libopenh264"
    }
    #[cfg(target_os = "macos")]
    {
        mac_encoder(ffmpeg)
    }
    #[cfg(target_os = "linux")]
    {
        static CHOSEN: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
        CHOSEN.get_or_init(|| {
            ffmpeg_command(ffmpeg)
                .args(["-hide_banner", "-encoders"])
                .stdin(Stdio::null())
                .output()
                .map(|o| pick_linux_encoder(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or(LINUX_ENCODERS[0])
        })
    }
}

fn push_h264_encoder_args(args: &mut Vec<String>, encoder: &str, bitrate: &str) {
    args.extend(["-c:v".to_owned(), encoder.to_owned()]);
    match encoder {
        "h264_videotoolbox" => args.extend(["-realtime".to_owned(), "1".to_owned(), "-allow_sw".to_owned(), "1".to_owned()]),
        "libx264" => args.extend(["-preset".to_owned(), "veryfast".to_owned()]),
        _ => {}
    }
    args.extend(["-b:v".to_owned(), bitrate.to_owned(), "-pix_fmt".to_owned(), "yuv420p".to_owned()]);
    if encoder == "libopenh264" {
        // Without this it uses one thread, too slow for a large screen at 60 frames per second.
        let n = (std::thread::available_parallelism().map_or(1, |n| n.get()) / 2).clamp(1, 8).to_string();
        args.extend(["-threads".to_owned(), n.clone(), "-slices".to_owned(), n]);
    }
}

/// Converts the colors of the screen the way players expect in HD video, and says so in the file.
/// Otherwise reds and greens come out slightly off.
const TO_VIDEO_COLORS: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p";

/// Writes to FFmpeg's error output when the video started, by the computer's clock in microseconds.
/// It's worked out again for several of the first frames, since a frame can only be late: see
/// [`video_start`]. The picture isn't changed.
const START_CLOCK: &str = "setpts='PTS+0*if(lt(N,120)*not(mod(N,10)),print(RTCTIME-T*1000000,16),0)'";

/// Separates the moment the video started, in seconds since 1970, from the actual errors in what
/// FFmpeg wrote.
fn video_start(output: &str) -> (Option<f64>, String) {
    let (clock, errors): (Vec<&str>, Vec<&str>) = output.lines().partition(|line| line.starts_with("[Eval @"));
    let start = clock
        .iter()
        .filter_map(|line| line.rsplit(' ').next()?.parse::<f64>().ok())
        .filter(|micros| micros.is_finite())
        .reduce(f64::min);
    (start.map(|micros| micros / 1e6), errors.join("\n"))
}

fn push_color_tags(args: &mut Vec<String>) {
    for tag in ["-colorspace", "-color_primaries", "-color_trc"] {
        args.extend([tag.to_owned(), "bt709".to_owned()]);
    }
}

/// FFmpeg command line to record the image of `rect` to `out` (Windows `gdigrab`, Linux `x11grab`).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn capture_args(rect: PxRect, options: Options, encoder: &str, out: &Path) -> Vec<String> {
    // H.264 requires an even width and height.
    let (w, h) = ((rect.2 - rect.0) & !1, (rect.3 - rect.1) & !1);
    let fps = options.fps.clamp(10, 60);
    let kbps = bitrate_kbps(w, h, options.quality);
    let draw_mouse = if options.draw_mouse { "1" } else { "0" };
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-thread_queue_size", "1024"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut add = |key: &str, value: String| a.extend([key.to_owned(), value]);
    #[cfg(not(target_os = "linux"))]
    {
        add("-f", "gdigrab".to_owned());
        add("-draw_mouse", draw_mouse.to_owned());
        add("-framerate", fps.to_string());
        add("-offset_x", rect.0.to_string());
        add("-offset_y", rect.1.to_string());
        add("-video_size", format!("{w}x{h}"));
        add("-i", "desktop".to_owned());
    }
    #[cfg(target_os = "linux")]
    {
        let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_owned());
        add("-f", "x11grab".to_owned());
        add("-draw_mouse", draw_mouse.to_owned());
        add("-framerate", fps.to_string());
        add("-video_size", format!("{w}x{h}"));
        add("-i", format!("{display}+{},{}", rect.0, rect.1));
    }
    a.extend(["-vf".to_owned(), format!("{START_CLOCK},{TO_VIDEO_COLORS}")]);
    finish_capture_args(&mut a, encoder, kbps, out);
    a
}

fn finish_capture_args(args: &mut Vec<String>, encoder: &str, kbps: i64, out: &Path) {
    push_h264_encoder_args(args, encoder, &format!("{kbps}k"));
    push_color_tags(args);
    args.extend(["-movflags".to_owned(), "+faststart".to_owned(), out.to_string_lossy().into_owned()]);
}

/// FFmpeg command line to record `rect` with `ddagrab`, from a monitor given as
/// [`crate::platform::desktop_output`] does. It gets every frame, even at 60 per second on a large
/// screen, where `gdigrab` gets about half.
#[cfg(windows)]
fn ddagrab_args(rect: PxRect, monitor: (u32, u32, (i32, i32)), options: Options, encoder: &str, out: &Path) -> Vec<String> {
    let (w, h) = ((rect.2 - rect.0) & !1, (rect.3 - rect.1) & !1);
    let (adapter, output, (left, top)) = monitor;
    let source = format!(
        "ddagrab=output_idx={output}:framerate={}:video_size={w}x{h}:offset_x={}:offset_y={}:draw_mouse={},hwdownload,format=bgra,{START_CLOCK},{TO_VIDEO_COLORS}[v]",
        options.fps.clamp(10, 60),
        rect.0 - left,
        rect.1 - top,
        options.draw_mouse as u8,
    );
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-init_hw_device"].map(str::to_owned).to_vec();
    a.push(format!("d3d11va=screen:{adapter}"));
    a.extend(["-filter_hw_device", "screen", "-filter_complex"].map(str::to_owned));
    a.push(source);
    a.extend(["-map", "[v]"].map(str::to_owned));
    finish_capture_args(&mut a, encoder, bitrate_kbps(w, h, options.quality), out);
    a
}

/// A way to record the screen.
struct Method {
    args: Vec<String>,
    /// It may not work on this computer: wait for the first frame before counting on it.
    unsure: bool,
}

/// The ways to record `rect`, the best one first.
fn capture_methods(ffmpeg: &Path, rect: PxRect, options: Options, out: &Path) -> Result<Vec<Method>, String> {
    let mut methods = Vec::new();
    #[cfg(windows)]
    if let Some(monitor) = crate::platform::desktop_output(rect) {
        let args = ddagrab_args(rect, monitor, options, preferred_h264_encoder(ffmpeg), out);
        methods.push(Method { args, unsure: true });
    }
    methods.push(Method { args: capture_command(ffmpeg, rect, options, out)?, unsure: false });
    Ok(methods)
}

/// The FFmpeg command line that records `rect` anywhere on Windows/Linux, straight from the desktop.
#[cfg(not(target_os = "macos"))]
fn capture_command(ffmpeg: &Path, rect: PxRect, options: Options, out: &Path) -> Result<Vec<String>, String> {
    Ok(capture_args(rect, options, preferred_h264_encoder(ffmpeg), out))
}

/// The FFmpeg command line that records `rect`: on macOS, the display that holds most of it,
/// cropped to the area.
#[cfg(target_os = "macos")]
fn capture_command(ffmpeg: &Path, rect: PxRect, options: Options, out: &Path) -> Result<Vec<String>, String> {
    let crop = screen_crop(rect, crate::platform::scale(), &screens())
        .ok_or_else(|| t!("a área não está em nenhuma tela", "the area isn't on any display").to_owned())?;
    Ok(avfoundation_args(crop, options, mac_encoder(ffmpeg), out))
}

/// A display as FFmpeg's `avfoundation` sees it.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    /// Position in `CGGetActiveDisplayList`, which is the N of FFmpeg's "Capture screen N".
    index: usize,
    /// Bounds in global points, top-left origin: (x, y, width, height).
    bounds: (f64, f64, f64, f64),
    /// The display's own pixels per point (2 on Retina screens, 1 on most external ones).
    scale: f64,
}

/// What to record of one display, in that display's own pixels.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
struct ScreenCrop {
    /// FFmpeg's number for the display ("Capture screen N").
    screen: usize,
    /// Size of the whole display.
    frame: (u32, u32),
    /// Area kept: (x, y, width, height), with even width and height.
    area: (u32, u32, u32, u32),
}

#[cfg(target_os = "macos")]
fn screens() -> Vec<Screen> {
    crate::platform::displays()
        .into_iter()
        .enumerate()
        .map(|(index, id)| {
            let b = objc2_core_graphics::CGDisplayBounds(id);
            Screen {
                index,
                bounds: (b.origin.x, b.origin.y, b.size.width, b.size.height),
                scale: crate::platform::display_scale(id),
            }
        })
        .collect()
}

/// Finds the display that holds most of `rect` (screen pixels, `global_scale` pixels per point)
/// and the part of `rect` on it, in the display's own pixels. FFmpeg records one display at a
/// time, so an area that spans two keeps only the part on the display that holds most of it. A display with
/// fewer pixels per point than `global_scale` gives a smaller video, with no pixels made up.
#[cfg(target_os = "macos")]
fn screen_crop(rect: PxRect, global_scale: f64, screens: &[Screen]) -> Option<ScreenCrop> {
    let g = global_scale.max(1e-6);
    let (l, t, r, b) = (rect.0 as f64 / g, rect.1 as f64 / g, rect.2 as f64 / g, rect.3 as f64 / g);
    let mut best: Option<(Screen, (f64, f64, f64, f64))> = None;
    let mut best_area = 0.0;
    for s in screens {
        let (bx, by, bw, bh) = s.bounds;
        let part = (l.max(bx), t.max(by), r.min(bx + bw), b.min(by + bh));
        let area = (part.2 - part.0).max(0.0) * (part.3 - part.1).max(0.0);
        if area > best_area {
            best_area = area;
            best = Some((*s, part));
        }
    }
    let (s, (x0, y0, x1, y1)) = best?;
    let px = |v: f64| (v * s.scale).round().max(0.0) as u32;
    let frame = (px(s.bounds.2), px(s.bounds.3));
    let (left, top) = (px(x0 - s.bounds.0).min(frame.0), px(y0 - s.bounds.1).min(frame.1));
    let (right, bottom) = (px(x1 - s.bounds.0).min(frame.0), px(y1 - s.bounds.1).min(frame.1));
    // H.264 requires an even width and height.
    let (w, h) = (right.saturating_sub(left) & !1, bottom.saturating_sub(top) & !1);
    (w >= 2 && h >= 2).then_some(ScreenCrop { screen: s.index, frame, area: (left, top, w, h) })
}

/// H.264 encoders for the screen recording on macOS, best first: the hardware one keeps the CPU
/// free (and frames from being dropped); the others are software fallbacks.
#[cfg(target_os = "macos")]
const MAC_ENCODERS: [&str; 3] = ["h264_videotoolbox", "libopenh264", "libx264"];

/// Picks the best encoder from FFmpeg's `-encoders` listing (lines like
/// ` V....D h264_videotoolbox    VideoToolbox H.264 Encoder`).
#[cfg(target_os = "macos")]
fn pick_encoder(listing: &str) -> &'static str {
    MAC_ENCODERS
        .into_iter()
        .find(|name| listing.lines().any(|l| l.split_whitespace().nth(1) == Some(*name)))
        .unwrap_or(MAC_ENCODERS[0])
}

/// The encoder the bundled FFmpeg offers, asked once per run.
#[cfg(target_os = "macos")]
fn mac_encoder(ffmpeg: &Path) -> &'static str {
    static CHOSEN: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| {
        ffmpeg_command(ffmpeg)
            .args(["-hide_banner", "-encoders"])
            .stdin(Stdio::null())
            .output()
            .map(|o| pick_encoder(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or(MAC_ENCODERS[0])
    })
}

/// FFmpeg command line to record `crop` to `out` (macOS, `avfoundation`).
#[cfg(target_os = "macos")]
fn avfoundation_args(crop: ScreenCrop, options: Options, encoder: &str, out: &Path) -> Vec<String> {
    let fps = options.fps.clamp(10, 60);
    let (x, y, w, h) = crop.area;
    let (fw, fh) = crop.frame;
    let kbps = bitrate_kbps(w as i32, h as i32, options.quality);
    let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-thread_queue_size", "1024", "-f", "avfoundation"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut add = |key: &str, value: String| a.extend([key.to_owned(), value]);
    add("-capture_cursor", flag(options.draw_mouse));
    add("-capture_mouse_clicks", flag(options.highlight_clicks));
    // A format every display offers; asking for one it doesn't makes FFmpeg complain and pick
    // another.
    add("-pixel_format", "uyvy422".to_owned());
    add("-framerate", fps.to_string());
    add("-i", format!("Capture screen {}:none", crop.screen));
    // The crop is written relative to the frame FFmpeg delivers (iw×ih): with the expected size
    // the values come out exact, and if a macOS version delivers the display at another size the
    // same area is still the one kept.
    add(
        "-vf",
        format!("{START_CLOCK},crop=trunc(iw*{w}/{fw}/2)*2:trunc(ih*{h}/{fh}/2)*2:trunc(iw*{x}/{fw}):trunc(ih*{y}/{fh})"),
    );
    add("-c:v", encoder.to_owned());
    match encoder {
        // Real-time hint; and the software path of VideoToolbox when there's no hardware encoder
        // (virtual machines).
        "h264_videotoolbox" => {
            add("-realtime", "1".to_owned());
            add("-allow_sw", "1".to_owned());
        }
        "libx264" => add("-preset", "veryfast".to_owned()),
        _ => {}
    }
    add("-b:v", format!("{kbps}k"));
    add("-pix_fmt", "yuv420p".to_owned());
    add("-movflags", "+faststart".to_owned());
    a.push(out.to_string_lossy().into_owned());
    a
}

/// Command line to join the video and the audio, dropping `skip` from the start of the audio.
fn mux_args(video: &Path, audio: &Path, skip: Duration, out: &Path) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
    a.push(path(video));
    a.extend(["-ss".to_owned(), format!("{:.3}", skip.as_secs_f64()), "-i".to_owned(), path(audio)]);
    // The image is copied without re-encoding; only the audio is converted to AAC.
    for s in ["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-shortest", "-movflags", "+faststart"] {
        a.push(s.to_owned());
    }
    a.push(path(out));
    a
}

/// Reads the length from FFmpeg's description of a file: `Duration: 00:01:02.50, …`.
fn parse_duration(description: &str) -> Option<Duration> {
    let start = description.find("Duration: ")? + "Duration: ".len();
    let value = description[start..].split(',').next()?.trim();
    let mut parts = value.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some(Duration::from_secs_f64(hours * 3600.0 + minutes * 60.0 + seconds))
}

fn media_duration(ffmpeg: &Path, file: &Path) -> Option<Duration> {
    let output = ffmpeg_command(ffmpeg).args(["-hide_banner", "-i"]).arg(file).output().ok()?;
    // The description goes to the error output (FFmpeg complains about the missing output file).
    parse_duration(&String::from_utf8_lossy(&output.stderr))
}

/// Recordings folder: the user's `Videos\SnapKit` (`Movies/SnapKit` on macOS).
pub fn videos_dir() -> PathBuf {
    crate::platform::movies_dir().join("SnapKit")
}

/// A recording in progress.
pub struct Recorder {
    ffmpeg: PathBuf,
    child: Child,
    stderr_reader: Option<std::thread::JoinHandle<String>>,
    audio: Option<AudioRecording>,
    tracker: Option<Tracker>,
    /// Final file and the two temporary ones (image and audio).
    path: PathBuf,
    video_part: PathBuf,
    audio_part: PathBuf,
    started: Instant,
    stopped: bool,
    /// Warnings about audio that couldn't be included.
    pub warnings: Vec<String>,
}

impl Recorder {
    /// Starts recording the area `rect` (screen coordinates) to the file `dir\name.mp4`.
    pub fn start(rect: PxRect, options: Options, dir: &Path, name: &str) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
        if rect.2 - rect.0 < 16 || rect.3 - rect.1 < 16 {
            return Err(t!("área pequena demais para gravar", "area too small to record").to_owned());
        }
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{name}.mp4"));
        let video_part = dir.join(format!("{name}.video.mp4"));
        let audio_part = dir.join(format!("{name}.audio.wav"));
        let methods = capture_methods(&ffmpeg, rect, options, &video_part)?;

        // Audio that fails doesn't stop the recording: it goes on without that source, with a
        // warning.
        let (audio, warnings) = if options.system_audio || options.microphone {
            AudioRecording::start(options.system_audio, options.microphone, &audio_part)
        } else {
            (None, Vec::new())
        };

        match start_capture(&ffmpeg, methods) {
            Ok((child, stderr_reader)) => {
                Ok(Self {
                    ffmpeg,
                    child,
                    stderr_reader,
                    audio,
                    tracker: options.track_pointer.then(|| Tracker::start(rect)),
                    path,
                    video_part,
                    audio_part,
                    started: Instant::now(),
                    stopped: false,
                    warnings,
                })
            }
            Err(e) => {
                if let Some(a) = audio {
                    let _ = a.stop();
                    let _ = std::fs::remove_file(&audio_part);
                }
                Err(tf!("não foi possível iniciar o FFmpeg: {e}", "could not start FFmpeg: {e}"))
            }
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Did FFmpeg exit on its own? (That only happens on error.)
    pub fn has_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// Ends the recording, joins image and audio and returns the final file.
    #[cfg(test)]
    pub fn stop(self) -> Result<PathBuf, String> {
        self.finish().map(|part| part.path)
    }

    /// Ends the recording and joins image and audio.
    fn finish(mut self) -> Result<Part, String> {
        self.stopped = true;
        let (stopped_at, stopped) = (SystemTime::now(), Instant::now());
        let track = self.tracker.take().map(Tracker::stop);
        // "q" on standard input asks FFmpeg to close the file properly; dropping stdin closes the
        // pipe so FFmpeg sees EOF as well.
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
            }
        }
        // FFmpeg takes a moment to obey, so the audio goes on until the image has really ended.
        let audio_extra = stopped.elapsed();
        let audio = self.audio.take().map(AudioRecording::stop);
        let output = self
            .stderr_reader
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        let (video_start, errors) = video_start(&output);
        if !std::fs::metadata(&self.video_part).is_ok_and(|m| m.len() > 0) {
            let _ = std::fs::remove_file(&self.video_part);
            let _ = std::fs::remove_file(&self.audio_part);
            return Err(tf!("a gravação não gerou arquivo. {}", "the recording produced no file. {}", errors.trim()));
        }

        let needs_length = track.is_some() || matches!(audio, Some(Ok(_)));
        let length = needs_length.then(|| media_duration(&self.ffmpeg, &self.video_part)).flatten();
        let seconds = length.unwrap_or_default().as_secs_f64();
        // Where the video was when it was asked to stop: that's what the pointer and the audio are
        // aligned with. Without a believable start time, that was its end.
        let stop_time = video_start
            .and_then(|start| Some(stopped_at.duration_since(UNIX_EPOCH).ok()?.as_secs_f64() - start))
            .filter(|at| (seconds - 1.0..seconds + 10.0).contains(at))
            .unwrap_or(seconds);
        let part = |path: &Path, track: Option<Stopped>| Part {
            path: path.to_path_buf(),
            length: seconds,
            track: track.map(|t| t.aligned(seconds, stop_time)).unwrap_or_default(),
        };
        let result = match audio {
            Some(Ok((wav, audio_len))) if length.is_some() => {
                let before = audio_len.as_secs_f64() - audio_extra.as_secs_f64() - stop_time;
                self.mux(&wav, Duration::from_secs_f64(before.max(0.0)))
            }
            Some(Ok(_)) => Err(t!("duração do vídeo desconhecida", "unknown video length").to_owned()),
            // No audio (not requested, or it failed): the image file is already the result.
            _ => std::fs::rename(&self.video_part, &self.path).map_err(|e| e.to_string()),
        };
        let _ = std::fs::remove_file(&self.audio_part);
        match result {
            Ok(()) => Ok(part(&self.path, track)),
            // If joining fails, the recorded image isn't lost: it just has no sound.
            Err(e) => match std::fs::rename(&self.video_part, &self.path) {
                Ok(()) => Ok(part(&self.path, track)),
                Err(_) => {
                    let _ = std::fs::remove_file(&self.video_part);
                    Err(e)
                }
            },
        }
    }

    /// Joins the image and the audio, leaving out the `skip` at the start of the audio, from before the
    /// image started.
    fn mux(&self, wav: &Path, skip: Duration) -> Result<(), String> {
        let output = ffmpeg_command(&self.ffmpeg)
            .args(mux_args(&self.video_part, wav, skip, &self.path))
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() && self.path.is_file() {
            let _ = std::fs::remove_file(&self.video_part);
            Ok(())
        } else {
            let _ = std::fs::remove_file(&self.path);
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    }
}

/// A stretch of the recording already closed.
struct Part {
    path: PathBuf,
    /// Seconds, when something needed to know.
    length: f64,
    track: Track,
}

type StderrReader = Option<std::thread::JoinHandle<String>>;

/// Longest wait for the first frame of a way of recording that may not work.
const FIRST_FRAME: Duration = Duration::from_secs(3);

/// Starts FFmpeg with the first of `methods` that works.
fn start_capture(ffmpeg: &Path, methods: Vec<Method>) -> std::io::Result<(Child, StderrReader)> {
    let mut last = Err(std::io::ErrorKind::NotFound.into());
    for method in methods {
        let child = ffmpeg_command(ffmpeg)
            .args(["-progress", "pipe:1", "-stats_period", "0.05"])
            .args(&method.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(e) => {
                last = Err(e);
                continue;
            }
        };
        crate::platform::end_with_us(&child);
        // Both outputs are read in the background so a full pipe can never block FFmpeg.
        let stderr_reader = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut buf = String::new();
                let _ = stderr.read_to_string(&mut buf);
                buf
            })
        });
        let recording = Arc::new(AtomicBool::new(false));
        if let Some(stdout) = child.stdout.take() {
            let recording = recording.clone();
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                    if line.strip_prefix("frame=").and_then(|n| n.trim().parse::<u64>().ok()).is_some_and(|n| n > 0) {
                        recording.store(true, Ordering::Relaxed);
                    }
                }
            });
        }
        if method.unsure {
            let deadline = Instant::now() + FIRST_FRAME;
            while !recording.load(Ordering::Relaxed) && Instant::now() < deadline && matches!(child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(10));
            }
            if !recording.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let error = stderr_reader.and_then(|h| h.join().ok()).unwrap_or_default();
                last = Err(std::io::Error::other(error.trim().to_owned()));
                continue;
            }
        }
        return Ok((child, stderr_reader));
    }
    last
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        if let Some(audio) = self.audio.take() {
            let _ = audio.stop();
        }
        drop(self.tracker.take().map(Tracker::stop));
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.stderr_reader.take() {
            let _ = reader.join();
        }
        let _ = std::fs::remove_file(&self.video_part);
        let _ = std::fs::remove_file(&self.audio_part);
    }
}

const MAX_RECOVERIES: u32 = 20;

/// A recording that can be paused. FFmpeg can't pause a screen capture, so each stretch between
/// pauses is a separate recording; when it stops, the stretches are joined without re-encoding.
pub struct Session {
    ffmpeg: PathBuf,
    rect: PxRect,
    options: Options,
    dir: PathBuf,
    name: String,
    /// Stretches already closed, in order.
    parts: Vec<PathBuf>,
    /// Path of the pointer in the stretches already closed, and their total length.
    track: Track,
    track_length: f64,
    current: Option<Recorder>,
    /// Times the recording went on after FFmpeg stopped by itself.
    recoveries: u32,
    /// Total time of the stretches already closed.
    recorded: Duration,
    stopped: bool,
    /// Warnings about audio that couldn't be included.
    pub warnings: Vec<String>,
}

impl Session {
    /// Starts recording the area `rect` (screen coordinates); the result will be `dir\name.mp4`.
    pub fn start(rect: PxRect, options: Options, dir: &Path, name: &str) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
        let mut session = Self {
            ffmpeg,
            rect,
            options,
            dir: dir.to_path_buf(),
            name: name.to_owned(),
            parts: Vec::new(),
            track: Track::default(),
            track_length: 0.0,
            current: None,
            recoveries: 0,
            recorded: Duration::ZERO,
            stopped: false,
            warnings: Vec::new(),
        };
        session.resume()?;
        Ok(session)
    }

    pub fn is_paused(&self) -> bool {
        self.current.is_none()
    }

    /// Closes the stretch in progress. The screen isn't recorded until [`Self::resume`].
    pub fn pause(&mut self) -> Result<(), String> {
        let Some(recorder) = self.current.take() else { return Ok(()) };
        self.recorded += recorder.elapsed();
        let part = recorder.finish()?;
        self.parts.push(part.path);
        self.track.append(part.track, self.track_length);
        self.track_length += part.length;
        Ok(())
    }

    /// Starts a new stretch.
    pub fn resume(&mut self) -> Result<(), String> {
        if self.current.is_some() {
            return Ok(());
        }
        let part = format!("{}.part{}", self.name, self.parts.len() + 1);
        let recorder = Recorder::start(self.rect, self.options, &self.dir, &part)?;
        for w in &recorder.warnings {
            if !self.warnings.contains(w) {
                self.warnings.push(w.clone());
            }
        }
        self.current = Some(recorder);
        Ok(())
    }

    /// Time recorded, not counting the pauses.
    pub fn elapsed(&self) -> Duration {
        self.recorded + self.current.as_ref().map_or(Duration::ZERO, Recorder::elapsed)
    }

    /// Did the recording end on its own? Windows takes the screen away from FFmpeg when it asks for
    /// permission, when a game goes full screen or when the resolution changes, so the recording goes
    /// on in a new stretch, unless that keeps happening.
    pub fn has_exited(&mut self) -> bool {
        if !self.current.as_mut().is_some_and(Recorder::has_exited) {
            return false;
        }
        self.recoveries += 1;
        // A stretch that didn't last leaves nothing behind, and the others are kept.
        let _ = self.pause();
        self.recoveries > MAX_RECOVERIES || self.resume().is_err()
    }

    /// Ends the recording, joins the stretches and returns the final file, with the path of the
    /// pointer beside it if it was asked for.
    pub fn stop(mut self) -> Result<PathBuf, String> {
        // An error in the last stretch doesn't throw away the earlier ones.
        let last = self.pause();
        self.stopped = true;
        let out = self.dir.join(format!("{}.mp4", self.name));
        if self.options.track_pointer {
            self.track.save(&out);
        }
        match self.parts.as_slice() {
            [] => Err(last.err().unwrap_or_else(|| t!("nada foi gravado", "nothing was recorded").to_owned())),
            [only] => std::fs::rename(only, &out).map(|()| out).map_err(|e| e.to_string()),
            parts => {
                let list = self.dir.join(format!("{}.parts.txt", self.name));
                std::fs::write(&list, concat_list(parts)).map_err(|e| e.to_string())?;
                let mut output = ffmpeg_command(&self.ffmpeg)
                    .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"])
                    .arg(&list)
                    .args(["-c", "copy", "-movflags", "+faststart"])
                    .arg(&out)
                    .output()
                    .map_err(|e| e.to_string())?;
                if !output.status.success() {
                    // If one stretch had audio and another fell back to video-only, retry joining
                    // the video stream alone rather than failing the whole recording.
                    let _ = std::fs::remove_file(&out);
                    if let Ok(fallback) = ffmpeg_command(&self.ffmpeg)
                        .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"])
                        .arg(&list)
                        .args(["-map", "0:v", "-c:v", "copy", "-movflags", "+faststart"])
                        .arg(&out)
                        .output()
                        && fallback.status.success()
                    {
                        output = fallback;
                    }
                }
                let _ = std::fs::remove_file(&list);
                if output.status.success() && out.is_file() {
                    for part in parts {
                        let _ = std::fs::remove_file(part);
                    }
                    Ok(out)
                } else {
                    let _ = std::fs::remove_file(&out);
                    Err(tf!(
                        "não foi possível emendar os trechos (eles continuam na pasta). {}",
                        "could not join the clips (they are still in the folder). {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ))
                }
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        drop(self.current.take());
        for part in self.parts.drain(..) {
            let _ = std::fs::remove_file(part);
        }
    }
}

/// List of files in the format FFmpeg uses for joining: one `file '…'` line per stretch.
fn concat_list(parts: &[PathBuf]) -> String {
    parts.iter().map(|p| format!("file '{}'\n", p.to_string_lossy().replace('\'', r"'\''"))).collect()
}

/// Metadata probed from a video file via FFmpeg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    pub fps: f64,
    pub has_audio: bool,
}

fn parse_video_info(description: &str) -> Option<VideoInfo> {
    let duration = parse_duration(description)?.as_secs_f64();
    let video_line = description.lines().find(|l| l.contains("Video:"))?;
    let mut dims = None;
    for token in video_line.split([',', ' ', '[', ']', '(', ')']) {
        if let Some((w_str, h_str)) = token.split_once('x')
            && !w_str.is_empty()
            && !h_str.is_empty()
            && !w_str.starts_with('0')
            && w_str.bytes().all(|b| b.is_ascii_digit())
            && h_str.bytes().all(|b| b.is_ascii_digit())
            && let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>())
            && w > 0
            && h > 0
        {
            dims = Some((w, h));
            break;
        }
    }
    let (width, height) = dims?;
    let fps = video_line
        .split(" fps")
        .next()
        .and_then(|before| before.rsplit(',').next())
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(30.0);
    let has_audio = description.lines().any(|l| l.contains("Audio:"));
    Some(VideoInfo { width, height, duration, fps, has_audio })
}

/// Probes dimensions, duration, frame rate, and audio presence of a video file.
pub fn probe(video: &Path) -> Option<VideoInfo> {
    let ffmpeg = find_ffmpeg()?;
    let output = ffmpeg_command(&ffmpeg).args(["-hide_banner", "-i"]).arg(video).output().ok()?;
    parse_video_info(&String::from_utf8_lossy(&output.stderr))
}

fn extract_frame_with(
    ffmpeg: &Path,
    video: &Path,
    at_secs: f64,
    scale_height: Option<u32>,
) -> Result<image::RgbaImage, String> {
    let run = |secs: f64| -> std::io::Result<std::process::Output> {
        let mut cmd = ffmpeg_command(ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-ss", &format!("{:.3}", secs.max(0.0)), "-i"])
            .arg(video);
        if let Some(h) = scale_height {
            cmd.args(["-vf", &format!("scale=-2:{}", h.max(32))]);
        }
        cmd.args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
    };
    let mut output = run(at_secs).map_err(|e| e.to_string())?;
    if output.stdout.is_empty() && at_secs > 0.0 {
        output = run(0.0).map_err(|e| e.to_string())?;
    }
    if output.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    image::load_from_memory(&output.stdout).map(|img| img.to_rgba8()).map_err(|e| e.to_string())
}

/// Extracts a single RGBA frame from `video` at `at_secs`.
pub fn extract_frame(video: &Path, at_secs: f64) -> Result<image::RgbaImage, String> {
    let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
    extract_frame_with(&ffmpeg, video, at_secs, None)
}

/// Fast single-frame RGBA extraction using rawvideo pipe instead of PNG encode/decode when
/// dimensions `(width, height)` are known; falls back to [`extract_frame`] otherwise.
pub fn extract_frame_fast(
    video: &Path,
    at_secs: f64,
    width: u32,
    height: u32,
) -> Result<image::RgbaImage, String> {
    if width == 0 || height == 0 {
        return extract_frame(video, at_secs);
    }
    let ffmpeg = find_ffmpeg().ok_or(t!(
        "o FFmpeg não foi encontrado (pasta ffmpeg)",
        "FFmpeg was not found (ffmpeg folder)"
    ))?;
    let need = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .unwrap_or(0);
    if need == 0 {
        return extract_frame_with(&ffmpeg, video, at_secs, None);
    }

    let run_raw = |secs: f64| -> Option<image::RgbaImage> {
        let mut child = ffmpeg_command(&ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-ss",
                &format!("{:.3}", secs.max(0.0)),
                "-i",
            ])
            .arg(video)
            .args([
                "-frames:v",
                "1",
                "-s",
                &format!("{width}x{height}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        crate::platform::end_with_us(&child);
        let mut stdout = child.stdout.take()?;
        let mut buf = vec![0u8; need];
        let ok = stdout.read_exact(&mut buf).is_ok();
        drop(stdout);
        let _ = child.kill();
        let _ = child.wait();
        if ok {
            image::RgbaImage::from_raw(width, height, buf)
        } else {
            None
        }
    };

    if let Some(img) = run_raw(at_secs) {
        return Ok(img);
    }
    if at_secs > 0.0
        && let Some(img) = run_raw(0.0)
    {
        return Ok(img);
    }
    extract_frame_with(&ffmpeg, video, at_secs, None)
}

fn stream_args(
    video: &Path,
    start_secs: f64,
    end_secs: Option<f64>,
    info: VideoInfo,
    max_width: u32,
) -> (Vec<String>, u32, u32, u32) {
    let w0 = info.width.max(2);
    let h0 = info.height.max(2);
    let (pw, ph) = if max_width > 0 && w0 > max_width {
        let scale = max_width as f64 / w0 as f64;
        let sw = ((w0 as f64 * scale).round() as u32 & !1).max(2);
        let sh = ((h0 as f64 * scale).round() as u32 & !1).max(2);
        (sw, sh)
    } else {
        ((w0 & !1).max(2), (h0 & !1).max(2))
    };
    let fps = info.fps.round().clamp(15.0, 60.0) as u32;
    let start = start_secs.max(0.0);
    let mut a = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-ss".to_owned(),
        format!("{start:.3}"),
    ];
    if let Some(end) = end_secs
        && end > start
    {
        a.extend(["-to".to_owned(), format!("{end:.3}")]);
    }
    a.extend([
        "-i".to_owned(),
        video.to_string_lossy().into_owned(),
        "-vf".to_owned(),
        format!("scale={pw}:{ph}:flags=fast_bilinear"),
        "-r".to_owned(),
        fps.to_string(),
        "-f".to_owned(),
        "rawvideo".to_owned(),
        "-pix_fmt".to_owned(),
        "rgba".to_owned(),
        "-".to_owned(),
    ]);
    (a, pw, ph, fps)
}

/// Continuous raw-RGBA video frame stream decoded by a single background `ffmpeg` child process.
pub struct FrameStream {
    child: Child,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<(f64, image::RgbaImage)>>>,
    reader: Option<std::thread::JoinHandle<()>>,
    stderr_reader: Option<std::thread::JoinHandle<()>>,
    stopped: bool,
}

impl FrameStream {
    /// Starts streaming scaled raw-RGBA frames from `video` starting at `start_secs` up to `end_secs`,
    /// paced in real time according to `info.fps` and `speed`.
    pub fn start(
        video: &Path,
        start_secs: f64,
        end_secs: Option<f64>,
        info: VideoInfo,
        speed: f64,
        max_width: u32,
        on_frame: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or(t!(
            "o FFmpeg não foi encontrado (pasta ffmpeg)",
            "FFmpeg was not found (ffmpeg folder)"
        ))?;
        let start = start_secs.max(0.0);
        let (args, pw, ph, fps) = stream_args(video, start, end_secs, info, max_width);
        let frame_bytes = (pw as usize) * (ph as usize) * 4;
        let eff_speed = speed.clamp(0.25, 4.0);

        let mut child = ffmpeg_command(&ffmpeg)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| tf!("não foi possível iniciar o FFmpeg: {e}", "could not start FFmpeg: {e}"))?;
        crate::platform::end_with_us(&child);

        let stderr_reader = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut sink = [0u8; 1024];
                while let Ok(n) = stderr.read(&mut sink) {
                    if n == 0 {
                        break;
                    }
                }
            })
        });

        let stop = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let latest: Arc<Mutex<Option<(f64, image::RgbaImage)>>> = Arc::new(Mutex::new(None));

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| "FFmpeg stdout unavailable".to_owned())?;
        let stop_clone = stop.clone();
        let finished_clone = finished.clone();
        let latest_clone = latest.clone();

        let reader = std::thread::spawn(move || {
            let mut stream_started: Option<Instant> = None;
            let frame_interval = 1.0 / (fps as f64 * eff_speed);
            let max_lag = Duration::from_secs_f64(frame_interval);
            let mut frame_idx: u64 = 0;
            let mut skipped_in_a_row: u32 = 0;
            let mut scratch = vec![0u8; frame_bytes];

            while !stop_clone.load(Ordering::Relaxed) {
                let ts = start + (frame_idx as f64) / (fps as f64);
                if let Some(end) = end_secs
                    && ts > end + 1e-4
                {
                    break;
                }
                if stdout.read_exact(&mut scratch).is_err() {
                    break;
                }
                if stop_clone.load(Ordering::Relaxed) {
                    break;
                }

                let started = *stream_started.get_or_insert_with(Instant::now);
                let target = started + Duration::from_secs_f64(frame_idx as f64 * frame_interval);
                let now = Instant::now();

                if target > now {
                    // Ahead of schedule: sleep in short slices so stop() wakes quickly.
                    while !stop_clone.load(Ordering::Relaxed) {
                        let cur = Instant::now();
                        if cur >= target {
                            break;
                        }
                        let rem = (target - cur).min(Duration::from_millis(12));
                        std::thread::sleep(rem);
                    }
                    if stop_clone.load(Ordering::Relaxed) {
                        break;
                    }
                } else if frame_idx > 0
                    && now.duration_since(target) > max_lag
                    && skipped_in_a_row < 3
                {
                    // Behind schedule by more than 1 frame: advance pipe without publishing
                    // so playback stays real-time without building latency.
                    skipped_in_a_row += 1;
                    frame_idx += 1;
                    continue;
                }

                skipped_in_a_row = 0;
                if let Some(img) = image::RgbaImage::from_raw(pw, ph, scratch.clone()) {
                    *latest_clone.lock().unwrap() = Some((ts, img));
                    on_frame();
                }
                frame_idx += 1;
            }

            if !stop_clone.load(Ordering::Relaxed) {
                finished_clone.store(true, Ordering::SeqCst);
                on_frame();
            }
        });

        Ok(Self {
            child,
            stop,
            finished,
            latest,
            reader: Some(reader),
            stderr_reader,
            stopped: false,
        })
    }

    /// Takes the most recently decoded `(timestamp_secs, RgbaImage)` frame, if a new one arrived.
    pub fn take_frame(&self) -> Option<(f64, image::RgbaImage)> {
        self.latest.lock().unwrap().take()
    }

    /// Returns true once the stream has reached `end_secs` or EOF.
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }

    /// Stops the background FFmpeg process and cleans up reader threads.
    pub fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.child.kill();
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_reader.take() {
            let _ = handle.join();
        }
        let _ = self.child.wait();
    }
}

impl Drop for FrameStream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Extracts `count` evenly spaced thumbnail frames scaled to `thumb_height` pixels tall.
pub fn extract_filmstrip(video: &Path, count: usize, thumb_height: u32) -> Vec<image::RgbaImage> {
    let Some(ffmpeg) = find_ffmpeg() else { return Vec::new() };
    let duration = probe(video).map(|i| i.duration).unwrap_or(0.0);
    let n = count.max(1);
    let h = thumb_height.max(32);
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let t = if duration <= 0.0 || n == 1 {
            0.0
        } else {
            ((i as f64 + 0.5) / n as f64 * duration).min((duration - 0.05).max(0.0))
        };
        if let Ok(frame) = extract_frame_with(&ffmpeg, video, t, Some(h)) {
            frames.push(frame);
        }
    }
    frames
}

/// Length of a video already recorded.
pub fn video_duration(video: &Path) -> Option<Duration> {
    media_duration(&find_ffmpeg()?, video)
}

/// Options for editing/exporting a video (trim, speed, mute, crop, resize).
#[derive(Clone, Debug, PartialEq)]
pub struct VideoEditOptions {
    pub start: f64,
    pub end: Option<f64>,
    pub speed: f64,
    pub mute: bool,
    /// Optional crop `(x, y, width, height)` in video pixels.
    pub crop: Option<(u32, u32, u32, u32)>,
    /// Maximum output width (`0` keeps original/cropped width).
    pub max_width: u32,
    /// Zooms and background.
    pub effects: Effects,
}

impl Default for VideoEditOptions {
    fn default() -> Self {
        Self { start: 0.0, end: None, speed: 1.0, mute: false, crop: None, max_width: 0, effects: Effects::default() }
    }
}

/// Public wrapper around [`atempo_filter`] used by [`crate::audio::AudioPlayer`].
pub fn atempo_filter_str(speed: f64) -> String {
    atempo_filter(speed)
}

/// Computes normalized (`0.0..=1.0`) peak/RMS waveform bars from mono float samples.
pub fn waveform_buckets(samples: &[f32], buckets: usize) -> Vec<f32> {
    let n = buckets.max(1);
    if samples.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0.0f32; n];
    let len = samples.len();
    for (b, slot) in out.iter_mut().enumerate() {
        let s0 = b * len / n;
        let s1 = ((b + 1) * len / n).max(s0 + 1).min(len);
        let mut sum_sq = 0.0f32;
        let mut peak = 0.0f32;
        for &s in &samples[s0..s1] {
            let v = if s.is_finite() { s.abs().min(1.5) } else { 0.0 };
            sum_sq += v * v;
            peak = peak.max(v);
        }
        let rms = (sum_sq / (s1 - s0) as f32).sqrt();
        *slot = rms * 0.65 + peak * 0.35;
    }
    let max_val = out.iter().copied().fold(0.0f32, f32::max);
    if max_val > 1e-4 {
        let norm = max_val.max(0.08);
        for v in &mut out {
            *v = (*v / norm).clamp(0.0, 1.0);
        }
    } else {
        out.fill(0.0);
    }
    out
}

/// Decodes the audio stream of `video` at 4 kHz mono and returns `buckets` normalized amplitude
/// values (`0.0..=1.0`) for timeline visualization.
pub fn extract_waveform(video: &Path, buckets: usize) -> Vec<f32> {
    let Some(ffmpeg) = find_ffmpeg() else { return Vec::new() };
    let Ok(output) = ffmpeg_command(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(video)
        .args(["-vn", "-ac", "1", "-ar", "4000", "-f", "f32le", "-"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() || output.stdout.len() < 4 {
        return Vec::new();
    }
    let (chunks, _) = output.stdout.as_chunks::<4>();
    let samples: Vec<f32> = chunks.iter().map(|b| f32::from_le_bytes(*b)).collect();
    waveform_buckets(&samples, buckets)
}

fn atempo_filter(speed: f64) -> String {
    let mut remaining = speed.clamp(0.25, 4.0);
    let mut stages = Vec::new();
    while remaining > 2.0 + 1e-4 {
        stages.push("atempo=2.0".to_owned());
        remaining /= 2.0;
    }
    while remaining < 0.5 - 1e-4 {
        stages.push("atempo=0.5".to_owned());
        remaining /= 0.5;
    }
    if (remaining - 1.0).abs() > 0.01 || stages.is_empty() {
        stages.push(format!("atempo={remaining:.3}"));
    }
    stages.join(",")
}

fn edit_video_args(video: &Path, opts: &VideoEditOptions, encoder: &str, kbps: i64, out: &Path) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
    a.push(path(video));
    if opts.start > 0.0 {
        a.extend(["-ss".to_owned(), format!("{:.3}", opts.start)]);
    }
    if let Some(end) = opts.end {
        a.extend(["-to".to_owned(), format!("{end:.3}")]);
    }

    let speed = opts.speed.clamp(0.25, 4.0);
    let mut vf_parts = Vec::new();
    if let Some((x, y, w, h)) = opts.crop {
        let cw = (w & !1).max(2);
        let ch = (h & !1).max(2);
        vf_parts.push(format!("crop={cw}:{ch}:{x}:{y}"));
    }
    if opts.max_width > 0 {
        let mw = (opts.max_width & !1).max(2);
        vf_parts.push(format!("scale='min({mw},iw)':-2"));
    }
    if (speed - 1.0).abs() > 0.01 {
        vf_parts.push(format!("setpts={:.4}*PTS", 1.0 / speed));
    }
    if !vf_parts.is_empty() {
        a.extend(["-vf".to_owned(), vf_parts.join(",")]);
    }

    push_h264_encoder_args(&mut a, encoder, &format!("{kbps}k"));
    if opts.mute {
        a.push("-an".to_owned());
    } else {
        if (speed - 1.0).abs() > 0.01 {
            a.extend(["-af".to_owned(), atempo_filter(speed)]);
        }
        for s in ["-c:a", "aac", "-b:a", "160k"] {
            a.push(s.to_owned());
        }
    }
    a.extend(["-movflags".to_owned(), "+faststart".to_owned(), path(out)]);
    a
}

/// Bit rate for an edited video. It's encoded a second time, so it never goes below 8 Mbit/s.
fn edit_kbps(size: Option<(u32, u32)>) -> i64 {
    size.map_or(0, |(w, h)| bitrate_kbps(w as i32, h as i32, crate::config::VideoQuality::High)).max(8000)
}

/// Size of the video that `opts` produces.
fn output_size(info: VideoInfo, opts: &VideoEditOptions) -> (u32, u32) {
    let (w, h) = opts.effects.picture_size(opts.crop.map_or((info.width, info.height), |(_, _, w, h)| (w, h)));
    let even = |v: f64| ((v.round() as u32) & !1).max(2);
    if opts.max_width > 0 && opts.max_width < w {
        (even(opts.max_width as f64), even(h as f64 * opts.max_width as f64 / w as f64))
    } else {
        (even(w as f64), even(h as f64))
    }
}

/// The stretches of the original video that `opts` keeps, each with its speed.
pub fn pieces(info: VideoInfo, opts: &VideoEditOptions) -> Vec<(f64, f64, f64)> {
    let end = opts.end.unwrap_or(info.duration).min(info.duration);
    motion::pieces(opts.start.max(0.0), end, opts.speed, &opts.effects.paces)
}

/// The path of the pointer for the video that `opts` makes out of `video`. With effects drawn into it
/// there's none: the pointer isn't where it was.
pub fn edited_track(video: &Path, opts: &VideoEditOptions) -> Track {
    if !opts.effects.is_empty() {
        return Track::default();
    }
    let (Some(track), Some(info)) = (Track::load(video), probe(video)) else { return Track::default() };
    track.cut(opts.start.max(0.0), opts.end, opts.speed, Crop::from_px(opts.crop, (info.width, info.height)))
}

/// Frames per second of a video with zooms: enough for the camera to move smoothly, even if the
/// recording has fewer.
fn render_fps(info: VideoInfo) -> u32 {
    (info.fps.round() as u32).clamp(30, 60)
}

/// The two FFmpeg command lines that apply the effects: one hands over the frames of the original
/// video, the other receives them drawn and adds the sound of `pieces`.
#[allow(clippy::too_many_arguments)]
fn render_args(
    video: &Path,
    opts: &VideoEditOptions,
    pieces: &[(f64, f64, f64)],
    fps: u32,
    source: (u32, u32),
    size: (u32, u32),
    encoder: &str,
    out: &Path,
) -> (Vec<String>, Vec<String>) {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let own = |list: &[&str]| -> Vec<String> { list.iter().map(|s| s.to_string()).collect() };
    let start = pieces.first().map_or(0.0, |p| p.0);
    let end = pieces.last().map_or(0.0, |p| p.1);
    let clip = ["-ss".to_owned(), format!("{start:.3}"), "-to".to_owned(), format!("{end:.3}"), "-i".to_owned(), path(video)];

    let crop = opts.crop.map_or(String::new(), |(x, y, w, h)| format!("crop={}:{}:{x}:{y},", (w & !1).max(2), (h & !1).max(2)));
    let mut read = own(&["-hide_banner", "-loglevel", "error"]);
    read.extend(clip.clone());
    read.extend(["-vf".to_owned(), format!("{crop}fps={fps},scale={}:{}", source.0, source.1)]);
    read.extend(own(&["-an", "-f", "rawvideo", "-pix_fmt", "rgba", "-"]));

    let mut write = own(&["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-video_size"]);
    write.extend([format!("{}x{}", size.0, size.1), "-framerate".to_owned(), fps.to_string(), "-i".to_owned(), "-".to_owned()]);
    if !opts.mute {
        write.extend(clip);
        // The sound of each stretch, at its own speed, one after the other.
        let n = pieces.len();
        let mut graph = format!("[1:a]asplit={n}{};", (0..n).map(|i| format!("[s{i}]")).collect::<String>());
        for (i, (from, to, speed)) in pieces.iter().enumerate() {
            graph += &format!(
                "[s{i}]atrim={:.3}:{:.3},asetpts=PTS-STARTPTS,{}[a{i}];",
                from - start,
                to - start,
                atempo_filter(*speed)
            );
        }
        graph += &format!("{}concat=n={n}:v=0:a=1[a]", (0..n).map(|i| format!("[a{i}]")).collect::<String>());
        write.extend(["-filter_complex".to_owned(), graph]);
        write.extend(own(&["-map", "[a]", "-c:a", "aac", "-b:a", "160k"]));
    }
    write.extend(own(&["-map", "0:v", "-vf", TO_VIDEO_COLORS]));
    push_h264_encoder_args(&mut write, encoder, &format!("{}k", edit_kbps(Some(size))));
    push_color_tags(&mut write);
    // The picture decides the length: the sound can be a hair longer or shorter.
    write.extend(["-t".to_owned(), format!("{:.3}", motion::playing_time(pieces)), "-movflags".to_owned(), "+faststart".to_owned(), path(out)]);
    (read, write)
}

/// Applies the options to `video` when they include effects, which are drawn here.
fn render_video(ffmpeg: &Path, video: &Path, info: VideoInfo, opts: &VideoEditOptions, out: &Path) -> Result<PathBuf, String> {
    let size = output_size(info, opts);
    let cropped = opts.crop.map_or((info.width, info.height), |(_, _, w, h)| (w, h));
    let crop = Crop::from_px(opts.crop, (info.width, info.height));
    let renderer = Renderer::new(&opts.effects, Track::load(video).as_ref(), crop, cropped, size);
    let fps = render_fps(info);
    let pieces = pieces(info, opts);
    let start = pieces.first().ok_or(t!("todos os trechos foram cortados", "every part of the video was cut"))?.0;
    let total = (motion::playing_time(&pieces) * fps as f64).round().max(1.0) as u64;
    let tmp = out.with_extension("tmp.mp4");
    let (read, write) = render_args(video, opts, &pieces, fps, renderer.source(), size, preferred_h264_encoder(ffmpeg), &tmp);

    let result = (|| -> Result<(), String> {
        let mut reader = Quiet::start(ffmpeg, &read, Stdio::null(), Stdio::piped())?;
        let mut writer = Quiet::start(ffmpeg, &write, Stdio::piped(), Stdio::null())?;
        let mut frames = reader.child.stdout.take().ok_or("FFmpeg stdout unavailable")?;
        let mut drawn = writer.child.stdin.take().ok_or("FFmpeg stdin unavailable")?;
        let (sw, sh) = renderer.source();
        let mut source = vec![0u8; sw as usize * sh as usize * 4];
        let mut picture = vec![0u8; size.0 as usize * size.1 as usize * 4];
        let mut read = 0u64;
        for n in 0..total {
            let t = motion::original_time(&pieces, n as f64 / fps as f64);
            // Frames left out by a cut or a faster stretch are read and skipped; a slower one shows
            // the same frame again.
            let wanted = ((t - start) * fps as f64).round() as u64 + 1;
            while read < wanted && frames.read_exact(&mut source).is_ok() {
                read += 1;
            }
            if read == 0 {
                break;
            }
            renderer.draw(&source, t, &mut picture);
            if drawn.write_all(&picture).is_err() {
                // Something went wrong: the writer says what.
                break;
            }
        }
        drop(frames);
        drop(drawn);
        if read == 0 {
            return Err(reader.end().err().unwrap_or_else(|| t!("nenhum quadro no trecho", "no frames in the clip").to_owned()));
        }
        writer.end()
    })();
    if result.is_ok() && tmp.is_file() {
        std::fs::rename(&tmp, out).map(|()| out.to_path_buf()).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    } else {
        let _ = std::fs::remove_file(&tmp);
        Err(result.err().unwrap_or_default())
    }
}

/// An FFmpeg whose complaints are kept, and that never outlives the job.
struct Quiet {
    child: Child,
    errors: StderrReader,
}

impl Quiet {
    fn start(ffmpeg: &Path, args: &[String], stdin: Stdio, stdout: Stdio) -> Result<Self, String> {
        let mut child = ffmpeg_command(ffmpeg)
            .args(args)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| tf!("não foi possível iniciar o FFmpeg: {e}", "could not start FFmpeg: {e}"))?;
        crate::platform::end_with_us(&child);
        let errors = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut buf = String::new();
                let _ = stderr.read_to_string(&mut buf);
                buf
            })
        });
        Ok(Self { child, errors })
    }

    /// Waits for it to finish and says whether it worked.
    fn end(&mut self) -> Result<(), String> {
        let status = self.child.wait().map_err(|e| e.to_string())?;
        let errors = self.errors.take().and_then(|h| h.join().ok()).unwrap_or_default();
        if status.success() { Ok(()) } else { Err(errors.trim().to_owned()) }
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Applies trim, crop, resize, speed, and mute options to `video` and writes the result to `out`.
/// Uses a temporary `.tmp.mp4` file and renames atomically so `out == video` is safe.
pub fn edit_video(video: &Path, opts: &VideoEditOptions, out: &Path) -> Result<PathBuf, String> {
    let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
    if let Some(end) = opts.end
        && end - opts.start < 0.1
    {
        return Err(t!("trecho curto demais", "clip too short").to_owned());
    }
    let info = probe(video);
    let has_audio = info.is_none_or(|i| i.has_audio);
    let mut effective = opts.clone();
    if !has_audio {
        effective.mute = true;
    }
    if !opts.effects.is_empty() {
        let info = info.ok_or(t!("não foi possível ler o vídeo", "the video could not be read"))?;
        return render_video(&ffmpeg, video, info, &effective, out);
    }
    let tmp = out.with_extension("tmp.mp4");
    let encoder = preferred_h264_encoder(&ffmpeg);
    let output = ffmpeg_command(&ffmpeg)
        .args(edit_video_args(video, &effective, encoder, edit_kbps(info.map(|i| output_size(i, opts))), &tmp))
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() && tmp.is_file() {
        std::fs::rename(&tmp, out).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
        Ok(out.to_path_buf())
    } else {
        let _ = std::fs::remove_file(&tmp);
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

fn trim_args(video: &Path, start: f64, end: f64, encoder: &str, kbps: i64, out: &Path) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
    a.push(path(video));
    // After "-i" the cut is frame-accurate; the image is re-encoded because of that.
    a.extend(["-ss".to_owned(), format!("{start:.3}"), "-to".to_owned(), format!("{end:.3}")]);
    push_h264_encoder_args(&mut a, encoder, &format!("{kbps}k"));
    for s in ["-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart"] {
        a.push(s.to_owned());
    }
    a.push(path(out));
    a
}

/// Saves only the clip between `start` and `end` (in seconds) to a new file, next to the original.
pub fn trim(video: &Path, start: f64, end: f64) -> Result<PathBuf, String> {
    let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
    if end - start < 0.1 {
        return Err(t!("trecho curto demais", "clip too short").to_owned());
    }
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let out = video.with_file_name(format!("{stem}-clip.mp4"));
    let encoder = preferred_h264_encoder(&ffmpeg);
    let output = ffmpeg_command(&ffmpeg).args(trim_args(video, start, end, encoder, edit_kbps(probe(video).map(|i| (i.width, i.height))), &out)).output().map_err(|e| e.to_string())?;
    if output.status.success() && out.is_file() {
        Ok(out)
    } else {
        let _ = std::fs::remove_file(&out);
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// How to turn a video into a GIF.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GifOptions {
    pub fps: u32,
    /// Maximum width in pixels; 0 keeps the video's.
    pub width: u32,
    /// Clip of the video, in seconds; an empty `end` goes to the end.
    pub start: f64,
    pub end: Option<f64>,
}

impl Default for GifOptions {
    fn default() -> Self {
        Self { fps: 12, width: 960, start: 0.0, end: None }
    }
}

fn gif_args(video: &Path, options: &GifOptions, gif: &Path) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
    a.push(path(video));
    if options.start > 0.0 {
        a.extend(["-ss".to_owned(), format!("{:.3}", options.start)]);
    }
    if let Some(end) = options.end {
        a.extend(["-to".to_owned(), format!("{end:.3}")]);
    }
    let scale = match options.width {
        0 => String::new(),
        w => format!("scale='min({w},iw)':-1:flags=lanczos,"),
    };
    // A palette of its own for the video: without it the GIF comes out with poor, dithered colors.
    let filter = format!("fps={},{scale}split[a][b];[a]palettegen[p];[b][p]paletteuse", options.fps.clamp(1, 60));
    a.extend(["-vf".to_owned(), filter, path(gif)]);
    a
}

/// Converts a video to a GIF at `out_gif`.
pub fn to_gif_at(video: &Path, options: &GifOptions, out_gif: &Path) -> Result<PathBuf, String> {
    let ffmpeg = find_ffmpeg().ok_or(t!("o FFmpeg não foi encontrado (pasta ffmpeg)", "FFmpeg was not found (ffmpeg folder)"))?;
    let output = ffmpeg_command(&ffmpeg).args(gif_args(video, options, out_gif)).output().map_err(|e| e.to_string())?;
    if output.status.success() && out_gif.is_file() {
        Ok(out_gif.to_path_buf())
    } else {
        let _ = std::fs::remove_file(out_gif);
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Converts a video to a GIF at `out_gif`, first applying `edit` if there is one. `edit` brings its own
/// clip, which replaces the one in `options`.
pub fn to_edited_gif(video: &Path, options: &GifOptions, edit: Option<&VideoEditOptions>, out_gif: &Path) -> Result<PathBuf, String> {
    let Some(edit) = edit else { return to_gif_at(video, options, out_gif) };
    // The library skips names ending in `.tmp.mp4`, so a leftover never shows up in it.
    let drawn = out_gif.with_extension("gif.tmp.mp4");
    let result = edit_video(video, edit, &drawn)
        .and_then(|_| to_gif_at(&drawn, &GifOptions { start: 0.0, end: None, ..*options }, out_gif));
    let _ = std::fs::remove_file(&drawn);
    result
}

/// Converts a video to a GIF, next to the original.
pub fn to_gif(video: &Path, options: &GifOptions) -> Result<PathBuf, String> {
    to_gif_at(video, options, &video.with_extension("gif"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_uses_even_size_and_screen_offsets() {
        // Monitor to the left of the primary one: negative coordinates; an odd size becomes even.
        let enc = if cfg!(target_os = "linux") { "libx264" } else { "libopenh264" };
        let a = capture_args((-1920, 191, -1119, 792), Options::default(), enc, Path::new("saida.mp4")).join(" ");
        #[cfg(not(target_os = "linux"))]
        {
            assert!(a.contains("-thread_queue_size 1024 -f gdigrab"), "{a}");
            assert!(a.contains("-offset_x -1920 -offset_y 191 -video_size 800x600 -i desktop"), "{a}");
        }
        #[cfg(target_os = "linux")]
        {
            assert!(a.contains("-thread_queue_size 1024 -f x11grab"), "{a}");
            assert!(a.contains("-video_size 800x600 -i") && a.contains("+-1920,191"), "{a}");
        }
        assert!(a.contains("-framerate 30") && a.contains(&format!("-c:v {enc}")), "{a}");
        assert!(a.contains("-draw_mouse 1"), "{a}");
        assert!(a.ends_with("-movflags +faststart saida.mp4"), "{a}");

        let no_mouse = Options { fps: 60, draw_mouse: false, ..Options::default() };
        let b = capture_args((0, 0, 800, 600), no_mouse, enc, Path::new("b.mp4")).join(" ");
        assert!(b.contains("-draw_mouse 0") && b.contains("-framerate 60"), "{b}");
    }

    #[test]
    fn stream_args_scales_to_even_max_width_and_clamps_fps() {
        let info = VideoInfo {
            width: 1920,
            height: 1080,
            duration: 10.0,
            fps: 59.94,
            has_audio: true,
        };
        let (args, pw, ph, fps) = stream_args(Path::new("clip.mp4"), 1.25, Some(5.5), info, 1280);
        let joined = args.join(" ");
        assert_eq!((pw, ph, fps), (1280, 720, 60));
        assert!(
            joined.contains("-ss 1.250 -to 5.500 -i clip.mp4 -vf scale=1280:720:flags=fast_bilinear -r 60 -f rawvideo -pix_fmt rgba -"),
            "{joined}"
        );
    }

    #[test]
    fn bitrate_scales_with_area_within_limits() {
        let kbps = |rect, quality| {
            let opts = Options { quality, ..Options::default() };
            let a = capture_args(rect, opts, "libopenh264", Path::new("s.mp4"));
            let i = a.iter().position(|x| x == "-b:v").unwrap();
            a[i + 1].clone()
        };
        assert_eq!(kbps((0, 0, 1920, 1080), crate::config::VideoQuality::High), "7975k");
        assert_eq!(kbps((0, 0, 1920, 1080), crate::config::VideoQuality::Standard), "5184k");
        assert_eq!(kbps((0, 0, 1920, 1080), crate::config::VideoQuality::Ultra), "12760k");
        assert_eq!(kbps((0, 0, 100, 100), crate::config::VideoQuality::Standard), "1000k");
        assert_eq!(kbps((0, 0, 7680, 4320), crate::config::VideoQuality::Ultra), "35000k");
    }

    #[test]
    fn mux_copies_video_and_skips_leading_audio() {
        let a = mux_args(Path::new("v.mp4"), Path::new("a.wav"), Duration::from_millis(350), Path::new("o.mp4"));
        let joined = a.join(" ");
        assert!(joined.contains("-i v.mp4 -ss 0.350 -i a.wav"), "{joined}");
        assert!(joined.contains("-c:v copy -c:a aac") && joined.contains("-shortest"), "{joined}");
        assert_eq!(a.last().unwrap(), "o.mp4");
    }

    #[test]
    fn duration_is_parsed_from_ffmpeg_description() {
        let text = "Input #0, mov,mp4, from 'x.mp4':\n  Duration: 00:01:02.50, start: 0.000000, bitrate: 814 kb/s\n";
        assert_eq!(parse_duration(text), Some(Duration::from_millis(62_500)));
        assert_eq!(parse_duration("  Duration: N/A, start: 1.0"), None);
        assert_eq!(parse_duration("nothing here"), None);
    }

    #[test]
    fn probe_parses_ffmpeg_description() {
        let sample = "\
Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'clip.mp4':
  Duration: 00:00:12.40, start: 0.000000, bitrate: 4120 kb/s
  Stream #0:0[0x1](und): Video: h264 (Constrained Baseline) (avc1 / 0x31637661), yuv420p(progressive), 1920x1080, 3955 kb/s, 29.97 fps, 30 tbr, 15360 tbn (default)
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706d), 48000 Hz, stereo, fltp, 160 kb/s (default)
";
        let info = parse_video_info(sample).unwrap();
        assert_eq!(info.width, 1920);
        assert_eq!(info.height, 1080);
        assert!((info.duration - 12.40).abs() < 1e-4);
        assert!((info.fps - 29.97).abs() < 1e-4);
        assert!(info.has_audio);

        let silent = "\
Input #0, mov,mp4, from 'silent.mp4':
  Duration: 00:01:05.00, start: 0.000000, bitrate: 2000 kb/s
  Stream #0:0(und): Video: h264 (avc1 / 0x31637661), yuv420p, 1280x720 [SAR 1:1 DAR 16:9], 60 fps, 60 tbr
";
        let info2 = parse_video_info(silent).unwrap();
        assert_eq!(info2.width, 1280);
        assert_eq!(info2.height, 720);
        assert!((info2.duration - 65.0).abs() < 1e-4);
        assert!((info2.fps - 60.0).abs() < 1e-4);
        assert!(!info2.has_audio);
    }

    #[test]
    fn edit_video_args_builds_filters_and_audio_options() {
        let opts = VideoEditOptions {
            start: 1.25,
            end: Some(8.5),
            speed: 2.0,
            mute: false,
            crop: Some((10, 20, 641, 481)),
            max_width: 1280,
            effects: Effects::default(),
        };
        let args = edit_video_args(Path::new("in.mp4"), &opts, "libopenh264", 8000, Path::new("out.mp4")).join(" ");
        assert!(args.contains("-ss 1.250 -to 8.500"), "{args}");
        assert!(args.contains("crop=640:480:10:20,scale='min(1280,iw)':-2,setpts=0.5000*PTS"), "{args}");
        assert!(args.contains("-af atempo=2.000"), "{args}");
        assert!(args.contains("-c:v libopenh264") && args.contains("-pix_fmt yuv420p"), "{args}");

        let vt_args = edit_video_args(Path::new("in.mp4"), &opts, "h264_videotoolbox", 8000, Path::new("out.mp4")).join(" ");
        assert!(vt_args.contains("-c:v h264_videotoolbox -realtime 1 -allow_sw 1 -b:v 8000k"), "{vt_args}");

        let muted = VideoEditOptions { mute: true, ..VideoEditOptions::default() };
        let args_m = edit_video_args(Path::new("in.mp4"), &muted, "libopenh264", 8000, Path::new("out.mp4")).join(" ");
        assert!(args_m.contains("-an") && !args_m.contains("-c:a"), "{args_m}");
    }

    #[test]
    fn the_video_start_is_the_earliest_seen() {
        let output = "[Eval @ 0000] 1798499738499250.000000\nsome error\n[Eval @ 0000] 1798499738353968.000000\n";
        let (start, errors) = video_start(output);
        assert!((start.unwrap() - 1798499738.353968).abs() < 1e-4);
        assert_eq!(errors, "some error");
        assert_eq!(video_start("some error"), (None, "some error".to_owned()));
    }

    #[test]
    fn effects_split_the_sound_like_the_picture() {
        let pieces = [(1.0, 3.0, 1.0), (5.0, 9.0, 4.0)];
        let opts = VideoEditOptions { crop: Some((10, 20, 641, 480)), ..VideoEditOptions::default() };
        let (read, write) = render_args(Path::new("v.mp4"), &opts, &pieces, 60, (640, 480), (800, 600), "libx264", Path::new("o.mp4"));
        let (read, write) = (read.join(" "), write.join(" "));
        assert!(read.contains("-ss 1.000 -to 9.000 -i v.mp4 -vf crop=640:480:10:20,fps=60,scale=640:480 -an"), "{read}");
        assert!(write.contains("[1:a]asplit=2[s0][s1];[s0]atrim=0.000:2.000,asetpts=PTS-STARTPTS,atempo=1.000[a0];"), "{write}");
        assert!(write.contains("atrim=4.000:8.000,asetpts=PTS-STARTPTS,atempo=2.0,atempo=2.000[a1];[a0][a1]concat=n=2:v=0:a=1[a]"), "{write}");
        assert!(write.contains("-video_size 800x600 -framerate 60 -i -") && write.contains("-t 3.000 "), "{write}");
        let muted = VideoEditOptions { mute: true, ..opts };
        let (_, write) = render_args(Path::new("v.mp4"), &muted, &pieces, 60, (640, 480), (800, 600), "libx264", Path::new("o.mp4"));
        assert!(!write.join(" ").contains("1:a"));
    }

    /// Makes a test video and applies every effect to it with the real FFmpeg.
    #[test]
    fn effects_are_drawn_into_the_exported_video() {
        let Some(ffmpeg) = find_ffmpeg() else { return };
        let dir = std::env::temp_dir().join(format!("snapkit-test-effects-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (video, out) = (dir.join("a.mp4"), dir.join("b.mp4"));
        let made = ffmpeg_command(&ffmpeg)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "color=red:s=320x240:r=30:d=6", "-f", "lavfi", "-i", "sine=d=6"])
            .args(["-c:v", preferred_h264_encoder(&ffmpeg), "-c:a", "aac"])
            .arg(&video)
            .status()
            .unwrap();
        assert!(made.success());
        let zoom = motion::Zoom { start: 1.0, end: 2.0, scale: 2.0, focus: (0.0, 0.0), follow: false };
        let background = motion::Background { colors: 1, margin: 10.0, shape: motion::Shape::Square };
        let opts = VideoEditOptions {
            effects: Effects {
                zooms: vec![zoom],
                background: Some(background),
                paces: vec![motion::Pace { start: 3.0, end: 5.0, speed: None }, motion::Pace { start: 5.0, end: 6.0, speed: Some(2.0) }],
                clicks: true,
            },
            ..VideoEditOptions::default()
        };
        edit_video(&video, &opts, &out).unwrap();
        let info = probe(&out).unwrap();
        assert_eq!((info.width, info.height, info.has_audio), (320, 320, true));
        assert!((info.duration - 3.5).abs() < 0.1, "{info:?}");
        let frame = extract_frame(&out, 0.0).unwrap();
        assert!(frame.get_pixel(160, 160)[0] > 200 && frame.get_pixel(160, 160)[2] < 60, "{:?}", frame.get_pixel(160, 160));
        assert!(frame.get_pixel(4, 4)[2] > 150, "background: {:?}", frame.get_pixel(4, 4));
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 2, "no temporary file is left: {left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// FFmpeg's description of the file (streams, length, frames per second).
    fn describe(file: &Path) -> String {
        let out = ffmpeg_command(&find_ffmpeg().unwrap()).args(["-hide_banner", "-i"]).arg(file).output().unwrap();
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    /// Average frames per second, read from "…, 29.67 fps, …".
    fn fps(description: &str) -> f64 {
        let line = description.lines().find(|l| l.contains("Video:")).expect("no video stream");
        let before = line.split(" fps").next().unwrap();
        before.rsplit(',').next().unwrap().trim().parse().unwrap()
    }

    /// True when the current desktop session does not allow screen capture (CI or sandboxed
    /// environment).
    fn screen_unavailable() -> bool {
        crate::in_ci() || crate::capture::grab_virtual((0, 0, 64, 64), false).is_err()
    }

    /// Records 3 s of a corner of the screen with system sound and microphone, using the real
    /// FFmpeg, and checks what matters most: the image doesn't drop frames and the sound gets in.
    /// Requires `vendor/ffmpeg` (scripts/fetch-ffmpeg.ps1).
    #[test]
    fn records_smooth_video_with_audio_and_converts_to_gif() {
        if screen_unavailable() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("snapkit-test-video-{}", std::process::id()));
        let options = Options { system_audio: true, microphone: true, ..Options::default() };
        let mut rec = Recorder::start((0, 0, 320, 240), options, &dir, "test").unwrap();
        let had_audio = rec.audio.is_some();
        std::thread::sleep(Duration::from_secs(3));
        assert!(!rec.has_exited(), "FFmpeg shouldn't have exited on its own");
        let video = rec.stop().unwrap();

        let description = describe(&video);
        assert!(fps(&description) > 25.0, "image dropping frames:
{description}");
        let length = parse_duration(&description).unwrap().as_secs_f64();
        assert!((2.3..3.6).contains(&length), "length {length} s");
        if had_audio {
            assert!(description.contains("Audio: aac"), "no sound in the file:
{description}");
            assert!(description.contains("stereo"), "{description}");
        }
        // The temporary files are gone; only the final file is left.
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");

        let gif = to_gif(&video, &GifOptions::default()).unwrap();
        assert!(std::fs::metadata(&gif).unwrap().len() > 500);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concat_list_quotes_each_part() {
        let parts = [PathBuf::from(r"C:\v\a.part1.mp4"), PathBuf::from(r"C:\v\it's.part2.mp4")];
        assert_eq!(concat_list(&parts), "file 'C:\\v\\a.part1.mp4'\nfile 'C:\\v\\it'\\''s.part2.mp4'\n");
    }

    #[test]
    fn gif_and_trim_commands_follow_the_options() {
        let gif = gif_args(Path::new("v.mp4"), &GifOptions::default(), Path::new("v.gif")).join(" ");
        assert!(gif.contains("-i v.mp4 -vf fps=12,scale='min(960,iw)':-1:flags=lanczos,split"), "{gif}");
        assert!(!gif.contains("-ss") && !gif.contains("-to"), "{gif}");

        let options = GifOptions { fps: 24, width: 0, start: 1.5, end: Some(4.0) };
        let gif = gif_args(Path::new("v.mp4"), &options, Path::new("v.gif")).join(" ");
        assert!(gif.contains("-i v.mp4 -ss 1.500 -to 4.000 -vf fps=24,split[a][b]"), "{gif}");

        let cut = trim_args(Path::new("v.mp4"), 2.0, 5.25, "libx264", 8000, Path::new("o.mp4")).join(" ");
        assert!(cut.contains("-i v.mp4 -ss 2.000 -to 5.250 -c:v libx264 -preset veryfast -b:v 8000k"), "{cut}");
        assert!(cut.ends_with("o.mp4"), "{cut}");
    }

    /// Records with a pause in the middle, trims a clip and makes a GIF of it, with the real
    /// FFmpeg.
    #[test]
    fn paused_recording_becomes_one_video_without_the_pause() {
        if screen_unavailable() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("snapkit-test-pause-{}", std::process::id()));
        let options = Options { system_audio: false, microphone: false, ..Options::default() };
        let mut session = Session::start((0, 0, 240, 160), options, &dir, "pause").unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        session.pause().unwrap();
        assert!(session.is_paused());
        let at_pause = session.elapsed();
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(session.elapsed(), at_pause, "the clock stops during the pause");
        session.resume().unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let video = session.stop().unwrap();

        let length = video_duration(&video).unwrap().as_secs_f64();
        assert!((2.0..4.0).contains(&length), "3 s recorded and 1.5 s paused; came out as {length} s");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "the parts are gone after being joined: {left:?}");

        let cut = trim(&video, 0.5, 1.5).unwrap();
        let cut_length = video_duration(&cut).unwrap().as_secs_f64();
        assert!((0.8..1.3).contains(&cut_length), "1 s clip came out as {cut_length} s");
        let gif = to_gif(&video, &GifOptions { fps: 8, width: 120, start: 0.5, end: Some(1.5) }).unwrap();
        assert!(std::fs::metadata(&gif).unwrap().len() > 300);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn video_without_audio_is_just_renamed() {
        if screen_unavailable() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("snapkit-test-mute-{}", std::process::id()));
        let options = Options { system_audio: false, microphone: false, ..Options::default() };
        let rec = Recorder::start((0, 0, 200, 160), options, &dir, "mute").unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let video = rec.stop().unwrap();
        let description = describe(&video);
        assert!(!description.contains("Audio:"), "{description}");
        assert!(fps(&description) > 25.0, "{description}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Retina laptop (1512×982 points at 2×) with a 1080p display at 1× to its right.
    #[cfg(target_os = "macos")]
    const SCREENS: [Screen; 2] = [
        Screen { index: 0, bounds: (0.0, 0.0, 1512.0, 982.0), scale: 2.0 },
        Screen { index: 1, bounds: (1512.0, 0.0, 1920.0, 1080.0), scale: 1.0 },
    ];

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_crop_uses_the_display_own_pixels() {
        // On the Retina display, screen pixels and display pixels are the same; odd sizes become even.
        let c = screen_crop((100, 50, 901, 651), 2.0, &SCREENS).unwrap();
        assert_eq!(c, ScreenCrop { screen: 0, frame: (3024, 1964), area: (100, 50, 800, 600) });
        // On the 1× display the same screen pixels hold half as many display pixels.
        let c = screen_crop((3124, 200, 3924, 801), 2.0, &SCREENS).unwrap();
        assert_eq!(c, ScreenCrop { screen: 1, frame: (1920, 1080), area: (50, 100, 400, 300) });
        // An area across both displays keeps the part on the one that holds most of it.
        let c = screen_crop((2724, 0, 3224, 400), 2.0, &SCREENS).unwrap();
        assert_eq!(c, ScreenCrop { screen: 0, frame: (3024, 1964), area: (2724, 0, 300, 400) });
        let c = screen_crop((2924, 0, 3624, 400), 2.0, &SCREENS).unwrap();
        assert_eq!(c, ScreenCrop { screen: 1, frame: (1920, 1080), area: (0, 0, 300, 200) });
        // Outside every display, or a sliver.
        assert_eq!(screen_crop((-500, -500, -100, -100), 2.0, &SCREENS), None);
        assert_eq!(screen_crop((3023, 0, 3025, 400), 2.0, &SCREENS), None);
        // A Mac with only 1× displays: screen pixels are points.
        let one = [Screen { index: 0, bounds: (0.0, 0.0, 1920.0, 1080.0), scale: 1.0 }];
        assert_eq!(screen_crop((10, 20, 330, 260), 1.0, &one).unwrap().area, (10, 20, 320, 240));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_capture_records_the_display_and_crops_the_area() {
        let crop = ScreenCrop { screen: 1, frame: (1920, 1080), area: (50, 100, 400, 300) };
        let a = avfoundation_args(crop, Options::default(), "h264_videotoolbox", Path::new("out.mp4")).join(" ");
        assert!(a.contains("-thread_queue_size 1024 -f avfoundation -capture_cursor 1 -capture_mouse_clicks 0"), "{a}");
        assert!(a.contains("-pixel_format uyvy422 -framerate 30 -i Capture screen 1:none"), "{a}");
        assert!(
            a.contains(&format!(
                "-vf {START_CLOCK},crop=trunc(iw*400/1920/2)*2:trunc(ih*300/1080/2)*2:trunc(iw*50/1920):trunc(ih*100/1080)"
            )),
            "{a}"
        );
        assert!(a.contains("-c:v h264_videotoolbox -realtime 1 -allow_sw 1 -b:v 1000k -pix_fmt yuv420p"), "{a}");
        assert!(a.ends_with("-movflags +faststart out.mp4"), "{a}");

        let options = Options { fps: 90, draw_mouse: false, highlight_clicks: true, ..Options::default() };
        let full = ScreenCrop { screen: 0, frame: (3024, 1964), area: (0, 0, 1920, 1080) };
        let b = avfoundation_args(full, options, "libx264", Path::new("b.mp4")).join(" ");
        assert!(b.contains("-capture_cursor 0 -capture_mouse_clicks 1") && b.contains("-framerate 60"), "{b}");
        assert!(b.contains("-i Capture screen 0:none"), "{b}");
        assert!(b.contains("-c:v libx264 -preset veryfast -b:v 7975k"), "{b}");
        let c = avfoundation_args(full, Options::default(), "libopenh264", Path::new("c.mp4")).join(" ");
        assert!(c.contains("-c:v libopenh264 -b:v 7975k"), "{c}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_prefers_the_hardware_encoder() {
        let listing = "Encoders:\n V..... = Video\n ------\n V....D libx264              libx264 H.264 / AVC (codec h264)\n V....D libopenh264          OpenH264 H.264 / AVC (codec h264)\n V....D h264_videotoolbox    VideoToolbox H.264 Encoder (codec h264)\n";
        assert_eq!(pick_encoder(listing), "h264_videotoolbox");
        let software = listing.replace("h264_videotoolbox", "hevc_videotoolbox");
        assert_eq!(pick_encoder(&software), "libopenh264");
        assert_eq!(pick_encoder(" V....D libx264  libx264 H.264\n"), "libx264");
        assert_eq!(pick_encoder(""), "h264_videotoolbox");
    }

    #[test]
    fn waveform_buckets_normalizes_peaks_and_handles_silence() {
        assert!(waveform_buckets(&[], 16).is_empty());
        assert_eq!(waveform_buckets(&[0.0; 100], 8), vec![0.0; 8]);
        let mut samples = vec![0.02f32; 400];
        for s in &mut samples[100..200] {
            *s = 0.8;
        }
        let bars = waveform_buckets(&samples, 4);
        assert_eq!(bars.len(), 4);
        assert!((bars[1] - 1.0).abs() < 1e-4, "loudest quarter normalizes to 1.0: {bars:?}");
        assert!(bars[0] < 0.1 && bars[2] < 0.1, "{bars:?}");
    }
}
