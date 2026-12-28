//! Finds the parts of a window (panels, toolbars, buttons) through UI Automation, the interface
//! that screen readers use. It also sees inside browsers and other programs that draw their own
//! controls.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
    IUIAutomationElement, TreeScope_Children, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId,
};
use windows::core::Interface;

use super::PxRect;

/// Longest a program may take to answer, in milliseconds. A frozen one must not hold the search.
const TIMEOUT_MS: u32 = 1000;

/// Time after which what was found in a window is searched again, since the screen stays live.
const FRESH: Duration = Duration::from_secs(3);

/// Browsers only build this information once someone asks for it, so an empty answer is tried again
/// after this time.
const RETRY: Duration = Duration::from_millis(400);

/// Deepest level searched. Web pages can nest dozens.
const MAX_DEPTH: usize = 80;

/// A window and the parts of it under a point, from the largest to the smallest.
type Found = Arc<Mutex<Option<(PxRect, Vec<PxRect>)>>>;

/// Search for the part of a window under the pointer. It runs in the background: asking other
/// programs can take a while.
pub struct Parts {
    points: Sender<(i32, i32)>,
    found: Found,
}

impl Parts {
    pub const AVAILABLE: bool = true;

    /// Starts the search, ignoring the window `skip`.
    pub fn new(skip: isize) -> Self {
        let (points, requests) = channel::<(i32, i32)>();
        let found = Found::default();
        let shared = found.clone();
        std::thread::spawn(move || {
            // SAFETY: COM is started and ended on this thread; every COM object lives in `Search`,
            // which is dropped before the end.
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                if let Ok(mut search) = Search::new() {
                    while let Ok(mut point) = requests.recv() {
                        // Only the latest position matters.
                        while let Ok(newer) = requests.try_recv() {
                            point = newer;
                        }
                        let result = search.at(point, skip);
                        *shared.lock().unwrap() = result;
                    }
                }
                CoUninitialize();
            }
        });
        Self { points, found }
    }

    /// Asks for the parts of the window `window` under `point` and returns the ones already known,
    /// from the largest to the smallest.
    pub fn at(&self, window: PxRect, point: (i32, i32)) -> Vec<PxRect> {
        let _ = self.points.send(point);
        match &*self.found.lock().unwrap() {
            // The answer may be about where the pointer was a moment ago: the parts that still
            // contain it are right anyway, because each one is inside the previous one.
            Some((found, parts)) if *found == window => {
                parts.iter().copied().take_while(|r| super::rect_contains(*r, point)).collect()
            }
            _ => Vec::new(),
        }
    }
}

struct Node {
    rect: PxRect,
    element: IUIAutomationElement,
    /// Filled in when the pointer first passes over this node, with the time it was.
    children: Option<(Instant, Vec<Node>)>,
}

struct Search {
    automation: IUIAutomation,
    /// Brings position and visibility along with each element, instead of one call for each.
    cache: IUIAutomationCacheRequest,
    all: IUIAutomationCondition,
    /// The window searched last, and when.
    window: Option<(isize, Instant, Node)>,
}

impl Search {
    unsafe fn new() -> windows::core::Result<Self> {
        // SAFETY: COM is active on this thread (see `Parts::new`).
        unsafe {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(timeouts) = automation.cast::<IUIAutomation2>() {
                let _ = timeouts.SetConnectionTimeout(TIMEOUT_MS);
                let _ = timeouts.SetTransactionTimeout(TIMEOUT_MS);
            }
            let cache = automation.CreateCacheRequest()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
            cache.AddProperty(UIA_IsOffscreenPropertyId)?;
            let all = automation.CreateTrueCondition()?;
            Ok(Self { automation, cache, all, window: None })
        }
    }

    /// The window under `point` and its parts there.
    unsafe fn at(&mut self, point: (i32, i32), skip: isize) -> Option<(PxRect, Vec<PxRect>)> {
        let (hwnd, rect) = super::top_windows(skip).into_iter().find(|(_, r)| super::rect_contains(*r, point))?;
        if !self.window.as_ref().is_some_and(|(h, since, root)| *h == hwnd && root.rect == rect && since.elapsed() < FRESH) {
            // SAFETY: a window handle that no longer exists only gives an error.
            let element = unsafe { self.automation.ElementFromHandleBuildCache(HWND(hwnd as _), &self.cache) }.ok()?;
            self.window = Some((hwnd, Instant::now(), Node { rect, element, children: None }));
        }
        let mut node = &mut self.window.as_mut()?.2;
        let mut parts = Vec::new();
        for _ in 0..MAX_DEPTH {
            let known = node.children.as_ref().is_some_and(|(when, list)| !list.is_empty() || when.elapsed() < RETRY);
            if !known {
                // SAFETY: the element belongs to this thread's COM apartment.
                let list = unsafe { children(&node.element, node.rect, &self.all, &self.cache) };
                node.children = Some((Instant::now(), list));
            }
            let next = node.children.as_mut()?.1.iter_mut().filter(|n| super::rect_contains(n.rect, point));
            // When several overlap, the smallest one is the most specific.
            let Some(next) = next.min_by_key(|n| area(n.rect)) else { break };
            node = next;
            parts.push(node.rect);
        }
        Some((rect, distinct(rect, parts)))
    }
}

/// The visible children of an element, cut to the part of them inside `parent`.
unsafe fn children(
    element: &IUIAutomationElement,
    parent: PxRect,
    all: &IUIAutomationCondition,
    cache: &IUIAutomationCacheRequest,
) -> Vec<Node> {
    // SAFETY: valid COM objects; an error at any step only leaves elements out.
    unsafe {
        let Ok(found) = element.FindAllBuildCache(TreeScope_Children, all, cache) else { return Vec::new() };
        (0..found.Length().unwrap_or(0))
            .filter_map(|i| {
                let element = found.GetElement(i).ok()?;
                if element.CachedIsOffscreen().is_ok_and(|off| off.as_bool()) {
                    return None;
                }
                let r = element.CachedBoundingRectangle().ok()?;
                let rect = (r.left.max(parent.0), r.top.max(parent.1), r.right.min(parent.2), r.bottom.min(parent.3));
                (rect.2 > rect.0 && rect.3 > rect.1).then_some(Node { rect, element, children: None })
            })
            .collect()
    }
}

fn area(r: PxRect) -> i64 {
    (r.2 - r.0) as i64 * (r.3 - r.1) as i64
}

/// Drops the parts too small to capture and the ones that look the same as the one they are in.
fn distinct(window: PxRect, parts: Vec<PxRect>) -> Vec<PxRect> {
    let mut last = window;
    parts
        .into_iter()
        .filter(|&r| {
            let same = [(r.0, last.0), (r.1, last.1), (r.2, last.2), (r.3, last.3)].iter().all(|(a, b)| (a - b).abs() <= 2);
            let keep = !same && r.2 - r.0 >= 8 && r.3 - r.1 >= 8;
            if keep {
                last = r;
            }
            keep
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_that_look_the_same_count_once() {
        let window = (0, 0, 800, 600);
        let parts = vec![(0, 1, 800, 600), (0, 40, 800, 600), (1, 41, 799, 599), (20, 60, 120, 90), (30, 62, 34, 80)];
        assert_eq!(distinct(window, parts), [(0, 40, 800, 600), (20, 60, 120, 90)]);
    }

    /// Prints the parts found under some points of each window on the screen:
    /// `cargo test window_parts -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn window_parts() {
        crate::platform::enable_per_monitor_dpi();
        let parts = Parts::new(0);
        for (_, w) in super::super::top_windows(0).into_iter().take(6) {
            println!("window {w:?}");
            for (fx, fy) in [(0.5, 0.02), (0.1, 0.5), (0.5, 0.5), (0.5, 0.97)] {
                let p = (w.0 + ((w.2 - w.0) as f32 * fx) as i32, w.1 + ((w.3 - w.1) as f32 * fy) as i32);
                let start = Instant::now();
                let mut found = Vec::new();
                while start.elapsed() < Duration::from_millis(1500) && found.is_empty() {
                    found = parts.at(w, p);
                    std::thread::sleep(Duration::from_millis(10));
                }
                println!("  {p:?}: {:?} in {:?}", found, start.elapsed());
            }
        }
    }
}
