use super::{en, es};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    ptr::null_mut,
    sync::atomic::{AtomicU8, Ordering},
};

/// The texts in the source are Turkish; the others live in their own module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Turkish,
    English,
    Spanish,
}

impl Language {
    /// Without one it is that of the system, which goes before the first one.
    pub fn next(chosen: Option<Self>) -> Option<Self> {
        match chosen {
            None => Some(Self::Turkish),
            Some(Self::Turkish) => Some(Self::English),
            Some(Self::English) => Some(Self::Spanish),
            Some(Self::Spanish) => None,
        }
    }
    /// The first of those the user prefers that there is here.
    pub fn of_the_system() -> Self {
        use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
        let (mut count, mut size) = (0, 0);
        let list = unsafe {
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, null_mut(), &mut size);
            let mut list = vec![0; size as usize];
            let room = list.as_mut_ptr();
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, room, &mut size);
            list
        };
        Self::first_of(&String::from_utf16_lossy(&list))
    }
    fn first_of(names: &str) -> Self {
        let known = |name: &str| match name.split('-').next()? {
            "tr" => Some(Self::Turkish),
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            _ => None,
        };
        names.split('\0').find_map(known).unwrap_or(Self::English)
    }
    /// For the setting that changes it, always in the language itself.
    pub fn title(chosen: Option<Self>) -> &'static str {
        match chosen {
            Some(Self::Turkish) => "Dil · Türkçe",
            Some(Self::English) => "Language · English",
            Some(Self::Spanish) => "Idioma · Español",
            None => match Self::of_the_system() {
                Self::Turkish => "Dil · Sistemin dili",
                Self::English => "Language · That of the system",
                Self::Spanish => "Idioma · El del sistema",
            },
        }
    }
}

static LANGUAGE: AtomicU8 = AtomicU8::new(Language::Spanish as u8);
pub fn set_language(value: Language) {
    LANGUAGE.store(value as u8, Ordering::Relaxed);
}

const MONTHS: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];

pub fn wide(s: &str) -> Vec<u16> {
    super::wide(&tr(s))
}
pub fn tr(s: &str) -> Cow<'_, str> {
    match LANGUAGE.load(Ordering::Relaxed) {
        v if v == Language::Turkish as u8 => Cow::Borrowed(s),
        v if v == Language::Spanish as u8 => translate(s, es::word, es::PARTS, es::WINDOWS),
        _ => translate(s, en::word, en::PARTS, en::WINDOWS),
    }
}
fn translate<'a>(
    s: &'a str,
    word: fn(&str) -> Option<&'static str>,
    parts: &[(&str, &str)],
    windows: &str,
) -> Cow<'a, str> {
    if let Some(found) = word(s) {
        return Cow::Borrowed(found);
    }
    let mut out = s.to_string();
    for (a, b) in parts {
        out = out.replace(a, b);
    }
    for month in MONTHS {
        if let Some(rest) = out.strip_prefix(month).filter(|rest| rest.starts_with(' ')) {
            out = format!("{}{rest}", word(month).unwrap_or(month));
            break;
        }
    }
    if let Some(n) = out.strip_suffix(" pencere") {
        if n.parse::<usize>().is_ok() {
            out = format!("{n} {windows}");
        }
    }
    if out == s {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text with letters that only Turkish has must be translated.
    #[test]
    fn the_first_language_there_is() {
        let of = Language::first_of;
        assert_eq!(of("fr-FR\0es-MX\0en-US\0\0"), Language::Spanish);
        assert_eq!(of("tr\0\0"), Language::Turkish);
        assert_eq!(of("\0"), Language::English);
    }
    #[test]
    fn nothing_stays_in_turkish() {
        const SOURCES: [&str; 12] = [
            include_str!("calendar.rs"),
            include_str!("main.rs"),
            include_str!("platform.rs"),
            include_str!("recording.rs"),
            include_str!("rename.rs"),
            include_str!("files.rs"),
            include_str!("bar.rs"),
            include_str!("settings_view.rs"),
            include_str!("snipping.rs"),
            include_str!("switcher.rs"),
            include_str!("weather.rs"),
            include_str!("widget.rs"),
        ];
        let is_turkish = |s: &str| s.contains(['ğ', 'ı', 'ş', 'Ğ', 'İ', 'Ş']);
        for line in SOURCES.iter().flat_map(|source| source.lines()) {
            // Letters on their own belong to the search, which ignores accents.
            if line.contains(".replace(") || line.contains("assert") || line.contains("fold(") {
                continue;
            }
            for text in line.split('"').skip(1).step_by(2) {
                for (word, parts) in [
                    (en::word as fn(&str) -> _, en::PARTS),
                    (es::word, es::PARTS),
                ] {
                    let done = translate(text, word, parts, "");
                    assert!(!is_turkish(&done), "{text} -> {done}");
                }
            }
        }
    }
}
