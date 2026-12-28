//! `snapkit --capture`: takes a screenshot without opening a window, for scripts that keep the
//! images of a documentation site up to date.

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::platform::{self, PxRect};
use crate::{capture, export, naming};

pub const CAPTURE_ARG: &str = "--capture";

/// Formats that can be written, by extension.
const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "pdf"];

#[derive(Debug, PartialEq)]
enum Area {
    /// The monitor the pointer is on.
    Monitor,
    AllScreens,
    /// The one from the last region capture made in the program.
    LastRegion,
    Rect(PxRect),
}

#[derive(Debug, PartialEq)]
enum Target {
    /// Exactly this file, replacing the one that is there.
    File(PathBuf),
    /// A new file, named by a template (the one in the preferences by default).
    Folder { dir: PathBuf, name: Option<String> },
}

#[derive(Debug, PartialEq)]
struct Request {
    area: Area,
    delay_secs: u64,
    cursor: bool,
    target: Target,
}

fn parse(args: &[String]) -> Result<Request, String> {
    let mut area = None;
    let mut set_area = |new: Area| match area.replace(new) {
        None => Ok(()),
        Some(_) => Err(t!("escolha uma área só", "choose only one area").to_owned()),
    };
    let (mut delay_secs, mut cursor) = (0, false);
    let (mut output, mut folder, mut name) = (None, None, None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        // Both `--delay 3` and `--delay=3`.
        let (option, inline) = match arg.split_once('=') {
            Some((option, value)) => (option, Some(value.to_owned())),
            None => (arg.as_str(), None),
        };
        let takes_value = matches!(option, "--region" | "--delay" | "--output" | "--folder" | "--name");
        let value = if takes_value {
            inline
                .or_else(|| rest.next().cloned())
                .filter(|v| !v.is_empty())
                .ok_or_else(|| tf!("falta o valor de {option}", "{option} needs a value"))?
        } else if inline.is_some() {
            return Err(tf!("opção desconhecida: {arg}", "unknown option: {arg}"));
        } else {
            String::new()
        };
        match option {
            CAPTURE_ARG => {}
            "--cursor" => cursor = true,
            "--all-screens" => set_area(Area::AllScreens)?,
            "--region" => set_area(parse_region(&value)?)?,
            "--delay" => {
                delay_secs = value.parse().ok().filter(|s| *s <= 3600).ok_or_else(|| {
                    tf!("--delay precisa ser um número de segundos, até 3600: {value}", "--delay must be a number of seconds, up to 3600: {value}")
                })?;
            }
            "--output" => output = Some(PathBuf::from(value)),
            "--folder" => folder = Some(PathBuf::from(value)),
            "--name" => name = Some(value),
            _ => return Err(tf!("opção desconhecida: {arg}", "unknown option: {arg}")),
        }
    }
    let target = match output {
        Some(_) if folder.is_some() || name.is_some() => {
            return Err(t!("use --output, ou --folder e --name", "use either --output, or --folder and --name").to_owned());
        }
        Some(file) if known_extension(&file).is_none() => {
            return Err(tf!(
                "--output precisa terminar em {}",
                "--output must end in {}",
                EXTENSIONS.map(|e| format!(".{e}")).join(", ")
            ));
        }
        Some(file) => Target::File(file),
        None => Target::Folder { dir: folder.unwrap_or_else(|| PathBuf::from(".")), name },
    };
    Ok(Request { area: area.unwrap_or(Area::Monitor), delay_secs, cursor, target })
}

/// `last`, or `x,y,width,height` in screen pixels.
fn parse_region(value: &str) -> Result<Area, String> {
    if value == "last" {
        return Ok(Area::LastRegion);
    }
    let numbers: Option<Vec<i32>> = value.split(',').map(|n| n.trim().parse().ok()).collect();
    match numbers.as_deref() {
        Some(&[x, y, w, h]) if w >= 4 && h >= 4 => match (x.checked_add(w), y.checked_add(h)) {
            (Some(right), Some(bottom)) => Some(Area::Rect((x, y, right, bottom))),
            _ => None,
        },
        _ => None,
    }
    .ok_or_else(|| {
        tf!(
            "--region precisa ser x,y,largura,altura ou last: {value}",
            "--region must be x,y,width,height or last: {value}"
        )
    })
}

fn known_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    EXTENSIONS.into_iter().find(|known| ext.eq_ignore_ascii_case(known))
}

/// The file for a new capture in `dir`. The extension can come in the template; without one, PNG.
fn new_file(dir: &Path, template: &str, title: &str) -> PathBuf {
    let ext = known_extension(Path::new(template));
    let template = ext.map_or(template, |ext| &template[..template.len() - ext.len() - 1]);
    let names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| Some(Path::new(&f.file_name()).file_stem()?.to_str()?.to_owned()))
        .collect();
    let in_use = |stem: &str| names.iter().any(|n| n.eq_ignore_ascii_case(stem));
    let stem = naming::new_stem(template, platform::local_time(), title, names.iter().map(String::as_str), in_use);
    dir.join(format!("{stem}.{}", ext.unwrap_or("png")))
}

fn take(request: Request, cfg: &Config) -> Result<PathBuf, String> {
    let all = platform::virtual_screen();
    let area = match request.area {
        Area::Monitor => None,
        Area::AllScreens => Some(all),
        Area::Rect(r) => Some(r),
        Area::LastRegion => Some(cfg.last_region.ok_or_else(|| {
            t!("ainda não há uma última região: capture uma no SnapKit", "there is no last region yet: capture one in SnapKit").to_owned()
        })?),
    };
    std::thread::sleep(std::time::Duration::from_secs(request.delay_secs));
    let title = platform::foreground_window_title();
    let image = match area {
        None => capture::capture_monitor_at_cursor(0, request.cursor)?.image,
        Some(r) => capture::grab_virtual(r, request.cursor)?,
    };
    let file = match request.target {
        Target::File(file) => file,
        Target::Folder { dir, name } => {
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            new_file(&dir, name.as_deref().unwrap_or(&cfg.file_name), &title)
        }
    };
    export::save_image_any(&image, &file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(std::path::absolute(&file).unwrap_or(file))
}

/// Runs `snapkit --capture …` and returns the exit code: 0 when the file was saved, 1 when the
/// capture failed, 2 when the options are wrong. The path of the file goes to the standard output.
pub fn run(args: &[String]) -> i32 {
    let cfg = Config::load();
    crate::i18n::set(cfg.language.unwrap_or_else(crate::i18n::Lang::system));
    let request = match parse(args) {
        Ok(request) => request,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    match take(request, &cfg) {
        Ok(file) => {
            println!("{}", file.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(line: &str) -> Result<Request, String> {
        parse(&line.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
    }

    #[test]
    fn options_are_read() {
        let folder = |dir: &str, name: Option<&str>| Target::Folder { dir: dir.into(), name: name.map(str::to_owned) };
        assert_eq!(
            request("--capture"),
            Ok(Request { area: Area::Monitor, delay_secs: 0, cursor: false, target: folder(".", None) })
        );
        assert_eq!(
            request("--capture --region -1920,10,800,600 --delay 3 --cursor --folder shots --name login-{nn}"),
            Ok(Request { area: Area::Rect((-1920, 10, -1120, 610)), delay_secs: 3, cursor: true, target: folder("shots", Some("login-{nn}")) })
        );
        assert_eq!(
            request("--capture --region=last --delay=2 --output=a/b.WEBP"),
            Ok(Request { area: Area::LastRegion, delay_secs: 2, cursor: false, target: Target::File("a/b.WEBP".into()) })
        );
        assert_eq!(request("--all-screens --capture").map(|r| r.area), Ok(Area::AllScreens));
    }

    #[test]
    fn wrong_options_are_refused() {
        for line in [
            "--capture --region",
            "--capture --region 1,2,3",
            "--capture --region 1,2,3,0",
            "--capture --region 2147483647,0,100,100",
            "--capture --region a,b,c,d",
            "--capture --region last --all-screens",
            "--capture --delay soon",
            "--capture --delay 999999",
            "--capture --output shot",
            "--capture --output shot.docx",
            "--capture --output shot.png --name x",
            "--capture --cursor=yes",
            "--capture --regoin 1,2,30,40",
            "--capture shot.png",
        ] {
            assert!(request(line).is_err(), "{line}");
        }
    }

    #[test]
    fn new_files_continue_the_numbers_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("snapkit-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(new_file(&dir, "login-{nn}", ""), dir.join("login-01.png"));
        std::fs::write(dir.join("login-01.png"), b"x").unwrap();
        assert_eq!(new_file(&dir, "login-{nn}.jpg", ""), dir.join("login-02.jpg"));
        assert_eq!(new_file(&dir, "login-01", ""), dir.join("login-01_2.png"), "never over another file");
        assert_eq!(new_file(&dir, "../v1.2", ""), dir.join("v1.2.png"), "a name can't leave the folder");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
