//! The colors that are chosen: the accent, and whether the taskbar, Start and the panels are dark.
//! They are in the registry, under the names of Windows.
use super::*;
use std::sync::atomic::AtomicBool;

const ACCENT: (&str, &str) = (r"Software\Microsoft\Windows\DWM", "AccentColor");
const LIGHT_SYSTEM: (&str, &str) = (
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
    "SystemUsesLightTheme",
);
const AUTOMATIC: (&str, &str) = (r"Control Panel\Desktop", "AutoColorization");
const MENU_ACCENT: (&str, &str) = (
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
    "AccentColorMenu",
);
/// The one that everything is drawn for: `BLUE`, unless another one is chosen.
const USUAL: u32 = BLUE;

static CHOSEN: AtomicU32 = AtomicU32::new(USUAL);
static DARK: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Reads them. Whether they have changed is known with `take_change`.
pub fn refresh() {
    // It is kept with red in the low bits.
    let accent = options::read(ACCENT).map(|value| color(value & 0xffffff));
    // In Windows it is another blue, almost the same.
    let accent = accent.filter(|c| *c != 0x0078d7 && *c != 0x0078d4);
    let accent = accent.unwrap_or(USUAL);
    let is_dark = options::read(LIGHT_SYSTEM) == Some(0);
    let old = CHOSEN.swap(accent, Ordering::Relaxed);
    if DARK.swap(is_dark, Ordering::Relaxed) != is_dark || old != accent {
        CHANGED.store(true, Ordering::Relaxed);
    }
}
/// In windrost, the menus and the messages are dark only if the program says that it knows how to be.
pub fn use_dark_colors() {
    unsafe {
        let library = GetModuleHandleW(wide("user32.dll").as_ptr());
        if let Some(address) = GetProcAddress(library, c"MiosUseDarkColors".as_ptr().cast()) {
            let use_them: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(address);
            use_them(1);
        }
    }
}
/// Whether the accent has to come from the wallpaper, and nobody else does it: Windows does.
pub fn is_automatic() -> bool {
    let is_mi_os = unsafe {
        let library = GetModuleHandleW(wide("user32.dll").as_ptr());
        GetProcAddress(library, c"MiosPalette".as_ptr().cast()).is_some()
    };
    is_mi_os && options::read(AUTOMATIC).is_some_and(|value| value != 0)
}
/// Chooses the one of the wallpaper and tells all the programs. It may have to wait for them.
pub fn set_automatic(accent: u32) {
    let kept = color(accent) | 0xff00_0000;
    if options::read(ACCENT) == Some(kept) {
        return;
    }
    options::write(ACCENT, kept);
    options::write(MENU_ACCENT, kept);
    options::write((ACCENT.0, "ColorizationColor"), accent | 0xc400_0000);
    let what = wide("ImmersiveColorSet");
    let mut answer = 0;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            what.as_ptr() as LPARAM,
            SMTO_ABORTIFHUNG,
            200,
            &mut answer,
        );
    }
}
pub fn take_change() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}
/// The accent, if it is not the usual one.
pub fn own_accent() -> Option<u32> {
    let accent = CHOSEN.load(Ordering::Relaxed);
    (accent != USUAL).then_some(accent)
}

fn parts(c: u32) -> [u32; 3] {
    [c >> 16 & 255, c >> 8 & 255, c & 255]
}
fn whole([red, green, blue]: [u32; 3]) -> u32 {
    red << 16 | green << 8 | blue
}
/// `over` on `under`, with that percentage.
pub fn mix(over: u32, under: u32, percent: u32) -> u32 {
    let (over, under) = (parts(over), parts(under));
    let percent = percent.min(100);
    whole(std::array::from_fn(|i| {
        (over[i] * percent + under[i] * (100 - percent) + 50) / 100
    }))
}
/// How light it looks, up to 255.
fn light(c: u32) -> u32 {
    let [red, green, blue] = parts(c);
    (red * 299 + green * 587 + blue * 114) / 1000
}
/// One on which white can be read.
fn strong(accent: u32) -> u32 {
    let mut c = accent;
    while light(c) > 140 {
        c = mix(0, c, 8);
    }
    c
}
fn is_blue(c: u32) -> bool {
    matches!(c, BLUE | 0x3167cd | 0x4385ef)
}
fn spread(c: u32) -> (u32, u32) {
    let parts = parts(c);
    let most = parts.into_iter().max().unwrap_or(0);
    let least = parts.into_iter().min().unwrap_or(0);
    (most, most - least)
}
fn fill_with(c: u32, accent: u32, is_dark: bool) -> u32 {
    if !is_dark && accent == USUAL {
        return c;
    }
    if is_blue(c) {
        return strong(accent);
    }
    let (most, spread) = spread(c);
    let [red, _, blue] = parts(c);
    // The light blues are what is chosen or under the pointer.
    if most > 200 && spread >= 20 && most - spread > 150 && blue > red {
        let percent = (blue - red) * 100 / 192;
        return match is_dark {
            true => mix(accent, 0x343434, percent * 3 / 2),
            false => mix(accent, WHITE, percent),
        };
    }
    if !is_dark || spread > 40 {
        return c;
    }
    match most {
        250.. => 0x2d2d2d,
        225.. => 0x202020,
        160.. => 0x010101 * (0x38 + (225 - most) / 2),
        _ => c,
    }
}
fn ink_with(c: u32, accent: u32, is_dark: bool) -> u32 {
    if !is_dark && accent == USUAL {
        return c;
    }
    if is_blue(c) {
        return match is_dark {
            true => mix(WHITE, accent, 45),
            false => strong(accent),
        };
    }
    let (most, spread) = spread(c);
    if is_dark && most < 170 && spread < 50 {
        return 0x010101 * (255 - most * 6 / 10);
    }
    c
}
/// The color of a surface drawn for the light panels and the usual accent.
pub fn fill(c: u32) -> u32 {
    let accent = CHOSEN.load(Ordering::Relaxed);
    fill_with(c, accent, DARK.load(Ordering::Relaxed))
}
/// That of a text or of a glyph.
pub fn ink(c: u32) -> u32 {
    let accent = CHOSEN.load(Ordering::Relaxed);
    ink_with(c, accent, DARK.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_usual_one_changes_nothing() {
        for c in [INK, SUB, BLUE, WHITE, LIGHT, 0xccdaf6, 0xeef1f8, 0xc42b1c] {
            assert_eq!(fill_with(c, USUAL, false), c);
            assert_eq!(ink_with(c, USUAL, false), c);
        }
    }
    #[test]
    fn text_is_read_on_every_surface() {
        for accent in [USUAL, 0xffb900, 0xe81123, 0x107c10, 0x000000, 0xffffff] {
            for is_dark in [false, true] {
                for back in [WHITE, 0xeef1f8, 0xdce9fb, 0xccdaf6, 0xbccbea] {
                    let back = light(fill_with(back, accent, is_dark));
                    let text = light(ink_with(INK, accent, is_dark));
                    assert!(
                        back.abs_diff(text) > 60,
                        "{accent:x} {is_dark} {back} {text}"
                    );
                }
                assert!(light(fill_with(BLUE, accent, is_dark)) <= 140);
            }
        }
    }
    #[test]
    fn what_has_its_own_color_keeps_it() {
        for c in [0xc42b1c, 0xffc65d, 0x107c10] {
            assert_eq!(fill_with(c, 0xe81123, true), c);
            assert_eq!(ink_with(c, 0xe81123, true), c);
        }
    }
}
