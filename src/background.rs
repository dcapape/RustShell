//! What is behind the icons: a picture, a color or several pictures that take turns. Windows keeps it
//! in the registry; what is ours is the folder of the pictures that take turns, which Windows does not
//! keep as text.
use super::*;
use image::{imageops::FilterType, RgbaImage};
use std::sync::atomic::AtomicBool;

const DESKTOP: &str = r"Control Panel\Desktop";
const COLORS: &str = r"Control Panel\Colors";
const KIND: (&str, &str) = (
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers",
    "BackgroundType",
);
const TURNS: &str = r"Control Panel\Personalization\Desktop Slideshow";
const OWN: &str = r"Software\RustShell\Background";
/// That of the desktop when none has been chosen.
const COLOR: u32 = 0x253956;

const SOLID: u32 = 1;
const SLIDES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
}
impl Fit {
    /// How Windows writes it, in two values.
    fn of(style: &str, tile: &str) -> Self {
        match (style.trim(), tile.trim()) {
            ("0", "1") => Self::Tile,
            ("0", _) => Self::Center,
            ("2", _) => Self::Stretch,
            ("6", _) => Self::Fit,
            _ => Self::Fill,
        }
    }
}
/// Everything the picture of the desktop depends on.
#[derive(Clone, PartialEq)]
struct Choice {
    /// The first one that can be read is used.
    files: Vec<PathBuf>,
    /// When the first one was written: it can change without changing its name.
    written: Option<std::time::SystemTime>,
    fit: Fit,
    color: u32,
    size: (i32, i32),
    /// The accent comes from it.
    gives_accent: bool,
}
pub struct Background {
    pub picture: Option<Pixels>,
    pub color: u32,
}

static LAST: Mutex<Option<Choice>> = Mutex::new(None);
static READY: Mutex<Option<Background>> = Mutex::new(None);
static IS_READY: AtomicBool = AtomicBool::new(false);
/// Which one was asked for last: those that finish late are not shown.
static TURN: AtomicU32 = AtomicU32::new(0);

fn locked<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}
/// Three numbers, as in `Control Panel\Colors`.
fn parse_color(text: &str) -> Option<u32> {
    let mut parts = text.split_whitespace().map(|part| part.parse::<u8>().ok());
    let mut next = || parts.next().flatten().map(u32::from);
    Some(next()? << 16 | next()? << 8 | next()?)
}
fn chosen_color() -> u32 {
    let text = options::text((COLORS, "Background"));
    text.and_then(|text| parse_color(&text)).unwrap_or(COLOR)
}
fn choice(custom: &str) -> Choice {
    let kind = options::read(KIND);
    let file = platform::system_wallpaper();
    let mut files = vec![PathBuf::from(custom), PathBuf::from(&file)];
    match kind {
        Some(SOLID) => files.clear(),
        // Nobody has chosen anything.
        None if file.is_empty() => files.extend(platform::usual_wallpapers()),
        _ => (),
    }
    files.retain(|file| file.is_file());
    let read = |name| options::text((DESKTOP, name)).unwrap_or_default();
    let (w, h) = screen();
    Choice {
        written: files
            .first()
            .and_then(|file| std::fs::metadata(file).ok()?.modified().ok()),
        files,
        fit: Fit::of(&read("WallpaperStyle"), &read("TileWallpaper")),
        color: chosen_color(),
        size: (px(w), px(h)),
        gives_accent: appearance::is_automatic(),
    }
}
fn open(file: &Path) -> Option<RgbaImage> {
    let reader = image::ImageReader::open(file).ok()?;
    let picture = reader.with_guessed_format().ok()?.decode().ok()?;
    Some(picture.into_rgba8())
}
/// The picture where it goes, on the color.
fn compose(picture: RgbaImage, fit: Fit, color: u32, (w, h): (i32, i32)) -> RgbaImage {
    let (w, h) = (w.max(1) as u32, h.max(1) as u32);
    let (from_w, from_h) = (
        picture.width().max(1) as f64,
        picture.height().max(1) as f64,
    );
    let (across, down) = (w as f64 / from_w, h as f64 / from_h);
    let scale = match fit {
        Fit::Fill => across.max(down),
        Fit::Fit => across.min(down),
        _ => 1.0,
    };
    let size = match fit {
        Fit::Stretch => (w, h),
        _ => (
            ((from_w * scale).round() as u32).max(1),
            ((from_h * scale).round() as u32).max(1),
        ),
    };
    let picture = match picture.dimensions() == size {
        true => picture,
        false => image::imageops::resize(&picture, size.0, size.1, FilterType::Triangle),
    };
    let [red, green, blue] = [color >> 16, color >> 8, color].map(|part| part as u8);
    let mut whole = RgbaImage::from_pixel(w, h, image::Rgba([red, green, blue, 255]));
    if fit == Fit::Tile {
        for y in (0..h).step_by(size.1 as usize) {
            for x in (0..w).step_by(size.0 as usize) {
                image::imageops::overlay(&mut whole, &picture, x.into(), y.into());
            }
        }
    } else {
        let middle = |whole: u32, part: u32| (i64::from(whole) - i64::from(part)) / 2;
        let at = (middle(w, size.0), middle(h, size.1));
        image::imageops::overlay(&mut whole, &picture, at.0, at.1);
    }
    whole
}
fn load(choice: &Choice) -> Background {
    let picture = choice.files.iter().find_map(|file| open(file));
    if choice.gives_accent {
        let accent = picture.as_ref().and_then(main_color);
        appearance::set_automatic(accent.unwrap_or(choice.color));
    }
    let picture = picture.map(|picture| {
        let whole = compose(picture, choice.fit, choice.color, choice.size);
        let mut bytes = whole.into_raw();
        for c in bytes.chunks_exact_mut(4) {
            c.swap(0, 2)
        }
        let (w, h) = choice.size;
        Pixels { w, h, bytes }
    });
    Background {
        picture,
        color: choice.color,
    }
}
/// The color that stands out in a picture, neither too dark nor too light. Without any, nothing.
fn main_color(picture: &RgbaImage) -> Option<u32> {
    /// The hues are gathered in groups.
    const GROUPS: usize = 24;
    /// Looking at this many pixels is enough.
    const LOOKED_AT: usize = 20_000;
    let mut groups = [[0u64; 4]; GROUPS];
    let step = (picture.pixels().len() / LOOKED_AT).max(1);
    for pixel in picture.pixels().step_by(step) {
        let [red, green, blue] = [0, 1, 2].map(|i| i64::from(pixel[i]));
        let most = red.max(green).max(blue);
        let spread = most - red.min(green).min(blue);
        // The grays have no hue, and the dark ones almost none.
        if spread < 40 || most < 60 {
            continue;
        }
        // From 0 to 6, in thousandths.
        let hue = match most {
            _ if most == red => ((green - blue) * 1000 / spread).rem_euclid(6000),
            _ if most == green => 2000 + (blue - red) * 1000 / spread,
            _ => 4000 + (red - green) * 1000 / spread,
        };
        let group = &mut groups[hue as usize * GROUPS / 6000 % GROUPS];
        let weight = (spread * spread) as u64;
        group[0] += weight;
        for (sum, part) in group[1..].iter_mut().zip([red, green, blue]) {
            *sum += part as u64 * weight;
        }
    }
    let [weight, sums @ ..] = groups.into_iter().max_by_key(|group| group[0])?;
    let [red, green, blue] = sums.map(|sum| sum.checked_div(weight));
    // Light enough to be told apart on a dark window.
    let parts = [red?, green?, blue?];
    let most = parts.into_iter().max()?.max(1);
    let [red, green, blue] = parts.map(|part| (part * most.max(170) / most).min(255) as u32);
    Some(red << 16 | green << 8 | blue)
}
/// The one there is when starting.
pub fn first(custom: &str) -> Background {
    let choice = choice(custom);
    let background = load(&choice);
    *locked(&LAST) = Some(choice);
    background
}
/// If another one has been chosen, it is prepared without stopping the desktop.
pub fn refresh(custom: &str) {
    let new = choice(custom);
    let mut last = locked(&LAST);
    if last.as_ref() == Some(&new) {
        return;
    }
    *last = Some(new.clone());
    drop(last);
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        let background = load(&new);
        let mut ready = locked(&READY);
        if TURN.load(Ordering::Relaxed) == turn {
            *ready = Some(background);
            IS_READY.store(true, Ordering::Release);
        }
    });
}
pub fn take_change() -> Option<Background> {
    if !IS_READY.swap(false, Ordering::Acquire) {
        return None;
    }
    locked(&READY).take()
}

/// The pictures that take turns.
struct Slides {
    folder: PathBuf,
    every: Duration,
    shuffles: bool,
}
fn slides() -> Option<Slides> {
    if options::read(KIND) != Some(SLIDES) {
        return None;
    }
    let folder = options::text((OWN, "Folder")).filter(|folder| !folder.is_empty())?;
    // Windows writes it in milliseconds.
    let seconds = options::read((TURNS, "Interval")).map(|interval| interval / 1000);
    let seconds = seconds.or_else(|| options::read((OWN, "Interval")));
    let shuffles = options::read((TURNS, "Shuffle")).or_else(|| options::read((OWN, "Shuffle")));
    Some(Slides {
        folder: folder.into(),
        every: Duration::from_secs(seconds.unwrap_or(1800).max(10).into()),
        shuffles: shuffles.is_some_and(|value| value != 0),
    })
}
fn is_picture(file: &Path) -> bool {
    let extension = file.extension().map(|e| e.to_ascii_lowercase());
    let known = ["jpg", "jpeg", "png", "bmp", "gif", "webp"];
    extension.is_some_and(|e| known.iter().any(|one| e == *one))
}
/// The one after `now` in `all`. With a `chance`, any of the others.
fn next_of(all: &[PathBuf], now: &Path, chance: Option<u64>) -> Option<usize> {
    let at = all.iter().position(|one| {
        let (one, now) = (one.to_string_lossy(), now.to_string_lossy());
        one.eq_ignore_ascii_case(&now)
    });
    match (at, chance) {
        _ if all.is_empty() => None,
        (Some(at), Some(chance)) if all.len() > 1 => {
            Some((at + 1 + (chance % (all.len() as u64 - 1)) as usize) % all.len())
        }
        (None, Some(chance)) => Some((chance % all.len() as u64) as usize),
        (Some(at), _) => Some((at + 1) % all.len()),
        (None, None) => Some(0),
    }
}
static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

pub fn has_slides() -> bool {
    slides().is_some()
}
pub fn next_slide(custom: &str) {
    if let Some(slides) = slides() {
        advance(&slides, custom);
    }
}
fn advance(slides: &Slides, custom: &str) {
    *locked(&SHOWN) = Some(Instant::now());
    let files = std::fs::read_dir(&slides.folder).into_iter().flatten();
    let mut all: Vec<_> = files
        .flatten()
        .map(|file| file.path())
        .filter(|file| is_picture(file))
        .collect();
    all.sort();
    let now = PathBuf::from(platform::system_wallpaper());
    let chance = slides.shuffles.then(|| {
        use std::hash::{BuildHasher, RandomState};
        RandomState::new().hash_one(all.len())
    });
    let Some(next) = next_of(&all, &now, chance) else {
        return;
    };
    // `SystemParametersInfoW` would leave it as the only one.
    options::write_text((DESKTOP, "WallPaper"), &all[next].to_string_lossy());
    refresh(custom);
}
/// Moves on to the next one when it is time, or if the one there is belongs to another folder.
pub fn tick(custom: &str) {
    let Some(slides) = slides() else {
        *locked(&SHOWN) = None;
        return;
    };
    let shown = *locked(&SHOWN);
    let is_due = match shown {
        Some(shown) => shown.elapsed() >= slides.every,
        None => {
            *locked(&SHOWN) = Some(Instant::now());
            false
        }
    };
    let now = PathBuf::from(platform::system_wallpaper());
    let is_elsewhere = now.parent() != Some(&slides.folder);
    // If the folder has none, it is not read all the time.
    let can_look = shown.is_none_or(|shown| shown.elapsed() >= Duration::from_secs(5));
    if is_due || is_elsewhere && can_look {
        advance(&slides, custom);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: image::Rgba<u8> = image::Rgba([255, 0, 0, 255]);
    const BACK: image::Rgba<u8> = image::Rgba([1, 2, 3, 255]);
    fn composed(from: (u32, u32), fit: Fit) -> RgbaImage {
        let picture = RgbaImage::from_pixel(from.0, from.1, RED);
        compose(picture, fit, 0x010203, (100, 50))
    }
    #[test]
    fn it_goes_where_it_was_chosen() {
        for (fit, corner, middle) in [
            (Fit::Fill, RED, RED),
            (Fit::Stretch, RED, RED),
            (Fit::Tile, RED, RED),
            (Fit::Fit, BACK, RED),
            (Fit::Center, BACK, RED),
        ] {
            let whole = composed((10, 10), fit);
            assert_eq!(whole.dimensions(), (100, 50));
            assert_eq!(*whole.get_pixel(0, 0), corner, "{fit:?}");
            assert_eq!(*whole.get_pixel(50, 25), middle, "{fit:?}");
        }
        // One that is larger than the screen is cut.
        assert_eq!(*composed((400, 400), Fit::Center).get_pixel(0, 0), RED);
        // As tall as the screen.
        assert_eq!(*composed((10, 10), Fit::Fit).get_pixel(50, 0), RED);
    }
    #[test]
    fn it_is_read_as_windows_writes_it() {
        assert_eq!(Fit::of("10", "0"), Fit::Fill);
        assert_eq!(Fit::of("6", "0"), Fit::Fit);
        assert_eq!(Fit::of("2", "0"), Fit::Stretch);
        assert_eq!(Fit::of("0", "0"), Fit::Center);
        assert_eq!(Fit::of("0", "1"), Fit::Tile);
        assert_eq!(Fit::of("", ""), Fit::Fill);
        assert_eq!(parse_color("1 2 3"), Some(0x010203));
        assert_eq!(parse_color("1 2"), None);
        assert_eq!(parse_color("1 2 300"), None);
    }
    #[test]
    fn the_accent_is_the_color_that_stands_out() {
        let mut picture = RgbaImage::from_pixel(40, 40, image::Rgba([90, 90, 90, 255]));
        assert_eq!(main_color(&picture), None);
        for x in 0..10 {
            for y in 0..10 {
                picture.put_pixel(x, y, image::Rgba([200, 30, 30, 255]));
            }
        }
        picture.put_pixel(30, 30, image::Rgba([0, 0, 255, 255]));
        assert_eq!(main_color(&picture), Some(0xc81e1e));
        let dark = RgbaImage::from_pixel(9, 9, image::Rgba([0, 85, 0, 255]));
        assert_eq!(main_color(&dark), Some(0x00aa00));
    }
    #[test]
    fn they_take_turns() {
        let all: Vec<_> = ["a", "b", "c"].map(PathBuf::from).into();
        assert_eq!(next_of(&all, Path::new("A"), None), Some(1));
        assert_eq!(next_of(&all, Path::new("c"), None), Some(0));
        assert_eq!(next_of(&all, Path::new("z"), None), Some(0));
        assert_eq!(next_of(&[], Path::new("a"), Some(4)), None);
        for chance in 0..9 {
            assert_ne!(next_of(&all, Path::new("b"), Some(chance)), Some(1));
        }
        assert_eq!(next_of(&all[..1], Path::new("a"), Some(3)), Some(0));
    }
}
