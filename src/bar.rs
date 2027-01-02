//! The Windows style taskbar: where it is, where each part goes, how it looks and its menu.
use super::*;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU8};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Side {
    Bottom,
    Top,
    Left,
    Right,
}
impl Side {
    pub fn is_vertical(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Search {
    Hidden,
    Icon,
    Label,
    Box,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum When {
    Never,
    Always,
    Full,
}
/// What the person chooses of the taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub side: Side,
    pub search: Search,
    pub left: bool,
    pub small: bool,
    pub hide: bool,
    pub combine: When,
    pub small_icons: When,
    pub network: bool,
    pub volume: bool,
    pub hidden_icons: bool,
    /// Only if there is a radio.
    pub bluetooth: bool,
}
impl Default for Choices {
    fn default() -> Self {
        Self {
            side: Side::Bottom,
            search: Search::Box,
            left: false,
            small: false,
            hide: false,
            combine: When::Always,
            small_icons: When::Full,
            network: true,
            volume: true,
            hidden_icons: true,
            bluetooth: true,
        }
    }
}
impl Choices {
    pub fn thickness(&self) -> i32 {
        match (self.side.is_vertical(), self.small) {
            (false, false) => BAR,
            (false, true) => 34,
            (true, false) => 70,
            (true, true) => 48,
        }
    }
    /// The whole taskbar in a screen of that size.
    pub fn place(&self, w: i32, h: i32) -> R {
        let t = self.thickness();
        match self.side {
            Side::Bottom => r(0, h - t, w, t),
            Side::Top => r(0, 0, w, t),
            Side::Left => r(0, 0, t, h),
            Side::Right => r(w - t, 0, t, h),
        }
    }
    /// What it leaves for the windows.
    pub fn usable(&self, w: i32, h: i32) -> R {
        let t = self.thickness();
        match self.side {
            _ if self.hide => r(0, 0, w, h),
            Side::Bottom => r(0, 0, w, h - t),
            Side::Top => r(0, t, w, h - t),
            Side::Left => r(t, 0, w - t, h),
            Side::Right => r(0, 0, w - t, h),
        }
    }
}

/// Where the taskbar is, for the panels that come out of it.
static SIDE: AtomicU8 = AtomicU8::new(0);
pub fn set_side(side: Side) {
    SIDE.store(side as u8, Ordering::Relaxed);
}
/// The panels grow down from a taskbar at the top.
pub fn grows_down() -> bool {
    SIDE.load(Ordering::Relaxed) == Side::Top as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Weather,
    Start,
    Search,
    Slot(usize),
    /// The arrow of the icons that do not fit.
    Hidden,
    /// An icon of the notification area.
    Tray(usize),
    /// The layout of the keyboard.
    Keyboard,
    Bluetooth,
    Network,
    Volume,
    Clock,
    Desktop,
}
pub struct Layout {
    pub parts: Vec<(Part, R)>,
    pub slots: Vec<tasks::Slot>,
    /// Side of the icons.
    pub icon: i32,
    pub labels: bool,
    /// Whether a slot stands for all the windows of its program.
    pub combined: bool,
}
impl Layout {
    /// `length` is the long side. `combined` has one slot for each program.
    pub fn new(
        o: &Choices,
        length: i32,
        // How many icons of the notification area, and whether there are more.
        (tray, more): (usize, bool),
        // How long the clock is, if it shows.
        clock: Option<i32>,
        // Whether there are several layouts to choose from, and whether there is Bluetooth.
        (keyboard, bluetooth): (bool, bool),
        separate: Vec<tasks::Slot>,
        combined: Vec<tasks::Slot>,
    ) -> Self {
        const LABEL: i32 = 160;
        const GAP: i32 = 6;
        let vertical = o.side.is_vertical();
        let t = o.thickness();
        let at = |from: i32, size: i32, margin: i32| {
            if vertical {
                r(margin, from, t - margin * 2, size)
            } else {
                r(from, margin, size, t - margin * 2)
            }
        };
        let mut parts = Vec::new();
        // From the end: the desktop, the clock and the tray.
        let mut end = length - 8;
        parts.push((Part::Desktop, at(end, 8, 0)));
        if let Some(clock) = clock {
            end -= clock;
            parts.push((Part::Clock, at(end, clock, 4)));
        }
        if o.volume {
            end -= 30;
            parts.push((Part::Volume, at(end, 30, 4)));
        }
        if o.network {
            end -= 30;
            parts.push((Part::Network, at(end, 30, 4)));
        }
        if bluetooth && o.bluetooth {
            end -= 30;
            parts.push((Part::Bluetooth, at(end, 30, 4)));
        }
        if keyboard {
            let size = if vertical { 26 } else { 36 };
            end -= size;
            parts.push((Part::Keyboard, at(end, size, 4)));
        }
        for i in (0..tray).rev() {
            end -= 26;
            parts.push((Part::Tray(i), at(end, 26, 4)));
        }
        if more {
            end -= 24;
            parts.push((Part::Hidden, at(end, 24, 4)));
        }
        let weather = match (vertical, o.small) {
            (true, false) => 48,
            (true, true) => 40,
            (false, false) => 136,
            (false, true) => 78,
        };
        let mut limit = 4;
        if o.left {
            end -= weather + 4;
            parts.push((Part::Weather, at(end, weather, 4)));
        } else {
            parts.push((Part::Weather, at(limit, weather, 4)));
            limit += weather + 4;
        }
        // The rest: start, search and the windows.
        let button = if o.small { 34 } else { 44 };
        let search = match o.search {
            Search::Hidden => 0,
            _ if vertical => button,
            Search::Icon => button,
            Search::Label => 96,
            Search::Box => 184,
        };
        let room = end - GAP * 2 - limit - button - search;
        let tight = if o.small { 30 } else { 34 };
        let size_of = |slot: &tasks::Slot, cell: i32, label: i32| {
            if slot.hwnd.is_some() {
                label.max(cell)
            } else {
                cell
            }
        };
        let total = |slots: &[tasks::Slot], cell, label| -> i32 {
            slots.iter().map(|slot| size_of(slot, cell, label)).sum()
        };
        let mut label = if vertical || o.combine == When::Always {
            0
        } else {
            LABEL
        };
        let is_combined = match o.combine {
            When::Never => false,
            When::Always => true,
            When::Full => total(&separate, button, label) > room,
        };
        let mut slots = if is_combined {
            label = 0;
            combined
        } else {
            separate
        };
        let mut cell = match o.small_icons {
            When::Always => tight,
            _ => button,
        };
        if label > 0 && total(&slots, cell, label) > room {
            // As narrow as it takes, while the text says something.
            let open = slots.iter().filter(|slot| slot.hwnd.is_some()).count() as i32;
            let others = (slots.len() as i32 - open) * cell;
            label = (room - others) / open.max(1);
            if label < cell + 24 {
                label = 0;
            }
        }
        if o.small_icons == When::Full && total(&slots, cell, label) > room {
            cell = tight;
        }
        while total(&slots, cell, label) > room && slots.pop().is_some() {}
        let used = button + search + total(&slots, cell, label);
        let mut from = if o.left {
            limit
        } else {
            ((length - used) / 2).min(end - GAP - used).max(limit)
        };
        parts.push((Part::Start, at(from, button - 2, 3)));
        from += button;
        if search > 0 {
            let margin = if search == button {
                3
            } else {
                (t - 32).max(8) / 2
            };
            parts.push((Part::Search, at(from, search - 6, margin)));
            from += search;
        }
        for (i, slot) in slots.iter().enumerate() {
            let size = size_of(slot, cell, label);
            parts.push((Part::Slot(i), at(from, size - 2, 3)));
            from += size;
        }
        Self {
            parts,
            slots,
            icon: if cell == tight || o.small { 20 } else { 26 },
            labels: label > 0,
            combined: is_combined,
        }
    }
    pub fn part(&self, x: i32, y: i32) -> Option<(Part, R)> {
        self.parts.iter().find(|(_, b)| b.has(x, y)).copied()
    }
    pub fn place(&self, part: Part) -> Option<R> {
        self.parts.iter().find(|(p, _)| *p == part).map(|(_, b)| *b)
    }
}

impl App {
    pub fn choices(&self) -> Choices {
        options::current()
    }
    pub fn bar_layout(&self) -> Layout {
        let (w, h) = screen();
        let choices = self.choices();
        let program = |slot: &tasks::Slot| {
            let task = self.tasks.iter().find(|t| Some(t.hwnd) == slot.hwnd);
            task.map(switcher::group_key)
        };
        // The windows of a program go together.
        let mut separate: Vec<tasks::Slot> = Vec::new();
        let mut combined = Vec::new();
        for slot in tasks::slots(&self.pins, &self.tasks) {
            let own = program(&slot);
            let last = separate
                .iter()
                .rposition(|other| own.is_some() && program(other) == own);
            match last {
                Some(i) => separate.insert(i + 1, slot),
                None => {
                    combined.push(slot.clone());
                    separate.push(slot);
                }
            }
        }
        let length = if choices.side.is_vertical() { h } else { w };
        let tray = tray::split(choices.hidden_icons);
        let clock = clock::length(choices.side.is_vertical(), choices.small);
        let more = (layouts::is_shown(), bluetooth::is_shown());
        Layout::new(&choices, length, tray, clock, more, separate, combined)
    }
    /// Where a panel of that size goes, beside the taskbar and as near that point of it as it
    /// can be.
    pub fn beside_bar(&self, w: i32, h: i32, middle: i32) -> (i32, i32) {
        const GAP: i32 = 6;
        let (sw, sh) = screen();
        let across = (middle - w / 2).min(sw - w - 10).max(0);
        let down = (middle - h / 2).min(sh - h - 10).max(0);
        if self.settings.options.mac_bar {
            return (across, (sh - self.bar_height() - h - GAP).max(0));
        }
        let choices = self.choices();
        let t = choices.thickness() + GAP;
        match choices.side {
            Side::Bottom => (across, (sh - t - h).max(0)),
            Side::Top => (across, t),
            Side::Left => (t, down),
            Side::Right => ((sw - t - w).max(0), down),
        }
    }
    /// The point of the taskbar a part is at, for `beside_bar`.
    pub fn bar_middle(&self, part: Part) -> i32 {
        let (sw, _) = screen();
        match self.bar_layout().place(part) {
            Some(b) if self.choices().side.is_vertical() => b.y + b.h / 2,
            Some(b) => b.x + b.w / 2,
            None => sw / 2,
        }
    }
    /// Places the taskbar again: the screen has another size, or has had it for a moment.
    pub fn screen_changed(&mut self) {
        if let Some((_, size)) = &mut self.bar_place {
            *size = (0, 0);
        }
        self.bar_shape = (false, 0, 0);
        self.update_bar_shape();
    }
    /// Puts the taskbar where it was chosen, if it is not there.
    pub fn place_bar(&mut self) {
        let choices = self.choices();
        let size = screen();
        if self.bar_place == Some((choices, size)) {
            return;
        }
        let before = self.bar_place.replace((choices, size));
        let (w, h) = size;
        set_side(choices.side);
        set_workarea(choices.usable(w, h));
        self.dock_progress = 1.0;
        self.dock_activity = Instant::now();
        let b = choices.place(w, h);
        unsafe {
            let win = self.bar as HWND;
            SetWindowRgn(win, null_mut(), 1);
            let ex = GetWindowLongPtrW(win, GWL_EXSTYLE);
            SetWindowLongPtrW(win, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
            SetWindowPos(
                win,
                HWND_TOPMOST,
                px(b.x),
                px(b.y),
                px(b.w),
                px(b.h),
                SWP_NOACTIVATE,
            );
            InvalidateRect(win, null(), 0);
            if before.is_some() && !choices.hide {
                self.move_windows(choices.usable(w, h));
            }
            // The icons keep out of its way.
            DESKTOP_BASE.with(|slot| *slot.borrow_mut() = None);
            if self.desk != 0 {
                InvalidateRect(self.desk as HWND, null(), 0);
            }
        }
    }
    /// Takes the windows out of the way of the taskbar, that could cover their titles.
    unsafe fn move_windows(&self, area: R) {
        let area = area.raw();
        for task in self.tasks.iter().filter(|t| !t.minimized) {
            let win = task.hwnd as HWND;
            if IsZoomed(win) != 0 {
                ShowWindowAsync(win, SW_RESTORE);
                ShowWindowAsync(win, SW_MAXIMIZE);
                continue;
            }
            let mut b: RECT = zeroed();
            if GetWindowRect(win, &mut b) == 0 {
                continue;
            }
            let x = b.left.min(area.right - (b.right - b.left)).max(area.left);
            let y = b.top.min(area.bottom - (b.bottom - b.top)).max(area.top);
            if (x, y) != (b.left, b.top) {
                let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
                SetWindowPos(win, null_mut(), x, y, 0, 0, flags);
            }
        }
    }
    /// Slides it out of the screen when it is not needed, if that was chosen.
    pub fn slide_bar(&mut self) {
        const SEEN: i32 = 2;
        const WAIT: Duration = Duration::from_millis(700);
        let choices = self.choices();
        if !choices.hide || self.bar == 0 || self.bar_hidden {
            return;
        }
        let (w, h) = screen();
        let b = choices.place(w, h);
        unsafe {
            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let on_screen = (0..sw).contains(&pt.x) && (0..sh).contains(&pt.y);
            let at_edge = match choices.side {
                Side::Bottom => pt.y >= sh - px(SEEN),
                Side::Top => pt.y < px(SEEN),
                Side::Left => pt.x < px(SEEN),
                Side::Right => pt.x >= sw - px(SEEN),
            };
            let needed = on_screen && at_edge
                || self.dock_progress > 0.1 && b.has(dip(pt.x), dip(pt.y))
                || self.menu != 0
                || self.popup != 0
                || self.calendar.hwnd != 0
                || self.preview != 0
                || tray::is_panel_open();
            if needed {
                self.dock_activity = Instant::now();
            }
            let target = if self.dock_activity.elapsed() < WAIT {
                1.0
            } else {
                0.0
            };
            let next = dock_step(self.dock_progress, target);
            if next == self.dock_progress {
                return;
            }
            self.dock_progress = next;
            let eased = next * next * (3.0 - 2.0 * next);
            let away = ((1.0 - eased) * (choices.thickness() - SEEN) as f32).round() as i32;
            let (dx, dy) = match choices.side {
                Side::Bottom => (0, away),
                Side::Top => (0, -away),
                Side::Left => (-away, 0),
                Side::Right => (away, 0),
            };
            let win = self.bar as HWND;
            let (x, y) = (px(b.x + dx), px(b.y + dy));
            // Another monitor may start where this one ends.
            let seen = inside(x, y, b.raw(), (sw, sh));
            SetWindowRgn(
                win,
                CreateRectRgn(seen.left, seen.top, seen.right, seen.bottom),
                1,
            );
            SetWindowPos(
                win,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
    pub fn paint_windows_bar(&mut self, c: &mut Surface, w: i32, h: i32) {
        const LINE: u32 = 0xc8cdd7;
        let choices = self.choices();
        let layout = self.bar_layout();
        let (vertical, small) = (choices.side.is_vertical(), choices.small);
        c.fill(r(0, 0, w, h), 0xe9ecf5);
        c.fill(
            match choices.side {
                Side::Bottom => r(0, 0, w, 1),
                Side::Top => r(0, h - 1, w, 1),
                Side::Left => r(w - 1, 0, 1, h),
                Side::Right => r(0, 0, 1, h),
            },
            LINE,
        );
        let front = tasks::foreground();
        for (part, b) in &layout.parts {
            let (part, b) = (*part, *b);
            let hot = self.is_hot(self.bar, b);
            if hot && !matches!(part, Part::Slot(_) | Part::Search | Part::Desktop) {
                c.round(b, 10, hover::BAR);
            }
            match part {
                Part::Weather => self.paint_weather(c, b, vertical, small),
                Part::Start => {
                    let side = if small { 28 } else { 40 };
                    c.window_logo(b.center(side));
                }
                Part::Search => self.paint_search(c, b, choices.search, vertical),
                Part::Slot(i) => self.paint_slot(c, b, &layout, i, front, choices),
                Part::Hidden => c.glyph(b, "\u{e70d}", 15, INK),
                Part::Tray(i) => tray::draw(c, b, i),
                Part::Keyboard => c.center(b, &layouts::label(), 11, 600, INK),
                Part::Bluetooth => {
                    let color = match bluetooth::is_on() {
                        (true, true) => BLUE,
                        (true, false) => INK,
                        _ => SUB,
                    };
                    c.glyph(b, "\u{e702}", 17, color);
                }
                Part::Network => {
                    let color = if network::online() { INK } else { SUB };
                    c.glyph(b, network::glyph(), 17, color);
                }
                Part::Volume => c.glyph(b, self.sound.glyph(), 18, INK),
                Part::Clock => {
                    let time = clock::time();
                    if small {
                        c.center(b, &time, 12, 400, INK);
                        continue;
                    }
                    let date = clock::date();
                    let (top, bottom) = (r(b.x, b.y, b.w, 21), r(b.x, b.y + 20, b.w, 19));
                    c.center(top, &time, 12, 400, INK);
                    c.center(bottom, &date, 11, 400, INK);
                }
                Part::Desktop if vertical => c.fill(r(5, b.y, w - 10, 1), 0xb4bac8),
                Part::Desktop => c.fill(r(b.x, 5, 1, h - 10), 0xb4bac8),
            }
        }
    }
    fn paint_weather(&self, c: &mut Surface, b: R, vertical: bool, small: bool) {
        const SUN: u32 = 0xf4a32d;
        let (temperature, description, icon) = self.weather.label();
        let unknown = !temperature.contains('°');
        if vertical {
            let icon_height = if unknown { b.h } else { b.h - 16 };
            c.glyph(r(b.x, b.y, b.w, icon_height), icon, 22, SUN);
            if !unknown {
                c.center(
                    r(b.x, b.y + icon_height, b.w, 16),
                    &temperature,
                    11,
                    600,
                    INK,
                );
            }
        } else if small && unknown {
            c.glyph(b, icon, 18, SUN);
        } else if small {
            c.glyph(r(b.x + 2, b.y, 28, b.h), icon, 18, SUN);
            c.text(r(b.x + 32, b.y, b.w - 32, b.h), &temperature, 11, 600, INK);
        } else {
            c.glyph(r(b.x + 7, 5, 34, 38), icon, 27, SUN);
            c.text(r(b.x + 43, 5, b.w - 45, 20), &temperature, 12, 600, INK);
            c.text(r(b.x + 43, 24, b.w - 45, 17), &description, 11, 400, SUB);
        }
    }
    fn paint_search(&self, c: &mut Surface, b: R, search: Search, vertical: bool) {
        const GLYPH: &str = "\u{e721}";
        if vertical || search == Search::Icon {
            if self.is_hot(self.bar, b) {
                c.round(b, 10, hover::BAR);
            }
            c.glyph(b, GLYPH, 18, INK);
            return;
        }
        let normal = if search == Search::Box {
            WHITE
        } else {
            0xe9ecf5
        };
        c.round(b, 17, self.shade(self.bar, b, normal));
        c.glyph(r(b.x + 8, b.y, 22, b.h), GLYPH, 18, SUB);
        c.text(r(b.x + 33, b.y, b.w - 38, b.h), "Ara", 13, 400, INK);
    }
    fn paint_slot(
        &mut self,
        c: &mut Surface,
        b: R,
        layout: &Layout,
        i: usize,
        front: isize,
        choices: Choices,
    ) {
        let slot = &layout.slots[i];
        let windows = self.slot_windows(slot, layout.combined);
        let active = windows.contains(&front);
        let radius = if layout.labels {
            8
        } else {
            b.w.min(b.h) * 3 / 7
        };
        match (active, self.is_hot(self.bar, b)) {
            (true, true) => c.round(b, radius, hover::ACTIVE),
            (true, false) => c.round(b, radius, 0xd6dbe8),
            (false, true) => c.round(b, radius, hover::BAR),
            (false, false) => (),
        }
        let labelled = layout.labels && slot.hwnd.is_some();
        let icon = if labelled {
            r(b.x + 2, b.y, 36, b.h)
        } else {
            b
        };
        self.cache
            .draw(c, icon, layout.icon, &slot.item.icon, &slot.item.name);
        if labelled {
            let text = r(b.x + 40, b.y, b.w - 46, b.h);
            c.text(text, &slot.item.name, 12, 400, INK);
        }
        let Some(hwnd) = slot.hwnd else {
            return;
        };
        let long = if windows.len() > 1 { 18 } else { 10 };
        let mark = match choices.side {
            Side::Left => r(1, b.y + (b.h - long) / 2, 3, long),
            Side::Right => r(b.x + b.w - 1, b.y + (b.h - long) / 2, 3, long),
            _ => r(b.x + (b.w - long) / 2, b.y + b.h - 2, long, 3),
        };
        c.round(mark, 2, if active { BLUE } else { 0x8998af });
        let pid = tasks::pid(hwnd as HWND);
        if let Some(session) = self.sessions.iter().find(|v| v.pid == pid) {
            let badge = sound_badge(b);
            let glyph = if session.muted {
                "\u{e74f}"
            } else {
                "\u{e767}"
            };
            c.round(badge, 8, 0xe9ecf5);
            c.glyph(badge, glyph, 12, BLUE);
        }
    }
    /// The windows a slot stands for.
    fn slot_windows(&self, slot: &tasks::Slot, combined: bool) -> Vec<isize> {
        match slot.hwnd {
            Some(hwnd) if combined => self.dock_windows(hwnd),
            Some(hwnd) => vec![hwnd],
            None => Vec::new(),
        }
    }
    pub unsafe fn click_bar(&mut self, h: HWND, x: i32, y: i32) {
        let layout = self.bar_layout();
        let Some((part, b)) = layout.part(x, y) else {
            return;
        };
        match part {
            // `tray::mouse` tells the program of an icon.
            Part::Weather | Part::Tray(_) => (),
            Part::Hidden => tray::toggle_panel(self),
            Part::Start => show_menu(self),
            Part::Search => show_search(self),
            Part::Keyboard => layouts::next(),
            Part::Bluetooth => bluetooth::show_menu(h),
            Part::Network => show_network(h),
            Part::Volume => show_volume(self),
            Part::Clock => show_calendar(self),
            Part::Desktop => tasks::toggle_desktop(&mut self.saved),
            Part::Slot(i) => {
                let slot = layout.slots[i].clone();
                let Some(hwnd) = slot.hwnd else {
                    launch_item(slot.item);
                    return;
                };
                let pid = tasks::pid(hwnd as HWND);
                let sounds = self.sessions.iter().any(|v| v.pid == pid);
                let windows = self.slot_windows(&slot, layout.combined);
                if sounds && sound_badge(b).has(x, y) {
                    show_volume(self);
                } else if windows.len() > 1 {
                    // Which one is chosen in the preview.
                    let middle = self.bar_middle(part);
                    show_preview(self, hwnd, middle);
                } else {
                    tasks::switch(hwnd, true);
                }
            }
        }
    }
}
/// The part of a window that is in the screen, from its corner, when it is moved to `x`, `y`.
fn inside(x: i32, y: i32, window: RECT, (sw, sh): (i32, i32)) -> RECT {
    let (w, h) = (window.right - window.left, window.bottom - window.top);
    RECT {
        left: (-x).max(0),
        top: (-y).max(0),
        right: w.min(sw - x),
        bottom: h.min(sh - y),
    }
}
fn sound_badge(b: R) -> R {
    r(b.x + b.w - 15, b.y + b.h - 24, 17, 18)
}

/// The menu of the taskbar itself. What can be chosen of it is in the settings of the system.
pub unsafe fn show_context(a: &mut App) {
    const CLOCK: usize = 1;
    const SHELL: usize = 2;
    const MANAGER: usize = 3;
    const SETTINGS: usize = 4;
    let bar = a.bar as HWND;
    let menu = CreatePopupMenu();
    for (id, label) in [
        (CLOCK, "Tarih ve saat ayarları"),
        (SHELL, "RustShell ayarları"),
        (MANAGER, "Görev Yöneticisi"),
        (SETTINGS, "Görev çubuğu ayarları"),
    ] {
        AppendMenuW(menu, MF_STRING, id, ui::wide(label).as_ptr());
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(bar);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        bar,
        null(),
    ) as usize;
    DestroyMenu(menu);
    match choice {
        CLOCK => {
            platform::shell_open("ms-settings:dateandtime", "", "");
        }
        SHELL => {
            PostMessageW(bar, WM_APP + 40, 0, 0);
        }
        MANAGER => open_task_manager(a),
        SETTINGS => {
            platform::shell_open("ms-settings:taskbar", "", "");
        }
        _ => (),
    }
}

/// The menu of Windows+X and of the right button on Start. Asked for again, it goes away.
///
/// The menu runs its own message loop, so nothing is locked while it is open.
pub unsafe fn show_quick_menu(bar: HWND) {
    const SYSTEM: usize = 1;
    const NETWORK: usize = 2;
    const TERMINAL: usize = 3;
    const ELEVATED: usize = 4;
    const MANAGER: usize = 5;
    const SETTINGS: usize = 6;
    const FILES: usize = 7;
    const SEARCH: usize = 8;
    const OFF: usize = 9;
    const RESTART: usize = 10;
    const SIGN_OUT: usize = 11;
    static OPEN: AtomicBool = AtomicBool::new(false);
    let Some(app) = APP.get() else { return };
    if OPEN.load(Ordering::Relaxed) {
        EndMenu();
        return;
    }
    let Ok(mut a) = app.try_lock() else { return };
    if a.menu != 0 {
        close_panel(a.menu as HWND);
        a.menu = 0;
    }
    let mut window: RECT = zeroed();
    GetWindowRect(bar, &mut window);
    let (x, y) = match a.bar_layout().place(Part::Start) {
        _ if a.settings.options.mac_bar => (px(a.start(screen().0)), window.top),
        Some(b) => (window.left + px(b.x), window.top + px(b.y)),
        None => (window.left, window.top),
    };
    let side = match a.settings.options.mac_bar {
        true => Side::Bottom,
        false => a.choices().side,
    };
    drop(a);
    let (x, y, align) = match side {
        Side::Bottom => (x, window.top, TPM_BOTTOMALIGN),
        Side::Top => (x, window.bottom, TPM_TOPALIGN),
        Side::Left => (window.right, y, TPM_LEFTALIGN),
        Side::Right => (window.left, y, TPM_RIGHTALIGN),
    };

    let menu = CreatePopupMenu();
    let power = CreatePopupMenu();
    for (id, label) in [
        (SIGN_OUT, "Oturumu kapat"),
        (OFF, "Bilgisayarı kapat"),
        (RESTART, "Yeniden başlat"),
    ] {
        AppendMenuW(power, MF_STRING, id, ui::wide(label).as_ptr());
    }
    for (id, label) in [
        (SYSTEM, "Sistem"),
        (NETWORK, "Ağ bağlantıları"),
        (0, ""),
        (TERMINAL, "Terminal"),
        (ELEVATED, "Terminal (Yönetici)"),
        (0, ""),
        (MANAGER, "Görev Yöneticisi"),
        (SETTINGS, "Ayarlar"),
        (FILES, "Dosya Gezgini"),
        (SEARCH, "Ara"),
        (0, ""),
    ] {
        match id {
            0 => AppendMenuW(menu, MF_SEPARATOR, 0, null()),
            _ => AppendMenuW(menu, MF_STRING, id, ui::wide(label).as_ptr()),
        };
    }
    AppendMenuW(menu, MF_POPUP, power as usize, ui::wide("Güç").as_ptr());
    SetForegroundWindow(bar);
    OPEN.store(true, Ordering::Relaxed);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | align,
        x,
        y,
        0,
        bar,
        null(),
    ) as usize;
    OPEN.store(false, Ordering::Relaxed);
    DestroyMenu(menu);
    match choice {
        SYSTEM => {
            platform::shell_open("ms-settings:about", "", "");
        }
        NETWORK => {
            platform::shell_open("ms-settings:network-status", "", "");
        }
        TERMINAL => platform::launch_background(Item::new("Terminal", platform::terminal())),
        ELEVATED => platform::elevated_terminal(),
        MANAGER => {
            PostMessageW(bar, WM_APP + 20, 0, 0);
        }
        SETTINGS => open_settings(),
        FILES => {
            platform::arke_folder("");
        }
        SEARCH => {
            if let Ok(mut a) = app.try_lock() {
                show_search(&mut a);
            }
        }
        SIGN_OUT => ask_power(bar, Power::SignOut),
        OFF => ask_power(bar, Power::Off),
        RESTART => ask_power(bar, Power::Restart),
        _ => (),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slots(pins: usize, windows: usize) -> Vec<tasks::Slot> {
        (0..pins + windows)
            .map(|i| tasks::Slot {
                item: Item::new("A", "a.exe"),
                hwnd: (i >= pins).then_some(i as isize),
                pinned: i < pins,
            })
            .collect()
    }
    fn overlap(a: R, b: R) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }
    #[test]
    fn a_hidden_bar_stays_in_its_screen() {
        let bar = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let (upright, flat) = (bar(0, 0, 70, 768), bar(0, 0, 1024, 48));
        for (x, y, window, seen) in [
            (0, 0, upright, (0, 0, 70, 768)),
            (-68, 0, upright, (68, 0, 70, 768)),
            (1022, 0, upright, (0, 0, 2, 768)),
            (0, -46, flat, (0, 46, 1024, 48)),
            (0, 766, flat, (0, 0, 1024, 2)),
            (0, 720, flat, (0, 0, 1024, 48)),
        ] {
            let b = inside(x, y, window, (1024, 768));
            assert_eq!((b.left, b.top, b.right, b.bottom), seen);
        }
    }
    #[test]
    fn nothing_is_on_top_of_anything() {
        let whens = [When::Never, When::Always, When::Full];
        for (w, h) in [(1024, 768), (800, 600), (1920, 1080)] {
            for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
                for search in [Search::Hidden, Search::Icon, Search::Label, Search::Box] {
                    for (combine, small_icons) in
                        whens.iter().flat_map(|a| whens.iter().map(|b| (*a, *b)))
                    {
                        for flags in 0..8 {
                            for (windows, tray) in
                                [(0, (0, false)), (3, (4, true)), (40, (8, false))]
                            {
                                let o = Choices {
                                    side,
                                    search,
                                    combine,
                                    small_icons,
                                    left: flags & 1 != 0,
                                    small: flags & 2 != 0,
                                    volume: flags & 4 != 0,
                                    ..Default::default()
                                };
                                let place = o.place(w, h);
                                let length = place.w.max(place.h);
                                let clock = (windows != 3).then_some(length / 10);
                                let (separate, combined) = (slots(5, windows), slots(5, 2));
                                let layout = Layout::new(
                                    &o,
                                    length,
                                    tray,
                                    clock,
                                    (windows == 3, windows != 0),
                                    separate,
                                    combined,
                                );
                                let inside = r(0, 0, place.w, place.h);
                                for (i, (part, b)) in layout.parts.iter().enumerate() {
                                    assert!(
                                        b.x >= 0
                                            && b.y >= 0
                                            && b.x + b.w <= inside.w
                                            && b.y + b.h <= inside.h,
                                        "{part:?} {o:?}"
                                    );
                                    for (other, c) in &layout.parts[i + 1..] {
                                        assert!(!overlap(*b, *c), "{part:?} {other:?} {o:?}");
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn labels_last_until_it_is_full() {
        let o = Choices {
            combine: When::Full,
            ..Default::default()
        };
        assert!(
            Layout::new(
                &o,
                1024,
                (0, false),
                Some(82),
                (false, false),
                slots(2, 2),
                slots(2, 1)
            )
            .labels
        );
        let full = Layout::new(
            &o,
            1024,
            (0, false),
            Some(82),
            (false, false),
            slots(2, 9),
            slots(2, 1),
        );
        assert!(!full.labels);
        assert_eq!(full.slots.len(), 3);
    }
    #[test]
    fn the_windows_get_the_rest_of_the_screen() {
        for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
            let mut o = Choices {
                side,
                ..Default::default()
            };
            let (bar, rest) = (o.place(1024, 768), o.usable(1024, 768));
            assert!(!overlap(bar, rest));
            assert_eq!(bar.w * bar.h + rest.w * rest.h, 1024 * 768);
            o.hide = true;
            assert_eq!(o.usable(1024, 768), r(0, 0, 1024, 768));
        }
    }
}
