//! What is chosen of the desktop and of Start. It is in the registry, where the settings window of
//! windrost changes it: what Windows has too, under its names, and the rest under our own.
use super::*;
use std::sync::atomic::AtomicBool;

const WINDOWS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const DESKTOP: &str = r"Software\RustShell\Desktop";
const START: &str = r"Software\RustShell\Start";

type Value = (&'static str, &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub icons: bool,
    pub extensions: bool,
    /// Small, medium and large.
    pub size: u8,
    pub sort: u8,
    /// What is playing, in Start.
    pub playing: bool,
}
static LAST: Mutex<Option<Shown>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);

fn numbers(o: &Shown) -> [(Value, u32); 5] {
    [
        ((WINDOWS, "HideIcons"), (!o.icons).into()),
        ((WINDOWS, "HideFileExt"), (!o.extensions).into()),
        ((DESKTOP, "IconSize"), o.size.into()),
        ((DESKTOP, "Sort"), o.sort.into()),
        ((START, "ShowPlaying"), o.playing.into()),
    ]
}
/// Those that are missing or mean nothing are taken from `old`.
fn choices(old: Shown, read: impl Fn(Value) -> Option<u32>) -> Shown {
    let [icons, extensions, size, sort, playing] = numbers(&old).map(|(value, _)| read(value));
    let one_of_three = |number: Option<u32>, old: u8| match number {
        Some(number @ 0..=2) => number as u8,
        _ => old,
    };
    Shown {
        icons: icons.map_or(old.icons, |number| number == 0),
        extensions: extensions.map_or(old.extensions, |number| number == 0),
        size: one_of_three(size, old.size),
        sort: one_of_three(sort, old.sort),
        playing: playing.map_or(old.playing, |number| number != 0),
    }
}
/// What the file of the preferences says.
fn of(prefs: &Preferences, playing: bool) -> Shown {
    Shown {
        icons: !prefs.hide_desktop_icons,
        extensions: prefs.show_ext,
        size: match (prefs.small, prefs.large_desktop_icons) {
            (_, true) => 2,
            (true, _) => 0,
            _ => 1,
        },
        sort: prefs.desktop_sort.min(2),
        playing,
    }
}
fn apply(shown: Shown, prefs: &mut Preferences) {
    prefs.hide_desktop_icons = !shown.icons;
    prefs.show_ext = shown.extensions;
    prefs.small = shown.size == 0;
    prefs.large_desktop_icons = shown.size == 2;
    prefs.desktop_sort = shown.sort;
}
fn last() -> std::sync::MutexGuard<'static, Option<Shown>> {
    LAST.lock().unwrap_or_else(|e| e.into_inner())
}
/// Whether Start shows what is playing.
pub fn playing() -> bool {
    last().is_none_or(|shown| shown.playing)
}
/// Reads them for the first time. Those that are not in the registry come from the file, and are kept
/// so that the settings window shows them.
pub fn start(prefs: &mut Preferences) {
    let new = choices(of(prefs, true), options::read);
    for (value, number) in numbers(&new) {
        if options::read(value).is_none() {
            options::write(value, number);
        }
    }
    apply(new, prefs);
    *last() = Some(new);
}
/// Keeps what has been changed from the menu of the desktop.
pub fn keep(prefs: &Preferences) {
    let new = of(prefs, playing());
    let old = last().replace(new);
    let old = old.map(|old| numbers(&old));
    for (at, (value, number)) in numbers(&new).into_iter().enumerate() {
        if old.is_none_or(|old| old[at].1 != number) {
            options::write(value, number);
        }
    }
}
/// Reads them again, when a setting of the system changes.
pub fn refresh() {
    let mut last = last();
    let Some(old) = *last else {
        return;
    };
    let new = choices(old, options::read);
    if new != old {
        *last = Some(new);
        CHANGED.store(true, Ordering::Relaxed);
    }
}
/// Puts in `prefs` what has changed since the last time this was asked. The icons go back to their
/// order if it is another one or they take up another space, as from the menu of the desktop.
pub fn take_change(prefs: &mut Preferences) -> bool {
    if !CHANGED.swap(false, Ordering::Relaxed) {
        return false;
    }
    let Some(new) = *last() else {
        return false;
    };
    let old = of(prefs, new.playing);
    apply(new, prefs);
    if (old.size, old.sort) != (new.size, new.sort) {
        prefs.desk.clear();
    }
    prefs.save();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_are_read_as_they_are_written() {
        let one = Shown {
            icons: false,
            extensions: true,
            size: 2,
            sort: 1,
            playing: false,
        };
        let other = of(&Preferences::default(), true);
        for (one, other) in [(one, other), (other, one)] {
            let kept = numbers(&one);
            let read = |value| kept.iter().find(|(v, _)| *v == value).map(|(_, n)| *n);
            assert_eq!(choices(other, read), one);
            assert_eq!(choices(one, |_| None), one);
            let mut prefs = Preferences::default();
            apply(one, &mut prefs);
            assert_eq!(of(&prefs, one.playing), one);
        }
        let strange = |(path, _): Value| (path == DESKTOP).then_some(7);
        assert_eq!(choices(one, strange), one);
    }
}
