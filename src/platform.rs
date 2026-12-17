//! Platform integration: drive listing, hidden-file detection, shell integration.

use std::fs;
use std::path::Path;
#[cfg(not(windows))]
use std::time::SystemTime;

use crate::loc::Lang;
use crate::model::Item;

/// List drives (Windows) or mount points (macOS/Linux) for the "This PC" view.
pub fn list_drives(_lang: Lang) -> Vec<Item> {
    let mut items = Vec::new();
    if let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() {
        for disk in disks.iter() {
            let mount = disk.mount_point();
            let mount_str = mount.to_string_lossy().to_string();
            if mount_str.is_empty() {
                continue;
            }
            #[cfg(target_os = "macos")]
            {
                // Hide internal APFS helper mounts; keep / and external volumes.
                if mount_str.starts_with("/System/Volumes") {
                    continue;
                }
            }
            let total = disk.total_space();
            let avail = disk.available_space();
            let used = total.saturating_sub(avail);
            #[cfg(windows)]
            {
                if !mount_str.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    continue;
                }
            }
            let key = drive_type_key(&mount_str, disk.is_removable());
            let mut name = mount_str.clone();
            // Append the volume label when it adds information (e.g. "C:\ (Windows)").
            let label = disk.name().to_string_lossy().to_string();
            if !label.is_empty()
                && label != mount_str
                && !label.starts_with('/')
                && !label.starts_with("\\\\")
                && label != "root"
            {
                name = format!("{mount_str} ({label})");
            }
            items.push(Item::drive(name, mount_str, key, used, total));
        }
    }

    #[cfg(not(windows))]
    if items.is_empty() {
        // Fallback on Unix systems where disk enumeration is unavailable.
        let modified: Option<SystemTime> = fs::metadata("/").and_then(|m| m.modified()).ok();
        items.push(Item::drive("/".into(), "/".into(), "DriveFixed", 0, 0));
        if let Some(home) = dirs::home_dir() {
            let name = format!("~  {}", home.display());
            let meta = fs::metadata(&home)
                .and_then(|m| m.modified())
                .ok()
                .or(modified);
            let mut item =
                Item::drive(name, home.to_string_lossy().to_string(), "DriveFixed", 0, 0);
            item.modified = meta;
            items.push(item);
        }
    }

    items.sort_by_key(|a| a.full_name.to_lowercase());
    items
}

#[cfg(windows)]
fn drive_type_key(mount: &str, removable: bool) -> &'static str {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
    }
    let wide: Vec<u16> = mount.encode_utf16().chain(std::iter::once(0)).collect();
    let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
    match kind {
        2 => "DriveRemovable",
        3 => "DriveFixed",
        4 => "DriveNetwork",
        5 => "DriveCd",
        6 => "DriveRam",
        _ if removable => "DriveRemovable",
        _ => "DriveFixed",
    }
}

#[cfg(not(windows))]
fn drive_type_key(_mount: &str, removable: bool) -> &'static str {
    if removable {
        "DriveRemovable"
    } else {
        "DriveFixed"
    }
}

/// Hidden attribute / dot-file detection.
pub fn is_hidden(_path: &Path, meta: &fs::Metadata, name: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        let _ = name;
        meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        name.starts_with('.')
    }
}

/// Open a file or folder with the default OS application.
pub fn open_path(path: &Path) -> std::io::Result<()> {
    open::that(path)
}

/// Register "Compress with zpX" / "Extract here with zpX" in the Explorer context menu.
/// This is a no-op outside Windows. All writes go to HKCU, so no admin rights are needed.
pub fn register_shell_integration(exe: &Path, lang: Lang) {
    #[cfg(windows)]
    {
        let exe_str = exe.to_string_lossy().to_string();
        if exe_str.is_empty() {
            return;
        }
        let compress = crate::loc::t(lang, "CompressWithZpX");
        let compress_folder = crate::loc::t(lang, "CompressFolderWithZpX");
        let extract = crate::loc::t(lang, "ExtractHereWithZpX");
        let _ = register_all(&exe_str, compress, compress_folder, extract);
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, lang);
    }
}

/// Remove the Explorer context menu entries written by [`register_shell_integration`].
pub fn remove_shell_integration() {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for path in [
            r"Software\Classes\*\shell\zpX",
            r"Software\Classes\Directory\shell\zpX",
            r"Software\Classes\Directory\Background\shell\zpX",
            r"Software\Classes\*\shell\zpX.Extract",
        ] {
            let _ = hkcu.delete_subkey_all(path);
        }
    }
}

#[cfg(windows)]
fn register_all(
    exe: &str,
    compress: &str,
    compress_folder: &str,
    extract: &str,
) -> std::io::Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    fn verb(
        hkcu: &RegKey,
        path: &str,
        label: &str,
        exe: &str,
        command: &str,
        multi_select: bool,
    ) -> std::io::Result<()> {
        let (key, _) = hkcu.create_subkey(path)?;
        key.set_value("", &label)?;
        key.set_value("Icon", &exe)?;
        if multi_select {
            key.set_value("MultiSelectModel", &"Player")?;
        }
        let (cmd_key, _) = hkcu.create_subkey(format!("{path}\\command"))?;
        cmd_key.set_value("", &command)?;
        Ok(())
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    verb(
        &hkcu,
        r"Software\Classes\*\shell\zpX",
        compress,
        exe,
        &format!("\"{exe}\" --compress \"%1\""),
        true,
    )?;
    verb(
        &hkcu,
        r"Software\Classes\Directory\shell\zpX",
        compress,
        exe,
        &format!("\"{exe}\" --compress \"%1\""),
        true,
    )?;
    verb(
        &hkcu,
        r"Software\Classes\Directory\Background\shell\zpX",
        compress_folder,
        exe,
        &format!("\"{exe}\" --compress \"%V\""),
        false,
    )?;
    verb(
        &hkcu,
        r"Software\Classes\*\shell\zpX.Extract",
        extract,
        exe,
        &format!("\"{exe}\" --extract-here \"%1\""),
        false,
    )?;
    Ok(())
}
