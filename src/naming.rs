//! File names from a template chosen by the user, such as `login-{nn}` for `login-01.png`.
//!
//! | Placeholder | Becomes |
//! |---|---|
//! | `{date}` | `2026-11-10` |
//! | `{time}` | `02-45-12` |
//! | `{title}` | Title of the window that was in use |
//! | `{n}`, `{nn}`, `{nnn}`… | The next number, with at least that many digits |

use crate::library::LocalTime;

/// The names SnapKit has always used: `2026-11-10_02-45-12`.
pub const DEFAULT_TEMPLATE: &str = "{date}_{time}";

/// Longest window title in a name, in characters. A browser tab can have hundreds.
const MAX_TITLE: usize = 60;

/// Longest name, in characters: Windows still limits most paths to 260 in total.
const MAX_STEM: usize = 120;

enum Piece {
    Text(String),
    Number { digits: usize },
}

/// Replaces everything but the number. What isn't a known placeholder stays as typed.
fn pieces(template: &str, now: LocalTime, title: &str) -> Vec<Piece> {
    let (y, mo, d, h, mi, s) = now;
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('}') else { break };
        match &rest[1..end] {
            "date" => text.push_str(&format!("{y:04}-{mo:02}-{d:02}")),
            "time" => text.push_str(&format!("{h:02}-{mi:02}-{s:02}")),
            "title" => {
                let title: String = clean(title).chars().take(MAX_TITLE).collect();
                let title = title.trim();
                text.push_str(if title.is_empty() { t!("captura", "capture") } else { title });
            }
            // Only the first one counts: two numbers would always be the same.
            n if !n.is_empty() && n.bytes().all(|b| b == b'n') && !out.iter().any(|p| matches!(p, Piece::Number { .. })) => {
                out.push(Piece::Text(std::mem::take(&mut text)));
                out.push(Piece::Number { digits: n.len().min(9) });
            }
            _ => text.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    text.push_str(rest);
    out.push(Piece::Text(text));
    out
}

/// Takes out what can't be in a file name on Windows, which has the strictest rules, so that the
/// files can go anywhere.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let c = if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c };
        // Leftover spaces, and the ones that were already there twice.
        if !(c.is_whitespace() && out.ends_with(' ')) {
            out.push(if c.is_whitespace() { ' ' } else { c });
        }
    }
    out
}

/// Last touches on a complete name, without the extension.
fn finish(stem: &str) -> String {
    let stem: String = clean(stem).chars().take(MAX_STEM).collect();
    // A dot at the start hides the file on macOS and Linux; Windows drops the ones at the end.
    let mut stem = stem.trim_matches(|c| c == ' ' || c == '.').to_owned();
    if crate::library::is_reserved_stem(&stem) {
        stem = stem.replace('.', "-");
    }
    let device = stem.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
    let numbered = |p: &str| device.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") {
        stem.insert(0, '_');
    }
    if stem.is_empty() { t!("captura", "capture").to_owned() } else { stem }
}

/// The name for a new file, without the extension. `existing` are the names already there, which
/// say what the next number is; `in_use` has the last word on whether a name is free.
pub fn new_stem<'a>(
    template: &str,
    now: LocalTime,
    title: &str,
    existing: impl Iterator<Item = &'a str>,
    in_use: impl Fn(&str) -> bool,
) -> String {
    let template = if template.trim().is_empty() { DEFAULT_TEMPLATE } else { template };
    let pieces = pieces(template, now, title);
    let digits = pieces.iter().find_map(|p| if let Piece::Number { digits } = p { Some(*digits) } else { None });
    let with = |number: &str| {
        let whole: String = pieces.iter().map(|p| if let Piece::Text(t) = p { t.as_str() } else { number }).collect();
        finish(&whole)
    };
    let Some(digits) = digits else {
        let base = with("");
        let mut stem = base.clone();
        let mut n = 2;
        while in_use(&stem) {
            stem = format!("{base}_{n}");
            n += 1;
        }
        return stem;
    };
    // The text on each side of the number, after the same cleaning the name goes through.
    const MARK: &str = "\u{1F5A8}";
    let marked = with(MARK);
    let (before, after) = marked.split_once(MARK).unwrap_or((&marked, ""));
    let (before, after) = (before.to_lowercase(), after.to_lowercase());
    let last = existing
        .filter_map(|name| {
            let name = name.to_lowercase();
            let number = name.strip_prefix(&before)?.strip_suffix(&after)?;
            (number.len() <= 9 && number.bytes().all(|b| b.is_ascii_digit())).then(|| number.parse::<u32>().ok())?
        })
        .max()
        .unwrap_or(0);
    let mut n = last + 1;
    let mut stem = with(&format!("{n:0digits$}"));
    let mut tries = 0;
    while in_use(&stem) && tries < 10_000 {
        n += 1;
        tries += 1;
        stem = with(&format!("{n:0digits$}"));
    }
    // Only when the name is so long that the number was cut off.
    let base = stem.clone();
    let mut extra = 2;
    while in_use(&stem) {
        stem = format!("{base}_{extra}");
        extra += 1;
    }
    stem
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: LocalTime = (2026, 11, 10, 2, 45, 12);

    fn name(template: &str, title: &str, existing: &[&str]) -> String {
        new_stem(template, NOW, title, existing.iter().copied(), |s| existing.iter().any(|e| e.eq_ignore_ascii_case(s)))
    }

    #[test]
    fn the_default_keeps_the_names_of_earlier_versions() {
        assert_eq!(name(DEFAULT_TEMPLATE, "Notepad", &[]), "2026-11-10_02-45-12");
        assert_eq!(name("  ", "Notepad", &["2026-11-10_02-45-12"]), "2026-11-10_02-45-12_2");
    }

    #[test]
    fn numbers_continue_from_the_highest() {
        assert_eq!(name("login-{nn}", "", &[]), "login-01");
        assert_eq!(name("login-{nn}", "", &["login-01", "Login-02", "login-x", "logout-07", "login-"]), "login-03");
        assert_eq!(name("login-{nn}", "", &["login-01", "login-05"]), "login-06", "gaps stay");
        assert_eq!(name("login-{n}", "", &["login-9"]), "login-10");
        assert_eq!(name("{nn}", "", &["99"]), "100");
        assert_eq!(name("{nnn} {title}", "Settings", &["004 Settings", "009 Other"]), "005 Settings");
        // Another day starts over.
        assert_eq!(name("{date} {nn}", "", &["2026-11-09 07"]), "2026-11-10 01");
        // Taken by something that isn't in the list.
        let busy = |s: &str| matches!(s, "a1" | "a2");
        assert_eq!(new_stem("a{n}", NOW, "", std::iter::empty(), busy), "a3");
    }

    #[test]
    fn titles_become_valid_names() {
        assert_eq!(name("{title}", "Report: Q3/Q4 <draft>? | Excel", &[]), "Report Q3 Q4 draft Excel");
        assert_eq!(name("{title}", "index.html", &[]), "index.html");
        assert_eq!(name("{title}", "..\\..\\evil.", &[]), "evil");
        assert_eq!(name("{title}", "", &[]), t!("captura", "capture"));
        assert_eq!(name("{title}", "con", &[]), "_con");
        assert_eq!(name("{title}", "COM1.txt", &[]), "_COM1.txt");
        assert_eq!(name("{title}", "Configurações", &[]), "Configurações");
        // Names SnapKit uses for the files that go with a capture.
        assert_eq!(name("{title}", "photo.base", &[]), "photo-base");
        assert_eq!(name("{title}", "clip.part2", &[]), "clip-part2");
        assert!(name("{title}", &"á".repeat(500), &[]).chars().count() <= MAX_TITLE);
        let long = "x".repeat(300) + "{n}";
        let first = name(&long, "", &[]);
        assert_eq!(name(&long, "", &[&first]), format!("{first}_2"), "the number didn't fit");
    }

    #[test]
    fn unknown_placeholders_stay_as_typed() {
        assert_eq!(name("a {user} {", "", &[]), "a {user} {");
        assert_eq!(name("{}{nx}", "", &[]), "{}{nx}");
        assert_eq!(name("{n}-{nn}", "", &[]), "1-{nn}");
    }
}
