//! What is chosen for the taskbar. It is in the registry, where the settings window changes it: what
//! Windows has too is under its names and with its numbers, and the rest under our own. What is in
//! neither place comes from the file of the settings.
use super::*;
use bar::{Choices, Search, Side, When};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_BINARY,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

const WINDOWS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const OWN: &str = r"Software\RustShell\Taskbar";
const AUTO_HIDE: Value = (OWN, "AutoHide");

/// What each number of Windows stands for, in order.
const SIDES: [Side; 4] = [Side::Left, Side::Top, Side::Right, Side::Bottom];
const SEARCHES: [Search; 4] = [Search::Hidden, Search::Icon, Search::Box, Search::Label];
const GROUPS: [When; 3] = [When::Always, When::Full, When::Never];
const SMALL_ICONS: [When; 3] = [When::Always, When::Never, When::Full];

/// Those that used to be under our own names, with other numbers.
const OLD_SIDES: [Side; 4] = [Side::Bottom, Side::Top, Side::Left, Side::Right];
const OLD_SEARCHES: [Search; 4] = [Search::Hidden, Search::Icon, Search::Label, Search::Box];

static CHOICES: Mutex<Option<Choices>> = Mutex::new(None);
/// Whether the taskbar does not show the last ones yet.
static CHANGED: AtomicBool = AtomicBool::new(false);

type Value = (&'static str, &'static str);
/// How each choice is kept, with its number.
fn numbers(o: &Choices) -> [(Value, u32); 11] {
    fn at<T: PartialEq>(all: &[T], value: T) -> u32 {
        all.iter().position(|one| *one == value).unwrap_or(0) as u32
    }
    [
        ((WINDOWS, "TaskbarAl"), (!o.left).into()),
        ((WINDOWS, "TaskbarGlomLevel"), at(&GROUPS, o.combine)),
        ((WINDOWS, "TaskbarLocation"), at(&SIDES, o.side)),
        ((WINDOWS, "TaskbarSize"), o.small.into()),
        (AUTO_HIDE, o.hide.into()),
        ((SEARCH, "SearchboxTaskbarMode"), at(&SEARCHES, o.search)),
        (
            (WINDOWS, "IconSizePreference"),
            at(&SMALL_ICONS, o.small_icons),
        ),
        ((OWN, "ShowNetwork"), o.network.into()),
        ((OWN, "ShowVolume"), o.volume.into()),
        ((OWN, "ShowHiddenIcons"), o.hidden_icons.into()),
        ((OWN, "ShowBluetooth"), o.bluetooth.into()),
    ]
}
fn one_of<T: Copy>(all: &[T], number: Option<usize>, old: T) -> T {
    number.and_then(|at| all.get(at).copied()).unwrap_or(old)
}
/// `old`, with what an earlier version kept under our own names.
fn before(old: Choices, read: impl Fn(Value) -> Option<u32>) -> Choices {
    let read = |name| read((OWN, name)).map(|number| number as usize);
    Choices {
        side: one_of(&OLD_SIDES, read("Side"), old.side),
        small: read("Small").map_or(old.small, |number| number != 0),
        search: one_of(&OLD_SEARCHES, read("Search"), old.search),
        small_icons: one_of(&GROUPS, read("SmallIcons"), old.small_icons),
        ..old
    }
}
/// The choices of those numbers. Those that are missing or mean nothing are taken from `old`.
fn choices(old: Choices, read: impl Fn(Value) -> Option<u32>) -> Choices {
    let numbers = numbers(&old).map(|(value, _)| read(value).map(|number| number as usize));
    let [left, combine, side, small, hide, search, small_icons, network, volume, hidden_icons, bluetooth] =
        numbers;
    let is_on = |number: Option<usize>, old: bool| number.map_or(old, |number| number != 0);
    Choices {
        side: one_of(&SIDES, side, old.side),
        search: one_of(&SEARCHES, search, old.search),
        left: !is_on(left, !old.left),
        small: is_on(small, old.small),
        hide: is_on(hide, old.hide),
        combine: one_of(&GROUPS, combine, old.combine),
        small_icons: one_of(&SMALL_ICONS, small_icons, old.small_icons),
        network: is_on(network, old.network),
        volume: is_on(volume, old.volume),
        hidden_icons: is_on(hidden_icons, old.hidden_icons),
        bluetooth: is_on(bluetooth, old.bluetooth),
    }
}
pub fn read((path, name): Value) -> Option<u32> {
    let (mut number, mut size) = (0u32, 4u32);
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ui::wide(path).as_ptr(),
            ui::wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut number).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(number)
}
/// Whether the taskbar of Windows hides, which it keeps together with its place.
fn windows_hides() -> Option<bool> {
    const PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3";
    let mut data = [0u8; 256];
    let mut size = data.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ui::wide(PATH).as_ptr(),
            ui::wide("Settings").as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| hides(&data[..size as usize]))?
}
/// The first number is the size of all of it, and the third one the state, as in `ABM_GETSTATE`.
fn hides(data: &[u8]) -> Option<bool> {
    let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    (number(0)? as usize == data.len()).then_some(number(8)? & 1 != 0)
}
/// What is kept of the taskbar: first what Windows says.
fn read_kept(value: Value) -> Option<u32> {
    if value == AUTO_HIDE {
        if let Some(hides) = windows_hides() {
            return Some(hides.into());
        }
    }
    read(value)
}
pub fn write((path, name): Value, number: u32) {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            ui::wide(path).as_ptr(),
            ui::wide(name).as_ptr(),
            REG_DWORD,
            (&raw const number).cast(),
            4,
        );
    }
}
pub fn text((path, name): (&str, &str)) -> Option<String> {
    // The longest path there can be.
    let mut buffer = vec![0u16; 32768];
    let mut size = buffer.len() as u32 * 2;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ui::wide(path).as_ptr(),
            ui::wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| from_wide(&buffer))
}
pub fn write_text((path, name): (&str, &str), text: &str) {
    let text = wide(text);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            ui::wide(path).as_ptr(),
            ui::wide(name).as_ptr(),
            REG_SZ,
            text.as_ptr().cast(),
            text.len() as u32 * 2,
        );
    }
}
fn kept() -> std::sync::MutexGuard<'static, Option<Choices>> {
    CHOICES.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn current() -> Choices {
    kept().unwrap_or_default()
}
/// Reads them for the first time. Those that are not in the registry come from `old`, which was in
/// the file of the settings, and are kept so that the settings window shows them.
pub fn start(old: Choices) {
    let new = choices(before(old, read), read_kept);
    for (value, number) in numbers(&new) {
        if read_kept(value).is_none() {
            write(value, number);
        }
    }
    *kept() = Some(new);
}
/// Reads them again, when a setting of the system changes.
pub fn refresh() {
    let mut kept = kept();
    let old = kept.unwrap_or_default();
    let new = choices(old, read_kept);
    if new != old {
        *kept = Some(new);
        CHANGED.store(true, Ordering::Relaxed);
    }
}
/// Whether they have changed since the last time this was asked.
pub fn take_change() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_are_read_as_they_are_written() {
        let all = Choices {
            side: Side::Right,
            search: Search::Label,
            left: true,
            small: true,
            hide: true,
            combine: When::Never,
            small_icons: When::Always,
            network: false,
            volume: false,
            hidden_icons: false,
            bluetooth: false,
        };
        for (one, other) in [(all, Choices::default()), (Choices::default(), all)] {
            let kept = numbers(&one);
            let read = |value| kept.iter().find(|(v, _)| *v == value).map(|(_, n)| *n);
            assert_eq!(choices(other, read), one);
            assert_eq!(choices(one, |_| None), one);
        }
        // What nobody knows changes nothing.
        let strange = |(path, _): Value| (path != OWN).then_some(9);
        assert_eq!(choices(all, strange).side, Side::Right);
        assert_eq!(choices(all, strange).search, Search::Label);
    }
    #[test]
    fn the_numbers_are_those_of_windows() {
        let read = |value: Value| match value.1 {
            "TaskbarLocation" => Some(1),
            "SearchboxTaskbarMode" => Some(3),
            "IconSizePreference" => Some(1),
            "TaskbarAl" => Some(0),
            _ => None,
        };
        let new = choices(Choices::default(), read);
        assert_eq!(new.side, Side::Top);
        assert_eq!(new.search, Search::Label);
        assert_eq!(new.small_icons, When::Never);
        assert!(new.left);
    }
    #[test]
    fn what_was_ours_before_is_still_valid() {
        let read = |value: Value| match value {
            (OWN, "Side") => Some(3),
            (OWN, "Search") => Some(2),
            (OWN, "SmallIcons") => Some(2),
            _ => None,
        };
        let old = before(Choices::default(), read);
        assert_eq!(old.side, Side::Right);
        assert_eq!(old.search, Search::Label);
        assert_eq!(old.small_icons, When::Never);
        // But Windows goes first.
        let windows = |value: Value| (value.1 == "TaskbarLocation").then_some(0);
        assert_eq!(choices(old, windows).side, Side::Left);
    }
    #[test]
    fn hiding_is_read_from_the_place_of_the_taskbar() {
        let mut data = [0u8; 48];
        data[0] = 48;
        data[8] = 2;
        assert_eq!(hides(&data), Some(false));
        data[8] = 3;
        assert_eq!(hides(&data), Some(true));
        assert_eq!(hides(&data[..40]), None);
        assert_eq!(hides(&[]), None);
    }
}
