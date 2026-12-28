//! What makes a screen recording easy to follow: zooms that go after the pointer, and a background
//! with a margin around the video.
//!
//! While recording, [`Tracker`] notes where the pointer is and where it clicks. The video editor
//! turns that into zooms ([`suggest`]), [`Camera`] tells what part of the picture shows at each
//! moment, and [`Renderer`] draws the frames of the exported file.
//!
//! The timing of the zooms, the easing curves, the pan between two zooms, the camera that follows
//! the pointer and the search for moments of rest are adapted from OpenScreen
//! (<https://github.com/siddharthvaddem/openscreen>), Copyright (c) 2025 Siddharth Vaddem, under
//! the MIT License. The full text is in `licenses/OpenScreen-LICENSE.txt`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::platform::PxRect;

const TRACK_VERSION: u32 = 1;

/// Time between two looks at the mouse: short enough not to miss a quick click.
const POLL: Duration = Duration::from_millis(5);
/// Time between two noted positions.
const SAMPLE_EVERY: f64 = 0.033;
/// Clicks this close to the end are the ones that stop or pause the recording.
const LAST_CLICKS: f64 = 0.4;

/// Where the pointer was: seconds since the start of the video, and a position from 0 to 1 inside
/// the recorded area.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(f64, f32, f32)", into = "(f64, f32, f32)")]
pub struct Point {
    pub t: f64,
    pub x: f32,
    pub y: f32,
}

impl From<(f64, f32, f32)> for Point {
    fn from((t, x, y): (f64, f32, f32)) -> Self {
        Self { t, x, y }
    }
}

impl From<Point> for (f64, f32, f32) {
    fn from(p: Point) -> Self {
        // Fewer digits keep the file small; the precision left is finer than a pixel.
        ((p.t * 1e3).round() / 1e3, (p.x * 1e4).round() / 1e4, (p.y * 1e4).round() / 1e4)
    }
}

/// The path of the pointer during a recording, kept beside the video.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    version: u32,
    pub moves: Vec<Point>,
    pub clicks: Vec<Point>,
}

impl Track {
    pub fn new(moves: Vec<Point>, clicks: Vec<Point>) -> Self {
        Self { version: TRACK_VERSION, moves, clicks }
    }

    /// The file that goes with a video: `name.mp4` → `name.cursor.json`.
    pub fn path_for(video: &Path) -> PathBuf {
        video.with_extension("cursor.json")
    }

    /// Reads the path that goes with a video. A missing or damaged file is just no path.
    pub fn load(video: &Path) -> Option<Self> {
        let track: Self = serde_json::from_slice(&std::fs::read(Self::path_for(video)).ok()?).ok()?;
        let fine = |p: &Point| p.t.is_finite() && p.x.is_finite() && p.y.is_finite();
        let sorted = |v: &[Point]| v.iter().all(fine) && v.windows(2).all(|w| w[0].t <= w[1].t);
        (track.version == TRACK_VERSION && track.moves.len() >= 2 && sorted(&track.moves) && sorted(&track.clicks))
            .then_some(track)
    }

    /// Saves the path beside the video, or removes an old one when there's nothing to keep.
    pub fn save(&self, video: &Path) {
        let path = Self::path_for(video);
        if self.moves.len() < 2 {
            let _ = std::fs::remove_file(path);
        } else if let Ok(json) = serde_json::to_vec(self) {
            let _ = crate::config::write_atomic(&path, &json);
        }
    }

    /// Moves everything `by` seconds and drops what falls outside `0..=length`.
    fn shifted(mut self, by: f64, length: f64) -> Self {
        for list in [&mut self.moves, &mut self.clicks] {
            for p in list.iter_mut() {
                p.t += by;
            }
            list.retain(|p| p.t >= 0.0 && p.t <= length);
        }
        self
    }

    /// Adds a stretch recorded after a pause, which starts at `offset` in the whole video.
    pub fn append(&mut self, part: Self, offset: f64) {
        self.version = TRACK_VERSION;
        let part = part.shifted(offset, f64::MAX);
        self.moves.extend(part.moves);
        self.clicks.extend(part.clicks);
    }

    /// The path that goes with an edited copy of the video.
    pub fn cut(&self, start: f64, end: Option<f64>, speed: f64, crop: Crop) -> Self {
        let speed = speed.max(0.01);
        let end = end.unwrap_or(f64::MAX);
        let keep = |list: &[Point]| -> Vec<Point> {
            list.iter()
                .filter(|p| p.t >= start && p.t <= end)
                .map(|p| {
                    let (x, y) = crop.inside((p.x, p.y));
                    Point { t: (p.t - start) / speed, x, y }
                })
                .collect()
        };
        let visible = |p: &Point| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
        let mut clicks = keep(&self.clicks);
        clicks.retain(visible);
        let mut moves = keep(&self.moves);
        for p in &mut moves {
            (p.x, p.y) = (p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0));
        }
        Self::new(moves, clicks)
    }

    /// Position at `t`, between the two noted positions around it.
    fn at(&self, t: f64) -> Option<(f32, f32)> {
        let next = self.moves.partition_point(|p| p.t <= t);
        let (Some(first), Some(last)) = (self.moves.first(), self.moves.last()) else { return None };
        if next == 0 {
            return Some((first.x, first.y));
        }
        if next == self.moves.len() {
            return Some((last.x, last.y));
        }
        let (a, b) = (self.moves[next - 1], self.moves[next]);
        let k = if b.t > a.t { ((t - a.t) / (b.t - a.t)) as f32 } else { 0.0 };
        Some((lerp(a.x, b.x, k), lerp(a.y, b.y, k)))
    }
}

/// Notes the pointer while the screen is being recorded.
pub struct Tracker {
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<(Track, f64)>,
}

impl Tracker {
    pub fn start(area: PxRect) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let started = Instant::now();
            let (w, h) = ((area.2 - area.0).max(1) as f32, (area.3 - area.1).max(1) as f32);
            let mut track = Track::new(Vec::new(), Vec::new());
            let mut was_down = true;
            while !stop_flag.load(Ordering::Relaxed) {
                let t = started.elapsed().as_secs_f64();
                let (px, py) = crate::platform::cursor_pos();
                let (x, y) = ((px - area.0) as f32 / w, (py - area.1) as f32 / h);
                let down = crate::platform::left_button_down() || crate::platform::right_button_down();
                if down && !was_down && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
                    track.clicks.push(Point { t, x, y });
                }
                was_down = down;
                if track.moves.last().is_none_or(|p| t - p.t >= SAMPLE_EVERY) {
                    let p = Point { t, x: x.clamp(0.0, 1.0), y: y.clamp(0.0, 1.0) };
                    // While the pointer rests, only the first and the last positions are kept.
                    let same = |q: &Point| q.x == p.x && q.y == p.y;
                    if let [.., a, b] = track.moves.as_mut_slice()
                        && same(a)
                        && same(b)
                    {
                        b.t = t;
                    } else {
                        track.moves.push(p);
                    }
                }
                std::thread::sleep(POLL);
            }
            (track, started.elapsed().as_secs_f64())
        });
        Self { stop, thread }
    }

    /// Asks the thread to end. Called at the moment the recording stops, which is what the times
    /// are measured against.
    pub fn stop(self) -> Stopped {
        self.stop.store(true, Ordering::SeqCst);
        Stopped(self.thread)
    }
}

/// A [`Tracker`] that has ended, waiting to know how long the video came out.
pub struct Stopped(std::thread::JoinHandle<(Track, f64)>);

impl Stopped {
    /// The path in the time of the video, which was at `stop_time` when the path ended. What came
    /// before the video started is dropped.
    pub fn aligned(self, video_length: f64, stop_time: f64) -> Track {
        let Ok((track, length)) = self.0.join() else { return Track::default() };
        let mut track = track.shifted(stop_time - length, video_length);
        track.clicks.retain(|p| p.t < stop_time - LAST_CLICKS);
        track
    }
}

/// How much a zoom enlarges, from the smallest to the largest.
pub const SCALES: [f32; 5] = [1.25, 1.5, 1.8, 2.2, 3.0];
pub const DEFAULT_SCALE: f32 = 1.8;
/// Shortest zoom, in seconds.
pub const MIN_ZOOM: f64 = 0.5;

/// A stretch of the video shown closer. Times are in the time of the original video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub start: f64,
    pub end: f64,
    pub scale: f32,
    /// Center, from 0 to 1 inside the original video.
    pub focus: (f32, f32),
    /// The camera goes after the pointer instead of staying on `focus`.
    pub follow: bool,
}

const TRANSITION: f64 = 1.015;
const ZOOM_IN: f64 = TRANSITION * 1.5;
/// Part of the zoom-in that happens after the stretch starts.
const ZOOM_IN_OVERLAP: f64 = 0.5;
/// Two zooms closer than this are linked by a pan, without zooming out in between.
const LINK_GAP: f64 = 1.5;
const LINK_TIME: f64 = 1.0;

/// Clicks closer than this belong to the same zoom.
const CLICK_GAP: f64 = 2.5;
const BEFORE_CLICK: f64 = 0.4;
const AFTER_CLICK: f64 = 1.6;
const REST: std::ops::RangeInclusive<f64> = 0.45..=2.6;
/// Moving less than this between two noted positions still counts as resting.
const REST_MOVE: f32 = 0.02;
const REST_SPACING: f64 = 1.8;
const REST_ZOOM: f64 = 3.0;

/// Zooms for the moments that matter: where there were clicks or, in a recording without any, where
/// the pointer stopped for a while.
pub fn suggest(track: &Track, length: f64) -> Vec<Zoom> {
    if length < MIN_ZOOM {
        return Vec::new();
    }
    let zoom = |start: f64, end: f64, focus| Zoom {
        start: start.max(0.0),
        end: end.min(length),
        scale: DEFAULT_SCALE,
        focus,
        follow: true,
    };
    let mut zooms: Vec<Zoom> = Vec::new();
    let mut last_click = f64::MIN;
    for c in track.clicks.iter().filter(|c| c.t <= length) {
        match zooms.last_mut() {
            Some(z) if c.t - last_click <= CLICK_GAP => z.end = (c.t + AFTER_CLICK).min(length),
            _ => zooms.push(zoom(c.t - BEFORE_CLICK, c.t + AFTER_CLICK, (c.x, c.y))),
        }
        last_click = c.t;
    }
    if zooms.is_empty() {
        // The longest rests come first, and the others only where there's room.
        let mut rests = rests(&track.moves);
        rests.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut centers: Vec<f64> = Vec::new();
        for (center, _, focus) in rests {
            let size = REST_ZOOM.min(length);
            let start = (center - size / 2.0).clamp(0.0, length - size);
            if centers.iter().any(|c| (c - center).abs() < REST_SPACING)
                || zooms.iter().any(|z| start + size > z.start && start < z.end)
            {
                continue;
            }
            centers.push(center);
            zooms.push(zoom(start, start + size, focus));
        }
        zooms.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    zooms.retain(|z| z.end - z.start >= MIN_ZOOM);
    zooms
}

/// Stretches in which the pointer stayed in place: `(middle, length, average position)`.
fn rests(moves: &[Point]) -> Vec<(f64, f64, (f32, f32))> {
    let mut found = Vec::new();
    let mut from = 0;
    for i in 1..=moves.len() {
        if i < moves.len() && (moves[i].x - moves[i - 1].x).hypot(moves[i].y - moves[i - 1].y) <= REST_MOVE {
            continue;
        }
        let run = &moves[from..i];
        let time = run[run.len() - 1].t - run[0].t;
        if run.len() >= 2 && REST.contains(&time) {
            let n = run.len() as f32;
            let focus = (run.iter().map(|p| p.x).sum::<f32>() / n, run.iter().map(|p| p.y).sum::<f32>() / n);
            found.push((run[0].t + time / 2.0, time, focus));
        }
        from = i;
    }
    found
}

/// Colors of a background, from the top left to the bottom right corner.
pub const BACKGROUNDS: [([u8; 3], [u8; 3]); 6] = [
    ([255, 138, 76], [196, 56, 112]),
    ([64, 132, 255], [38, 44, 128]),
    ([42, 178, 148], [16, 78, 104]),
    ([168, 124, 255], [74, 46, 150]),
    ([58, 62, 74], [22, 24, 30]),
    ([246, 247, 250], [214, 219, 230]),
];

/// Proportions of the finished video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Those of the recording.
    #[default]
    Original,
    Wide,
    Square,
    Tall,
}

impl Shape {
    pub const ALL: [Self; 4] = [Self::Original, Self::Wide, Self::Square, Self::Tall];

    fn ratio(self) -> Option<f64> {
        match self {
            Self::Original => None,
            Self::Wide => Some(16.0 / 9.0),
            Self::Square => Some(1.0),
            Self::Tall => Some(9.0 / 16.0),
        }
    }
}

/// What goes around the video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Background {
    /// Which of [`BACKGROUNDS`].
    pub colors: usize,
    /// Margin, in percent of the picture on each side.
    pub margin: f32,
    pub shape: Shape,
}

pub const MARGINS: std::ops::RangeInclusive<f32> = 2.0..=20.0;

impl Default for Background {
    fn default() -> Self {
        Self { colors: 0, margin: 8.0, shape: Shape::Original }
    }
}

impl Background {
    fn video_scale(&self) -> f32 {
        1.0 - 2.0 * self.margin.clamp(*MARGINS.start(), *MARGINS.end()) / 100.0
    }

    /// The gradient with the shadow of the video on it, `w`×`h` pixels, for a video of size `video`.
    pub fn paint(&self, (w, h): (u32, u32), video: (u32, u32)) -> RgbaImage {
        let (from, to) = BACKGROUNDS[self.colors.min(BACKGROUNDS.len() - 1)];
        let frame = Frame::new(Some(*self), (w, h), video);
        let blur = w.min(h) as f32 * 0.035;
        let drop = blur * 0.45;
        RgbaImage::from_fn(w, h, |x, y| {
            let k = (x as f32 / w.max(1) as f32 + y as f32 / h.max(1) as f32) / 2.0;
            let d = frame.distance(x as f32 + 0.5, y as f32 + 0.5 - drop);
            let shade = 1.0 - 0.42 * (1.0 - smoothstep((d + blur) / (2.0 * blur)));
            // A little noise, always the same, hides the steps the video encoder makes in a gradient.
            let noise = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE3D) >> 24;
            let noise = noise as f32 / 255.0 - 0.5;
            let mix = |i: usize| (lerp(from[i] as f32, to[i] as f32, k) * shade + noise).round().clamp(0.0, 255.0) as u8;
            image::Rgba([mix(0), mix(1), mix(2), 255])
        })
    }
}

/// Part of the original video that's kept, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Crop {
    pub const FULL: Self = Self { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    pub fn from_px(crop: Option<(u32, u32, u32, u32)>, size: (u32, u32)) -> Self {
        let (vw, vh) = (size.0.max(1) as f32, size.1.max(1) as f32);
        crop.map_or(Self::FULL, |(x, y, w, h)| Self {
            x: x as f32 / vw,
            y: y as f32 / vh,
            w: w.max(1) as f32 / vw,
            h: h.max(1) as f32 / vh,
        })
    }

    fn inside(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.x) / self.w, (p.1 - self.y) / self.h)
    }
}

/// A stretch of the video that goes at another pace. Times are in the time of the original video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub start: f64,
    pub end: f64,
    /// How many times faster, or `None` to leave the stretch out.
    pub speed: Option<f64>,
}

/// Slowest and fastest a video can go.
pub const SPEEDS: std::ops::RangeInclusive<f64> = 0.25..=4.0;

/// The stretches of the original video that are shown, in order, each at one speed:
/// `(start, end, speed)`.
pub fn pieces(start: f64, end: f64, speed: f64, paces: &[Pace]) -> Vec<(f64, f64, f64)> {
    let limit = |s: f64| s.clamp(*SPEEDS.start(), *SPEEDS.end());
    let mut paces: Vec<Pace> = paces.iter().copied().filter(|p| p.end > start && p.start < end && p.end > p.start).collect();
    paces.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = Vec::new();
    let mut add = |from: f64, to: f64, speed: f64| {
        if to - from > 1e-3 {
            out.push((from, to, limit(speed)));
        }
    };
    let mut at = start;
    for p in paces {
        let (from, to) = (p.start.max(at), p.end.min(end));
        if to <= from {
            continue;
        }
        add(at, from, speed);
        if let Some(own) = p.speed {
            add(from, to, own * speed);
        }
        at = to;
    }
    add(at, end, speed);
    out
}

/// How long `pieces` take to play.
pub fn playing_time(pieces: &[(f64, f64, f64)]) -> f64 {
    pieces.iter().map(|(from, to, speed)| (to - from) / speed).sum()
}

/// The moment of the original video that shows after playing `pieces` for `t` seconds.
pub fn original_time(pieces: &[(f64, f64, f64)], mut t: f64) -> f64 {
    for &(from, to, speed) in pieces {
        let length = (to - from) / speed;
        if t < length {
            return from + t.max(0.0) * speed;
        }
        t -= length;
    }
    pieces.last().map_or(0.0, |p| p.1)
}

/// Everything chosen in the video editor that needs the frames to be drawn again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub zooms: Vec<Zoom>,
    pub background: Option<Background>,
    pub paces: Vec<Pace>,
    /// Draws a ring around each click.
    pub clicks: bool,
}

impl Effects {
    pub fn is_empty(&self) -> bool {
        self.zooms.is_empty() && self.background.is_none() && self.paces.is_empty() && !self.clicks
    }

    /// Size of the finished picture for a video of `video` pixels: its longest side stays the same.
    pub fn picture_size(&self, video: (u32, u32)) -> (u32, u32) {
        let even = |v: f64| ((v.round() as u32) & !1).max(2);
        let (w, h) = (video.0 as f64, video.1 as f64);
        match self.background.and_then(|b| b.shape.ratio()) {
            None => (even(w), even(h)),
            Some(ratio) if ratio >= 1.0 => (even(w.max(h)), even(w.max(h) / ratio)),
            Some(ratio) => (even(w.max(h) * ratio), even(w.max(h))),
        }
    }

    /// The largest zoom, 1 without any.
    fn max_scale(&self) -> f32 {
        self.zooms.iter().fold(1.0, |m, z| m.max(z.scale))
    }
}

/// What part of the whole picture (video and background) shows: enlarged `scale` times, with the
/// top left corner moved by `(x, y)`, in sizes of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}

impl View {
    pub const WHOLE: Self = Self { scale: 1.0, x: 0.0, y: 0.0 };

    fn mix(self, other: Self, k: f32) -> Self {
        Self { scale: lerp(self.scale, other.scale, k), x: lerp(self.x, other.x, k), y: lerp(self.y, other.y, k) }
    }

    /// Fully zoomed in on `focus`.
    fn on(focus: (f32, f32), scale: f32) -> Self {
        Self { scale, x: 0.5 - focus.0 * scale, y: 0.5 - focus.1 * scale }
    }

    /// Where a point of the whole picture shows.
    pub fn show(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.scale + self.x, p.1 * self.scale + self.y)
    }
}

/// Turns a point of the original video into a point of the whole picture, both from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    crop: Crop,
    frame: Frame,
    picture: (f32, f32),
}

impl Place {
    /// `video` is the size of the video after `crop`.
    pub fn new(effects: &Effects, crop: Crop, video: (u32, u32)) -> Self {
        let size = effects.picture_size(video);
        Self { crop, frame: Frame::new(effects.background, size, video), picture: (size.0 as f32, size.1 as f32) }
    }

    pub fn at(&self, p: (f32, f32)) -> (f32, f32) {
        let (x, y) = self.crop.inside(p);
        (
            (self.frame.x + x.clamp(0.0, 1.0) * self.frame.w) / self.picture.0,
            (self.frame.y + y.clamp(0.0, 1.0) * self.frame.h) / self.picture.1,
        )
    }

    /// The opposite of [`Self::at`].
    pub fn original(&self, p: (f32, f32)) -> (f32, f32) {
        let x = ((p.0 * self.picture.0 - self.frame.x) / self.frame.w).clamp(0.0, 1.0);
        let y = ((p.1 * self.picture.1 - self.frame.y) / self.frame.h).clamp(0.0, 1.0);
        (self.crop.x + x * self.crop.w, self.crop.y + y * self.crop.h)
    }

    /// Whether the crop keeps this point.
    fn keeps(&self, p: (f32, f32)) -> bool {
        let (x, y) = self.crop.inside(p);
        (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)
    }
}

/// A ring around a click, in the whole picture: center, radius (in heights or widths of the picture,
/// whichever is smaller) and how visible it is, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub center: (f32, f32),
    pub radius: f32,
    pub alpha: f32,
}

pub const RING_COLOR: [u8; 3] = [255, 176, 32];
/// Thickness of a ring, in the same unit as its radius.
pub const RING_WIDTH: f32 = 0.006;
const RING_TIME: f64 = 0.45;

/// The rings that show at `t`, in the time of the original video.
pub fn rings(track: &Track, place: &Place, t: f64) -> impl Iterator<Item = Ring> {
    let from = track.clicks.partition_point(|c| c.t < t - RING_TIME);
    track.clicks[from..].iter().take_while(move |c| c.t <= t).filter(|c| place.keeps((c.x, c.y))).map(move |c| {
        let k = ((t - c.t) / RING_TIME) as f32;
        let grown = 1.0 - (1.0 - k).powi(3);
        Ring { center: place.at((c.x, c.y)), radius: 0.010 + 0.034 * grown, alpha: 1.0 - k * k }
    })
}

/// Smoothing of the camera that follows the pointer: slower when it's close, faster when it's far.
const FOLLOW_SLOW: f32 = 0.1;
const FOLLOW_FAST: f32 = 0.25;
const FOLLOW_FAR: f32 = 0.15;
const FOLLOW_REFERENCE: f64 = 1.0 / 40.0;
const PATH_STEP: f64 = 1.0 / 60.0;

/// Tells what shows at each moment. The path of the camera is worked out beforehand, so the same
/// moment always shows the same thing, in the preview, when jumping around and in the exported file.
#[derive(Clone, Debug, Default)]
pub struct Camera {
    shots: Vec<Shot>,
}

#[derive(Clone, Debug)]
struct Shot {
    zoom: Zoom,
    /// Center in the whole picture, when it doesn't move.
    still: (f32, f32),
    /// Positions of the center, one every [`PATH_STEP`] from the beginning of the zoom-in.
    path: Vec<(f32, f32)>,
}

impl Shot {
    fn begins(zoom: &Zoom) -> f64 {
        zoom.start + ZOOM_IN_OVERLAP - ZOOM_IN
    }

    fn view(&self, t: f64) -> View {
        let focus = if self.path.is_empty() {
            self.still
        } else {
            let at = ((t - Self::begins(&self.zoom)) / PATH_STEP).clamp(0.0, (self.path.len() - 1) as f64);
            let (a, b) = (self.path[at as usize], self.path[(at as usize + 1).min(self.path.len() - 1)]);
            let k = at.fract() as f32;
            (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
        };
        View::on(focus, self.zoom.scale)
    }

    /// How far into the zoom, from 0 to 1.
    fn strength(&self, t: f64) -> f32 {
        let begins = Self::begins(&self.zoom);
        if t < begins || t > self.zoom.end + TRANSITION {
            0.0
        } else if t < begins + ZOOM_IN && t <= self.zoom.end {
            ease_zoom((t - begins) / ZOOM_IN)
        } else if t <= self.zoom.end {
            1.0
        } else {
            // A zoom shorter than its own zoom-in leaves from where it got to.
            let reached = ease_zoom((self.zoom.end - begins) / ZOOM_IN);
            reached * (1.0 - ease_zoom((t - self.zoom.end) / TRANSITION))
        }
    }
}

impl Camera {
    /// `video` is the size of the video after `crop`.
    pub fn new(effects: &Effects, track: Option<&Track>, crop: Crop, video: (u32, u32)) -> Self {
        let place_of_video = Place::new(effects, crop, video);
        // From the original video to the whole picture, keeping the view inside it.
        let place = |p: (f32, f32), scale: f32| {
            let (x, y) = place_of_video.at(p);
            let edge = 0.5 / scale.max(1.0);
            (x.clamp(edge, 1.0 - edge), y.clamp(edge, 1.0 - edge))
        };
        let mut zooms = effects.zooms.clone();
        zooms.sort_by(|a, b| a.start.total_cmp(&b.start));
        let shots = zooms
            .into_iter()
            .map(|zoom| {
                let still = place(zoom.focus, zoom.scale);
                let mut path = Vec::new();
                if let Some(track) = track.filter(|_| zoom.follow) {
                    let begins = Shot::begins(&zoom);
                    let steps = ((zoom.end + TRANSITION - begins) / PATH_STEP).ceil() as usize + 1;
                    let mut at: Option<(f32, f32)> = None;
                    for i in 0..steps {
                        let Some(p) = track.at(begins + i as f64 * PATH_STEP) else { break };
                        let target = place(p, zoom.scale);
                        let next = at.map_or(target, |from| follow(from, target, PATH_STEP));
                        path.push(next);
                        at = Some(next);
                    }
                }
                Shot { zoom, still, path }
            })
            .collect();
        Self { shots }
    }

    /// What shows at `t`, in the time of the original video.
    pub fn at(&self, t: f64) -> View {
        let mut best: Option<(f32, View)> = None;
        for (i, shot) in self.shots.iter().enumerate() {
            let linked = |a: &Shot, b: &Shot| b.zoom.start - a.zoom.end <= LINK_GAP;
            if let Some(next) = self.shots.get(i + 1).filter(|next| linked(shot, next)) {
                let ends = shot.zoom.end;
                if t >= ends && t <= ends + LINK_TIME {
                    let k = ease_pan((t - ends) / LINK_TIME);
                    return shot.view(t).mix(next.view(t), k);
                }
                if t > ends + LINK_TIME && t < next.zoom.start {
                    return next.view(t);
                }
                // The pan takes the place of this zoom-out.
                if t > ends {
                    continue;
                }
            }
            if let Some(previous) = i.checked_sub(1).map(|p| &self.shots[p]).filter(|p| linked(p, shot)) {
                // ...and of this zoom-in.
                if t < previous.zoom.end {
                    continue;
                }
                if t <= shot.zoom.end {
                    return shot.view(t);
                }
            }
            let strength = shot.strength(t);
            if strength > 0.0 && best.is_none_or(|(s, _)| strength >= s) {
                best = Some((strength, View::WHOLE.mix(shot.view(t), strength)));
            }
        }
        best.map_or(View::WHOLE, |(_, view)| view)
    }
}

fn follow(from: (f32, f32), to: (f32, f32), dt: f64) -> (f32, f32) {
    let distance = (to.0 - from.0).hypot(to.1 - from.1);
    let base = lerp(FOLLOW_SLOW, FOLLOW_FAST, (distance / FOLLOW_FAR).min(1.0));
    let k = 1.0 - (1.0 - base).powf((dt / FOLLOW_REFERENCE) as f32);
    (lerp(from.0, to.0, k), lerp(from.1, to.1, k))
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Quick, but without a jolt on the first frame.
fn ease_zoom(t: f64) -> f32 {
    cubic_bezier(0.22, 0.1, 0.1, 1.0, t)
}

fn ease_pan(t: f64) -> f32 {
    cubic_bezier(0.1, 0.0, 0.2, 1.0, t)
}

/// The curve CSS calls `cubic-bezier(x1, y1, x2, y2)`, at `t`.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let sample = |a: f64, b: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * a * r * r * s + 3.0 * b * r * s * s + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    let mut s = t;
    for _ in 0..24 {
        if sample(x1, x2, s) < t {
            low = s;
        } else {
            high = s;
        }
        s = (low + high) / 2.0;
    }
    sample(y1, y2, s) as f32
}

/// Place of the video in the whole picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
}

impl Frame {
    /// The largest place for a video of size `video` in the middle of `picture`, inside the margins.
    pub fn new(background: Option<Background>, picture: (u32, u32), video: (u32, u32)) -> Self {
        let (pw, ph) = (picture.0 as f32, picture.1 as f32);
        let scale = background.map_or(1.0, |b| b.video_scale());
        let (mut w, mut h) = (pw * scale, ph * scale);
        if background.is_some_and(|b| b.shape != Shape::Original) {
            let fit = (w / video.0.max(1) as f32).min(h / video.1.max(1) as f32);
            (w, h) = (video.0.max(1) as f32 * fit, video.1.max(1) as f32 * fit);
        }
        let radius = if background.is_some() { pw.min(ph) * 0.02 } else { 0.0 };
        Self { x: (pw - w) / 2.0, y: (ph - h) / 2.0, w, h, radius }
    }

    /// Distance from a point to the edge, negative inside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let qx = (x - self.x - self.w / 2.0).abs() - self.w / 2.0 + self.radius;
        let qy = (y - self.y - self.h / 2.0).abs() - self.h / 2.0 + self.radius;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.radius
    }
}

/// Draws the frames of the exported video.
pub struct Renderer {
    camera: Camera,
    /// The clicks to mark, if any.
    clicks: Option<Track>,
    place: Place,
    frame: Frame,
    backdrop: Option<RgbaImage>,
    /// Size of the frames it receives, already cropped.
    source: (u32, u32),
    size: (u32, u32),
}

impl Renderer {
    /// `size` is the size of the result. The frames given to [`Self::draw`] must have the size of
    /// [`Self::source`].
    pub fn new(effects: &Effects, track: Option<&Track>, crop: Crop, cropped: (u32, u32), size: (u32, u32)) -> Self {
        let frame = Frame::new(effects.background, size, cropped);
        // The largest zoom shows this many pixels across the video. More than that is never seen.
        let useful = |side: f32, original: u32| {
            (((side * effects.max_scale()).ceil() as u32).min(original).max(2) + 1) & !1
        };
        Self {
            camera: Camera::new(effects, track, crop, cropped),
            clicks: track.filter(|_| effects.clicks).cloned(),
            place: Place::new(effects, crop, cropped),
            backdrop: effects.background.map(|b| b.paint(size, cropped)),
            source: (useful(frame.w, cropped.0), useful(frame.h, cropped.1)),
            frame,
            size,
        }
    }

    pub fn source(&self) -> (u32, u32) {
        self.source
    }

    /// Draws into `out` the frame `source` (RGBA) as it shows at `t`, in the time of the original
    /// video.
    pub fn draw(&self, source: &[u8], t: f64, out: &mut [u8]) {
        let view = self.camera.at(t);
        let row_bytes = self.size.0 as usize * 4;
        let rows = self.size.1 as usize;
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
        let per_worker = rows.div_ceil(workers).max(1);
        std::thread::scope(|s| {
            for (i, chunk) in out.chunks_mut(per_worker * row_bytes).enumerate() {
                s.spawn(move || {
                    for (j, row) in chunk.chunks_exact_mut(row_bytes).enumerate() {
                        self.draw_row(source, view, i * per_worker + j, row);
                    }
                });
            }
        });
        for ring in self.clicks.iter().flat_map(|track| rings(track, &self.place, t)) {
            self.draw_ring(ring, view, out);
        }
    }

    fn draw_ring(&self, ring: Ring, view: View, out: &mut [u8]) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let unit = w.min(h) * view.scale;
        let (cx, cy) = view.show(ring.center);
        let (cx, cy, radius, half) = (cx * w, cy * h, ring.radius * unit, RING_WIDTH * unit / 2.0);
        let reach = radius + half + 1.0;
        let span = |c: f32, side: f32| (c - reach).clamp(0.0, side) as usize..(c + reach).ceil().clamp(0.0, side) as usize;
        for y in span(cy, h) {
            for x in span(cx, w) {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                let line = (half + 0.5 - (d - radius).abs()).clamp(0.0, 1.0);
                let inside = if d < radius { 0.18 } else { 0.0 };
                let cover = line.max(inside) * ring.alpha;
                if cover > 0.0 {
                    let i = (y * self.size.0 as usize + x) * 4;
                    for (o, c) in out[i..i + 3].iter_mut().zip(RING_COLOR) {
                        *o = lerp(*o as f32, c as f32, cover).round() as u8;
                    }
                }
            }
        }
    }

    fn draw_row(&self, source: &[u8], view: View, y: usize, row: &mut [u8]) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let f = &self.frame;
        let sy = (y as f32 + 0.5 - view.y * h) / view.scale;
        let (kx, ky) = (self.source.0 as f32 / f.w, self.source.1 as f32 / f.h);
        for (x, out) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let sx = (x as f32 + 0.5 - view.x * w) / view.scale;
            let video = || sample(source, self.source, (sx - f.x) * kx, (sy - f.y) * ky);
            *out = match &self.backdrop {
                None => video(),
                Some(back) => {
                    // One pixel of soft edge, whatever the zoom.
                    let cover = (0.5 - f.distance(sx, sy) * view.scale).clamp(0.0, 1.0);
                    if cover >= 1.0 {
                        video()
                    } else {
                        let behind = sample(back.as_raw(), self.size, sx, sy);
                        if cover <= 0.0 {
                            behind
                        } else {
                            let front = video();
                            std::array::from_fn(|i| lerp(behind[i] as f32, front[i] as f32, cover).round() as u8)
                        }
                    }
                }
            };
        }
    }
}

/// One frame of the video, already cropped, as it shows at `t` with the effects.
pub fn draw_image(effects: &Effects, track: Option<&Track>, crop: Crop, frame: &RgbaImage, t: f64) -> RgbaImage {
    let size = effects.picture_size(frame.dimensions());
    let renderer = Renderer::new(effects, track, crop, frame.dimensions(), size);
    let (w, h) = renderer.source();
    let mut out = RgbaImage::new(size.0, size.1);
    if (w, h) == frame.dimensions() {
        renderer.draw(frame.as_raw(), t, &mut out);
    } else {
        let resized = image::imageops::resize(frame, w, h, image::imageops::FilterType::Triangle);
        renderer.draw(resized.as_raw(), t, &mut out);
    }
    out
}

/// The color at a point of an RGBA image, mixing the four pixels around it.
fn sample(image: &[u8], (w, h): (u32, u32), x: f32, y: f32) -> [u8; 4] {
    let (w, h) = (w as usize, h as usize);
    // Positions in 1/256 of a pixel, counted from the center of the first one.
    let fx = (((x - 0.5) * 256.0).round() as i64).clamp(0, (w as i64 - 1) * 256) as usize;
    let fy = (((y - 0.5) * 256.0).round() as i64).clamp(0, (h as i64 - 1) * 256) as usize;
    let (x0, y0, ax, ay) = (fx >> 8, fy >> 8, (fx & 255) as u32, (fy & 255) as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let pixel = |x: usize, y: usize| -> &[u8] {
        let i = (y * w + x) * 4;
        &image[i..i + 4]
    };
    let (a, b, c, d) = (pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1));
    std::array::from_fn(|i| {
        let top = a[i] as u32 * (256 - ax) + b[i] as u32 * ax;
        let bottom = c[i] as u32 * (256 - ax) + d[i] as u32 * ax;
        ((top * (256 - ay) + bottom * ay + (1 << 15)) >> 16) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: f64, x: f32, y: f32) -> Point {
        Point { t, x, y }
    }

    fn zoom(start: f64, end: f64, focus: (f32, f32)) -> Zoom {
        Zoom { start, end, scale: 2.0, focus, follow: false }
    }

    fn zoomed(zooms: Vec<Zoom>) -> Effects {
        Effects { zooms, ..Effects::default() }
    }

    fn camera(zooms: &[Zoom]) -> Camera {
        Camera::new(&zoomed(zooms.to_vec()), None, Crop::FULL, (160, 90))
    }

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for ease in [ease_zoom as fn(f64) -> f32, ease_pan] {
            assert!(ease(0.0).abs() < 1e-3 && (ease(1.0) - 1.0).abs() < 1e-3);
            let values: Vec<f32> = (0..=50).map(|i| ease(i as f64 / 50.0)).collect();
            assert!(values.windows(2).all(|w| w[1] >= w[0] - 1e-4), "{values:?}");
        }
        assert!(ease_zoom(0.5) > 0.8, "most of the zoom happens at the beginning");
    }

    #[test]
    fn nearby_clicks_share_a_zoom_and_distant_ones_get_their_own() {
        let track = Track::new(
            vec![p(0.0, 0.5, 0.5), p(20.0, 0.5, 0.5)],
            vec![p(3.0, 0.2, 0.3), p(4.5, 0.3, 0.3), p(12.0, 0.8, 0.7)],
        );
        let zooms = suggest(&track, 20.0);
        assert_eq!(zooms.len(), 2, "{zooms:?}");
        assert!((zooms[0].start - 2.6).abs() < 1e-9 && (zooms[0].end - 6.1).abs() < 1e-9, "{zooms:?}");
        assert_eq!(zooms[0].focus, (0.2, 0.3));
        assert!(zooms.iter().all(|z| z.follow && z.end <= 20.0));
        assert!(suggest(&Track::default(), 20.0).is_empty());
    }

    #[test]
    fn without_clicks_the_zoom_goes_where_the_pointer_rested() {
        let mut moves: Vec<Point> = (0..30).map(|i| p(i as f64 * 0.033, i as f32 / 30.0, 0.1)).collect();
        moves.extend((0..40).map(|i| p(1.0 + i as f64 * 0.033, 0.7, 0.6)));
        moves.extend((0..20).map(|i| p(2.4 + i as f64 * 0.033, 0.7 - i as f32 * 0.03, 0.6)));
        let zooms = suggest(&Track::new(moves, Vec::new()), 10.0);
        assert_eq!(zooms.len(), 1, "{zooms:?}");
        assert!((zooms[0].focus.0 - 0.7).abs() < 0.02, "{zooms:?}");
    }

    #[test]
    fn the_view_never_leaves_the_picture() {
        let c = camera(&[zoom(2.0, 4.0, (0.0, 1.0)), zoom(5.0, 7.0, (1.0, 0.0)), zoom(12.0, 12.6, (0.9, 0.9))]);
        for i in 0..1600 {
            let v = c.at(i as f64 / 100.0);
            assert!(v.scale >= 0.999 && v.scale <= 2.001, "{v:?}");
            let (low, high) = (v.show((0.0, 0.0)), v.show((1.0, 1.0)));
            assert!(low.0 <= 1e-3 && low.1 <= 1e-3 && high.0 >= 0.999 && high.1 >= 0.999, "{i}: {v:?}");
        }
        assert_eq!(c.at(0.5), View::WHOLE);
        assert_eq!(c.at(15.0), View::WHOLE);
        assert!((c.at(3.5).scale - 2.0).abs() < 1e-3);
    }

    #[test]
    fn the_camera_never_jumps() {
        let track = Track::new((0..600).map(|i| p(i as f64 / 30.0, (i as f32 / 20.0).sin() * 0.5 + 0.5, 0.5)).collect(), Vec::new());
        let mut zooms = vec![zoom(2.0, 4.0, (0.1, 0.1)), zoom(5.0, 7.0, (0.9, 0.9)), zoom(12.0, 12.6, (0.9, 0.9)), zoom(15.0, 18.0, (0.5, 0.5))];
        zooms[1].follow = true;
        zooms[3].follow = true;
        let effects = Effects { background: Some(Background::default()), ..zoomed(zooms) };
        let c = Camera::new(&effects, Some(&track), Crop::FULL, (160, 90));
        let views: Vec<View> = (0..4000).map(|i| c.at(i as f64 / 200.0)).collect();
        for (i, w) in views.windows(2).enumerate() {
            let step = (w[1].scale - w[0].scale).abs().max((w[1].x - w[0].x).abs()).max((w[1].y - w[0].y).abs());
            assert!(step < 0.04, "at {} s: {:?} to {:?}", i as f64 / 200.0, w[0], w[1]);
        }
    }

    #[test]
    fn close_zooms_pan_without_zooming_out() {
        let near = camera(&[zoom(2.0, 4.0, (0.3, 0.3)), zoom(5.0, 7.0, (0.7, 0.7))]);
        let far = camera(&[zoom(2.0, 4.0, (0.3, 0.3)), zoom(9.0, 11.0, (0.7, 0.7))]);
        assert!((0..=30).all(|i| (near.at(3.5 + i as f64 / 10.0).scale - 2.0).abs() < 1e-3));
        assert_eq!(far.at(6.0), View::WHOLE);
    }

    #[test]
    fn following_reaches_the_pointer_smoothly() {
        let track = Track::new(vec![p(0.0, 0.3, 0.5), p(5.0, 0.3, 0.5), p(5.1, 0.7, 0.5), p(9.0, 0.7, 0.5)], Vec::new());
        let effects = zoomed(vec![Zoom { follow: true, ..zoom(3.0, 9.0, (0.5, 0.5)) }]);
        let c = Camera::new(&effects, Some(&track), Crop::FULL, (160, 90));
        let center = |t: f64| (0.5 - c.at(t).x) / c.at(t).scale;
        assert!((center(4.9) - 0.3).abs() < 0.01);
        assert!(center(5.15) < 0.6, "it takes a moment: {}", center(5.15));
        assert!((center(8.0) - 0.7).abs() < 0.01, "{}", center(8.0));
    }

    #[test]
    fn a_track_survives_the_file_and_follows_the_edits() {
        let dir = std::env::temp_dir().join(format!("snapkit-track-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("a.mp4");
        let track = Track::new(vec![p(0.0, 0.0, 0.0), p(1.0, 0.5, 0.5), p(3.0, 1.0, 1.0)], vec![p(1.0, 0.5, 0.5), p(2.9, 0.1, 0.1)]);
        track.save(&video);
        assert_eq!(Track::load(&video), Some(track.clone()));
        let crop = Crop { x: 0.25, y: 0.25, w: 0.5, h: 0.5 };
        let cut = track.cut(0.5, None, 2.0, crop);
        assert_eq!(cut.clicks, [p(0.25, 0.5, 0.5)], "the click outside the crop is gone");
        assert_eq!(cut.moves[1], p(1.25, 1.0, 1.0));
        std::fs::write(Track::path_for(&video), b"{\"version\":1").unwrap();
        assert_eq!(Track::load(&video), None);
        track.save(&video);
        Track::default().save(&video);
        assert!(!Track::path_for(&video).exists(), "an empty path leaves no file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aligning_drops_what_came_before_the_video_and_the_final_click() {
        let track = Track::new(vec![p(0.1, 0.1, 0.1), p(1.0, 0.2, 0.2), p(5.0, 0.3, 0.3)], vec![p(0.2, 0.0, 0.0), p(2.0, 0.5, 0.5), p(4.9, 1.0, 1.0)]);
        let stopped = Stopped(std::thread::spawn(move || (track, 5.0)));
        let aligned = stopped.aligned(4.6, 4.5);
        assert_eq!(aligned.moves, [p(0.5, 0.2, 0.2), p(4.5, 0.3, 0.3)]);
        assert_eq!(aligned.clicks, [p(1.5, 0.5, 0.5)]);
    }

    #[test]
    fn drawing_without_zoom_or_background_changes_nothing() {
        let image = RgbaImage::from_fn(64, 36, |x, y| image::Rgba([x as u8 * 3, y as u8 * 5, (x ^ y) as u8, 255]));
        let effects = zoomed(vec![zoom(10.0, 12.0, (0.5, 0.5))]);
        let r = Renderer::new(&effects, None, Crop::FULL, (64, 36), (64, 36));
        assert_eq!(r.source(), (64, 36));
        let mut out = vec![0; 64 * 36 * 4];
        r.draw(image.as_raw(), 0.0, &mut out);
        assert_eq!(&out, image.as_raw());
        // Zoomed in twice on a corner, the corner of the result is the corner of the picture.
        let corner = Renderer::new(&zoomed(vec![zoom(0.0, 9.0, (0.0, 0.0))]), None, Crop::FULL, (64, 36), (64, 36));
        corner.draw(image.as_raw(), 5.0, &mut out);
        let last = |d: &[u8], x: usize, y: usize| d[(y * 64 + x) * 4];
        assert!((last(&out, 63, 0) as i32 - 31 * 3).abs() <= 3, "{}", last(&out, 63, 0));
    }

    #[test]
    fn shapes_keep_the_longest_side_and_center_the_video() {
        let with = |shape| Effects { background: Some(Background { shape, ..Background::default() }), ..Effects::default() };
        assert_eq!(Effects::default().picture_size((1280, 801)), (1280, 800));
        assert_eq!(with(Shape::Original).picture_size((1280, 800)), (1280, 800));
        assert_eq!(with(Shape::Wide).picture_size((1280, 800)), (1280, 720));
        assert_eq!(with(Shape::Tall).picture_size((1920, 1080)), (1080, 1920));
        let tall = with(Shape::Tall);
        let place = Place::new(&tall, Crop::FULL, (1920, 1080));
        let (a, b) = (place.at((0.0, 0.0)), place.at((1.0, 1.0)));
        assert!((a.0 - 0.08).abs() < 1e-4 && (b.0 - 0.92).abs() < 1e-4, "{a:?} {b:?}");
        assert!((a.1 + b.1 - 1.0).abs() < 1e-4 && a.1 > 0.3, "{a:?} {b:?}");
        let back = place.original(place.at((0.2, 0.7)));
        assert!((back.0 - 0.2).abs() < 1e-4 && (back.1 - 0.7).abs() < 1e-4, "{back:?}");
    }

    #[test]
    fn paces_speed_up_and_leave_out_stretches() {
        let pace = |start, end, speed| Pace { start, end, speed };
        assert_eq!(pieces(1.0, 5.0, 2.0, &[]), [(1.0, 5.0, 2.0)]);
        let p = pieces(1.0, 20.0, 1.0, &[pace(12.0, 16.0, Some(4.0)), pace(0.0, 3.0, None), pace(15.0, 17.0, Some(2.0))]);
        assert_eq!(p, [(3.0, 12.0, 1.0), (12.0, 16.0, 4.0), (16.0, 17.0, 2.0), (17.0, 20.0, 1.0)]);
        assert_eq!(playing_time(&p), 9.0 + 1.0 + 0.5 + 3.0);
        assert_eq!(original_time(&p, 0.0), 3.0);
        assert_eq!(original_time(&p, 9.5), 14.0);
        assert_eq!(original_time(&p, 11.5), 18.0);
        assert_eq!(original_time(&p, 99.0), 20.0);
        assert!(pieces(1.0, 5.0, 1.0, &[pace(0.0, 9.0, None)]).is_empty());
        assert_eq!(pieces(0.0, 4.0, 2.0, &[pace(0.0, 4.0, Some(4.0))]), [(0.0, 4.0, 4.0)], "never faster than the limit");
    }

    #[test]
    fn clicks_get_a_ring_that_goes_away() {
        let gray = vec![100u8; 200 * 100 * 4];
        let track = Track::new(vec![p(0.0, 0.5, 0.5), p(9.0, 0.5, 0.5)], vec![p(1.0, 0.5, 0.5)]);
        let effects = Effects { clicks: true, ..Effects::default() };
        let r = Renderer::new(&effects, Some(&track), Crop::FULL, (200, 100), (200, 100));
        let mut out = vec![0; gray.len()];
        r.draw(&gray, 0.9, &mut out);
        assert_eq!(out, gray);
        r.draw(&gray, 1.2, &mut out);
        assert!(out[(50 * 200 + 100) * 4] > 100 && out[..200 * 40 * 4] == gray[..200 * 40 * 4]);
        r.draw(&gray, 1.6, &mut out);
        assert_eq!(out, gray);
    }

    #[test]
    fn the_background_surrounds_the_video() {
        let red = vec![[255u8, 0, 0, 255]; 200 * 100].concat();
        let effects = Effects { background: Some(Background { colors: 1, margin: 10.0, ..Background::default() }), ..Effects::default() };
        let r = Renderer::new(&effects, None, Crop::FULL, (400, 200), (200, 100));
        assert_eq!(r.source(), (160, 80), "no more pixels than the result shows");
        let mut out = vec![0; 200 * 100 * 4];
        r.draw(&red[..160 * 80 * 4], 0.0, &mut out);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&out[(y * 200 + x) * 4..][..4]).unwrap();
        assert_eq!(at(100, 50), [255, 0, 0, 255]);
        assert!(at(5, 5)[2] > 150, "the background shows in the corner: {:?}", at(5, 5));
        assert!(at(20, 10)[0] < 200, "the corners are rounded: {:?}", at(20, 10));
        assert_eq!(at(20, 50)[0], 255, "the sides are straight");
    }
}
