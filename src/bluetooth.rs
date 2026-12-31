//! The Bluetooth radio and the paired devices, which the taskbar shows if there is a radio. What
//! Windows does not let programs do, which is turning it on and connecting, windrost gives with
//! functions of its own.
use super::*;
use std::ffi::{c_void, CStr};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Power {
    /// There is no radio. In Windows it may also be off.
    #[default]
    Missing,
    Off,
    /// Being turned on, which takes a moment.
    Starting,
    On,
    Broken,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device {
    address: u64,
    name: String,
    is_connected: bool,
    /// It has something that is used here, so it can be connected.
    is_useful: bool,
}
#[derive(Clone, Default, PartialEq, Eq)]
struct Status {
    power: Power,
    devices: Vec<Device>,
}

struct Shown {
    status: Status,
    last: Option<Instant>,
    /// The device that is being connected, or disconnected if it is false.
    working: Option<(u64, bool)>,
}
static STATE: Mutex<Shown> = Mutex::new(Shown {
    status: Status {
        power: Power::Missing,
        devices: Vec::new(),
    },
    last: None,
    working: None,
});
static BUSY: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, Shown> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `BLUETOOTH_DEVICE_INFO`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    size: u32,
    address: u64,
    class: u32,
    is_connected: i32,
    is_remembered: i32,
    is_authenticated: i32,
    times: [[u16; 8]; 2],
    name: [u16; 248],
}
const _: () = assert!(size_of::<Record>() == 560);
impl Record {
    fn new() -> Self {
        Self {
            size: size_of::<Self>() as u32,
            ..unsafe { zeroed() }
        }
    }
}
/// `BLUETOOTH_DEVICE_SEARCH_PARAMS`.
#[repr(C)]
struct Search {
    size: u32,
    with_authenticated: i32,
    with_remembered: i32,
    with_unknown: i32,
    with_connected: i32,
    is_new: i32,
    timeout: u8,
    radio: HANDLE,
}

/// A function of the library, or one of those of windrost. `T` has to be its type.
unsafe fn function<T: Copy>(module: HMODULE, name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    let address = GetProcAddress(module, name.as_ptr().cast())?;
    Some(std::mem::transmute_copy(&address))
}
unsafe fn own<T: Copy>(name: &CStr) -> Option<T> {
    function(GetModuleHandleW(wide("kernel32.dll").as_ptr()), name)
}
fn library() -> HMODULE {
    static LIBRARY: OnceLock<usize> = OnceLock::new();
    let load = || unsafe {
        let name = wide("bluetoothapis.dll");
        LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) as usize
    };
    *LIBRARY.get_or_init(load) as HMODULE
}

unsafe fn power() -> Power {
    if let Some(get) = own::<unsafe extern "system" fn() -> u32>(c"MiosGetBluetooth") {
        return match get() {
            0 => Power::Missing,
            1 => Power::Off,
            2 => Power::Starting,
            3 => Power::On,
            _ => Power::Broken,
        };
    }
    type First = unsafe extern "system" fn(*const u32, *mut HANDLE) -> HANDLE;
    type Close = unsafe extern "system" fn(HANDLE) -> i32;
    let library = library();
    if library.is_null() {
        return Power::Missing;
    }
    let first = function::<First>(library, c"BluetoothFindFirstRadio");
    let close = function::<Close>(library, c"BluetoothFindRadioClose");
    let (Some(first), Some(close)) = (first, close) else {
        return Power::Missing;
    };
    let mut radio = null_mut();
    let search = first(&(size_of::<u32>() as u32), &mut radio);
    if search.is_null() {
        return Power::Missing;
    }
    close(search);
    CloseHandle(radio);
    Power::On
}
unsafe fn paired() -> Option<Vec<Device>> {
    type First = unsafe extern "system" fn(*const Search, *mut Record) -> HANDLE;
    type Next = unsafe extern "system" fn(HANDLE, *mut Record) -> i32;
    type Close = unsafe extern "system" fn(HANDLE) -> i32;
    type List = unsafe extern "system" fn(HANDLE, *const Record, *mut u32, *mut c_void) -> u32;
    let library = library();
    if library.is_null() {
        return None;
    }
    let first = function::<First>(library, c"BluetoothFindFirstDevice")?;
    let next = function::<Next>(library, c"BluetoothFindNextDevice")?;
    let close = function::<Close>(library, c"BluetoothFindDeviceClose")?;
    let list = function::<List>(library, c"BluetoothEnumerateInstalledServices")?;
    // Those that are already known: it does not make the radio look for them.
    let search = Search {
        size: size_of::<Search>() as u32,
        with_authenticated: 1,
        with_remembered: 1,
        with_unknown: 0,
        with_connected: 1,
        is_new: 0,
        timeout: 0,
        radio: null_mut(),
    };
    let (mut all, mut record) = (Vec::new(), Record::new());
    let found = first(&search, &mut record);
    if found.is_null() {
        return Some(all);
    }
    loop {
        if record.is_remembered != 0 {
            let mut services = 0;
            list(null_mut(), &record, &mut services, null_mut());
            all.push(Device {
                address: record.address,
                name: name(&record),
                is_connected: record.is_connected != 0,
                is_useful: services > 0,
            });
        }
        record = Record::new();
        if next(found, &mut record) == 0 {
            break;
        }
    }
    close(found);
    all.sort_by_cached_key(|device| (device.name.to_lowercase(), device.address));
    Some(all)
}
/// Its name or, if it has not said it, its address.
fn name(record: &Record) -> String {
    let end = record.name.iter().position(|c| *c == 0);
    let text = String::from_utf16_lossy(&record.name[..end.unwrap_or(record.name.len())]);
    match text.trim() {
        "" => {
            let bytes = &record.address.to_be_bytes()[2..];
            let pairs: Vec<_> = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
            pairs.join(":")
        }
        text => text.to_string(),
    }
}
fn query() -> Status {
    let power = unsafe { power() };
    Status {
        power,
        devices: match power {
            Power::On => unsafe { paired() }.unwrap_or_default(),
            _ => Vec::new(),
        },
    }
}

/// Reads it again every few seconds, from another thread. Says whether what the taskbar shows has
/// changed.
pub fn refresh() -> bool {
    let is_old = |last: Option<Instant>| last.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
    if is_old(state().last) && !BUSY.swap(true, Ordering::AcqRel) {
        state().last = Some(Instant::now());
        std::thread::spawn(|| {
            let next = query();
            let mut state = state();
            if state.status != next {
                state.status = next;
                CHANGED.store(true, Ordering::Release);
            }
            BUSY.store(false, Ordering::Release);
        });
    }
    CHANGED.swap(false, Ordering::AcqRel)
}
/// Whether there is a radio.
pub fn is_shown() -> bool {
    state().status.power != Power::Missing
}
/// Whether it is on, and whether something is connected.
pub fn is_on() -> (bool, bool) {
    let status = &state().status;
    let is_connected = status.devices.iter().any(|device| device.is_connected);
    (status.power == Power::On, is_connected)
}

fn turn(is_on: bool) {
    unsafe {
        if let Some(set) = own::<unsafe extern "system" fn(i32) -> i32>(c"MiosSetBluetooth") {
            set(is_on.into());
        }
    }
    state().last = None;
}
/// It may take a few seconds: it is done in another thread.
fn connect(device: &Device) {
    type Connect = unsafe extern "system" fn(u64, i32) -> u32;
    let (address, is_wanted) = (device.address, !device.is_connected);
    let Some(connect) = (unsafe { own::<Connect>(c"MiosConnectBluetooth") }) else {
        return;
    };
    state().working = Some((address, is_wanted));
    std::thread::spawn(move || {
        let error = unsafe { connect(address, is_wanted.into()) };
        {
            let mut state = state();
            (state.working, state.last) = (None, None);
        }
        if error != 0 && is_wanted {
            message("Cihaza bağlanılamadı. Açık ve yakında olduğundan emin olun.");
        }
    });
}

/// What is said of a device next to its name.
fn describe(device: &Device, working: Option<(u64, bool)>) -> &'static str {
    match working {
        Some((address, true)) if address == device.address => "Bağlanıyor…",
        Some((address, false)) if address == device.address => "Bağlantı kesiliyor…",
        _ if device.is_connected => "Bağlı",
        _ => "",
    }
}
/// The menu of its icon: turning it on and off, the paired devices, and its settings.
pub unsafe fn show_menu(hwnd: HWND) {
    const POWER: usize = 1;
    const SETTINGS: usize = 2;
    const DEVICES: usize = 10;
    let (status, working) = {
        let state = state();
        (state.status.clone(), state.working)
    };
    // Windows does not let programs do either of the two.
    let can_change = own::<usize>(c"MiosSetBluetooth").is_some();
    let menu = CreatePopupMenu();
    let add = |flags, id, text: &[u16]| {
        AppendMenuW(menu, MF_STRING | flags, id, text.as_ptr());
    };
    let line = || {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    };
    let check = |is_so| if is_so { MF_CHECKED } else { 0 };
    let gray = |is_so| if is_so { MF_GRAYED } else { 0 };
    let is_on = status.power != Power::Off;
    let flags = check(is_on && can_change) | gray(!can_change);
    add(flags, POWER, &wide("Bluetooth"));
    line();
    for (index, device) in status.devices.iter().enumerate() {
        let mut text = device.name.replace('&', "&&").replace('\t', " ");
        let state = describe(device, working);
        if !state.is_empty() {
            text = format!("{text}\t{}", ui::tr(state));
        }
        let can_press =
            can_change && working.is_none() && (device.is_useful || device.is_connected);
        let flags = check(device.is_connected) | gray(!can_press);
        add(flags, DEVICES + index, &wide(&text));
    }
    let nothing = match status.power {
        Power::Broken => Some("Bluetooth bağdaştırıcısı yanıt vermiyor"),
        Power::On if status.devices.is_empty() => Some("Eşleştirilmiş cihaz yok"),
        _ => None,
    };
    if let Some(text) = nothing {
        add(MF_GRAYED, 0, &ui::wide(text));
    }
    if nothing.is_some() || !status.devices.is_empty() {
        line();
    }
    add(0, SETTINGS, &ui::wide("Bluetooth ayarları"));
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(menu);
    match choice {
        POWER => turn(!is_on),
        SETTINGS => {
            platform::shell_open("ms-settings:bluetooth", "", "");
        }
        _ => {
            let index = choice.checked_sub(DEVICES);
            if let Some(device) = index.and_then(|index| status.devices.get(index)) {
                connect(device);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_device_without_a_name_shows_its_address() {
        let mut record = Record::new();
        record.address = 0x0002_5b00_10ff;
        assert_eq!(name(&record), "00:02:5B:00:10:FF");
        record.name[..3].copy_from_slice(&[b'A'.into(), b'b'.into(), b' '.into()]);
        assert_eq!(name(&record), "Ab");
    }
    #[test]
    fn it_says_what_is_being_done() {
        let device = Device {
            address: 5,
            name: "A".into(),
            is_connected: true,
            is_useful: true,
        };
        assert_eq!(describe(&device, None), "Bağlı");
        assert_eq!(describe(&device, Some((6, true))), "Bağlı");
        assert_eq!(describe(&device, Some((5, false))), "Bağlantı kesiliyor…");
    }
}
