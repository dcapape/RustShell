//! The keyboard layout in use, which the taskbar shows when there are several to choose from.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};

/// The one that was drawn, or zero with only one.
static SHOWN: AtomicUsize = AtomicUsize::new(0);

fn all() -> Vec<usize> {
    unsafe {
        let count = GetKeyboardLayoutList(0, null_mut()).max(0);
        let mut all: Vec<HKL> = vec![null_mut(); count as usize];
        let count = GetKeyboardLayoutList(count, all.as_mut_ptr()).max(0);
        all.truncate(count as usize);
        all.into_iter().map(|layout| layout as usize).collect()
    }
}
/// That of the window that gets the keys: in Windows each thread has its own.
fn current() -> usize {
    unsafe {
        let thread = GetWindowThreadProcessId(tasks::foreground() as HWND, null_mut());
        GetKeyboardLayout(thread) as usize
    }
}
/// Reads it again. Says whether what the taskbar shows changes.
pub fn refresh() -> bool {
    let now = if all().len() > 1 { current() } else { 0 };
    SHOWN.swap(now, Ordering::Relaxed) != now
}
pub fn is_shown() -> bool {
    SHOWN.load(Ordering::Relaxed) != 0
}
fn language(layout: usize) -> usize {
    layout & 0xffff
}
/// Three letters of its language, and which one it is if there are several with the same one.
pub fn label() -> String {
    /// `LOCALE_SOPENTYPELANGUAGETAG`: the three letters that Windows shows.
    const SHORT_NAME: u32 = 0x7a;
    let shown = SHOWN.load(Ordering::Relaxed);
    let name = |kind: u32| {
        let mut text = [0u16; 16];
        let size = unsafe {
            let number = language(shown) as u32;
            GetLocaleInfoW(number, kind, text.as_mut_ptr(), text.len() as i32)
        };
        let text = String::from_utf16_lossy(&text[..(size.max(1) - 1) as usize]);
        text.trim().to_uppercase()
    };
    let mut label = name(SHORT_NAME);
    if label.is_empty() {
        label = name(LOCALE_SISO639LANGNAME);
    }
    label + &place(&all(), shown)
}
fn place(all: &[usize], shown: usize) -> String {
    let same = all.iter().filter(|one| language(**one) == language(shown));
    let same: Vec<_> = same.collect();
    match same.iter().position(|one| **one == shown) {
        Some(at) if same.len() > 1 => format!("{}", at + 1),
        _ => String::new(),
    }
}
/// The one after that one, going back to the first one after the last one.
fn after(all: &[usize], shown: usize) -> Option<usize> {
    let at = all.iter().position(|one| *one == shown);
    let next = at.map_or(0, |at| at + 1);
    all.get(next).or(all.first()).copied()
}
/// Asks the window that gets the keys to use the next one, as the keys that change it do.
pub fn next() {
    let Some(next) = after(&all(), current()) else {
        return;
    };
    let front = tasks::foreground() as HWND;
    unsafe {
        if front.is_null() {
            ActivateKeyboardLayout(next as HKL, 0);
        } else {
            PostMessageW(front, WM_INPUTLANGCHANGEREQUEST, 0, next as LPARAM);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_take_turns() {
        let all = [0x040a_0c0a, 0x0407_0407, 0x0409_0409];
        assert_eq!(after(&all, all[0]), Some(all[1]));
        assert_eq!(after(&all, all[2]), Some(all[0]));
        assert_eq!(after(&all, 1), Some(all[0]));
        assert_eq!(after(&[], 1), None);
    }
    #[test]
    fn two_of_a_language_are_told_apart() {
        let all = [0x0409_0409, 0x0407_0407, 0xf001_0409];
        assert_eq!(place(&all, all[0]), "1");
        assert_eq!(place(&all, all[1]), "");
        assert_eq!(place(&all, all[2]), "2");
    }
}
