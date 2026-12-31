//! The night light of windrost, which turns on and off at the chosen hours. The system knows how; it
//! only needs someone who is always there to ask it to look at the clock.
use super::*;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

/// Called twice a second. It looks at the clock every five.
pub fn follow() {
    const TURNS: u32 = 10;
    static CALLS: AtomicU32 = AtomicU32::new(0);
    static FOLLOW: OnceLock<Option<unsafe extern "system" fn()>> = OnceLock::new();
    if CALLS.fetch_add(1, Ordering::Relaxed) % TURNS != 0 {
        return;
    }
    let follow = FOLLOW.get_or_init(|| unsafe {
        let module = GetModuleHandleW(wide("user32.dll").as_ptr());
        // Windows does not have it, and does this by itself.
        let address = GetProcAddress(module, c"MiosFollowNightLight".as_ptr().cast());
        address.map(|address| std::mem::transmute(address))
    });
    if let Some(follow) = follow {
        unsafe { follow() };
    }
}
