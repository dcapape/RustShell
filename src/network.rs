use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
use std::time::{Duration, Instant};
use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub name: String,
    pub kind: u8,
    pub level: i32,
    pub bars: Option<u8>,
}
static STATE: OnceLock<Mutex<Status>> = OnceLock::new();
static LAST: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);
fn profile(p: ConnectionProfile) -> Status {
    let level = p.GetNetworkConnectivityLevel().map(|v| v.0).unwrap_or(0);
    let kind = if p.IsWlanConnectionProfile().unwrap_or(false) {
        1
    } else if p.IsWwanConnectionProfile().unwrap_or(false) {
        2
    } else {
        3
    };
    let name = p
        .GetNetworkNames()
        .ok()
        .and_then(|v| v.GetAt(0).ok())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| p.ProfileName().ok().map(|s| s.to_string()))
        .unwrap_or_default();
    let bars = if kind == 1 {
        p.GetSignalBars().and_then(|v| v.Value()).ok()
    } else {
        None
    };
    Status {
        name,
        kind,
        level,
        bars,
    }
}
/// What the older functions of Windows say, where there are no connection profiles, as in windrost: only
/// whether there is a way out.
fn way_out() -> Status {
    use windows_sys::Win32::Networking::WinInet::InternetGetConnectedState;
    const NETWORK: u8 = 3;
    let mut flags = 0;
    if unsafe { InternetGetConnectedState(&mut flags, 0) } == 0 {
        return Status::default();
    }
    Status {
        kind: NETWORK,
        level: NetworkConnectivityLevel::InternetAccess.0,
        ..Status::default()
    }
}
/// Nothing if the system has no connection profiles.
fn query() -> Option<Status> {
    use windows_sys::Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    };
    let lib = unsafe { LoadLibraryW(super::wide("combase.dll").as_ptr()) };
    if lib.is_null() {
        return None;
    }
    let (init, uninit) = unsafe {
        (
            GetProcAddress(lib, b"RoInitialize\0".as_ptr()),
            GetProcAddress(lib, b"RoUninitialize\0".as_ptr()),
        )
    };
    let (Some(init), Some(uninit)) = (init, uninit) else {
        unsafe {
            FreeLibrary(lib);
        }
        return None;
    };
    let init: unsafe extern "system" fn(u32) -> i32 = unsafe { std::mem::transmute(init) };
    let uninit: unsafe extern "system" fn() = unsafe { std::mem::transmute(uninit) };
    if unsafe { init(1) } < 0 {
        unsafe {
            FreeLibrary(lib);
        }
        return None;
    }
    let result = (|| {
        if let Ok(p) = NetworkInformation::GetInternetConnectionProfile() {
            let s = profile(p);
            if s.level == NetworkConnectivityLevel::InternetAccess.0 {
                return Some(s);
            }
        }
        let list = NetworkInformation::GetConnectionProfiles().ok()?;
        let mut best = Status::default();
        for i in 0..list.Size().unwrap_or(0) {
            if let Ok(p) = list.GetAt(i) {
                let s = profile(p);
                if s.level > best.level {
                    best = s;
                }
            }
        }
        Some(best)
    })();
    unsafe {
        uninit();
        FreeLibrary(lib);
    }
    result
}
pub fn status() -> Status {
    STATE.get_or_init(Default::default).lock().unwrap().clone()
}
pub fn refresh() -> bool {
    let last = LAST.get_or_init(Default::default);
    if let Ok(mut last) = last.lock() {
        if last.is_none_or(|t| t.elapsed() > Duration::from_secs(4))
            && !BUSY.swap(true, Ordering::AcqRel)
        {
            *last = Some(Instant::now());
            std::thread::spawn(|| {
                let next = query().unwrap_or_else(way_out);
                let mut state = STATE.get_or_init(Default::default).lock().unwrap();
                if *state != next {
                    *state = next;
                    CHANGED.store(true, Ordering::Release);
                }
                BUSY.store(false, Ordering::Release);
            });
        }
    }
    CHANGED.swap(false, Ordering::AcqRel)
}
pub fn online() -> bool {
    status().level == 3
}
pub fn glyph() -> &'static str {
    let s = status();
    if s.level == 0 {
        "\u{e968}"
    } else if s.kind == 1 {
        "\u{e701}"
    } else {
        "\u{e839}"
    }
}
