use super::*;
use icons::Source;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Shell as ws;
pub fn local() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
}
pub fn roaming() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
}
pub fn windows() -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
}
pub fn system(file: &str) -> String {
    windows()
        .join("System32")
        .join(file)
        .to_string_lossy()
        .into_owned()
}
/// Where the package manager of windrost installs, and where it did before.
const GESTOR: &str = r"C:\Program Files\Gestor\";
const OLD_GESTOR: &str = r"C:\Apps\";
pub fn arke() -> String {
    format!(r"{GESTOR}arke\arke.exe")
}
pub fn use_arke() -> bool {
    Path::new(&arke()).is_file()
}
pub fn terminal() -> String {
    // En windrost, sin argumentos abre el intérprete de comandos en una ventana.
    system("consola.exe")
}
pub fn registry_editor() -> String {
    windows().join("regedit.exe").to_string_lossy().into_owned()
}
pub fn rustyard() -> String {
    // El lanzador, que abre la versión del gestor si la hay.
    windows()
        .join(r"Unix\rustyard.exe")
        .to_string_lossy()
        .into_owned()
}
/// The web browser, where the package manager of windrost puts it.
pub fn sanderling() -> String {
    format!(r"{GESTOR}sanderling\sanderling.exe")
}
/// Offers to install the browser, for whoever has removed it, and opens it.
fn install_sanderling() -> bool {
    if confirm("Sanderling yüklü değil. İnternetten indirilip yüklensin mi?") {
        // The window stays open only if something goes wrong.
        let line = format!(
            r#"/c gestor install sanderling && start "" "{}" || pause"#,
            sanderling()
        );
        return shell_open(&system("cmd.exe"), &line, "");
    }
    true
}
pub fn task_manager() -> String {
    windows()
        .join(r"Taskman\taskman.exe")
        .to_string_lossy()
        .into_owned()
}
/// El programa que windrost trae detrás de un lanzador, que no tiene ni sus iconos ni sus
/// ventanas.
pub fn behind(target: &str) -> Option<PathBuf> {
    let name = Path::new(target)
        .file_name()?
        .to_str()?
        .to_ascii_lowercase();
    let program = match name.as_str() {
        "notepad.exe" => r"Notepad0\notepad0.exe",
        "taskmgr.exe" | "taskman.exe" => r"Taskman\taskman.exe",
        "rustyard.exe" => r"C:\Program Files\Rustyard\rustyard.exe",
        _ => return None,
    };
    Some(windows().join(program))
}
/// Whether it is one of those launchers, and not a version that the user has installed.
fn is_launcher(path: &str) -> bool {
    ["System32", "Unix"].iter().any(|folder| {
        let folder = windows().join(folder);
        Path::new(path).parent().is_some_and(|parent| {
            parent
                .to_string_lossy()
                .eq_ignore_ascii_case(&folder.to_string_lossy())
        })
    })
}
pub fn known(id: &windows_sys::core::GUID) -> String {
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(id, 0, null_mut(), &mut p) < 0 || p.is_null() {
            return String::new();
        }
        let s = windows::core::PWSTR(p).to_string().unwrap_or_default();
        CoTaskMemFree(p.cast());
        s
    }
}
pub fn desktop_dir() -> String {
    known(&FOLDERID_Desktop)
}
pub fn profile() -> String {
    std::env::var("USERPROFILE").unwrap_or_default()
}
/// Older versions of windrost had no `LOCALAPPDATA`, so the settings ended up in the root of the disk.
pub fn move_old_settings() {
    const FILES: [&str; 6] = [
        "layout.json",
        "settings.json",
        "desktop-effects.json",
        "widget.json",
        "weather.json",
        "weather-city.txt",
    ];
    let (old, new) = (Path::new(r"C:\RustShell"), local().join("RustShell"));
    let has_settings = FILES.iter().any(|file| old.join(file).is_file());
    if !has_settings || new.exists() || fs::create_dir_all(&new).is_err() {
        return;
    }
    for file in FILES {
        let _ = fs::rename(old.join(file), new.join(file));
    }
    // Only if nothing is left inside.
    let _ = fs::remove_dir(old);
}
pub fn settings_file() -> PathBuf {
    local().join("RustShell").join("layout.json")
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub hide_desktop_icons: bool,
    pub desktop_sort: u8,
    pub large_desktop_icons: bool,
    pub desk: HashMap<String, (i32, i32)>,
    pub pins: Vec<(String, String)>,
    pub hide: bool,
    pub small: bool,
    pub align_left: bool,
    pub show_ext: bool,
    pub background: String,
    pub initialized: bool,
    /// Si ya se le han anclado Rustyard y el editor del registro.
    pub has_tools: bool,
    /// The same for the web browser.
    pub has_browser: bool,
}
impl Preferences {
    pub fn load() -> Self {
        let mut prefs: Self = fs::read(settings_file())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        if !prefs.initialized {
            prefs.initialized = true;
            prefs.pins.push(("Dosya Gezgini".into(), arke()));
            prefs.pins.push(("Terminal".into(), terminal()));
            prefs
                .pins
                .push(("Not Defteri".into(), system("notepad.exe")));
            let folder =
                roaming().join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
            for de in fs::read_dir(folder).into_iter().flatten().flatten() {
                let p = de.path();
                let title = label(&p, false);
                if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
                    && !matches!(
                        fold(&title).as_str(),
                        "file explorer"
                            | "dosya gezgini"
                            | "arka"
                            | "arke"
                            | "terminal"
                            | "windows terminal"
                    )
                {
                    prefs.pins.push((title, p.to_string_lossy().to_string()))
                }
            }
        }
        // Pinned when the package manager installed somewhere else.
        for (_, target) in &mut prefs.pins {
            let start = target.get(..OLD_GESTOR.len());
            if start.is_some_and(|start| start.eq_ignore_ascii_case(OLD_GESTOR)) {
                target.replace_range(..OLD_GESTOR.len(), GESTOR);
            }
        }
        // Aparte, para que salgan también a quien ya usaba el escritorio.
        if !prefs.has_tools {
            prefs.has_tools = true;
            for (name, target) in [
                ("Rustyard", rustyard()),
                ("Kayıt Defteri Düzenleyicisi", registry_editor()),
            ] {
                if !prefs
                    .pins
                    .iter()
                    .any(|(_, pin)| pin.eq_ignore_ascii_case(&target))
                {
                    prefs.pins.push((name.into(), target));
                }
            }
        }
        if !prefs.has_browser {
            prefs.has_browser = true;
            let target = sanderling();
            let is_pinned = |pin: &(String, String)| pin.1.eq_ignore_ascii_case(&target);
            if !prefs.pins.iter().any(is_pinned) {
                prefs.pins.push(("Sanderling".into(), target));
            }
        }
        prefs
    }
    /// Side of the desktop icons.
    pub fn icon_size(&self) -> i32 {
        if self.large_desktop_icons {
            58
        } else if self.small {
            32
        } else {
            40
        }
    }
    pub fn save(&self) {
        let p = settings_file();
        let _ = fs::create_dir_all(p.parent().unwrap());
        if let Ok(buf) = serde_json::to_vec_pretty(self) {
            let tmp = p.with_extension("new");
            if fs::write(&tmp, buf).is_ok() {
                let _ = fs::rename(&tmp, p);
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub target: String,
    pub icon: Source,
    pub folder: bool,
}
impl Item {
    pub fn new(name: &str, target: impl Into<String>) -> Self {
        let target = target.into();
        let mut icon = Source::file(target.clone());
        if let Some(id) = target.strip_prefix(r"shell:AppsFolder\") {
            icon.app = id.to_string();
        }
        if target.eq_ignore_ascii_case(&terminal()) && target.to_lowercase().ends_with("wt.exe") {
            icon.app = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into()
        }
        if target.starts_with("ms-settings:") {
            icon.path = windows()
                .join("configuracion.exe")
                .to_string_lossy()
                .to_string();
        }
        Self {
            name: name.into(),
            target,
            icon,
            folder: false,
        }
    }
    pub fn dir(name: &str, path: String) -> Self {
        Self {
            folder: true,
            ..Self::new(name, path)
        }
    }
}
fn label(p: &Path, show_ext: bool) -> String {
    let ext = p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let strip = ext == "lnk" || ext == "url" || (!show_ext && !p.is_dir());
    (if strip { p.file_stem() } else { p.file_name() })
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
/// The name of a desktop icon with the extensions as they are now.
pub fn shown_name(p: &Path) -> String {
    label(p, Preferences::load().show_ext)
}
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .replace(['ı', 'İ'], "i")
        .replace('\u{307}', "")
        .replace('ü', "u")
        .replace('ö', "o")
        .replace('ç', "c")
        .replace('ş', "s")
        .replace('ğ', "g")
}
/// The Recycle Bin, that is in the desktop but not in its folder.
const BIN: &str = "shell:RecycleBinFolder";
pub static BIN_FULL: AtomicBool = AtomicBool::new(false);
/// What its icon goes by, empty and full.
pub const BIN_ICONS: [&str; 2] = ["recycler:empty", "recycler:full"];
pub fn is_bin(target: &str) -> bool {
    target == BIN
}
fn bin_item() -> Item {
    let mut item = Item::new("Geri Dönüşüm Kutusu", BIN);
    item.icon.path = BIN_ICONS[BIN_FULL.load(Ordering::Relaxed) as usize].into();
    item
}
fn open_bin() -> bool {
    let program = if use_arke() {
        arke()
    } else {
        windows()
            .join("explorer.exe")
            .to_string_lossy()
            .into_owned()
    };
    Command::new(program).arg(BIN).spawn().is_ok()
}
pub fn read_desktop(show_ext: bool) -> Vec<Item> {
    let mut items = Vec::new();
    for folder in [desktop_dir(), known(&FOLDERID_PublicDesktop)] {
        if folder.is_empty() {
            continue;
        }
        for f in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(meta) = f.metadata() else { continue };
            if meta.file_attributes() & 6 != 0 {
                continue;
            }
            let p = f.path();
            let name = label(&p, show_ext);
            if name.is_empty() || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let mut item = Item::new(&name, p.to_string_lossy().into_owned());
            item.folder = meta.is_dir();
            items.push(item);
        }
    }
    items.push(bin_item());
    items.sort_by_key(|it| (!is_bin(&it.target), !it.folder, fold(&it.name)));
    items
}
pub fn desktop_pos(items: &[Item], prefs: &Preferences, w: i32, h: i32) -> Vec<R> {
    let (cw, ch) = cell(prefs);
    let area = usable(w, h);
    let rows = ((area.h - 8) / ch).max(1);
    let cols = ((area.w - 8) / cw).max(1);
    let slots = rows * cols;
    let mut occupied = HashSet::new();
    let mut placed = vec![None; items.len()];
    for (i, item) in items.iter().enumerate() {
        if let Some(&(x, y)) = prefs.desk.get(&item.target) {
            if (0..cols).contains(&x) && (0..rows).contains(&y) && occupied.insert(x * rows + y) {
                placed[i] = Some(x * rows + y);
            }
        }
    }
    let mut next = 0;
    placed
        .into_iter()
        .map(|pos| {
            let slot = pos.unwrap_or_else(|| {
                while occupied.contains(&next) {
                    next += 1
                }
                let n = next;
                next += 1;
                n
            });
            if slot >= slots {
                return r(-cw, -ch, cw, ch);
            }
            let (x, y) = (area.x + slot / rows * cw, area.y + slot % rows * ch);
            r(x + 6, y + 5, cw - 2, ch - 2)
        })
        .collect()
}
pub fn move_desktop(
    items: &[Item],
    prefs: &mut Preferences,
    selected: &[usize],
    dx: i32,
    dy: i32,
    w: i32,
    h: i32,
) {
    let (cw, ch) = cell(prefs);
    let area = usable(w, h);
    let cols = ((area.w - 8) / cw).max(1);
    let rows = ((area.h - 8) / ch).max(1);
    let positions = desktop_pos(items, prefs, w, h);
    let mut used = std::collections::HashSet::new();
    let mut moving = Vec::new();
    for (i, b) in positions.iter().enumerate() {
        if b.x < 0 {
            continue;
        }
        let pos = (
            ((b.x - area.x - 6) / cw).clamp(0, cols - 1),
            ((b.y - area.y - 5) / ch).clamp(0, rows - 1),
        );
        if selected.contains(&i) {
            moving.push((i, pos));
        } else {
            used.insert(pos);
            prefs.desk.insert(items[i].target.clone(), pos);
        }
    }
    let mut sx = dx;
    let mut sy = dy;
    for (_, (x, y)) in &moving {
        sx = sx.clamp(-*x, cols - 1 - *x);
        sy = sy.clamp(-*y, rows - 1 - *y);
    }
    for (i, (x, y)) in moving {
        let desired = (x + sx, y + sy);
        let mut dest = desired;
        if used.contains(&dest) {
            let mut best = None;
            for cx in 0..cols {
                for cy in 0..rows {
                    if !used.contains(&(cx, cy)) {
                        let distance = (cx - desired.0).abs() + (cy - desired.1).abs();
                        if best.is_none_or(|(d, _)| distance < d) {
                            best = Some((distance, (cx, cy)));
                        }
                    }
                }
            }
            let Some((_, free)) = best else { continue };
            dest = free;
        }
        used.insert(dest);
        prefs.desk.insert(items[i].target.clone(), dest);
    }
    prefs.save();
}
pub fn sort_desktop(items: &mut [Item], mode: u8) {
    items.sort_by_key(|it| {
        let meta = fs::metadata(&it.target).ok();
        let size = meta.as_ref().map_or(0, |m| m.len());
        let modified = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        (
            !is_bin(&it.target),
            !it.folder,
            match mode {
                1 => size,
                2 => u64::MAX - modified,
                _ => 0,
            },
            fold(&it.name),
        )
    });
}
pub fn cell(p: &Preferences) -> (i32, i32) {
    if p.large_desktop_icons {
        (116, 116)
    } else if p.small {
        (82, 78)
    } else {
        (98, 96)
    }
}
pub fn wallpaper(w: i32, h: i32, custom: &str) -> Option<Pixels> {
    let mut file = [0; 32768];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            file.len() as u32,
            file.as_mut_ptr() as _,
            0,
        );
    }
    let paths = [
        PathBuf::from(custom),
        PathBuf::from(from_wide(&file)),
        roaming().join(r"Microsoft\Windows\Themes\TranscodedWallpaper"),
        windows().join(r"Web\Wallpaper\Windows\img0.jpg"),
    ];
    for p in paths {
        if !p.is_file() {
            continue;
        }
        let Ok(reader) = image::ImageReader::open(p).and_then(|r| r.with_guessed_format()) else {
            continue;
        };
        if let Ok(img) = reader.decode() {
            let mut pixels = img
                .resize_to_fill(w as u32, h as u32, image::imageops::FilterType::Triangle)
                .into_rgba8()
                .into_raw();
            for c in pixels.chunks_exact_mut(4) {
                c.swap(0, 2)
            }
            return Some(Pixels {
                w,
                h,
                bytes: pixels,
            });
        }
    }
    None
}
pub fn quick_items() -> Vec<Item> {
    let mut items = vec![
        Item::new("Dosya Gezgini", arke()),
        Item::new("Terminal", terminal()),
        Item::new("Rustyard", rustyard()),
        Item::new("Sanderling", sanderling()),
        Item::new("Kayıt Defteri Düzenleyicisi", registry_editor()),
        Item::new("Ayarlar", "ms-settings:"),
        Item::new("Görev Yöneticisi", task_manager()),
        Item::new("Not Defteri", system("notepad.exe")),
        Item::new("Hesap Makinesi", system("calc.exe")),
        Item::dir("Masaüstü", desktop_dir()),
        Item::dir("İndirilenler", known(&FOLDERID_Downloads)),
        Item::dir("Belgeler", known(&FOLDERID_Documents)),
        Item::dir("Resimler", known(&FOLDERID_Pictures)),
        Item::dir("Müzik", known(&FOLDERID_Music)),
        Item::dir("Videolar", known(&FOLDERID_Videos)),
    ];
    // Solo lo que hay.
    items.retain(|it| it.target.starts_with("ms-settings:") || Path::new(&it.target).exists());
    items
}
/// The programs with windows that the package manager of windrost has installed, each one in its folder.
/// The ones from before it made shortcuts have none.
fn installed_apps() -> Vec<Item> {
    let has_windows = |path: &Path| {
        use std::io::Read;
        const WINDOWS: u16 = 2;
        let mut data = Vec::new();
        let file = fs::File::open(path).map(|file| file.take(4096));
        if file
            .and_then(|mut file| file.read_to_end(&mut data))
            .is_err()
        {
            return false;
        }
        let long = |at: usize| {
            let bytes = data.get(at..at + 4)?;
            Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        };
        // La cabecera, y dentro de ella el subsistema.
        let header = long(0x3C).map(|at| at as usize);
        header.and_then(|at| long(at + 0x5C)).map(|v| v as u16) == Some(WINDOWS)
    };
    let mut apps = Vec::new();
    for folder in fs::read_dir(GESTOR).into_iter().flatten().flatten() {
        if folder.file_name() == "bin" {
            continue;
        }
        for file in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let path = file.path();
            let is_program = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            if is_program && !path.ends_with(r"arke\arke.exe") && has_windows(&path) {
                apps.push(Item::new(&label(&path, false), path.to_string_lossy()));
            }
        }
    }
    apps
}
unsafe fn get_name(item: &ws::IShellItem, kind: ws::SIGDN) -> String {
    let Ok(p) = item.GetDisplayName(kind) else {
        return String::new();
    };
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(p.0.cast());
    s
}
pub fn app_catalog() -> Vec<Item> {
    let mut apps = Vec::new();
    unsafe {
        if let Ok(folder) = ws::SHGetKnownFolderItem::<_, ws::IShellItem>(
            &ws::FOLDERID_AppsFolder,
            ws::KF_FLAG_DEFAULT,
            None,
        ) {
            if let Ok(list) =
                folder.BindToHandler::<_, ws::IEnumShellItems>(None, &ws::BHID_EnumItems)
            {
                for _ in 0..4096 {
                    let mut next = [None];
                    let mut got = 0;
                    if list.Next(&mut next, Some(&mut got)).is_err() || got != 1 {
                        break;
                    }
                    let Some(it) = next[0].take() else { break };
                    let name = get_name(&it, ws::SIGDN_NORMALDISPLAY);
                    let id = get_name(&it, ws::SIGDN_PARENTRELATIVEPARSING);
                    if name.is_empty() || id.is_empty() {
                        continue;
                    }
                    let path = get_name(&it, ws::SIGDN_FILESYSPATH);
                    let target = if !path.is_empty() && Path::new(&path).is_file() {
                        path
                    } else {
                        format!(r"shell:AppsFolder\{id}")
                    };
                    if matches!(
                        fold(&name).as_str(),
                        "file explorer" | "dosya gezgini" | "windows explorer"
                    ) {
                        continue;
                    }
                    apps.push(Item::new(&name, target));
                }
            }
        }
    }
    let mut names: HashSet<_> = apps.iter().map(|a| fold(&a.name)).collect();
    for folder in [known(&FOLDERID_Programs), known(&FOLDERID_CommonPrograms)] {
        if folder.is_empty() {
            continue;
        }
        let mut stack = vec![(PathBuf::from(folder), 0)];
        while let Some((dir, depth)) = stack.pop() {
            for de in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = de.path();
                let Ok(meta) = de.metadata() else { continue };
                if meta.file_attributes() & 0x406 != 0 {
                    continue;
                }
                if meta.is_dir() && depth < 6 {
                    stack.push((path, depth + 1));
                    continue;
                }
                if !path
                    .extension()
                    .is_some_and(|v| v.eq_ignore_ascii_case("lnk"))
                {
                    continue;
                }
                let name = label(&path, false);
                let key = fold(&name);
                if matches!(
                    key.as_str(),
                    "file explorer" | "dosya gezgini" | "windows explorer" | "arke"
                ) {
                    continue;
                }
                if names.insert(key) {
                    apps.push(Item::new(&name, path.to_string_lossy().to_string()))
                }
            }
        }
    }
    let installed = installed_apps().into_iter();
    apps.extend(installed.filter(|app| names.insert(fold(&app.name))));
    apps.sort_by_key(|it| fold(&it.name));
    apps.dedup_by(|a, b| a.target == b.target);
    apps
}
/// In front of what is run as it was written.
const RUN: &str = "run:";
/// What matches a search. If nothing does, it can be run as in the Run window of Windows.
pub fn results(query: &str, apps: &[Item], desktop: &[Item], quick: &[Item]) -> Vec<Item> {
    if query.is_empty() {
        return apps.to_vec();
    }
    let q = fold(query.trim());
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for a in quick.iter().chain(apps).chain(desktop) {
        let n = fold(&a.name);
        let shown_name = fold(&ui::tr(&a.name));
        if (q.split_whitespace().all(|word| n.contains(word))
            || q.split_whitespace().all(|word| shown_name.contains(word)))
            // A shortcut has the name that is shown.
            && seen.insert(shown_name)
        {
            let rank = if n == q {
                0
            } else if n.starts_with(&q) {
                1
            } else {
                2
            };
            found.push((rank, n, a.clone()))
        }
    }
    let line = query.trim();
    if found.is_empty() && !line.is_empty() {
        let run = Item::new(&format!("Çalıştır: {line}"), format!("{RUN}{line}"));
        return vec![run];
    }
    found.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    found.into_iter().map(|v| v.2).collect()
}
pub fn arke_folder(path: &str) -> bool {
    if !use_arke() {
        message(
            "Klasörleri görmek için bir dosya gezgini gerekir. Terminalde: gestor instalar arke",
        );
        return true;
    }
    let mut cmd = Command::new(arke());
    if !path.is_empty() {
        cmd.arg(path);
    }
    cmd.spawn().is_ok()
}
/// The pages that the settings window of windrost has, by the names of Windows.
const SETTINGS: [&str; 14] = [
    "ms-settings:",
    "ms-settings:dateandtime",
    "ms-settings:regionlanguage",
    "ms-settings:regionformatting",
    "ms-settings:network",
    "ms-settings:network-status",
    "ms-settings:network-ethernet",
    "ms-settings:network-advancedsettings",
    "ms-settings:network-proxy",
    "ms-settings:bluetooth",
    "ms-settings:sound",
    "ms-settings:apps-volume",
    "ms-settings:taskbar",
    "ms-settings:about",
];
fn open_settings(page: &str) -> bool {
    let program = windows().join("configuracion.exe");
    SETTINGS.contains(&page) && Command::new(program).arg(page).spawn().is_ok()
}
pub fn shell_open(path: &str, args: &str, verb: &str) -> bool {
    if path.trim().is_empty() {
        return false;
    }
    // The system knows who has the page of the updates.
    let is_updates = path.starts_with("ms-settings:windowsupdate");
    if path.starts_with("ms-settings:") && !is_updates {
        if !open_settings(path) {
            message("Bu ayarlar windrost'ta henüz yok.");
        }
        return true;
    }
    // The launchers are for the terminal: from here they would open a console of their own.
    let program = behind(path)
        .filter(|program| is_launcher(path) && program.is_file())
        .map(|program| program.to_string_lossy().into_owned());
    let path = program.as_deref().unwrap_or(path);
    let (p, a, v) = (wide(path), wide(args), wide(verb));
    unsafe {
        (ShellExecuteW(
            null_mut(),
            if verb.is_empty() { null() } else { v.as_ptr() },
            p.as_ptr(),
            if args.is_empty() { null() } else { a.as_ptr() },
            null(),
            SW_SHOWNORMAL,
        ) as isize)
            > 32
    }
}
pub fn launch(item: &Item) -> bool {
    let target = &item.target;
    if let Some(line) = target.strip_prefix(RUN) {
        return run_input(line);
    }
    if is_bin(target) {
        return open_bin();
    }
    if item.folder || Path::new(target).is_dir() {
        return arke_folder(target);
    }
    if target.eq_ignore_ascii_case(&arke()) {
        return arke_folder("");
    }
    if target.eq_ignore_ascii_case("explorer.exe")
        || target.eq_ignore_ascii_case(&windows().join("explorer.exe").to_string_lossy())
    {
        return arke_folder("");
    }
    if target.eq_ignore_ascii_case(&sanderling()) && !Path::new(target).is_file() {
        return install_sanderling();
    }
    if let Some(id) = target.strip_prefix(r"shell:AppsFolder\") {
        if id.contains('!') {
            unsafe {
                if let Ok(manager) = CoCreateInstance::<_, ws::IApplicationActivationManager>(
                    &ws::ApplicationActivationManager,
                    None,
                    CLSCTX_LOCAL_SERVER,
                ) {
                    if manager
                        .ActivateApplication(
                            windows::core::PCWSTR(wide(id).as_ptr()),
                            None,
                            ws::AO_NONE,
                        )
                        .is_ok()
                    {
                        return true;
                    }
                }
            }
        }
    }
    shell_open(target, "", "")
}
pub fn run_input(line: &str) -> bool {
    let input = line.trim();
    if input.is_empty() {
        return false;
    }
    if Path::new(input).exists() {
        return launch(&Item::new("", input));
    }
    let (exe, args) = if let Some(s) = input.strip_prefix('"') {
        s.split_once('"').unwrap_or((s, ""))
    } else {
        input.split_once(char::is_whitespace).unwrap_or((input, ""))
    };
    if args.trim().is_empty() {
        launch(&Item::new("", exe))
    } else {
        shell_open(exe, args.trim(), "open")
    }
}
/// A terminal with the rights of an administrator. Windows asks for permission first.
pub fn elevated_terminal() {
    std::thread::spawn(|| {
        let _co = Com::init();
        shell_open(&terminal(), "", "runas");
    });
}
pub fn launch_background(item: Item) {
    std::thread::spawn(move || {
        let _co = Com::init();
        if !launch(&item) {
            message(&match item.target.strip_prefix(RUN) {
                Some(line) => format!("Bulunamadı: {line}"),
                None => format!(
                    "{} açılamadı. Uygulama veya dosya taşınmış olabilir.",
                    item.name
                ),
            });
        }
    });
}
pub fn clipboard_text() -> String {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return String::new();
        }
        let mut s = String::new();
        let data = GetClipboardData(13);
        if !data.is_null() {
            let p = GlobalLock(data);
            if !p.is_null() {
                s = from_wide(std::slice::from_raw_parts(
                    p.cast(),
                    (GlobalSize(data) / 2).min(4096),
                ));
                GlobalUnlock(data);
            }
        }
        CloseClipboard();
        s
    }
}
pub fn copy_text(owner: HWND, s: &str) {
    unsafe {
        let t = wide(s);
        if OpenClipboard(owner) == 0 {
            return;
        }
        let h = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        if !h.is_null() {
            let p = GlobalLock(h);
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(t.as_ptr(), p.cast(), t.len());
                GlobalUnlock(h);
                if EmptyClipboard() == 0 || SetClipboardData(13, h).is_null() {
                    GlobalFree(h);
                }
            } else {
                GlobalFree(h);
            }
        }
        CloseClipboard();
    }
}
pub fn command_hidden(exe: &Path, args: &[&str]) -> bool {
    Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}
pub fn message(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            ui::wide(s).as_ptr(),
            wide("RustShell").as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}
pub fn confirm(s: &str) -> bool {
    unsafe {
        MessageBoxW(
            null_mut(),
            ui::wide(s).as_ptr(),
            wide("RustShell").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_SETFOREGROUND,
        ) == IDYES
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_not_found_is_run() {
        let apps = [Item::new("Notepad0", "x")];
        let targets = |query: &str| {
            let found = results(query, &apps, &[], &[]);
            found.into_iter().map(|it| it.target).collect::<Vec<_>>()
        };
        assert_eq!(targets("note"), ["x"]);
        assert_eq!(targets(" services.msc "), ["run:services.msc"]);
        assert_eq!(targets("cmd /k ver"), ["run:cmd /k ver"]);
        assert!(targets("  ").len() <= 1);
    }
    #[test]
    fn search_turkish() {
        assert_eq!(fold("İNDİRİLENLER ı I"), "indirilenler i i");
        assert_eq!(
            results("gorev", &[Item::new("Görev Yöneticisi", "x")], &[], &[]).len(),
            1
        );
    }
    #[test]
    fn grid_collisions() {
        let mut p = Preferences::default();
        p.desk.insert("a".into(), (0, 0));
        p.desk.insert("b".into(), (0, 0));
        let it = vec![Item::new("a", "a"), Item::new("b", "b")];
        let out = desktop_pos(&it, &p, 1920, 1080);
        assert_ne!(out[0], out[1]);
    }
}
