use super::*;
pub struct Fit {
    hwnd: isize,
    pid: u32,
    original: RECT,
    fitted: RECT,
}
fn close(a: RECT, b: RECT) -> bool {
    (a.left - b.left).abs() <= 3
        && (a.top - b.top).abs() <= 3
        && (a.right - b.right).abs() <= 3
        && (a.bottom - b.bottom).abs() <= 3
}
unsafe fn place(h: HWND, r: RECT) -> bool {
    SetWindowPos(
        h,
        null_mut(),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
    ) != 0
}
pub fn restore(fit: &mut Option<Fit>) {
    unsafe {
        if let Some(f) = fit.take() {
            let mut rect: RECT = zeroed();
            let h = f.hwnd as HWND;
            if IsWindow(h) != 0
                && tasks::pid(h) == f.pid
                && GetWindowRect(h, &mut rect) != 0
                && close(rect, f.fitted)
            {
                place(h, f.original);
            }
        }
    }
}
pub fn update(fit: &mut Option<Fit>, choices: bar::Choices, video: bool) {
    unsafe {
        let fg = GetForegroundWindow();
        if let Some(f) = fit.as_ref() {
            let mut rect: RECT = zeroed();
            let h = f.hwnd as HWND;
            if fg != h || video {
                restore(fit);
            } else if IsWindow(h) == 0
                || tasks::pid(h) != f.pid
                || GetWindowRect(h, &mut rect) == 0
                || !close(rect, f.fitted)
            {
                *fit = None;
            } else {
                return;
            }
        }
        if video
            || choices.hide
            || fg.is_null()
            || !tasks::fullscreen()
            || switcher::GAME_BLOCK.load(Ordering::Acquire)
        {
            return;
        }
        let mut original: RECT = zeroed();
        if GetWindowRect(fg, &mut original) == 0 {
            return;
        }
        let (w, h) = screen();
        let area = choices.usable(w, h).raw();
        let fitted = RECT {
            left: original.left.max(area.left),
            top: original.top.max(area.top),
            right: original.right.min(area.right),
            bottom: original.bottom.min(area.bottom),
        };
        if close(original, fitted) || fitted.right - fitted.left < px(100) {
            return;
        }
        if fitted.bottom - fitted.top < px(100) {
            return;
        }
        let pid = tasks::pid(fg);
        if place(fg, fitted) {
            *fit = Some(Fit {
                hwnd: fg as isize,
                pid,
                original,
                fitted,
            });
        }
    }
}
