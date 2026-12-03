//! Scrolling capture, in two modes:
//!
//! * **Automatic** ([`run`]): the program scrolls the area by itself (vertically, horizontally or
//!   both), takes a shot at each step and stitches the shots together.
//! * **Panoramic** ([`start_panoramic`]): the user scrolls freely and the program builds the image
//!   from whatever passes through the area.
//!
//! Stitching needs to find out how far the content moved between two shots. There are two methods:
//!
//! * **Row signature** ([`find_motion`]): fast and exact, but only works when the whole row moves
//!   together. It also recognizes a fixed header and footer.
//! * **Pixel voting** ([`estimate_shift`]): compares pixels sampled along several thin strips and
//!   picks the shift at which the most "informative" pixels match. It works even with parts of the
//!   area standing still (a fixed sidebar, a fixed wallpaper behind the content) and tolerates
//!   small color differences.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use image::RgbaImage;

use crate::capture;
use crate::platform::{self, PxRect};

/// Safety limits for endless pages. The length is the real limit; the step count only guards
/// against a loop that keeps going without growing the image.
const MAX_FRAMES: usize = 300;
const MAX_LENGTH: u32 = 32_000;
/// Largest wheel step of the automatic capture, in notches.
const MAX_NOTCHES: i32 = 25;
/// Share of the scrolling rows each automatic step aims to move; the rest overlaps the previous
/// shot so the stitching can find it.
const STEP_SHARE: f64 = 0.7;
/// Most notches sent in one wheel event: some programs (the Windows rich text box among them)
/// scroll much less than asked, or not at all, when one event carries many notches.
const NOTCHES_PER_EVENT: i32 = 3;
/// Maximum difference per color channel for two pixels to count as equal in the tolerant comparison
/// (antialiasing and compression change 1 or 2 levels).
const COLOR_TOLERANCE: i16 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Vertical,
    Horizontal,
    Both,
}

#[derive(Debug, PartialEq)]
enum Motion {
    /// Both shots are the same: the scrolling reached the end.
    None,
    /// The content moved up `offset` rows; `top`/`bottom` rows at the edges didn't move.
    Moved { top: usize, bottom: usize, offset: usize },
    /// Couldn't find the overlap between the shots.
    Lost,
}

/// One signature per row. The right-hand strip is ignored because the scroll bar changes position
/// in every shot.
fn row_signatures(img: &RgbaImage) -> Vec<u64> {
    let w = img.width() as usize;
    let usable = usable_width(w);
    let raw = img.as_raw();
    (0..img.height() as usize)
        .map(|y| {
            let row = &raw[y * w * 4..(y * w + usable) * 4];
            // FNV-1a over RGB, every other pixel.
            let mut h: u64 = 0xcbf29ce484222325;
            for px in row.as_chunks::<4>().0.iter().step_by(2) {
                for &c in &px[..3] {
                    h = (h ^ c as u64).wrapping_mul(0x100000001b3);
                }
            }
            h
        })
        .collect()
}

fn usable_width(w: usize) -> usize {
    if w >= 120 { w - (w / 20).max(24) } else { w }
}

fn find_motion(prev: &[u64], next: &[u64]) -> Motion {
    let h = prev.len();
    if h != next.len() {
        return Motion::Lost;
    }
    let top = prev.iter().zip(next).take_while(|(a, b)| a == b).count();
    if top == h {
        return Motion::None;
    }
    let bottom = prev[top..].iter().rev().zip(next[top..].iter().rev()).take_while(|(a, b)| a == b).count();
    let end = h - bottom;
    let band = end - top;
    if band < 16 {
        return Motion::Lost;
    }
    // Rows equal to their neighbor (plain background) match anywhere and prove nothing.
    let informative = |y: usize| y > 0 && prev[y] != prev[y - 1];

    let min_compared = (band / 8).max(12);
    let mut best: Option<(usize, usize)> = None; // (informative rows that matched, shift)
    for offset in 1..band {
        let compared = band - offset;
        if compared < min_compared {
            break;
        }
        let (mut matches, mut info) = (0, 0);
        for y in top..end - offset {
            if next[y] == prev[y + offset] {
                matches += 1;
                if informative(y + offset) {
                    info += 1;
                }
            }
        }
        if matches * 10 >= compared * 9 && info >= 3 && best.is_none_or(|(b, _)| info > b) {
            best = Some((info, offset));
        }
    }
    match best {
        Some((_, offset)) => Motion::Moved { top, bottom, offset },
        None => Motion::Lost,
    }
}

/// Pieces each row is cut into by [`cell_signatures`].
const CELLS: usize = 8;

/// One signature per piece of each row, `CELLS` side-by-side pieces of the usable width per row,
/// row by row. Lets a change in one corner be told apart from a change across the whole row.
fn cell_signatures(img: &RgbaImage) -> Vec<u64> {
    let w = img.width() as usize;
    let usable = usable_width(w);
    let raw = img.as_raw();
    let mut out = Vec::with_capacity(img.height() as usize * CELLS);
    for y in 0..img.height() as usize {
        for c in 0..CELLS {
            let (from, to) = (usable * c / CELLS, usable * (c + 1) / CELLS);
            let mut h: u64 = 0xcbf29ce484222325;
            for px in raw[(y * w + from) * 4..(y * w + to) * 4].as_chunks::<4>().0.iter().step_by(2) {
                for &v in &px[..3] {
                    h = (h ^ v as u64).wrapping_mul(0x100000001b3);
                }
            }
            out.push(h);
        }
    }
    out
}

/// Whether two shots show the content in the same place: identical, or with only a small part
/// changed in place (an animated picture, a blinking caret, a spinner) and no sign of scrolling.
/// Takes [`cell_signatures`].
fn at_rest(prev: &[u64], next: &[u64]) -> bool {
    if prev == next {
        return true;
    }
    let n = prev.len();
    if n != next.len() || n == 0 {
        return false;
    }
    let same = (0..n).filter(|&i| prev[i] == next[i]).count();
    // Pieces that differ from the one above carry the content; plain ones match anywhere.
    let informative: Vec<usize> = (CELLS..n).filter(|&i| prev[i] != prev[i - CELLS]).collect();
    let same_informative = informative.iter().filter(|&&i| prev[i] == next[i]).count();
    let mostly_same =
        same * 50 >= n * 49 || (informative.len() >= 16 && same_informative * 4 >= informative.len() * 3);
    // Content that scrolled under a large fixed part still counts as moving.
    let rows = |cells: &[u64]| -> Vec<u64> {
        cells.chunks(CELLS).map(|row| row.iter().fold(0xcbf29ce484222325, |h, &v| (h ^ v).wrapping_mul(0x100000001b3))).collect()
    };
    mostly_same && !matches!(find_motion(&rows(prev), &rows(next)), Motion::Moved { .. })
}

type Rgb = [u8; 3];

fn similar(a: Rgb, b: Rgb) -> bool {
    (0..3).all(|c| (a[c] as i16 - b[c] as i16).abs() <= COLOR_TOLERANCE)
}

/// Strips one pixel wide along the axis of motion: columns for vertical motion, rows for
/// horizontal. Only the indices `from..to` of that axis are read.
fn sample_lines(img: &RgbaImage, vertical: bool, from: usize, to: usize) -> Vec<Vec<Rgb>> {
    const LINES: usize = 28;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let across = if vertical { w } else { h };
    if across == 0 || from >= to {
        return Vec::new();
    }
    let raw = img.as_raw();
    (0..LINES)
        .map(|k| {
            // Spread across the area, away from the edges.
            let pos = (across * (2 * k + 1)) / (2 * LINES);
            (from..to)
                .map(|i| {
                    let (x, y) = if vertical { (pos, i) } else { (i, pos) };
                    let o = (y * w + x) * 4;
                    [raw[o], raw[o + 1], raw[o + 2]]
                })
                .collect()
        })
        .collect()
}

/// Counts rows at the top and bottom that stayed in place between `prev` and `next`, either
/// bit-for-bit or within [`COLOR_TOLERANCE`] across the usable width.
fn fixed_edges(prev: &RgbaImage, prev_sigs: &[u64], next: &RgbaImage, next_sigs: &[u64]) -> (usize, usize) {
    let h = prev_sigs.len();
    let w = prev.width() as usize;
    let usable = usable_width(w);
    let (p_raw, n_raw) = (prev.as_raw(), next.as_raw());
    let row_equal = |y: usize| {
        if prev_sigs[y] == next_sigs[y] {
            return true;
        }
        let range = y * w * 4..(y * w + usable) * 4;
        let (pr, nr) = (p_raw[range.clone()].as_chunks::<4>().0, n_raw[range].as_chunks::<4>().0);
        pr.iter().step_by(2).zip(nr.iter().step_by(2)).all(|(a, b)| similar([a[0], a[1], a[2]], [b[0], b[1], b[2]]))
    };
    let top = (0..h).take_while(|&y| row_equal(y)).count();
    let bottom = (top..h).rev().take_while(|&y| row_equal(y)).count();
    (top, bottom)
}

/// Shift `d` such that `next[i] ≈ prev[i + d]` for most informative pixels. Positive: the content
/// moved toward the start of the axis (the page was scrolled forward).
///
/// Strips that stand completely still don't vote (a fixed part of the screen). A pixel only counts
/// as evidence if it differs from its neighbor in the previous shot: a plain background matches
/// anywhere.
fn estimate_shift(prev: &[Vec<Rgb>], next: &[Vec<Rgb>], allow_backward: bool) -> Option<i64> {
    let len = prev.first()?.len();
    let moving: Vec<usize> = (0..prev.len()).filter(|&k| prev[k] != next[k]).collect();
    if moving.is_empty() || len < 24 {
        return None;
    }
    let informative: Vec<Vec<bool>> = moving
        .iter()
        .map(|&k| (0..len).map(|i| i > 0 && !similar(prev[k][i], prev[k][i - 1])).collect())
        .collect();

    let min_overlap = (len / 8).max(12) as i64;
    let max_shift = len as i64 - min_overlap;
    let mut best: Option<(u32, i64)> = None; // (informative pixels that matched, shift)
    // In order of increasing |d|: on a tie, the smallest motion wins.
    for magnitude in 1..=max_shift {
        for d in [magnitude, -magnitude] {
            if d < 0 && !allow_backward {
                continue;
            }
            let (lo, hi) = ((-d).max(0) as usize, (len as i64 - d.max(0)) as usize);
            let (mut score, mut possible) = (0u32, 0u32);
            for (m, &k) in moving.iter().enumerate() {
                let (p, n, info) = (&prev[k], &next[k], &informative[m]);
                for (i, &ni) in n.iter().enumerate().take(hi).skip(lo) {
                    let j = (i as i64 + d) as usize;
                    if info[j] {
                        possible += 1;
                        if similar(ni, p[j]) {
                            score += 1;
                        }
                    }
                }
            }
            // At least a third of the available evidence has to agree.
            if score >= 24 && score * 3 >= possible && best.is_none_or(|(b, _)| score > b) {
                best = Some((score, d));
            }
        }
    }
    best.map(|(_, d)| d)
}

#[derive(Debug, PartialEq)]
pub enum Push {
    Added,
    NoMovement,
    Lost,
}

/// Accumulates shots from a top-to-bottom scroll into a single image.
pub struct Stitcher {
    width: u32,
    frame_height: u32,
    /// RGBA rows already stitched, top to bottom.
    rows: Vec<u8>,
    last: RgbaImage,
    last_sigs: Vec<u64>,
    /// Rows of the shot that scrolled in the last step, fixed edges left out.
    scrolling: u32,
    /// Whether the last shot was placed by whole rows ([`find_motion`]) rather than by pixel
    /// voting.
    exact: bool,
}

impl Stitcher {
    pub fn new(first: &RgbaImage) -> Self {
        Self {
            width: first.width(),
            frame_height: first.height(),
            rows: first.as_raw().clone(),
            last_sigs: row_signatures(first),
            last: first.clone(),
            scrolling: first.height(),
            exact: true,
        }
    }

    /// Whether `next` shows the content where the last added shot left it, apart from small changes
    /// in place (see [`at_rest`]).
    fn unchanged(&self, next: &RgbaImage) -> bool {
        next.dimensions() == self.last.dimensions() && at_rest(&cell_signatures(&self.last), &cell_signatures(next))
    }

    pub fn height(&self) -> u32 {
        (self.rows.len() / (self.width as usize * 4)) as u32
    }

    pub fn push(&mut self, next: &RgbaImage) -> Push {
        self.push_with(next, Some(0))
    }

    /// Like [`Stitcher::push`], but pixel voting only places the shot when `vote_floor` allows it
    /// and the shift found is at least that large. Pixel voting can settle on a wrong, short shift
    /// when the shots don't overlap at all and the content repeats (lines of text), so it isn't
    /// trusted after a large step or for much less movement than the step should have made.
    fn push_with(&mut self, next: &RgbaImage, vote_floor: Option<usize>) -> Push {
        if next.width() != self.width || next.height() != self.frame_height {
            return Push::Lost;
        }
        let sigs = row_signatures(next);
        let mut exact = true;
        let (top, bottom, offset) = match find_motion(&self.last_sigs, &sigs) {
            Motion::None => return Push::NoMovement,
            Motion::Moved { top, bottom, offset } => (top, bottom, offset),
            Motion::Lost => {
                let Some(floor) = vote_floor else { return Push::Lost };
                exact = false;
                // The fixed edges (identical rows at the top and bottom) are left out of the vote.
                let h = self.frame_height as usize;
                let (top, bottom) = fixed_edges(&self.last, &self.last_sigs, next, &sigs);
                let (prev, cur) = (
                    sample_lines(&self.last, true, top, h - bottom),
                    sample_lines(next, true, top, h - bottom),
                );
                match estimate_shift(&prev, &cur, false) {
                    Some(offset) if offset as usize >= floor => (top, bottom, offset as usize),
                    _ => return Push::Lost,
                }
            }
        };
        let stride = self.width as usize * 4;
        let h = self.frame_height as usize;
        // Removes the fixed footer from the previous shot and adds the new content plus the current
        // footer.
        self.rows.truncate(self.rows.len() - bottom * stride);
        let from = (h - bottom - offset) * stride;
        self.rows.extend_from_slice(&next.as_raw()[from..]);
        self.last_sigs = sigs;
        self.last = next.clone();
        self.scrolling = (h - top - bottom) as u32;
        self.exact = exact;
        Push::Added
    }

    pub fn finish(self) -> RgbaImage {
        let height = self.height();
        RgbaImage::from_raw(self.width, height, self.rows).expect("whole rows by construction")
    }
}

/// Swaps rows and columns. Lets the vertical stitching be reused horizontally.
fn transpose(img: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(img.height(), img.width(), |x, y| *img.get_pixel(y, x))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Axis {
    Vertical,
    Horizontal,
}

/// What the automatic capture drives: the real screen, or a made-up page in the tests (which also
/// keeps the tests from waiting for real).
trait ScrollTarget {
    /// Turns the wheel `notches` steps forward (down or right) or back along `axis`.
    fn wheel(&mut self, axis: Axis, notches: i32, forward: bool);
    /// One shot of the area, as it is on the screen.
    fn grab(&mut self) -> Result<RgbaImage, String>;
    /// Gives the program time to react.
    fn wait(&mut self, ms: u64);
    /// Whether the user is pressing Esc.
    fn escape(&mut self) -> bool;
}

/// The area `rect` of the real screen.
struct Screen(PxRect);

impl ScrollTarget for Screen {
    fn wheel(&mut self, axis: Axis, notches: i32, forward: bool) {
        match (axis, forward) {
            (Axis::Vertical, true) => platform::wheel(-notches),
            (Axis::Vertical, false) => platform::wheel(notches),
            (Axis::Horizontal, true) => platform::hwheel(notches),
            (Axis::Horizontal, false) => platform::hwheel(-notches),
        }
    }

    fn grab(&mut self) -> Result<RgbaImage, String> {
        capture::grab_rect(self.0)
    }

    fn wait(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    fn escape(&mut self) -> bool {
        platform::escape_pressed()
    }
}

/// Turns the wheel `notches` steps, in events of at most [`NOTCHES_PER_EVENT`] notches.
fn turn_wheel<T: ScrollTarget>(target: &mut T, axis: Axis, notches: i32, forward: bool) {
    let mut left = notches;
    while left > 0 {
        let n = left.min(NOTCHES_PER_EVENT);
        target.wheel(axis, n, forward);
        left -= n;
    }
}

/// A settled shot, turned so that `axis` runs top to bottom.
fn grab_along<T: ScrollTarget>(target: &mut T, axis: Axis) -> Result<RgbaImage, String> {
    let img = grab_stable(target)?;
    Ok(if axis == Axis::Horizontal { transpose(&img) } else { img })
}

/// Takes shots until two in a row show the content at rest (end of the scroll animation; see
/// [`at_rest`]). Gives up after a while and keeps the last one.
fn grab_stable<T: ScrollTarget>(target: &mut T) -> Result<RgbaImage, String> {
    let mut last = target.grab()?;
    let mut last_sigs = cell_signatures(&last);
    for _ in 0..12 {
        target.wait(70);
        let now = target.grab()?;
        let sigs = cell_signatures(&now);
        if at_rest(&last_sigs, &sigs) {
            return Ok(now);
        }
        (last, last_sigs) = (now, sigs);
    }
    Ok(last)
}

/// Takes the area back to the start (top or left). Returns `false` if Esc was pressed.
fn scroll_to_start<T: ScrollTarget>(target: &mut T, axis: Axis) -> Result<bool, String> {
    let mut before = cell_signatures(&target.grab()?);
    for _ in 0..60 {
        if target.escape() {
            return Ok(false);
        }
        turn_wheel(target, axis, 10, false);
        target.wait(140);
        let after = cell_signatures(&target.grab()?);
        if at_rest(&before, &after) {
            break;
        }
        before = after;
    }
    grab_stable(target)?;
    Ok(true)
}

/// Chooses how many notches each wheel step of the automatic capture turns, from how far the
/// content moved per notch in the last good steps.
struct Stepper {
    notches: i32,
    /// Size of the first steps, and of the steps that check whether the end was reached.
    start: i32,
    /// Largest step allowed for now: halved when a shot doesn't fit, grows back after a few good
    /// steps.
    cap: i32,
    /// Pixels per notch measured in the last good steps.
    rates: Vec<f64>,
    good_streak: u32,
    /// The content needed pixel voting to be placed (a fixed sidebar or background): steps stay at
    /// the starting size, where the shots surely overlap.
    voting: bool,
}

impl Stepper {
    fn new(notches: i32) -> Self {
        Self { notches, start: notches, cap: MAX_NOTCHES, rates: Vec::new(), good_streak: 0, voting: false }
    }

    /// How a step of `notches` may be placed by pixel voting (see [`Stitcher::push_with`]): not
    /// at all above the starting size; otherwise for at least half the movement measured so far,
    /// unless the step is a single notch and can't be made smaller.
    fn vote_floor(&self, notches: i32) -> Option<usize> {
        if notches > self.start {
            return None;
        }
        match self.rate() {
            Some(rate) if notches > 1 => Some((rate * notches as f64 / 2.0) as usize),
            _ => Some(0),
        }
    }

    /// A step of `notches` moved the content `offset` pixels, with `scrolling` rows of the shot
    /// scrolling; `exact` tells whether it was placed by whole rows.
    fn moved(&mut self, notches: i32, offset: u32, scrolling: u32, exact: bool) {
        if !exact {
            self.voting = true;
            self.cap = self.cap.min(self.start);
        }
        let rate = offset as f64 / notches as f64;
        if notches > self.start && self.rate().is_some_and(|before| rate < before / 2.0) {
            // A larger step moved much less per notch: the program doesn't scroll in proportion
            // (a limit on fast scrolling, the end of the page). Back to a size that worked.
            self.cap = (notches / 2).max(self.start);
            self.notches = self.cap;
            self.good_streak = 0;
            return;
        }
        if offset > 0 {
            if self.rates.len() == 3 {
                self.rates.remove(0);
            }
            self.rates.push(rate);
        }
        self.good_streak += 1;
        if self.good_streak >= 3 && self.cap < MAX_NOTCHES && !self.voting {
            self.cap = (self.cap + (self.cap / 2).max(1)).min(MAX_NOTCHES);
            self.good_streak = 0;
        }
        if let Some(rate) = self.rate() {
            let fit = (scrolling as f64 * STEP_SHARE / rate).floor() as i32;
            // Grows at most twice the last step at a time.
            self.notches = fit.clamp(1, self.cap.min(notches * 2));
        }
    }

    /// A step moved nothing. The next ones use the starting size, so the end isn't concluded
    /// from a large step the program may have dropped.
    fn stalled(&mut self) {
        self.notches = self.notches.min(self.start);
    }

    /// A step of `notches` was too far for the shots to overlap.
    fn lost(&mut self, notches: i32) {
        self.cap = (notches / 2).max(1);
        self.notches = self.cap;
        self.good_streak = 0;
    }

    /// Median of the recent measurements, so a step cut short at the end of the page counts little.
    fn rate(&self) -> Option<f64> {
        let mut rates = self.rates.clone();
        rates.sort_by(f64::total_cmp);
        rates.get(rates.len() / 2).copied()
    }
}

/// Adds a shot (see [`Stitcher::push_with`]). One that doesn't fit but shows the content where it
/// was (only an animation changed) counts as no movement.
fn push_settled(stitcher: &mut Stitcher, next: &RgbaImage, vote_floor: Option<usize>) -> Push {
    match stitcher.push_with(next, vote_floor) {
        Push::Lost if stitcher.unchanged(next) => Push::NoMovement,
        outcome => outcome,
    }
}

/// Scrolls the area along one axis to the end, stitching. The image comes back in the normal
/// orientation.
fn strip<T: ScrollTarget>(target: &mut T, axis: Axis) -> Result<(RgbaImage, String), String> {
    strip_inner(target, axis).map(|(img, reason, _)| (img, reason))
}

fn strip_inner<T: ScrollTarget>(target: &mut T, axis: Axis) -> Result<(RgbaImage, String, bool), String> {
    let first = grab_along(target, axis)?;
    let mut stitcher = Stitcher::new(&first);
    // Short areas need small steps for the shots to overlap, until the step is measured.
    let mut stepper = Stepper::new(if first.height() < 500 { 1 } else { 3 });
    let mut reason = t!("limite de fotos atingido", "shot limit reached").to_owned();
    let mut stopped_by_esc = false;
    let mut still = 0;

    for _ in 0..MAX_FRAMES {
        if target.escape() {
            reason = t!("interrompida com Esc", "stopped with Esc").to_owned();
            stopped_by_esc = true;
            break;
        }
        let notches = stepper.notches;
        let height_before = stitcher.height();
        turn_wheel(target, axis, notches, true);
        target.wait(120);
        let vote_floor = stepper.vote_floor(notches);
        let mut outcome = push_settled(&mut stitcher, &grab_along(target, axis)?, vote_floor);
        // A shot can be spoiled for a moment (a popup, a hover effect, content still loading):
        // look again before blaming the step.
        let retries = if notches > 1 { 1 } else { 2 };
        for attempt in 1..=retries {
            if outcome != Push::Lost || target.escape() {
                break;
            }
            target.wait(150 * attempt);
            outcome = push_settled(&mut stitcher, &grab_along(target, axis)?, vote_floor);
        }
        match outcome {
            Push::Added => {
                still = 0;
                stepper.moved(notches, stitcher.height() - height_before, stitcher.scrolling, stitcher.exact);
            }
            Push::NoMovement => {
                // Slow programs sometimes ignore a step: try again before concluding it's over.
                still += 1;
                stepper.stalled();
                if still >= 3 {
                    reason = t!("chegou ao fim da rolagem", "reached the end of the scroll").to_owned();
                    break;
                }
                target.wait(200);
            }
            Push::Lost if notches > 1 => {
                // Step too large: go back and try again with smaller steps.
                turn_wheel(target, axis, notches, false);
                target.wait(120);
                grab_along(target, axis)?;
                stepper.lost(notches);
            }
            Push::Lost => {
                reason = t!(
                    "parou: o conteúdo mudou de um jeito que não deu para costurar",
                    "stopped: the content changed in a way that could not be stitched"
                )
                .to_owned();
                break;
            }
        }
        if stitcher.height() >= MAX_LENGTH {
            reason = tf!("parou no limite de {MAX_LENGTH} px", "stopped at the {MAX_LENGTH} px limit");
            break;
        }
    }
    let out = stitcher.finish();
    Ok((if axis == Axis::Horizontal { transpose(&out) } else { out }, reason, stopped_by_esc))
}

/// Scrolls on both axes: a full vertical strip for each horizontal position, then joins the strips
/// side by side.
fn both_axes<T: ScrollTarget>(target: &mut T) -> Result<(RgbaImage, String), String> {
    let mut columns: Vec<RgbaImage> = Vec::new();
    let mut reason;
    loop {
        let (column, why, esc) = strip_inner(target, Axis::Vertical)?;
        let h_notches = if column.width() < 500 { 1 } else { 3 };
        columns.push(column);
        reason = why;
        if esc || columns.len() >= 12 {
            break;
        }
        if !scroll_to_start(target, Axis::Vertical)? {
            reason = t!("interrompida com Esc", "stopped with Esc").to_owned();
            break;
        }
        let before = cell_signatures(&grab_stable(target)?);
        turn_wheel(target, Axis::Horizontal, h_notches, true);
        target.wait(150);
        if at_rest(&before, &cell_signatures(&grab_stable(target)?)) {
            break; // there's nothing more to the right
        }
    }
    // The strips can differ in height by a few pixels; trims them to the shortest.
    let height = columns.iter().map(|c| c.height()).min().unwrap_or(0);
    let mut iter = columns.iter().map(|c| transpose(&image::imageops::crop_imm(c, 0, 0, c.width(), height).to_image()));
    let first = iter.next().ok_or(t!("nenhuma faixa capturada", "no strip captured"))?;
    let mut stitcher = Stitcher::new(&first);
    for column in iter {
        if stitcher.push(&column) == Push::Lost {
            reason = t!("parou: não deu para juntar as faixas na horizontal", "stopped: the strips could not be joined horizontally").to_owned();
            break;
        }
    }
    Ok((transpose(&stitcher.finish()), reason))
}

/// Automatic capture: scrolls the area `rect` (screen coordinates) in the requested direction, from
/// the start, and returns the stitched image and why the capture stopped.
pub fn run(rect: PxRect, direction: Direction) -> Result<(RgbaImage, String), String> {
    let original_cursor = platform::cursor_pos();
    let center = ((rect.0 + rect.2) / 2, (rect.1 + rect.3) / 2);
    // The mouse wheel goes to the window under the cursor; bringing it to the front keeps another
    // window from covering the area in the middle of the capture.
    platform::focus_window_at(center);
    platform::set_cursor_pos(center);
    std::thread::sleep(Duration::from_millis(200));

    let result = run_on(&mut Screen(rect), direction);
    platform::set_cursor_pos(original_cursor);
    result
}

fn run_on<T: ScrollTarget>(target: &mut T, direction: Direction) -> Result<(RgbaImage, String), String> {
    let axes: &[Axis] = match direction {
        Direction::Vertical => &[Axis::Vertical],
        Direction::Horizontal => &[Axis::Horizontal],
        Direction::Both => &[Axis::Vertical, Axis::Horizontal],
    };
    for &axis in axes {
        if !scroll_to_start(target, axis)? {
            return Ok((target.grab()?, t!("interrompida com Esc", "stopped with Esc").to_owned()));
        }
    }
    match direction {
        Direction::Vertical => strip(target, Axis::Vertical),
        Direction::Horizontal => strip(target, Axis::Horizontal),
        Direction::Both => both_axes(target),
    }
}

/// Panoramic capture mosaic: each shot is pasted at the position the content moved to, in any of
/// the four directions.
pub struct Panorama {
    canvas: RgbaImage,
    /// Position of the last shot inside the mosaic.
    pos: (u32, u32),
    last: RgbaImage,
    last_rows: Vec<u64>,
}

impl Panorama {
    pub fn new(first: &RgbaImage) -> Self {
        Self { canvas: first.clone(), pos: (0, 0), last: first.clone(), last_rows: row_signatures(first) }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.canvas.width(), self.canvas.height())
    }

    /// How far the content moved from `last` to `next`: (dx, dy) in mosaic pixels.
    fn displacement(&self, next: &RgbaImage, next_rows: &[u64]) -> Option<(i64, i64)> {
        // Fast path: the whole area scrolled vertically.
        if let Motion::Moved { offset, top: 0, bottom: 0 } = find_motion(&self.last_rows, next_rows) {
            return Some((0, offset as i64));
        }
        if let Motion::Moved { offset, top: 0, bottom: 0 } = find_motion(next_rows, &self.last_rows) {
            return Some((0, -(offset as i64)));
        }
        let (w, h) = (next.width() as usize, next.height() as usize);
        let vertical = estimate_shift(
            &sample_lines(&self.last, true, 0, h),
            &sample_lines(next, true, 0, h),
            true,
        );
        if let Some(dy) = vertical {
            return Some((0, dy));
        }
        let horizontal = estimate_shift(
            &sample_lines(&self.last, false, 0, w),
            &sample_lines(next, false, 0, w),
            true,
        );
        horizontal.map(|dx| (dx, 0))
    }

    /// Adds a shot. `Lost` means it was ignored (scrolling too fast).
    pub fn push(&mut self, next: &RgbaImage) -> Push {
        if next.dimensions() != self.last.dimensions() {
            return Push::Lost;
        }
        if *next == self.last {
            return Push::NoMovement;
        }
        let next_rows = row_signatures(next);
        let Some((dx, dy)) = self.displacement(next, &next_rows) else { return Push::Lost };
        let (x, y) = (self.pos.0 as i64 + dx, self.pos.1 as i64 + dy);
        // Grows the mosaic on the side where the shot goes past the edge.
        let (grow_left, grow_top) = ((-x).max(0) as u32, (-y).max(0) as u32);
        let new_w = (x.max(0) as u32 + next.width()).max(self.canvas.width()) + grow_left;
        let new_h = (y.max(0) as u32 + next.height()).max(self.canvas.height()) + grow_top;
        if new_w > MAX_LENGTH || new_h > MAX_LENGTH {
            return Push::Lost;
        }
        if (new_w, new_h) != self.canvas.dimensions() {
            let mut bigger = RgbaImage::from_pixel(new_w, new_h, image::Rgba([255, 255, 255, 255]));
            image::imageops::replace(&mut bigger, &self.canvas, grow_left as i64, grow_top as i64);
            self.canvas = bigger;
        }
        self.pos = ((x + grow_left as i64) as u32, (y + grow_top as i64) as u32);
        image::imageops::replace(&mut self.canvas, next, self.pos.0 as i64, self.pos.1 as i64);
        self.last = next.clone();
        self.last_rows = next_rows;
        Push::Added
    }

    pub fn finish(self) -> RgbaImage {
        self.canvas
    }
}

/// A panoramic capture in progress.
pub struct PanoramicSession {
    stop: Arc<AtomicBool>,
    size: Arc<Mutex<(u32, u32)>>,
    lost: Arc<AtomicU32>,
    worker: Option<JoinHandle<Result<RgbaImage, String>>>,
}

/// Starts watching the area `rect`; the user scrolls and the shots get pasted in.
pub fn start_panoramic(rect: PxRect) -> PanoramicSession {
    let stop = Arc::new(AtomicBool::new(false));
    let size = Arc::new(Mutex::new((0, 0)));
    let lost = Arc::new(AtomicU32::new(0));
    let (stop2, size2, lost2) = (stop.clone(), size.clone(), lost.clone());
    let worker = std::thread::spawn(move || {
        let mut pano = Panorama::new(&capture::grab_rect(rect)?);
        *size2.lock().unwrap() = pano.size();
        while !stop2.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(40));
            let frame = capture::grab_rect(rect)?;
            match pano.push(&frame) {
                Push::Added => *size2.lock().unwrap() = pano.size(),
                Push::Lost => {
                    lost2.fetch_add(1, Ordering::Relaxed);
                }
                Push::NoMovement => {}
            }
        }
        Ok(pano.finish())
    });
    PanoramicSession { stop, size, lost, worker: Some(worker) }
}

impl PanoramicSession {
    /// Current size of the mosaic, to show progress.
    pub fn size(&self) -> (u32, u32) {
        *self.size.lock().unwrap()
    }

    /// Shots that couldn't be fitted so far.
    pub fn lost(&self) -> u32 {
        self.lost.load(Ordering::Relaxed)
    }

    /// Stops watching and returns the mosaic and a note for the user.
    pub fn finish(mut self) -> Result<(RgbaImage, String), String> {
        self.stop.store(true, Ordering::Relaxed);
        let lost = self.lost.load(Ordering::Relaxed);
        let worker = self.worker.take().ok_or_else(|| t!("a captura panorâmica falhou", "the panoramic capture failed").to_owned())?;
        let image = worker.join().map_err(|_| t!("a captura panorâmica falhou", "the panoramic capture failed").to_owned())??;
        let note = if lost == 0 {
            t!("panorâmica concluída", "panoramic finished").to_owned()
        } else {
            tf!(
                "panorâmica concluída; {lost} fotos não encaixaram (role mais devagar)",
                "panoramic finished; {lost} shots did not fit (scroll more slowly)"
            )
        };
        Ok((image, note))
    }
}

impl Drop for PanoramicSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 200;

    /// Deterministic "random" color for the point (x, y) of a made-up page.
    fn page_pixel(x: u32, y: u32) -> [u8; 4] {
        let v = (x / 8).wrapping_mul(2654435761).wrapping_add(y.wrapping_mul(40503)) >> 7;
        [v as u8, (v >> 8) as u8, (v >> 16) as u8, 255]
    }

    /// A shot of `h` rows of the page starting at `scroll`, with a fixed header and footer and a
    /// "scroll bar" on the right that changes in every shot.
    fn frame(scroll: u32, h: u32, header: u32, footer: u32) -> RgbaImage {
        RgbaImage::from_fn(W, h, |x, y| {
            if x >= W - 10 {
                let thumb = y.abs_diff(scroll / 4) < 20;
                return image::Rgba(if thumb { [90, 90, 90, 255] } else { [230, 230, 230, 255] });
            }
            if y < header {
                image::Rgba([10, 20, (y * 7) as u8, 255])
            } else if y >= h - footer {
                image::Rgba([200, (y * 3) as u8, 30, 255])
            } else {
                image::Rgba(page_pixel(x, scroll + y - header))
            }
        })
    }

    /// Window onto a 2D page with no fixed edges, for the panoramic tests.
    fn view(x0: u32, y0: u32) -> RgbaImage {
        RgbaImage::from_fn(160, 120, |x, y| {
            let (px, py) = (x0 + x, y0 + y);
            let v = px.wrapping_mul(2654435761).wrapping_add(py.wrapping_mul(40503)) >> 5;
            image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
        })
    }

    fn stitch(scrolls: &[u32], h: u32, header: u32, footer: u32) -> RgbaImage {
        let mut s = Stitcher::new(&frame(scrolls[0], h, header, footer));
        for &sc in &scrolls[1..] {
            assert_eq!(s.push(&frame(sc, h, header, footer)), Push::Added, "scroll {sc}");
        }
        s.finish()
    }

    #[test]
    fn stitches_plain_page() {
        let out = stitch(&[0, 120, 240, 300], 300, 0, 0);
        assert_eq!(out.height(), 600);
        for y in [0, 150, 299, 300, 450, 599] {
            assert_eq!(out.get_pixel(40, y).0, page_pixel(40, y), "row {y}");
        }
    }

    #[test]
    fn keeps_sticky_header_and_footer_once() {
        let (h, header, footer) = (300, 40, 30);
        let out = stitch(&[0, 100, 200], h, header, footer);
        assert_eq!(out.height(), h + 200);
        assert_eq!(out.get_pixel(40, 10).0, [10, 20, 70, 255], "header at the top");
        // The body is continuous: row y of the image is row (y - header) of the page.
        for y in [header, 200, 350, h + 200 - footer - 1] {
            assert_eq!(out.get_pixel(40, y).0, page_pixel(40, y - header), "row {y}");
        }
        let last = out.height() - 1;
        assert_eq!(out.get_pixel(40, last).0[0], 200, "footer only at the end");
        assert_ne!(out.get_pixel(40, h - 1).0[0], 200, "no footer in the middle");
    }

    #[test]
    fn identical_frame_means_end_of_scroll() {
        let mut s = Stitcher::new(&frame(500, 300, 0, 0));
        assert_eq!(s.push(&frame(500, 300, 0, 0)), Push::NoMovement);
        assert_eq!(s.finish().height(), 300);
    }

    #[test]
    fn unrelated_frame_is_reported_as_lost() {
        let mut s = Stitcher::new(&frame(0, 300, 0, 0));
        // A jump larger than the shot's height: no rows in common.
        assert_eq!(s.push(&frame(5000, 300, 0, 0)), Push::Lost);
        assert_eq!(s.push(&RgbaImage::new(W, 100)), Push::Lost, "different size");
        assert_eq!(s.finish().height(), 300, "the accumulated image stays intact");
    }

    #[test]
    fn blank_page_does_not_invent_a_match() {
        let blank = RgbaImage::from_pixel(W, 300, image::Rgba([255, 255, 255, 255]));
        let mut other = blank.clone();
        for x in 0..100 {
            other.put_pixel(x, 150, image::Rgba([0, 0, 0, 255]));
        }
        let mut s = Stitcher::new(&blank);
        assert_eq!(s.push(&other), Push::Lost);
    }

    #[test]
    fn tolerates_small_color_noise() {
        // The second shot has ±2 noise in every pixel: no exact signature matches, including on
        // the sticky header and footer.
        let noisy = |scroll: u32, header: u32, footer: u32| {
            let mut f = frame(scroll, 300, header, footer);
            for (i, p) in f.pixels_mut().enumerate() {
                let d = (i % 5) as i16 - 2;
                for c in 0..3 {
                    p.0[c] = (p.0[c] as i16 + d).clamp(0, 255) as u8;
                }
            }
            f
        };
        let mut s = Stitcher::new(&frame(0, 300, 40, 30));
        assert_eq!(s.push(&noisy(90, 40, 30)), Push::Added);
        let out = s.finish();
        assert_eq!(out.height(), 390);
        assert_ne!(out.get_pixel(40, 299).0[0], 200, "noisy sticky footer stripped from middle");
    }

    #[test]
    fn large_color_change_is_not_matched() {
        let mut different = frame(90, 300, 0, 0);
        for p in different.pixels_mut() {
            p.0[0] = p.0[0].wrapping_add(40);
        }
        let mut s = Stitcher::new(&frame(0, 300, 0, 0));
        assert_eq!(s.push(&different), Push::Lost);
    }

    /// Like `frame`, but with a fixed 60 px sidebar on the left (it doesn't scroll).
    fn frame_with_sidebar(scroll: u32, h: u32) -> RgbaImage {
        let mut f = frame(scroll, h, 0, 0);
        for y in 0..h {
            for x in 0..60 {
                f.put_pixel(x, y, image::Rgba([(x * 3) as u8, (y * 5) as u8, 77, 255]));
            }
        }
        f
    }

    #[test]
    fn fixed_sidebar_does_not_block_stitching() {
        let mut s = Stitcher::new(&frame_with_sidebar(0, 300));
        for sc in [80, 170, 260] {
            assert_eq!(s.push(&frame_with_sidebar(sc, 300)), Push::Added, "scroll {sc}");
        }
        let out = s.finish();
        assert_eq!(out.height(), 560);
        assert_eq!(out.get_pixel(120, 500).0, page_pixel(120, 500));
    }

    /// Content that scrolls over a fixed patterned background (like a chat wallpaper): only the
    /// "bubbles" move; the background between them stays still.
    fn chat_view(scroll: u32) -> RgbaImage {
        RgbaImage::from_fn(240, 200, |x, y| {
            let page_y = scroll + y;
            let in_bubble = (page_y / 40).is_multiple_of(2) && x > 30 && x < 200;
            if in_bubble {
                let v = x.wrapping_mul(2654435761).wrapping_add(page_y.wrapping_mul(40503)) >> 5;
                image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
            } else {
                // Fixed background: depends only on the position on the screen, not on the
                // scrolling.
                let v = (x / 3).wrapping_mul(97).wrapping_add((y / 3).wrapping_mul(193));
                image::Rgba([40 + (v % 20) as u8, 50 + (v % 13) as u8, 60, 255])
            }
        })
    }

    #[test]
    fn panorama_follows_content_over_fixed_background() {
        let mut p = Panorama::new(&chat_view(0));
        for sc in [30, 75, 130, 90] {
            assert_eq!(p.push(&chat_view(sc)), Push::Added, "scroll {sc}");
        }
        assert_eq!(p.size(), (240, 330));
    }

    #[test]
    fn panorama_follows_content_beside_fixed_sidebar() {
        let side = |x0: u32, y0: u32| {
            let mut v = view(x0, y0);
            for y in 0..v.height() {
                for x in 0..40 {
                    v.put_pixel(x, y, image::Rgba([9, (y * 2) as u8, (x * 6) as u8, 255]));
                }
            }
            v
        };
        let mut p = Panorama::new(&side(0, 0));
        assert_eq!(p.push(&side(0, 50)), Push::Added);
        assert_eq!(p.push(&side(0, 20)), Push::Added);
        assert_eq!(p.size(), (160, 170));
    }

    #[test]
    fn estimate_shift_reports_direction_and_rejects_noise() {
        let lines = |sc: u32| sample_lines(&frame(sc, 300, 0, 0), true, 0, 300);
        assert_eq!(estimate_shift(&lines(100), &lines(160), true), Some(60));
        assert_eq!(estimate_shift(&lines(160), &lines(100), true), Some(-60));
        assert_eq!(estimate_shift(&lines(160), &lines(100), false), None, "no permission to go back");
        assert_eq!(estimate_shift(&lines(0), &lines(9000), true), None, "unrelated shots");
    }

    /// Measures the cost per shot on a large area: `cargo test bench_pano -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn bench_pano() {
        let big = |y0: u32, fixed: bool| {
            RgbaImage::from_fn(1400, 1000, |x, y| {
                let py = if fixed && x < 300 { y } else { y0 + y };
                let v = x.wrapping_mul(2654435761).wrapping_add(py.wrapping_mul(40503)) >> 5;
                image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
            })
        };
        for (label, fixed) in [("whole row scrolls", false), ("with fixed sidebar", true)] {
            let frames: Vec<RgbaImage> = (0..6).map(|i| big(i * 130, fixed)).collect();
            let mut p = Panorama::new(&frames[0]);
            let t = std::time::Instant::now();
            for f in &frames[1..] {
                assert_eq!(p.push(f), Push::Added);
            }
            println!("{label}: {:.0} ms por foto", t.elapsed().as_secs_f64() * 1000.0 / 5.0);
        }
        let mut p = Panorama::new(&big(0, false));
        let t = std::time::Instant::now();
        assert_eq!(p.push(&big(50_000, false)), Push::Lost);
        println!("unrelated shot (worst case): {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    fn transpose_swaps_axes_and_round_trips() {
        let img = view(3, 7);
        let t = transpose(&img);
        assert_eq!(t.dimensions(), (120, 160));
        assert_eq!(t.get_pixel(5, 9), img.get_pixel(9, 5));
        assert_eq!(transpose(&t), img);
    }

    #[test]
    fn horizontal_strip_via_transpose() {
        let mut s = Stitcher::new(&transpose(&view(0, 0)));
        for x in [50, 100, 130] {
            assert_eq!(s.push(&transpose(&view(x, 0))), Push::Added, "x {x}");
        }
        let out = transpose(&s.finish());
        assert_eq!(out.dimensions(), (160 + 130, 120));
        assert_eq!(out.get_pixel(250, 60), view(130, 0).get_pixel(120, 60));
    }

    #[test]
    fn panorama_follows_all_four_directions() {
        let mut p = Panorama::new(&view(100, 100));
        // goes down, up past the start, to the right and back past the start
        for (x, y) in [(100, 150), (100, 190), (100, 110), (100, 60), (140, 60), (60, 60)] {
            assert_eq!(p.push(&view(x, y)), Push::Added, "({x}, {y})");
        }
        assert_eq!(p.push(&view(60, 60)), Push::NoMovement);
        // x covered 60..300 and y covered 60..310
        assert_eq!(p.size(), (240, 250));
        let out = p.finish();
        // Point (0,0) of the mosaic is point (60,60) of the page.
        assert_eq!(out.get_pixel(0, 0), view(60, 60).get_pixel(0, 0));
        assert_eq!(out.get_pixel(50, 200), view(100, 190).get_pixel(10, 70));
    }

    /// Cost of one shot on the simulated clock.
    const SHOT_MS: u64 = 15;

    /// A made-up program showing a long page in a `W`-wide area, scrolled by the automatic capture.
    /// Nothing sleeps: time only passes on `clock`, through `wait` and the cost of each shot.
    struct SimPage {
        view_h: u32,
        /// Rows at the top of the area that never scroll.
        header: u32,
        /// Columns at the left of the area that never scroll (a fixed sidebar).
        sidebar: u32,
        /// Lines of text made of a few repeated words instead of noise.
        text: bool,
        page_h: u32,
        per_notch: u32,
        /// From this scroll position on, each notch moves this many pixels instead.
        faster: Option<(u32, u32)>,
        /// How long the scroll animation after a wheel turn takes.
        anim_ms: u64,
        clock: u64,
        /// Scroll animation: from `from` to `to`, started at `since`.
        from: f64,
        to: f64,
        since: u64,
        shots: usize,
        /// Forward wheel turns, counted once for the events sent together in one step.
        forward_turns: usize,
        last_turn_at: Option<u64>,
        /// Forward wheel turns (counted from 0) that the program ignores.
        ignored_turns: Vec<usize>,
        /// Wheel events carrying more notches than this don't scroll at all (like the Windows rich
        /// text box with large wheel events).
        max_event_notches: i32,
        /// While the clock is in this range every shot comes out the same garbled image (a popup
        /// covering the area for a moment).
        garbled: std::ops::Range<u64>,
        /// Page rows `y % period` in `rows` and columns in `cols` hold an animation that changes in
        /// every shot (like a GIF in an article).
        animated: Option<(u32, std::ops::Range<u32>, std::ops::Range<u32>)>,
        /// Extra rows that appear this long after the end of the page was first shown (lazy loading).
        lazy: Option<(u32, u64)>,
        end_seen_at: Option<u64>,
        /// Esc is down from this shot on.
        escape_at: Option<usize>,
    }

    impl SimPage {
        fn new(page_h: u32, per_notch: u32) -> Self {
            Self {
                view_h: 600,
                header: 0,
                sidebar: 0,
                text: false,
                page_h,
                per_notch,
                faster: None,
                anim_ms: 200,
                clock: 0,
                from: 0.0,
                to: 0.0,
                since: 0,
                shots: 0,
                forward_turns: 0,
                last_turn_at: None,
                ignored_turns: Vec::new(),
                max_event_notches: i32::MAX,
                garbled: 0..0,
                animated: None,
                lazy: None,
                end_seen_at: None,
                escape_at: None,
            }
        }

        fn scrolled_to(mut self, pos: u32) -> Self {
            (self.from, self.to) = (pos as f64, pos as f64);
            self
        }

        fn length(&self) -> u32 {
            match (self.lazy, self.end_seen_at) {
                (Some((extra, delay)), Some(seen)) if self.clock >= seen + delay => self.page_h + extra,
                _ => self.page_h,
            }
        }

        fn max_scroll(&self) -> f64 {
            (self.length() - (self.view_h - self.header)) as f64
        }

        fn pos(&self) -> u32 {
            let t = ((self.clock - self.since) as f64 / self.anim_ms as f64).min(1.0);
            (self.from + (self.to - self.from) * t).round() as u32
        }

        fn is_animated(&self, x: u32, page_y: u32) -> bool {
            self.animated.as_ref().is_some_and(|(period, rows, cols)| rows.contains(&(page_y % period)) && cols.contains(&x))
        }

        fn page_px(&self, x: u32, page_y: u32) -> [u8; 4] {
            if self.text { text_pixel(x, page_y) } else { page_pixel(x, page_y) }
        }

        /// What the stitched capture should look like: the header once, then the whole page.
        fn expected_pixel(&self, x: u32, y: u32) -> [u8; 4] {
            if y < self.header { [10, 20, (y * 7) as u8, 255] } else { self.page_px(x, y - self.header) }
        }
    }

    impl ScrollTarget for SimPage {
        fn wheel(&mut self, axis: Axis, notches: i32, forward: bool) {
            assert_eq!(axis, Axis::Vertical, "the simulated page only scrolls vertically");
            if forward {
                if self.last_turn_at != Some(self.clock) {
                    self.forward_turns += 1;
                    self.last_turn_at = Some(self.clock);
                }
                if self.ignored_turns.contains(&(self.forward_turns - 1)) {
                    return;
                }
            }
            if notches > self.max_event_notches {
                return;
            }
            let now = self.pos() as f64;
            let per_notch = match self.faster {
                Some((from, per)) if now >= from as f64 => per,
                _ => self.per_notch,
            };
            let delta = (notches as u32 * per_notch) as f64;
            self.to = if forward { (self.to + delta).min(self.max_scroll()) } else { (self.to - delta).max(0.0) };
            (self.from, self.since) = (now, self.clock);
        }

        fn grab(&mut self) -> Result<RgbaImage, String> {
            self.clock += SHOT_MS;
            let shot = self.shots;
            self.shots += 1;
            let pos = self.pos();
            if pos as f64 >= self.max_scroll() && self.end_seen_at.is_none() {
                self.end_seen_at = Some(self.clock);
            }
            if self.garbled.contains(&self.clock) {
                return Ok(RgbaImage::from_fn(W, self.view_h, |x, y| image::Rgba(page_pixel(x ^ 0x55, y + 900_000))));
            }
            Ok(RgbaImage::from_fn(W, self.view_h, |x, y| {
                if x >= W - 10 {
                    let thumb = y.abs_diff(pos / 40) < 20;
                    return image::Rgba(if thumb { [90, 90, 90, 255] } else { [230, 230, 230, 255] });
                }
                if y < self.header {
                    return image::Rgba(self.expected_pixel(x, y));
                }
                if x < self.sidebar {
                    return image::Rgba([(x * 5) as u8, (y * 3) as u8, 77, 255]);
                }
                let page_y = pos + y - self.header;
                if self.is_animated(x, page_y) {
                    image::Rgba(page_pixel(x + 7 * shot as u32, page_y + 50_000 + 13 * shot as u32))
                } else {
                    image::Rgba(self.page_px(x, page_y))
                }
            }))
        }

        fn wait(&mut self, ms: u64) {
            self.clock += ms;
        }

        fn escape(&mut self) -> bool {
            self.escape_at.is_some_and(|n| self.shots >= n)
        }
    }

    /// Runs the automatic vertical capture on `sim`, prints what it cost and returns the image and
    /// the reason it stopped.
    fn capture_sim(label: &str, sim: &mut SimPage) -> (RgbaImage, String) {
        let (img, reason) = run_on(sim, Direction::Vertical).unwrap();
        println!(
            "{label}: {} shots, {} wheel turns, {:.1} s simulated, {} px of {} -> {reason}",
            sim.shots,
            sim.forward_turns,
            sim.clock as f64 / 1000.0,
            img.height(),
            sim.header + sim.length()
        );
        (img, reason)
    }

    /// The capture is the whole page, pixel for pixel (scroll bar and animated spots aside).
    fn assert_whole_page(img: &RgbaImage, sim: &SimPage) {
        assert_eq!(img.height(), sim.header + sim.length(), "height");
        for y in 0..img.height() {
            for x in sim.sidebar..W - 10 {
                if y >= sim.header && sim.is_animated(x, y - sim.header) {
                    continue;
                }
                assert_eq!(img.get_pixel(x, y).0, sim.expected_pixel(x, y), "pixel ({x}, {y})");
            }
        }
    }

    /// Dark-on-white "text": 18 px lines, a number that differs on every line, then words from a
    /// five-word vocabulary, so different lines look much alike.
    fn text_pixel(x: u32, y: u32) -> [u8; 4] {
        let mix = |v: u32| {
            let v = v.wrapping_mul(2654435761);
            v ^ (v >> 15)
        };
        let (line, row) = (y / 18, y % 18);
        if row >= 14 || x % 8 == 7 {
            return [255, 255, 255, 255];
        }
        let ink = if x < 32 {
            mix(line.wrapping_mul(97) ^ mix(x / 4 * 31 + row))
        } else {
            let word = mix(line * 131 + (x - 32) / 48) % 5;
            mix(word * 4099 + ((x - 32) % 48) / 4 * 31 + row)
        };
        if ink & 4 != 0 { [30, 30, 30, 255] } else { [255, 255, 255, 255] }
    }

    fn end_of_scroll() -> String {
        t!("chegou ao fim da rolagem", "reached the end of the scroll").to_owned()
    }

    #[test]
    fn sim_long_page_is_captured_whole() {
        for per_notch in [100, 133, 40] {
            let mut sim = SimPage::new(20_000, per_notch);
            let (img, reason) = capture_sim(&format!("20 000 px, {per_notch} px/notch"), &mut sim);
            assert_eq!(reason, end_of_scroll(), "{per_notch} px/notch");
            assert_whole_page(&img, &sim);
        }
    }

    #[test]
    fn sim_one_garbled_shot_does_not_end_the_capture() {
        let mut sim = SimPage::new(20_000, 100);
        sim.garbled = 6_000..6_300;
        let (img, reason) = capture_sim("garbled for 300 ms", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_animated_spots_neither_break_the_fit_nor_stall_each_shot() {
        let mut plain = SimPage::new(20_000, 100);
        capture_sim("plain page", &mut plain);
        let mut sim = SimPage::new(20_000, 100);
        // 60 x 100 px in every 600 rows: 5% of the area.
        sim.animated = Some((600, 250..350, 70..130));
        let (img, reason) = capture_sim("animated 5%", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
        assert!(sim.shots * 2 <= plain.shots * 3, "{} shots vs {} on a still page", sim.shots, plain.shots);
    }

    #[test]
    fn sim_ignored_steps_do_not_end_the_capture() {
        let mut sim = SimPage::new(8_000, 100);
        sim.ignored_turns = vec![5, 6];
        let (img, reason) = capture_sim("2 ignored turns", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_sticky_header_appears_once() {
        let mut sim = SimPage::new(8_000, 100);
        sim.header = 60;
        let (img, reason) = capture_sim("60 px header", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_lazy_loaded_content_is_waited_for() {
        let mut sim = SimPage::new(6_000, 100);
        sim.lazy = Some((3_000, 400));
        let (img, reason) = capture_sim("3 000 px loading 400 ms late", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_starts_from_the_top_even_with_animation() {
        let mut sim = SimPage::new(8_000, 100).scrolled_to(5_000);
        sim.animated = Some((600, 250..350, 70..130));
        let (img, reason) = capture_sim("starting at 5 000 px, animated", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_step_shrinks_when_the_page_speeds_up_and_grows_back() {
        // Halfway down, each notch suddenly scrolls 250 px instead of 60: a step measured on the
        // slow part overshoots the shot once, then the capture adapts.
        let mut sim = SimPage::new(12_000, 60);
        sim.faster = Some((5_000, 250));
        let (img, reason) = capture_sim("60 -> 250 px/notch", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_repetitive_text_is_not_misplaced_after_an_overshoot() {
        // Lines of text that look alike, and a page that suddenly scrolls 4x faster: the step
        // measured before overshoots the shot once. That shot must not be placed by a lookalike
        // line.
        let mut sim = SimPage::new(12_000, 60);
        sim.text = true;
        sim.faster = Some((4_000, 250));
        let (img, reason) = capture_sim("text, 60 -> 250 px/notch", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_fixed_sidebar_keeps_the_proven_step() {
        let mut sim = SimPage::new(8_000, 100);
        sim.sidebar = 60;
        let (img, reason) = capture_sim("60 px fixed sidebar", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_program_that_drops_large_wheel_events() {
        let mut sim = SimPage::new(20_000, 40);
        sim.max_event_notches = 3;
        let (img, reason) = capture_sim("events over 3 notches dropped", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn stepper_aims_at_most_of_the_area_and_never_sticks_to_one_notch() {
        let mut s = Stepper::new(3);
        s.moved(3, 300, 600, true);
        assert_eq!(s.notches, 4, "100 px per notch, 70% of 600 rows");
        s.moved(4, 400, 400, true);
        assert_eq!(s.notches, 2, "fewer rows scroll: smaller step");
        s.lost(4);
        assert_eq!(s.notches, 2, "halved after a lost shot");
        s.lost(2);
        assert_eq!(s.notches, 1);
        for _ in 0..3 {
            s.moved(1, 100, 600, true);
        }
        assert_eq!(s.notches, 2, "grows back after good steps");
        for _ in 0..9 {
            s.moved(s.notches, 100 * s.notches as u32, 600, true);
        }
        assert_eq!(s.notches, 4, "back to the measured size");
        let mut tiny = Stepper::new(3);
        tiny.moved(3, 3, 600, true);
        assert_eq!(tiny.notches, 6, "grows at most twice the last step");
        for _ in 0..12 {
            tiny.moved(tiny.notches, tiny.notches as u32, 600, true);
        }
        assert_eq!(tiny.notches, MAX_NOTCHES, "capped");
        // A larger step that moves much less per notch goes back to a size that worked.
        let mut slow = Stepper::new(3);
        slow.moved(3, 300, 600, true);
        assert_eq!(slow.notches, 4);
        slow.moved(4, 40, 600, true);
        assert_eq!(slow.notches, 3);
        slow.stalled();
        assert_eq!(slow.notches, 3);
        let mut big = Stepper::new(3);
        big.moved(3, 30, 600, true);
        big.stalled();
        assert_eq!(big.notches, 3, "a step that moved nothing: back to the starting size");
        // Content placed by pixel voting keeps the starting size.
        let mut voting = Stepper::new(3);
        voting.moved(3, 300, 600, false);
        assert_eq!(voting.notches, 3);
        assert_eq!(voting.vote_floor(4), None, "no voting above the starting size");
        assert_eq!(voting.vote_floor(3), Some(150), "at least half the measured movement");
        assert_eq!(voting.vote_floor(1), Some(0));
        for _ in 0..9 {
            voting.moved(3, 300, 600, true);
        }
        assert_eq!(voting.notches, 3, "doesn't grow back");
    }

    #[test]
    fn at_rest_tells_animation_from_scrolling() {
        let sigs = |sc: u32, header: u32| cell_signatures(&frame(sc, 600, header, 0));
        assert!(at_rest(&sigs(300, 0), &sigs(300, 0)));
        assert!(!at_rest(&sigs(300, 0), &sigs(301, 0)), "one row of scrolling");
        assert!(!at_rest(&sigs(300, 0), &sigs(450, 0)));
        // A big fixed header with only the bottom quarter scrolling.
        assert!(!at_rest(&sigs(300, 450), &sigs(340, 450)), "scrolling under a fixed header");
        // A picture changing in place over 5% of the area.
        let mut animated = frame(300, 600, 0, 0);
        for y in 250..350 {
            for x in 70..130 {
                animated.put_pixel(x, y, image::Rgba([1, 2, 3, 255]));
            }
        }
        assert!(at_rest(&sigs(300, 0), &cell_signatures(&animated)), "animation in place");
        // A blank page with one changing line (a blinking caret) is at rest too.
        let blank = RgbaImage::from_pixel(W, 600, image::Rgba([255, 255, 255, 255]));
        let mut caret = blank.clone();
        for y in 100..112 {
            caret.put_pixel(30, y, image::Rgba([0, 0, 0, 255]));
        }
        assert!(at_rest(&cell_signatures(&blank), &cell_signatures(&caret)));
    }

    /// Measures what checking for "at rest" costs per shot on a large area: `cargo test
    /// bench_at_rest -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bench_at_rest() {
        let big = |y0: u32| {
            RgbaImage::from_fn(2560, 1440, |x, y| {
                let v = x.wrapping_mul(2654435761).wrapping_add((y0 + y).wrapping_mul(40503)) >> 5;
                image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
            })
        };
        let (a, b) = (big(0), big(90));
        let mut animated = a.clone();
        for y in 300..700 {
            for x in 900..1300 {
                animated.put_pixel(x, y, image::Rgba([1, 2, 3, 255]));
            }
        }
        let t = std::time::Instant::now();
        for _ in 0..10 {
            assert!(a == a.clone());
        }
        println!("bit-for-bit compare (old): {:.1} ms", t.elapsed().as_secs_f64() * 100.0);
        let (sa, sb, sc) = (cell_signatures(&a), cell_signatures(&b), cell_signatures(&animated));
        let t = std::time::Instant::now();
        for _ in 0..10 {
            cell_signatures(&b);
        }
        println!("cell signatures of one shot: {:.1} ms", t.elapsed().as_secs_f64() * 100.0);
        for (label, other, rest) in [("scrolled", &sb, false), ("animated in place", &sc, true)] {
            let t = std::time::Instant::now();
            for _ in 0..10 {
                assert_eq!(at_rest(&sa, other), rest);
            }
            println!("at_rest, {label}: {:.1} ms", t.elapsed().as_secs_f64() * 100.0);
        }
    }

    /// Runs the automatic capture on the real screen. It moves the mouse and turns the wheel over
    /// the area, so it only runs on request: set `SNAPKIT_SCROLL_RECT=left,top,right,bottom`
    /// (physical pixels) and optionally `SNAPKIT_SCROLL_OUT=out.png`, then `cargo test
    /// real_screen_scroll -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_screen_scroll() {
        let Ok(spec) = std::env::var("SNAPKIT_SCROLL_RECT") else { return };
        let v: Vec<i32> = spec.split(',').map(|n| n.trim().parse().unwrap()).collect();
        platform::enable_per_monitor_dpi();
        let started = std::time::Instant::now();
        let (img, reason) = run((v[0], v[1], v[2], v[3]), Direction::Vertical).unwrap();
        println!("{}x{} px in {:.1} s -> {reason}", img.width(), img.height(), started.elapsed().as_secs_f64());
        if let Ok(out) = std::env::var("SNAPKIT_SCROLL_OUT") {
            img.save(out).unwrap();
        }
    }

    #[test]
    fn sim_escape_stops_promptly() {
        let mut sim = SimPage::new(20_000, 100);
        sim.escape_at = Some(30);
        let (_, reason) = capture_sim("Esc at shot 30", &mut sim);
        assert_eq!(reason, t!("interrompida com Esc", "stopped with Esc"));
        assert!(sim.shots <= 30 + 14, "{} shots", sim.shots);
    }

    #[test]
    fn panorama_ignores_frames_it_cannot_place() {
        let mut p = Panorama::new(&view(0, 0));
        assert_eq!(p.push(&view(4000, 9000)), Push::Lost);
        assert_eq!(p.size(), (160, 120));
        assert_eq!(p.push(&view(0, 40)), Push::Added, "continues from the last good shot");
    }
}
