//! Filesystem listing and file operations (copy, move, delete).

use std::fs;
use std::io;
use std::path::Path;
use std::time::SystemTime;

use rayon::prelude::*;

use crate::model::Item;
use crate::platform;

/// Read a directory. Metadata is fetched in parallel for large directories and
/// the result is sorted folders-first, then case-insensitively by name.
pub fn list_dir(dir: &Path, show_hidden: bool) -> io::Result<Vec<Item>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        entries.push(entry);
    }

    let mut items: Vec<Item> = entries
        .into_par_iter()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let meta = fs::symlink_metadata(&path).ok()?;
            // Follow symlinks for the directory flag, but never fail on broken links.
            let is_dir = if meta.file_type().is_symlink() {
                fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false)
            } else {
                meta.is_dir()
            };
            if !show_hidden && platform::is_hidden(&path, &meta, &name) {
                return None;
            }
            let full_name = path.to_string_lossy().to_string();
            let modified: Option<SystemTime> = meta.modified().ok();
            Some(if is_dir {
                Item::dir(name, full_name, modified)
            } else {
                let size = if meta.is_file() { meta.len() } else { 0 };
                Item::file(name, full_name, size, modified)
            })
        })
        .collect();

    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name_lower.cmp(&b.name_lower))
    });
    Ok(items)
}

/// Copy a file or directory tree. Existing files are overwritten.
pub fn copy_path(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::metadata(src)?;
    if meta.is_dir() {
        copy_dir(src, dst)
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            // Skip symlinks to avoid cycles and unexpected copies.
            continue;
        }
        if file_type.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

/// Move a file or directory, falling back to copy + delete across volumes.
pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(err) if is_cross_device(&err) => {
            copy_path(src, dst)?;
            remove_path(src)
        }
        Err(err) => Err(err),
    }
}

fn is_cross_device(err: &io::Error) -> bool {
    #[cfg(unix)]
    {
        // EXDEV
        err.raw_os_error() == Some(18)
    }
    #[cfg(windows)]
    {
        // ERROR_NOT_SAME_DEVICE
        err.raw_os_error() == Some(17)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = err;
        false
    }
}

/// Human-readable attribute summary for the Properties dialog.
pub fn describe_attributes(meta: &fs::Metadata) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let attrs = meta.file_attributes();
        let mut parts = Vec::new();
        if attrs & 0x1 != 0 {
            parts.push("ReadOnly");
        }
        if attrs & 0x2 != 0 {
            parts.push("Hidden");
        }
        if attrs & 0x4 != 0 {
            parts.push("System");
        }
        if attrs & 0x10 != 0 {
            parts.push("Directory");
        }
        if attrs & 0x20 != 0 {
            parts.push("Archive");
        }
        if parts.is_empty() {
            "Normal".to_string()
        } else {
            parts.join(", ")
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = meta.mode();
        let kind = if meta.is_dir() {
            'd'
        } else if meta.file_type().is_symlink() {
            'l'
        } else {
            '-'
        };
        let mut out = String::new();
        out.push(kind);
        for shift in [6, 3, 0] {
            let bits = (mode >> shift) & 0o7;
            out.push(if bits & 0o4 != 0 { 'r' } else { '-' });
            out.push(if bits & 0o2 != 0 { 'w' } else { '-' });
            out.push(if bits & 0o1 != 0 { 'x' } else { '-' });
        }
        out
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = meta;
        String::new()
    }
}

/// Recursively delete a file or directory.
pub fn remove_path(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}
