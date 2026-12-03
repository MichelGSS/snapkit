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
//! * **Color comparison** ([`color_shift`]): when no pixels match closely enough, because the
//!   content is shown at a display scale other than 100% and moved by a fraction of a pixel, the
//!   shift with the smallest color difference at the edges wins, to a fraction of a pixel.
//!
//! Voting and the color comparison only accept a shift that fits clearly better than any other
//! ([`AMBIGUITY`]): content that repeats, like lines of text, can otherwise seem to fit shots that
//! don't overlap at all. Elements floating over the scrolling content (a chat button) are found and
//! painted over with the content once a later shot shows it ([`floating_boxes`]).

use std::collections::BTreeMap;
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
/// How much better than any clearly different shift the chosen one has to fit, in the pixel vote
/// and in the color comparison. Content that repeats (lines of text, table rows) fits well at
/// several shifts, and picking one of them would be a guess.
const AMBIGUITY: f64 = 2.0;
/// Smallest color step between neighbors along the axis (summed over the channels) for a pixel to
/// count as an edge in the color comparison.
const EDGE_STEP: i32 = 48;
/// Fewest edge pixels the color comparison needs to decide anything, and most it looks at (spread
/// evenly over the strips), which bounds its cost on large, busy areas.
const MIN_EDGES: usize = 64;
const MAX_EDGES: usize = 2048;
/// Edges the color comparison tries every shift on before looking closer at the best ones.
const SCAN_EDGES: usize = 384;
/// Largest mean difference per channel, and largest typical tint (median signed difference),
/// accepted from the color comparison: rescaled content differs a little at the edges, other
/// content (or the same picture with its colors changed) a lot.
const MAX_COLOR_ERROR: f64 = 24.0;
const MAX_TINT: f64 = 6.0;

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
    if !mostly_same {
        return false;
    }
    // Content that scrolled beside or under a large fixed part (a header, a detailed sidebar)
    // still counts as moving: whole rows moved, or the pieces of any one column did, or most of
    // the pieces with content in one column changed (a jump too large to overlap). Something
    // changing in place covers much less of a column.
    let rows = |cells: &[u64]| -> Vec<u64> {
        cells.chunks(CELLS).map(|row| row.iter().fold(0xcbf29ce484222325, |h, &v| (h ^ v).wrapping_mul(0x100000001b3))).collect()
    };
    if matches!(find_motion(&rows(prev), &rows(next)), Motion::Moved { .. }) {
        return false;
    }
    let column = |cells: &[u64], c: usize| -> Vec<u64> { cells.iter().skip(c).step_by(CELLS).copied().collect() };
    !(0..CELLS).any(|c| {
        let (a, b) = (column(prev, c), column(next, c));
        if a == b {
            return false;
        }
        let with_content: Vec<usize> = (1..a.len()).filter(|&i| a[i] != a[i - 1] || b[i] != b[i - 1]).collect();
        let changed = with_content.iter().filter(|&&i| a[i] != b[i]).count();
        (with_content.len() >= 8 && changed * 5 >= with_content.len() * 3) || matches!(find_motion(&a, &b), Motion::Moved { .. })
    })
}

/// [`cell_signatures`] of a shot turned so that `axis` runs top to bottom: [`at_rest`] only
/// recognizes scrolling along the height.
fn rest_signatures(img: &RgbaImage, axis: Axis) -> Vec<u64> {
    if axis == Axis::Horizontal { cell_signatures(&transpose(img)) } else { cell_signatures(img) }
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
    // (shift, informative pixels that matched, informative pixels compared) for every shift.
    let mut votes: Vec<(i64, u32, u32)> = Vec::with_capacity(2 * max_shift as usize);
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
            votes.push((d, score, possible));
            // At least a third of the available evidence has to agree.
            if score >= 24 && score * 3 >= possible && best.is_none_or(|(b, _)| score > b) {
                best = Some((score, d));
            }
        }
    }
    let (_, d) = best?;
    let share = |&(_, score, possible): &(i64, u32, u32)| score as f64 / possible.max(1) as f64;
    let best_share = votes.iter().find(|v| v.0 == d).map_or(0.0, share);
    let rival = votes.iter().filter(|v| (v.0 - d).abs() >= 3 && v.1 >= 24).map(share).fold(0.0, f64::max);
    (best_share >= rival * AMBIGUITY).then_some(d)
}

/// Pixels of the strips in `next`, (strip, index), that differ from a neighbor along the axis by
/// at least [`EDGE_STEP`], at most [`MAX_EDGES`] of them. Plain areas look the same at any shift,
/// so only these are compared.
fn edge_samples(next: &[Vec<Rgb>], moving: &[usize]) -> Vec<(usize, usize)> {
    let step = |a: Rgb, b: Rgb| (0..3).map(|c| (a[c] as i32 - b[c] as i32).abs()).sum::<i32>();
    let mut out = Vec::new();
    for &k in moving {
        let line = &next[k];
        for i in 1..line.len().saturating_sub(1) {
            if step(line[i], line[i - 1]).max(step(line[i], line[i + 1])) >= EDGE_STEP {
                out.push((k, i));
            }
        }
    }
    let every = out.len().div_ceil(MAX_EDGES).max(1);
    out.into_iter().step_by(every).collect()
}

/// The strips blurred a little along their length (1-2-1), so that reading between two pixels
/// comes closer to how the content looks moved by a fraction of a pixel.
fn softened(lines: &[Vec<Rgb>]) -> Vec<Vec<Rgb>> {
    lines
        .iter()
        .map(|l| {
            (0..l.len())
                .map(|i| {
                    let (a, b, c) = (l[i.saturating_sub(1)], l[i], l[(i + 1).min(l.len() - 1)]);
                    [0, 1, 2].map(|k| ((a[k] as u16 + 2 * b[k] as u16 + c[k] as u16 + 2) / 4) as u8)
                })
                .collect()
        })
        .collect()
}

/// Steps per pixel at which the color comparison tries shifts. Between two pixels, `prev` is read
/// as a weighted average of both.
const SUBSTEPS: i64 = 4;

/// `line` read at `i` + `q` / [`SUBSTEPS`], times [`SUBSTEPS`]; `None` outside of it.
fn read_between(line: &[Rgb], i: i64, q: i64) -> Option<[i64; 3]> {
    let (j, part) = (i + q.div_euclid(SUBSTEPS), q.rem_euclid(SUBSTEPS));
    let k = j + (part > 0) as i64;
    if j < 0 || k >= line.len() as i64 {
        return None;
    }
    let (a, b) = (line[j as usize], line[k as usize]);
    Some([0, 1, 2].map(|c| (SUBSTEPS - part) * a[c] as i64 + part * b[c] as i64))
}

/// How far the edge samples of `next` are from `prev` shifted by `q` / [`SUBSTEPS`] pixels.
struct ColorFit {
    /// Mean difference per channel.
    error: f64,
    /// Samples that exactly matched.
    exact: usize,
    compared: usize,
}

fn color_fit(prev: &[Vec<Rgb>], next: &[Vec<Rgb>], samples: &[(usize, usize)], q: i64) -> ColorFit {
    let (mut sum, mut exact, mut compared) = (0i64, 0, 0);
    for &(k, i) in samples {
        let Some(p) = read_between(&prev[k], i as i64, q) else { continue };
        let n = next[k][i];
        let diff: i64 = (0..3).map(|c| (SUBSTEPS * n[c] as i64 - p[c]).abs()).sum();
        sum += diff;
        exact += (diff == 0) as usize;
        compared += 1;
    }
    ColorFit { error: sum as f64 / ((SUBSTEPS * 3) as f64 * compared.max(1) as f64), exact, compared }
}

/// Median signed difference per channel between `next` and `prev` shifted by `q` / [`SUBSTEPS`]
/// pixels, over every pixel of the strips in `moving`: how much the whole shot is tinted (a hover
/// effect, a different picture) rather than only rescaled, which changes edges but leaves plain
/// areas as they were. The median ignores a few spots that differ (a floating button).
fn tint(prev: &[Vec<Rgb>], next: &[Vec<Rgb>], moving: &[usize], q: i64) -> [f64; 3] {
    let mut signed: [Vec<i16>; 3] = Default::default();
    for &k in moving {
        for (i, n) in next[k].iter().enumerate() {
            if let Some(p) = read_between(&prev[k], i as i64, q) {
                for c in 0..3 {
                    signed[c].push((SUBSTEPS * n[c] as i64 - p[c]) as i16);
                }
            }
        }
    }
    signed.map(|mut v| {
        let mid = v.len() / 2;
        if v.is_empty() { 0.0 } else { *v.select_nth_unstable(mid).1 as f64 / SUBSTEPS as f64 }
    })
}

/// Fraction of a step to add to the best of three evenly spaced fits so it lands where the
/// differences would be smallest (they grow about linearly on both sides of the true shift).
fn between_fits(before: f64, at: f64, after: f64) -> f64 {
    let rise = before.max(after) - at;
    if rise <= 0.0 { 0.0 } else { ((before - after) / (2.0 * rise)).clamp(-0.5, 0.5) }
}

/// The shift `d` found by [`estimate_shift`], to a fraction of a pixel: content shown at a display
/// scale other than 100% can move by part of a pixel, and those parts add up over the shots.
fn refine_shift(prev: &[Vec<Rgb>], next: &[Vec<Rgb>], d: i64) -> f64 {
    let (prev, next) = (&softened(prev), &softened(next));
    let moving: Vec<usize> = (0..prev.len()).filter(|&k| prev[k] != next[k]).collect();
    let samples = edge_samples(next, &moving);
    let at = color_fit(prev, next, &samples, SUBSTEPS * d);
    // Content that moved by whole pixels matches exactly at most of its edges.
    if samples.len() < MIN_EDGES || at.exact * 2 >= at.compared {
        return d as f64;
    }
    // Up to half a pixel to each side.
    let span = SUBSTEPS * d - SUBSTEPS / 2 - 1..=SUBSTEPS * d + SUBSTEPS / 2 + 1;
    let fits: Vec<(i64, f64)> = span.map(|q| (q, color_fit(prev, next, &samples, q).error)).collect();
    let best = (1..fits.len() - 1).min_by(|&a, &b| fits[a].1.total_cmp(&fits[b].1)).unwrap_or(fits.len() / 2);
    let fraction = between_fits(fits[best - 1].1, fits[best].1, fits[best + 1].1);
    (fits[best].0 as f64 + fraction) / SUBSTEPS as f64
}

/// Shift like [`estimate_shift`], to a fraction of a pixel, found by how little the colors differ
/// rather than by pixels matching: content shown at a display scale other than 100% and moved by
/// part of a pixel never matches exactly. Only edges are compared, at every quarter-pixel shift,
/// and the best one has to clearly beat any shift 3 or more pixels away.
///
/// All shifts are tried on a few of the edges, then the most promising places again on all of them.
fn color_shift(prev: &[Vec<Rgb>], next: &[Vec<Rgb>], allow_backward: bool) -> Option<f64> {
    let (prev, next) = (&softened(prev), &softened(next));
    let len = prev.first()?.len();
    let moving: Vec<usize> = (0..prev.len()).filter(|&k| prev[k] != next[k]).collect();
    if moving.is_empty() || len < 24 {
        return None;
    }
    let samples = edge_samples(next, &moving);
    if samples.len() < MIN_EDGES {
        return None;
    }
    let max_q = SUBSTEPS * (len as i64 - (len / 8).max(12) as i64);
    let few: Vec<(usize, usize)> = samples.iter().step_by(samples.len().div_ceil(SCAN_EDGES)).copied().collect();
    let (min_few, min_all) = ((few.len() / 16).max(MIN_EDGES / 4), (samples.len() / 16).max(MIN_EDGES / 2));
    // (shift in steps, mean difference over the few edges) at every shift of at least a pixel.
    let mut scan: Vec<(i64, f64)> = Vec::with_capacity(2 * max_q as usize);
    for magnitude in SUBSTEPS..=max_q {
        for q in [magnitude, -magnitude] {
            if q < 0 && !allow_backward {
                continue;
            }
            let fit = color_fit(prev, next, &few, q);
            if fit.compared >= min_few {
                scan.push((q, fit.error));
            }
        }
    }
    scan.sort_by(|a, b| a.1.total_cmp(&b.1));
    // The best few places at least 3 pixels apart, each with a step to either side.
    let mut places: Vec<i64> = Vec::new();
    for &(q, _) in &scan {
        if places.len() == 4 {
            break;
        }
        if places.iter().all(|p| (p - q).abs() >= 3 * SUBSTEPS) {
            places.push(q);
        }
    }
    let mut fits: Vec<(i64, f64)> = Vec::new();
    for q in places.iter().flat_map(|&p| p - 2..=p + 2) {
        let fit = color_fit(prev, next, &samples, q);
        if fit.compared >= min_all && q.abs() >= SUBSTEPS && (q > 0 || allow_backward) {
            fits.push((q, fit.error));
        }
    }
    let &(q, error) = fits.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let rival = fits.iter().filter(|f| (f.0 - q).abs() >= 3 * SUBSTEPS).map(|f| f.1).fold(f64::INFINITY, f64::min);
    let tinted = tint(prev, next, &moving, q);
    if error > MAX_COLOR_ERROR || error * AMBIGUITY > rival || tinted.iter().any(|t| t.abs() > MAX_TINT) {
        return None;
    }
    let error_at = |q: i64| fits.iter().find(|f| f.0 == q).map_or(error, |f| f.1);
    Some((q as f64 + between_fits(error_at(q - 1), error, error_at(q + 1))) / SUBSTEPS as f64)
}

/// Size of the squares [`floating_boxes`] works on.
const FLOAT_CELL: usize = 8;
type FloatRect = (usize, usize, usize, usize);

#[derive(Debug)]
struct FloatingBox {
    /// Bounds expanded by the step size, used to retain and later restore short-step edge pixels.
    tracked: FloatRect,
}

/// Bounds of the elements of `next` that stayed in place while the
/// content under them scrolled `shift` rows (a chat button, a "back to top" bubble), within the
/// rows `top..end` of the usable width.
///
/// A pixel gives one away when it is the same in both shots but isn't where the scrolled content
/// would put it: `shift` rows further on in `prev`, nor back in `next`. Squares with a few such
/// pixels are taken, then joined down a column across squares that didn't change at all (the plain
/// inside of a button). A box that covers more than half the height is a fixed part of the layout
/// (a sidebar), not a floating element.
fn floating_boxes(prev: &RgbaImage, next: &RgbaImage, top: usize, end: usize, shift: f64) -> Vec<FloatingBox> {
    // Rescaled content shows up between two pixels, give or take a little.
    const SLACK: i16 = 8;
    let w = next.width() as usize;
    let usable = usable_width(w);
    if end < top + 4 * FLOAT_CELL || usable < 4 * FLOAT_CELL || prev.dimensions() != next.dimensions() {
        return Vec::new();
    }
    let (cols, rows) = (usable.div_ceil(FLOAT_CELL), (end - top).div_ceil(FLOAT_CELL));
    let (mut hits, mut changed) = (vec![0u16; cols * rows], vec![false; cols * rows]);
    let (p, n) = (prev.as_raw().as_chunks::<4>().0, next.as_raw().as_chunks::<4>().0);
    let d = shift.max(0.0).floor() as usize;
    let between = |v: &[u8; 4], a: &[u8; 4], b: &[u8; 4]| {
        (0..3).all(|c| (a[c].min(b[c]) as i16 - SLACK..=a[c].max(b[c]) as i16 + SLACK).contains(&(v[c] as i16)))
    };
    for y in top..end {
        let row = y * w;
        let cells = (y - top) / FLOAT_CELL * cols;
        for x in (0..usable).step_by(2) {
            let (a, b) = (&p[row + x], &n[row + x]);
            let cell = cells + x / FLOAT_CELL;
            if a != b { changed[cell] = true; continue; }
            // Both ways where both can be checked: plain background that happens to match in
            // place would otherwise count next to a button, whose spot hides the content it is
            // compared with one way.
            // Ignore a matching pair only when its unchanged color also matches this pixel. If
            // the pair is a uniform page margin under an orange button, it remains evidence.
            let ahead = if y + d + 1 < end {
                let (p0, p1) = (&p[row + d * w + x], &p[row + (d + 1) * w + x]);
                let stationary = p0 == &n[row + d * w + x] && p1 == &n[row + (d + 1) * w + x];
                if stationary && between(b, p0, p1) { None } else { Some(!between(b, p0, p1)) }
            } else { None };
            let behind = if y > top + d {
                let (n0, n1) = (&n[row - d * w + x], &n[row - (d + 1) * w + x]);
                let stationary = n0 == &p[row - d * w + x] && n1 == &p[row - (d + 1) * w + x];
                if stationary && between(a, n0, n1) { None } else { Some(!between(a, n0, n1)) }
            } else { None };
            if (ahead.is_some() || behind.is_some()) && ahead != Some(false) && behind != Some(false) {
                hits[cell] += 1;
            }
        }
    }
    let mut floating: Vec<bool> = hits.iter().map(|&h| h >= 3).collect();
    for c in 0..cols {
        let mut last: Option<usize> = None;
        for r in 0..rows {
            if floating[r * cols + c] {
                if let Some(l) = last && (l + 1..r).all(|g| !changed[g * cols + c]) {
                    (l + 1..r).for_each(|g| floating[g * cols + c] = true);
                }
                last = Some(r);
            }
        }
    }
    let mut boxes = Vec::new();
    let mut seen = vec![false; cols * rows];
    for start in 0..cols * rows {
        if !floating[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut c0, mut r0, mut c1, mut r1) = (cols, rows, 0, 0);
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            let (c, r) = (i % cols, i / cols);
            (c0, r0, c1, r1) = (c0.min(c), r0.min(r), c1.max(c), r1.max(r));
            for nr in r.saturating_sub(1)..(r + 2).min(rows) {
                for nc in c.saturating_sub(1)..(c + 2).min(cols) {
                    let j = nr * cols + nc;
                    if floating[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if (r1 - r0 + 1) * 2 > rows {
            continue;
        }
        // A short step can hide detections inside the overlay. Track beyond detected cells by the
        // step size so exposed pixels are restored on later shots.
        let right = (c1 + 2) * FLOAT_CELL;
        let x0 = c0.saturating_sub(1) * FLOAT_CELL;
        let x1 = if right >= usable { w } else { right };
        let reach = 2 + d.div_ceil(FLOAT_CELL);
        boxes.push(FloatingBox {
            tracked: (
                x0,
                top + r0.saturating_sub(reach) * FLOAT_CELL,
                x1,
                (top + (r1 + reach + 1) * FLOAT_CELL).min(end),
            ),
        });
    }
    boxes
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
    /// Fraction of a row the content moved beyond the whole rows used so far (see
    /// [`refine_shift`]), carried to the next shot so it doesn't build up.
    carry: f64,
    /// Parts of rows of the image, (left, right) by row, that show a floating element (see
    /// [`floating_boxes`]) and get the content painted over them once a later shot shows it.
    covered: BTreeMap<usize, Vec<(usize, usize)>>,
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
            carry: 0.0,
            covered: BTreeMap::new(),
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

    /// Whether `next` shows content from before the last added shot: the last shot fits it as a
    /// step forward.
    fn behind(&self, next: &RgbaImage) -> bool {
        if next.dimensions() != self.last.dimensions() {
            return false;
        }
        let sigs = row_signatures(next);
        match find_motion(&sigs, &self.last_sigs) {
            Motion::Moved { .. } => true,
            Motion::None => false,
            Motion::Lost => {
                let h = self.frame_height as usize;
                let (top, bottom) = fixed_edges(next, &sigs, &self.last, &self.last_sigs);
                let (earlier, last) = (sample_lines(next, true, top, h - bottom), sample_lines(&self.last, true, top, h - bottom));
                estimate_shift(&earlier, &last, false).is_some() || color_shift(&earlier, &last, false).is_some()
            }
        }
    }

    pub fn push(&mut self, next: &RgbaImage) -> Push {
        self.push_with(next, true)
    }

    /// Like [`Stitcher::push`], but only whole rows place the shot unless `vote` allows pixel voting
    /// and the color comparison (not trusted after a large step, see [`Stepper::may_vote`]).
    fn push_with(&mut self, next: &RgbaImage, vote: bool) -> Push {
        if next.width() != self.width || next.height() != self.frame_height {
            return Push::Lost;
        }
        let sigs = row_signatures(next);
        let mut exact = true;
        let mut carry = self.carry;
        // How far the content moved, to a fraction of a row.
        let shift;
        let (top, bottom, offset) = match find_motion(&self.last_sigs, &sigs) {
            Motion::None => return Push::NoMovement,
            Motion::Moved { top, bottom, offset } => {
                shift = offset as f64;
                (top, bottom, offset)
            }
            Motion::Lost => {
                if !vote {
                    return Push::Lost;
                }
                exact = false;
                // The fixed edges (identical rows at the top and bottom) are left out of the vote.
                let h = self.frame_height as usize;
                let (top, bottom) = fixed_edges(&self.last, &self.last_sigs, next, &sigs);
                let (prev, cur) = (
                    sample_lines(&self.last, true, top, h - bottom),
                    sample_lines(next, true, top, h - bottom),
                );
                // When no pixels match closely enough (content shown rescaled), the colors decide.
                shift = match estimate_shift(&prev, &cur, false) {
                    Some(d) => refine_shift(&prev, &cur, d),
                    None => match color_shift(&prev, &cur, false) {
                        Some(shift) => shift,
                        None => return Push::Lost,
                    },
                };
                // The image grows by whole rows; the fraction left is carried to the next shot.
                let rows = (shift + carry).round().clamp(0.0, (h - top - bottom) as f64);
                carry += shift - rows;
                (top, bottom, rows as usize)
            }
        };
        let stride = self.width as usize * 4;
        let h = self.frame_height as usize;
        let before = self.rows.len() / stride;
        // Removes the fixed footer from the previous shot and adds the new content plus the current
        // footer.
        self.rows.truncate(self.rows.len() - bottom * stride);
        let from = (h - bottom - offset) * stride;
        self.rows.extend_from_slice(&next.as_raw()[from..]);
        if offset > 0 {
            self.clear_floating(next, top, h - bottom, shift, before - h, self.rows.len() / stride - h);
        }
        self.last_sigs = sigs;
        self.last = next.clone();
        self.scrolling = (h - top - bottom) as u32;
        self.exact = exact;
        self.carry = carry;
        Push::Added
    }

    /// Elements that stay in place on the screen while the content scrolls under them would be
    /// repeated down the image, once per shot. Marks where the last shot and `next` (placed at the
    /// image rows `last_at` and `next_at`, the content having moved `shift` rows) showed them,
    /// paints over the marked spots that `next` shows uncovered, and forgets the ones above it,
    /// which no later shot can show.
    fn clear_floating(&mut self, next: &RgbaImage, top: usize, end: usize, shift: f64, last_at: usize, next_at: usize) {
        let boxes = floating_boxes(&self.last, next, top, end, shift);
        if boxes.is_empty() && self.covered.is_empty() {
            return;
        }
        let mark = |covered: &mut BTreeMap<usize, Vec<(usize, usize)>>, at: usize| {
            for b in &boxes {
                let (x0, y0, x1, y1) = b.tracked;
                for y in y0..y1 {
                    let spans = covered.entry(at + y).or_default();
                    if !spans.contains(&(x0, x1)) {
                        spans.push((x0, x1));
                    }
                }
            }
        };
        mark(&mut self.covered, last_at);
        let (w, raw) = (self.width as usize, next.as_raw());
        let shown: Vec<usize> = self.covered.range(next_at + top..next_at + end).map(|(&r, _)| r).collect();
        for r in shown {
            let y = r - next_at;
            for (x0, x1) in self.covered.remove(&r).unwrap_or_default() {
                for x in x0..x1 {
                    let screen = (y * w + x) * 4;
                    let min = raw[screen..screen + 3].iter().copied().min().unwrap_or(0);
                    let max = raw[screen..screen + 3].iter().copied().max().unwrap_or(0);
                    // Only rows previously marked as a floating box reach this loop. An unchanged
                    // colored pixel remains covered even when this short step hid every fresh hit.
                    let still_covered = max - min > 20 && self.last.as_raw()[screen..screen + 4] == raw[screen..screen + 4];
                    if !still_covered {
                        let (to, from) = ((r * w + x) * 4, (y * w + x) * 4);
                        self.rows[to..to + 4].copy_from_slice(&raw[from..from + 4]);
                    }
                }
            }
        }
        self.covered = self.covered.split_off(&(next_at + top));
        mark(&mut self.covered, next_at);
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

/// A settled shot, turned so that `axis` runs top to bottom: takes shots until two in a row show
/// the content at rest (end of the scroll animation; see [`at_rest`]). Gives up after a while and
/// keeps the last one.
fn grab_along<T: ScrollTarget>(target: &mut T, axis: Axis) -> Result<RgbaImage, String> {
    let turned = |img: RgbaImage| if axis == Axis::Horizontal { transpose(&img) } else { img };
    let mut last = turned(target.grab()?);
    let mut last_sigs = cell_signatures(&last);
    for _ in 0..12 {
        target.wait(70);
        let now = turned(target.grab()?);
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
    let mut before = rest_signatures(&target.grab()?, axis);
    for _ in 0..60 {
        if target.escape() {
            return Ok(false);
        }
        turn_wheel(target, axis, 10, false);
        target.wait(140);
        let after = rest_signatures(&target.grab()?, axis);
        if at_rest(&before, &after) {
            break;
        }
        before = after;
    }
    grab_along(target, axis)?;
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

    /// Whether a step of `notches` may be placed by pixel voting and the color comparison (see
    /// [`Stitcher::push_with`]): not above the starting size, where the shots may not overlap.
    /// Below it, a shot that overlaps nothing is told apart by the content having to fit clearly
    /// better at one shift than at any other ([`AMBIGUITY`]).
    fn may_vote(&self, notches: i32) -> bool {
        notches <= self.start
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
fn push_settled(stitcher: &mut Stitcher, next: &RgbaImage, vote: bool) -> Push {
    match stitcher.push_with(next, vote) {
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
        let vote = stepper.may_vote(notches);
        let mut shot = grab_along(target, axis)?;
        let mut outcome = push_settled(&mut stitcher, &shot, vote);
        // A shot can be spoiled for a moment (a popup, a hover effect, content still loading):
        // look again before blaming the step.
        let retries = if notches > 1 { 1 } else { 2 };
        for attempt in 1..=retries {
            if outcome != Push::Lost || target.escape() {
                break;
            }
            target.wait(150 * attempt);
            shot = grab_along(target, axis)?;
            outcome = push_settled(&mut stitcher, &shot, vote);
        }
        if target.escape() {
            reason = t!("interrompida com Esc", "stopped with Esc").to_owned();
            stopped_by_esc = true;
            break;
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
            Push::Lost if stitcher.behind(&shot) => {
                // A step back went further than the step forward had gone (it was cut short at
                // the end of the page): the next steps forward find the last shot again.
            }
            Push::Lost if notches > 1 => {
                // Step too large: go back and try again with smaller steps. Going back may land
                // before the last shot; see the case above.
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
        let before = cell_signatures(&grab_along(target, Axis::Horizontal)?);
        turn_wheel(target, Axis::Horizontal, h_notches, true);
        target.wait(150);
        if at_rest(&before, &cell_signatures(&grab_along(target, Axis::Horizontal)?)) {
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
        let columns = (sample_lines(&self.last, true, 0, h), sample_lines(next, true, 0, h));
        if let Some(dy) = estimate_shift(&columns.0, &columns.1, true) {
            return Some((0, dy));
        }
        let rows = (sample_lines(&self.last, false, 0, w), sample_lines(next, false, 0, w));
        if let Some(dx) = estimate_shift(&rows.0, &rows.1, true) {
            return Some((dx, 0));
        }
        // Content shown rescaled (display scale other than 100%): by color difference.
        if let Some(dy) = color_shift(&columns.0, &columns.1, true) {
            return Some((0, dy.round() as i64));
        }
        color_shift(&rows.0, &rows.1, true).map(|dx| (dx.round() as i64, 0))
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

    /// `h` rows of text shown at `scale` from the screen row `pos` (fractions allowed), `w` wide.
    fn scaled_text(pos: f64, w: u32, h: u32, scale: f64) -> RgbaImage {
        let mut sim = SimPage::new(1_000_000, 1);
        (sim.text, sim.scale) = (true, scale);
        RgbaImage::from_fn(w, h, |x, y| image::Rgba(sim.scaled_px(x, pos + y as f64)))
    }

    #[test]
    fn color_shift_measures_rescaled_content_to_a_fraction_of_a_pixel() {
        let lines = |pos: f64, scale: f64| sample_lines(&scaled_text(pos, W, 300, scale), true, 0, 300);
        for (scale, from, to) in [(1.25, 0.0, 41.25), (1.5, 10.5, 84.75), (1.25, 100.0, 37.5)] {
            let shift = color_shift(&lines(from, scale), &lines(to, scale), true);
            assert!(shift.is_some_and(|s| (s - (to - from)).abs() <= 0.15), "{scale}: {shift:?} for {}", to - from);
            assert!(estimate_shift(&lines(from, scale), &lines(to, scale), true).is_none_or(|d| (d as f64 - (to - from)).abs() < 1.0));
        }
        let mut tinted = scaled_text(41.25, W, 300, 1.25);
        for p in tinted.pixels_mut() {
            p.0[0] = p.0[0].saturating_sub(40);
        }
        assert_eq!(color_shift(&lines(0.0, 1.25), &sample_lines(&tinted, true, 0, 300), true), None, "tinted");
        assert_eq!(color_shift(&lines(0.0, 1.25), &lines(700.0, 1.25), true), None, "no overlap, only lookalike lines");
    }

    #[test]
    fn panorama_follows_rescaled_content() {
        let mut p = Panorama::new(&scaled_text(0.0, W, 300, 1.25));
        for pos in [41.25, 82.5, 61.875] {
            assert_eq!(p.push(&scaled_text(pos, W, 300, 1.25)), Push::Added, "{pos}");
        }
        assert!(p.size().1.abs_diff(382) <= 2, "{:?}", p.size());
    }

    /// Cost per shot of the color comparison and of the search for floating elements on large
    /// areas: `cargo test bench_tolerant -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bench_tolerant() {
        let time = |label: &str, runs: u32, mut f: Box<dyn FnMut() + '_>| {
            let t = std::time::Instant::now();
            for _ in 0..runs {
                f();
            }
            println!("{label}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / runs as f64);
        };
        let (a, b) = (scaled_text(0.0, 1400, 1000, 1.25), scaled_text(412.5, 1400, 1000, 1.25));
        time("1400 x 1000 at 125%, shot placed by color", 5, Box::new(|| {
            let mut s = Stitcher::new(&a);
            assert_eq!(s.push(&b), Push::Added);
        }));
        let (la, lb) = (sample_lines(&a, true, 0, 1000), sample_lines(&b, true, 0, 1000));
        time("  of which the color comparison", 5, Box::new(|| assert!(color_shift(&la, &lb, false).is_some())));
        let unrelated = scaled_text(90_000.0, 1400, 1000, 1.25);
        time("1400 x 1000 at 125%, unrelated shot (worst case)", 5, Box::new(|| {
            assert_eq!(Stitcher::new(&a).push(&unrelated), Push::Lost);
        }));
        let text = |y0: u32| RgbaImage::from_fn(2560, 1440, |x, y| image::Rgba(text_pixel(x, y0 + y)));
        let (c, d) = (text(0), text(1000));
        time("floating elements, 2560 x 1440 of text", 5, Box::new(|| {
            floating_boxes(&c, &d, 0, 1440, 1000.0);
        }));
        let noise = |y0: u32| {
            RgbaImage::from_fn(2560, 1440, |x, y| {
                let v = x.wrapping_mul(2654435761).wrapping_add((y0 + y).wrapping_mul(40503)) >> 5;
                image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
            })
        };
        let (e, f) = (noise(0), noise(1000));
        time("floating elements, 2560 x 1440 of pictures", 5, Box::new(|| {
            floating_boxes(&e, &f, 0, 1440, 1000.0);
        }));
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
        /// Display scale: the page is drawn this much larger, each screen pixel the average of the
        /// page under it, and a notch scrolls `per_notch` page pixels, so the content usually moves
        /// by a fraction of a screen pixel as well.
        scale: f64,
        /// A floating button, 80 x 80 px with its corner at this point of the area, that stays put
        /// while the page scrolls under it.
        bubble: Option<(u32, u32)>,
        /// The page runs left to right: shots come out turned and the wheel turns sideways.
        horizontal: bool,
        /// For this long after the end of the page is first shown, every shot comes out garbled.
        garbled_at_end: u64,
        /// Esc goes down as soon as a garbled shot is taken.
        escape_on_garbled: bool,
        garbled_seen: bool,
        /// Wheel turns made while Esc was down.
        turns_after_escape: usize,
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
                scale: 1.0,
                bubble: None,
                horizontal: false,
                garbled_at_end: 0,
                escape_on_garbled: false,
                garbled_seen: false,
                turns_after_escape: 0,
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
            self.length() as f64 * self.scale - (self.view_h - self.header) as f64
        }

        /// Scroll position in screen pixels: whole ones at scale 1, any fraction otherwise.
        fn pos_f(&self) -> f64 {
            let t = ((self.clock - self.since) as f64 / self.anim_ms as f64).min(1.0);
            let pos = self.from + (self.to - self.from) * t;
            if self.scale == 1.0 { pos.round() } else { pos }
        }

        fn pos(&self) -> u32 {
            self.pos_f().round() as u32
        }

        /// The page as shown at `scale`: screen pixel (x, `screen_y`) averages the page pixels it
        /// covers. Page pixels come in 2 x 2 squares so the strokes stay visible once averaged.
        fn scaled_px(&self, x: u32, screen_y: f64) -> [u8; 4] {
            let s = self.scale;
            let spans = |from: f64, to: f64| {
                let (a, b) = (from / s, to / s);
                (a.floor() as u32..b.ceil() as u32).map(move |i| (i, (b.min(i as f64 + 1.0) - a.max(i as f64)).max(0.0)))
            };
            let (mut sum, mut total) = ([0.0f64; 3], 0.0);
            for (v, wv) in spans(screen_y, screen_y + 1.0) {
                for (u, wu) in spans(x as f64, x as f64 + 1.0) {
                    let p = self.page_px(u & !1, v & !1);
                    for c in 0..3 {
                        sum[c] += p[c] as f64 * wu * wv;
                    }
                    total += wu * wv;
                }
            }
            let c = |i: usize| (sum[i] / total).round() as u8;
            [c(0), c(1), c(2), 255]
        }

        fn is_animated(&self, x: u32, page_y: u32) -> bool {
            self.animated.as_ref().is_some_and(|(period, rows, cols)| rows.contains(&(page_y % period)) && cols.contains(&x))
        }

        fn page_px(&self, x: u32, page_y: u32) -> [u8; 4] {
            if self.text { text_pixel(x, page_y) } else { page_pixel(x, page_y) }
        }

        /// What the stitched capture should look like: the header once, then the whole page.
        fn expected_pixel(&self, x: u32, y: u32) -> [u8; 4] {
            if y < self.header {
                [10, (x * 3) as u8, (y * 7) as u8, 255]
            } else if self.scale != 1.0 {
                self.scaled_px(x, (y - self.header) as f64)
            } else {
                self.page_px(x, y - self.header)
            }
        }
    }

    impl ScrollTarget for SimPage {
        fn wheel(&mut self, axis: Axis, notches: i32, forward: bool) {
            let along = if self.horizontal { Axis::Horizontal } else { Axis::Vertical };
            assert_eq!(axis, along, "the simulated page only scrolls one way");
            if self.escape() {
                self.turns_after_escape += 1;
            }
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
            let now = self.pos_f();
            let per_notch = match self.faster {
                Some((from, per)) if now >= from as f64 * self.scale => per,
                _ => self.per_notch,
            };
            let delta = notches as f64 * per_notch as f64 * self.scale;
            self.to = if forward { (self.to + delta).min(self.max_scroll()) } else { (self.to - delta).max(0.0) };
            (self.from, self.since) = (now, self.clock);
        }

        fn grab(&mut self) -> Result<RgbaImage, String> {
            self.clock += SHOT_MS;
            let shot = self.shots;
            self.shots += 1;
            let (pos, pos_f) = (self.pos(), self.pos_f());
            if pos_f >= self.max_scroll() && self.end_seen_at.is_none() {
                self.end_seen_at = Some(self.clock);
            }
            let at_end = self.end_seen_at.is_some_and(|t| self.clock < t + self.garbled_at_end);
            let shot_img = if self.garbled.contains(&self.clock) || at_end {
                self.garbled_seen = true;
                RgbaImage::from_fn(W, self.view_h, |x, y| image::Rgba(page_pixel(x ^ 0x55, y + 900_000)))
            } else {
                self.render(shot, pos, pos_f)
            };
            Ok(if self.horizontal { transpose(&shot_img) } else { shot_img })
        }

        fn wait(&mut self, ms: u64) {
            self.clock += ms;
        }

        fn escape(&mut self) -> bool {
            self.escape_at.is_some_and(|n| self.shots >= n) || (self.escape_on_garbled && self.garbled_seen)
        }
    }

    impl SimPage {
        /// The area as it shows the page at `pos` (`pos_f` with fractions), top to bottom.
        fn render(&self, shot: usize, pos: u32, pos_f: f64) -> RgbaImage {
            RgbaImage::from_fn(W, self.view_h, |x, y| {
                if x >= W - 10 {
                    let thumb = y.abs_diff(pos / 40) < 20;
                    return image::Rgba(if thumb { [90, 90, 90, 255] } else { [230, 230, 230, 255] });
                }
                if let Some((bx, by)) = self.bubble
                    && (bx..bx + 80).contains(&x)
                    && (by..by + 80).contains(&y)
                {
                    return image::Rgba(bubble_pixel(x - bx, y - by));
                }
                if y < self.header {
                    return image::Rgba(self.expected_pixel(x, y));
                }
                if x < self.sidebar {
                    return image::Rgba([(x * 5) as u8, (y * 3) as u8, 77, 255]);
                }
                if self.scale != 1.0 {
                    return image::Rgba(self.scaled_px(x, pos_f + (y - self.header) as f64));
                }
                let page_y = pos + y - self.header;
                if self.is_animated(x, page_y) {
                    image::Rgba(page_pixel(x + 7 * shot as u32, page_y + 50_000 + 13 * shot as u32))
                } else {
                    image::Rgba(self.page_px(x, page_y))
                }
            })
        }
    }

    /// Runs the automatic capture on `sim` (turned back to top to bottom if it runs sideways), prints what it cost and returns the image and
    /// the reason it stopped.
    fn capture_sim(label: &str, sim: &mut SimPage) -> (RgbaImage, String) {
        let (img, reason) = if sim.horizontal {
            run_on(sim, Direction::Horizontal).map(|(img, reason)| (transpose(&img), reason)).unwrap()
        } else {
            run_on(sim, Direction::Vertical).unwrap()
        };
        println!(
            "{label}: {} shots, {} wheel turns, {:.1} s simulated, {} px of {} -> {reason}",
            sim.shots,
            sim.forward_turns,
            sim.clock as f64 / 1000.0,
            img.height(),
            (sim.header as f64 + sim.length() as f64 * sim.scale).round()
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

    /// The floating button of [`SimPage::bubble`]: blue with three white bars.
    fn bubble_pixel(x: u32, y: u32) -> [u8; 4] {
        let bar = [30..34, 38..42, 46..50].iter().any(|r| r.contains(&y)) && (20..60).contains(&x);
        if bar { [255, 255, 255, 255] } else { [40, 120, 240, 255] }
    }

    fn floating_button_pixel(button: u32, x: u32, y: u32, gradient: bool) -> [u8; 4] {
        if gradient && (x < 2 || y < 2 || x + 2 >= button || y + 2 >= button) {
            [25, 45, 85, 255]
        } else if gradient {
            [180 + (x * 40 / button) as u8, 70 + (y * 100 / button) as u8, 25, 255]
        } else {
            [235, 110, 20, 255]
        }
    }

    fn floating_regression_frame(
        scroll: u32, button: u32, x0: u32, y0: u32, text: bool, white_margin: bool, gradient: bool,
    ) -> RgbaImage {
        const WIDTH: u32 = 520;
        const HEIGHT: u32 = 480;
        RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
            if (x0..x0 + button).contains(&x) && (y0..y0 + button).contains(&y) {
                let (bx, by) = (x - x0, y - y0);
                image::Rgba(floating_button_pixel(button, bx, by, gradient))
            } else if white_margin && x >= 420 {
                image::Rgba([255, 255, 255, 255])
            } else {
                image::Rgba(if text { text_pixel(x, scroll + y) } else { page_pixel(x, scroll + y) })
            }
        })
    }

    #[test]
    fn floating_boxes_cover_uniform_margins_and_short_step_edges() {
        let cases = [
            (64, 20, 440, 400, true, true, false), (64, 42, 440, 400, true, true, false),
            (64, 42, 440, 400, true, false, false),
            (64, 42, 440, 400, true, false, true),
            (64, 100, 440, 400, true, true, false), (80, 42, 424, 16, false, false, false),
            (64, 20, 440, 0, false, false, false), (80, 20, 424, 400, false, false, true),
        ];
        for (size, shift, x0, y0, text, white_margin, gradient) in cases {
            let prev = floating_regression_frame(0, size, x0, y0, text, white_margin, gradient);
            let next = floating_regression_frame(shift, size, x0, y0, text, white_margin, gradient);
            let boxes = floating_boxes(&prev, &next, 0, 480, shift as f64);
            assert!(boxes.iter().any(|b| {
                let (left, top, right, bottom) = b.tracked;
                left <= x0 as usize && right >= (x0 + size) as usize
                    && top <= y0 as usize && bottom >= (y0 + size) as usize
            }),
                "size={size}, shift={shift}, pos=({x0},{y0}), white_margin={white_margin}, gradient={gradient}: {boxes:?}");
        }
    }

    #[test]
    fn floating_button_short_steps_do_not_stamp_or_change_page_pixels() {
        const PAGE_HEIGHT: u32 = 3_600;
        const VIEW_HEIGHT: u32 = 480;
        let cases = [
            (64, 42, 440, 400, false, false, false), (64, 20, 440, 400, false, false, false), (64, 100, 440, 400, false, false, false),
            (64, 42, 440, 400, true, false, false), (64, 20, 440, 400, true, false, false), (64, 100, 440, 400, true, false, false),
            (80, 42, 424, 384, false, false, false), (80, 20, 424, 384, false, false, false), (80, 100, 424, 384, false, false, false),
            (80, 42, 424, 384, true, false, false), (80, 20, 424, 384, true, false, false), (80, 100, 424, 384, true, false, false),
            (64, 42, 440, 400, true, false, true),
            (64, 20, 440, 400, true, true, false), (64, 42, 440, 400, true, true, false), (64, 100, 440, 400, true, true, false),
            (64, 20, 440, 0, true, false, false), (64, 20, 440, 0, false, false, false),
            (80, 20, 424, 400, true, false, false), (80, 20, 424, 400, false, false, true),
            (80, 42, 424, 16, false, false, false),
        ];
        for (button, step, x0, y0, text, white_margin, gradient) in cases {
            let first = floating_regression_frame(0, button, x0, y0, text, white_margin, gradient);
            let mut stitcher = Stitcher::new(&first);
            let (mut pos, end) = (0, PAGE_HEIGHT - VIEW_HEIGHT);
            while pos < end {
                pos = (pos + step).min(end);
                let frame = floating_regression_frame(pos, button, x0, y0, text, white_margin, gradient);
                assert_eq!(stitcher.push(&frame), Push::Added, "button={button}, step={step}, pos=({x0},{y0}), text={text}, margin={white_margin}, gradient={gradient}, at={pos}");
            }
            let image = stitcher.finish();
            assert_eq!(image.height(), PAGE_HEIGHT, "button={button}, step={step}, pos=({x0},{y0}), text={text}, margin={white_margin}, gradient={gradient}");
            let final_y = PAGE_HEIGHT - VIEW_HEIGHT + y0;
            let mut mismatches = 0usize;
            let mut button_pixels = 0usize;
            for y in 0..PAGE_HEIGHT {
                for x in 0..520 {
                    let in_initial_overlay = (x0..x0 + button).contains(&x) && (y0..y0 + button).contains(&y);
                    let visible_before_overlay = (1..=y / step).any(|n| y - n * step < y0);
                    // A row first hidden by the starting overlay can only be checked if a later
                    // sampled position exposes it above the overlay before it scrolls offscreen.
                    let under_start_overlay = in_initial_overlay && !visible_before_overlay;
                    let in_button = (x0..x0 + button).contains(&x) && (final_y..final_y + button).contains(&y);
                    button_pixels += (!under_start_overlay && image.get_pixel(x, y).0 == [235, 110, 20, 255]) as usize;
                    if under_start_overlay || in_button { continue; }
                    let expected = if white_margin && x >= 420 {
                        [255, 255, 255, 255]
                    } else if text {
                        text_pixel(x, y)
                    } else {
                        page_pixel(x, y)
                    };
                    let actual = image.get_pixel(x, y).0;
                    mismatches += (actual != expected) as usize;
                }
            }
            assert_eq!(mismatches, 0, "button={button}, step={step}, pos=({x0},{y0}), text={text}, margin={white_margin}, gradient={gradient}");
            if !gradient {
                assert!(button_pixels <= (button * button) as usize,
                    "button={button}, step={step}, pos=({x0},{y0}), text={text}, margin={white_margin}: {button_pixels} orange pixels");
            }
        }
    }

    /// How well a capture of [`SimPage::scale`] fits the page, band by band of 30 rows. Each band
    /// is compared with the page drawn at whole pixels and moved by the quarter pixel that fits it
    /// best (the shots are taken at fractions of a pixel). Returns the mean difference per color
    /// channel without moving and after it, the largest move (how far the content drifted) and the
    /// largest difference between the moves of neighboring bands (a seam placed off).
    fn fit_to_page(img: &RgbaImage, sim: &SimPage) -> (f64, f64, f64, f64) {
        let rows = img.height().min(sim.header + (sim.length() as f64 * sim.scale) as u32) as usize;
        let xs: Vec<u32> = (sim.sidebar..W - 10).step_by(2).collect();
        // The page drawn every quarter of a row, from 3 rows above the top on.
        let page: Vec<Vec<[u8; 4]>> = (0..4 * rows + 24)
            .map(|t| xs.iter().map(|&x| sim.scaled_px(x, (t as f64 / 4.0 - 3.0).max(0.0))).collect())
            .collect();
        let error = |y0: usize, quarters: i64| {
            let (end, mut sum) = ((y0 + 30).min(rows), 0u64);
            for y in y0..end {
                let expected = &page[(4 * y as i64 + 12 + quarters) as usize];
                for (i, &x) in xs.iter().enumerate() {
                    let (a, b) = (img.get_pixel(x, y as u32).0, expected[i]);
                    sum += (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>();
                }
            }
            sum as f64 / ((end - y0) as f64 * xs.len() as f64 * 3.0)
        };
        let (mut raw, mut fitted, mut moves) = (0.0, 0.0, Vec::new());
        for y0 in (0..rows).step_by(30) {
            raw += error(y0, 0);
            let (best, shift) = (-12..=12)
                .map(|q| (error(y0, q), q as f64 / 4.0))
                .fold((f64::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a });
            fitted += best;
            moves.push(shift);
        }
        let n = moves.len() as f64;
        let drift = moves.iter().fold(0.0f64, |m, s| m.max(s.abs()));
        let seam = moves.windows(2).fold(0.0f64, |m, w| m.max((w[1] - w[0]).abs()));
        (raw / n, fitted / n, drift, seam)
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
    fn sim_display_scale_with_fractional_scroll() {
        // 125% and 150%: a notch moves 41.25 or 49.5 screen pixels, and the shots come out
        // averaged at different fractions of a pixel, so rows never match bit for bit.
        for scale in [1.25, 1.5] {
            let mut sim = SimPage::new(4_000, 33);
            sim.text = true;
            sim.scale = scale;
            let (img, reason) = capture_sim(&format!("text at {scale}x"), &mut sim);
            let expected = sim.header as f64 + sim.length() as f64 * scale;
            let (raw, fitted, drift, seam) = fit_to_page(&img, &sim);
            println!("  {} px for {expected}; mean error per channel {raw:.2} as is, {fitted:.2} aligned", img.height());
            println!("  (each band moved by the quarter pixel that fits best); drift up to {drift} px, seams off by up to {seam} px");
            assert_eq!(reason, end_of_scroll(), "{scale}");
            assert!((img.height() as f64 - expected).abs() <= 2.0, "{scale}: height {}", img.height());
            assert!(fitted <= 3.0 && drift <= 2.0 && seam <= 0.75, "{scale}: {fitted:.2}, drift {drift}, seam {seam}");
        }
    }

    #[test]
    fn sim_floating_button_appears_at_most_once() {
        for (text, per_notch) in [(false, 100), (true, 60)] {
            let mut sim = SimPage::new(8_000, per_notch);
            sim.text = text;
            sim.bubble = Some((100, 480));
            let (img, reason) = capture_sim(&format!("floating button, text {text}"), &mut sim);
            let last = img.height().saturating_sub(sim.view_h);
            let (mut wrong, mut copies, mut inside) = (0, 0, false);
            for y in 0..img.height() {
                let blue = img.get_pixel(105, y).0 == bubble_pixel(5, 0);
                copies += (blue && !inside) as u32;
                inside = blue;
                for x in 0..W - 10 {
                    let last_button = (100..180).contains(&x) && (last + 480..last + 560).contains(&y);
                    wrong += (!last_button && img.get_pixel(x, y).0 != sim.expected_pixel(x, y)) as u32;
                }
            }
            println!("  button shown {copies} times; {wrong} pixels differ from the page elsewhere");
            assert_eq!(reason, end_of_scroll());
            assert_eq!(img.height(), sim.header + sim.length(), "height");
            assert!(copies <= 1 && wrong == 0, "{copies} copies, {wrong} pixels wrong");
        }
    }

    #[test]
    fn sim_text_whose_first_step_overshoots() {
        // 3 notches of 250 px skip past the 600 px area before any step was measured: that shot
        // must not be placed on a lookalike line.
        let mut sim = SimPage::new(12_000, 250);
        sim.text = true;
        let (img, reason) = capture_sim("text, 250 px/notch from the start", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_text_that_overshoots_every_notch_stops_instead_of_guessing() {
        // Each notch moves 650 px in a 600 px area: no two shots overlap, and only a lookalike
        // line could "fit" them.
        let mut sim = SimPage::new(12_000, 650);
        sim.text = true;
        let (img, reason) = capture_sim("text, 650 px/notch", &mut sim);
        assert_eq!(
            reason,
            t!(
                "parou: o conteúdo mudou de um jeito que não deu para costurar",
                "stopped: the content changed in a way that could not be stitched"
            )
        );
        assert_eq!(img.height(), sim.view_h, "nothing placed");
    }

    #[test]
    fn sim_short_last_step_at_the_end_of_the_page() {
        // Shots placed by pixel voting or by color keep 3-notch steps; on these pages the last step
        // moves less than half of one.
        let cases: [(&str, u32, u32, f64); 4] = [
            ("sidebar, 7 900 px", 7_900, 60, 1.0),
            ("sidebar, 7 850 px", 7_850, 60, 1.0),
            ("animated, 19 900 px", 19_900, 0, 1.0),
            ("text at 1.25x, 3 990 px", 3_990, 0, 1.25),
        ];
        for (label, page_h, sidebar, scale) in cases {
            let mut sim = SimPage::new(page_h, if scale == 1.0 { 100 } else { 33 });
            sim.sidebar = sidebar;
            if label.starts_with("animated") {
                sim.animated = Some((600, 250..350, 70..130));
            }
            if scale != 1.0 {
                (sim.text, sim.scale) = (true, scale);
            }
            let (img, reason) = capture_sim(label, &mut sim);
            assert_eq!(reason, end_of_scroll(), "{label}");
            if scale == 1.0 {
                assert_whole_page(&img, &sim);
            } else {
                let expected = sim.length() as f64 * scale;
                let (_, fitted, drift, _) = fit_to_page(&img, &sim);
                assert!((img.height() as f64 - expected).abs() <= 2.0 && fitted <= 3.0 && drift <= 2.0, "{label}");
            }
        }
    }

    #[test]
    fn sim_step_back_past_the_last_shot_is_caught_up() {
        // The shots are garbled for a moment right when the end of the page shows up: the step is
        // taken back, further than it went, and the capture has to find its place again.
        for (page_h, sidebar) in [(20_000, 0), (7_900, 60)] {
            let mut sim = SimPage::new(page_h, 100);
            (sim.sidebar, sim.garbled_at_end) = (sidebar, 400);
            let (img, reason) = capture_sim(&format!("garbled at the end, {page_h} px, sidebar {sidebar}"), &mut sim);
            assert_eq!(reason, end_of_scroll());
            assert_whole_page(&img, &sim);
        }
    }

    #[test]
    fn sim_horizontal_capture_beside_a_large_fixed_part() {
        // Sideways, with 3/4 of the area standing still: the content still moving must not be
        // taken for the end of the scroll, neither going back to the start nor stitching.
        let mut sim = SimPage::new(6_000, 100).scrolled_to(3_000);
        (sim.horizontal, sim.header) = (true, 450);
        let (img, reason) = capture_sim("sideways, 450 of 600 px fixed", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_dense_fixed_sidebar_does_not_look_still() {
        // A detailed fixed sidebar over 85% of the width: scrolling in the rest still counts.
        let mut sim = SimPage::new(8_000, 100).scrolled_to(3_000);
        sim.sidebar = 150;
        let (img, reason) = capture_sim("150 px fixed sidebar", &mut sim);
        assert_eq!(reason, end_of_scroll());
        assert_whole_page(&img, &sim);
    }

    #[test]
    fn sim_escape_while_retrying_a_lost_shot_stops_at_once() {
        // Steps of 3 notches (600 px area) and of 1 notch (400 px area).
        for view_h in [600, 400] {
            let mut sim = SimPage::new(20_000, 100);
            sim.view_h = view_h;
            (sim.garbled, sim.escape_on_garbled) = (3_000..u64::MAX, true);
            let (_, reason) = capture_sim(&format!("Esc while retrying, {view_h} px area"), &mut sim);
            assert_eq!(reason, t!("interrompida com Esc", "stopped with Esc"), "{view_h}");
            assert_eq!(sim.turns_after_escape, 0, "{view_h}: no step back after Esc");
        }
    }

    #[test]
    fn sim_fixed_sidebar_keeps_the_proven_step() {
        // 8 050 px: the last step moves only 50 px, far less than the steps before.
        for page_h in [8_000, 8_050] {
            let mut sim = SimPage::new(page_h, 100);
            sim.sidebar = 60;
            let (img, reason) = capture_sim(&format!("60 px fixed sidebar, {page_h} px"), &mut sim);
            assert_eq!(reason, end_of_scroll());
            assert_whole_page(&img, &sim);
        }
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
        assert!(!voting.may_vote(4), "no voting above the starting size");
        assert!(voting.may_vote(3) && voting.may_vote(1));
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
        // A detailed fixed sidebar over most of the width, the rest scrolling.
        let beside = |sc: u32| {
            let mut f = frame(sc, 600, 0, 0);
            for y in 0..600 {
                for x in 0..150 {
                    f.put_pixel(x, y, image::Rgba([(x * 5) as u8, (y * 3) as u8, 77, 255]));
                }
            }
            f
        };
        assert!(!at_rest(&cell_signatures(&beside(300)), &cell_signatures(&beside(340))));
        assert!(!at_rest(&cell_signatures(&beside(300)), &cell_signatures(&beside(2_000))), "a jump with no overlap");
        // The same, sideways: compared along the axis.
        let (left, right) = (transpose(&beside(300)), transpose(&beside(340)));
        assert!(!at_rest(&rest_signatures(&left, Axis::Horizontal), &rest_signatures(&right, Axis::Horizontal)));
        assert!(at_rest(&rest_signatures(&left, Axis::Horizontal), &rest_signatures(&left, Axis::Horizontal)));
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
        if crate::in_ci() {
            return;
        }
        let Ok(spec) = std::env::var("SNAPKIT_SCROLL_RECT") else { return };
        let v: Vec<i32> = spec.split(',').map(|n| n.trim().parse().unwrap()).collect();
        assert_eq!(v.len(), 4, "SNAPKIT_SCROLL_RECT=left,top,right,bottom");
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
