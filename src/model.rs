//! Shared data model: filesystem/archive items, locations and formatting helpers.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local};

use crate::loc::{t, Lang};

#[derive(Clone, Debug)]
pub struct Item {
    /// Display name (leaf).
    pub name: String,
    /// Full filesystem path, or normalised archive entry key.
    pub full_name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Compressed size for archive entries (0 when unknown).
    pub compressed: u64,
    pub modified: Option<SystemTime>,
    /// True for drive entries in "This PC".
    pub is_drive: bool,
    /// Localisation key for the drive type ("DriveFixed", ...).
    pub drive_type_key: &'static str,
    /// Used and total bytes for drive entries.
    pub drive_used: u64,
    pub drive_total: u64,
    /// Lower-cased name for fast searching.
    pub name_lower: String,
}

impl Item {
    pub fn file(name: String, full_name: String, size: u64, modified: Option<SystemTime>) -> Self {
        let name_lower = name.to_lowercase();
        Self {
            name,
            full_name,
            is_dir: false,
            size,
            compressed: 0,
            modified,
            is_drive: false,
            drive_type_key: "DriveUnknown",
            drive_used: 0,
            drive_total: 0,
            name_lower,
        }
    }

    pub fn dir(name: String, full_name: String, modified: Option<SystemTime>) -> Self {
        let name_lower = name.to_lowercase();
        Self {
            name,
            full_name,
            is_dir: true,
            size: 0,
            compressed: 0,
            modified,
            is_drive: false,
            drive_type_key: "DriveUnknown",
            drive_used: 0,
            drive_total: 0,
            name_lower,
        }
    }

    pub fn drive(
        name: String,
        full_name: String,
        drive_type_key: &'static str,
        used: u64,
        total: u64,
    ) -> Self {
        let name_lower = name.to_lowercase();
        Self {
            name,
            full_name,
            is_dir: true,
            size: 0,
            compressed: 0,
            modified: None,
            is_drive: true,
            drive_type_key,
            drive_used: used,
            drive_total: total,
            name_lower,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    ThisPc,
    Fs(PathBuf),
    Archive { path: PathBuf, prefix: String },
}

impl Location {
    pub fn is_archive(&self) -> bool {
        matches!(self, Location::Archive { .. })
    }

    pub fn is_this_pc(&self) -> bool {
        matches!(self, Location::ThisPc)
    }

    pub fn is_fs(&self) -> bool {
        matches!(self, Location::Fs(_))
    }

    pub fn fs_path(&self) -> Option<&Path> {
        match self {
            Location::Fs(p) => Some(p),
            _ => None,
        }
    }
}

/// True for languages that use a decimal comma.
pub fn decimal_comma(lang: Lang) -> bool {
    matches!(
        lang,
        Lang::Tr | Lang::Es | Lang::Fr | Lang::De | Lang::It | Lang::Pt | Lang::Ru
    )
}

/// Format a byte count using binary units (1 KB = 1024 B), mirroring the original zpX.
pub fn format_size(bytes: u64, lang: Lang) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let mut text = if unit == 0 || value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    if decimal_comma(lang) {
        text = text.replace('.', ",");
    }
    format!("{text} {}", UNITS[unit])
}

/// Locale-aware date/time formatting for file listings.
pub fn format_time(time: SystemTime, lang: Lang) -> String {
    let dt: DateTime<Local> = time.into();
    match lang {
        Lang::En => dt.format("%m/%d/%Y %I:%M %p").to_string(),
        Lang::Fr => dt.format("%d/%m/%Y %H:%M").to_string(),
        Lang::Ja | Lang::Zh => dt.format("%Y/%m/%d %H:%M").to_string(),
        _ => dt.format("%d.%m.%Y %H:%M").to_string(),
    }
}

/// Human-readable date and time for property dialogs.
pub fn format_datetime_full(time: SystemTime, lang: Lang) -> String {
    let dt: DateTime<Local> = time.into();
    match lang {
        Lang::En => dt.format("%m/%d/%Y %I:%M:%S %p").to_string(),
        Lang::Fr => dt.format("%d/%m/%Y %H:%M:%S").to_string(),
        Lang::Ja | Lang::Zh => dt.format("%Y/%m/%d %H:%M:%S").to_string(),
        _ => dt.format("%d.%m.%Y %H:%M:%S").to_string(),
    }
}

/// Upper-cased extension used in the "Type" column, or localised Folder/File.
pub fn type_label(item: &Item, lang: Lang) -> String {
    if item.is_drive {
        return t(lang, item.drive_type_key).to_string();
    }
    if item.is_dir {
        return t(lang, "Folder").to_string();
    }
    match Path::new(&item.name).extension() {
        Some(ext) if !ext.is_empty() => ext.to_string_lossy().to_uppercase(),
        _ => t(lang, "File").to_string(),
    }
}

/// Build a `UsedOf` string ("1.2 GB used of 10 GB").
pub fn format_used_of(used: u64, total: u64, lang: Lang) -> String {
    t(lang, "UsedOf")
        .replace("{0}", &format_size(used, lang))
        .replace("{1}", &format_size(total, lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_formatting() {
        assert_eq!(format_size(0, Lang::En), "0 B");
        assert_eq!(format_size(999, Lang::En), "999 B");
        assert_eq!(format_size(1024, Lang::En), "1.0 KB");
        assert_eq!(format_size(1536, Lang::En), "1.5 KB");
        assert_eq!(format_size(1536, Lang::Tr), "1,5 KB");
        assert_eq!(format_size(150 * 1024 * 1024, Lang::En), "150 MB");
        assert_eq!(format_size(1024 * 1024 * 1024, Lang::En), "1.0 GB");
    }

    #[test]
    fn type_labels() {
        let item = Item::file("photo.PNG".into(), "photo.PNG".into(), 1, None);
        assert_eq!(type_label(&item, Lang::En), "PNG");
        let item = Item::file("README".into(), "README".into(), 1, None);
        assert_eq!(type_label(&item, Lang::En), "File");
        let item = Item::dir("src".into(), "src".into(), None);
        assert_eq!(type_label(&item, Lang::En), "Folder");
        assert_eq!(type_label(&item, Lang::Tr), "Klasör");
    }
}
