//! Archive engine: listing, testing, extraction and creation.
//!
//! All extraction paths are sanitised before touching the filesystem so that
//! malicious archive entries (`../`, absolute paths, drive prefixes) cannot
//! escape the destination directory.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, TimeZone, Timelike};
use sevenz_rust::{Password, SevenZReader};

pub const IO_BUF: usize = 1 << 20; // 1 MiB streaming buffer

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum ArchiveError {
    Io(io::Error),
    PasswordRequired,
    WrongPassword,
    Unsupported(String),
    Other(String),
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Io(e) => write!(f, "{e}"),
            ArchiveError::PasswordRequired => write!(f, "Password required"),
            ArchiveError::WrongPassword => write!(f, "Wrong password or corrupted archive"),
            ArchiveError::Unsupported(m) => write!(f, "Unsupported archive: {m}"),
            ArchiveError::Other(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

impl From<io::Error> for ArchiveError {
    fn from(value: io::Error) -> Self {
        ArchiveError::Io(value)
    }
}

impl From<zip::result::ZipError> for ArchiveError {
    fn from(value: zip::result::ZipError) -> Self {
        ArchiveError::Other(value.to_string())
    }
}

impl From<sevenz_rust::Error> for ArchiveError {
    fn from(value: sevenz_rust::Error) -> Self {
        ArchiveError::Other(value.to_string())
    }
}

impl From<unrar::error::UnrarError> for ArchiveError {
    fn from(value: unrar::error::UnrarError) -> Self {
        ArchiveError::Other(value.to_string())
    }
}

impl From<iso9660::ISOError> for ArchiveError {
    fn from(value: iso9660::ISOError) -> Self {
        ArchiveError::Other(value.to_string())
    }
}

type Result<T> = std::result::Result<T, ArchiveError>;

fn zip_err(err: zip::result::ZipError, had_password: bool) -> ArchiveError {
    use zip::result::ZipError;
    match err {
        ZipError::InvalidPassword => {
            if had_password {
                ArchiveError::WrongPassword
            } else {
                ArchiveError::PasswordRequired
            }
        }
        ZipError::UnsupportedArchive(msg)
            if msg.contains("PASSWORD_REQUIRED")
                || msg.to_ascii_lowercase().contains("password required") =>
        {
            if had_password {
                ArchiveError::WrongPassword
            } else {
                ArchiveError::PasswordRequired
            }
        }
        ZipError::Io(io) if had_password && io.kind() == io::ErrorKind::InvalidData => {
            ArchiveError::WrongPassword
        }
        other => ArchiveError::Other(other.to_string()),
    }
}

fn sevenz_err(err: sevenz_rust::Error, had_password: bool) -> ArchiveError {
    let lower = err.to_string().to_ascii_lowercase();
    if lower.contains("password")
        || lower.contains("aes")
        || lower.contains("crc")
        || lower.contains("checksum")
    {
        if had_password {
            ArchiveError::WrongPassword
        } else {
            ArchiveError::PasswordRequired
        }
    } else {
        ArchiveError::Other(err.to_string())
    }
}

fn unrar_err(err: unrar::error::UnrarError, had_password: bool) -> ArchiveError {
    let lower = err.to_string().to_ascii_lowercase();
    if lower.contains("password") {
        if had_password {
            ArchiveError::WrongPassword
        } else {
            ArchiveError::PasswordRequired
        }
    } else {
        ArchiveError::Other(err.to_string())
    }
}

// ---------------------------------------------------------------------------
// Formats & entries
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Zip,
    SevenZ,
    Rar,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    TarZst,
    Gz,
    Bz2,
    Xz,
    Zst,
    Iso,
}

pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "zpx", "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "tbz", "xz", "txz", "zst",
    "tzst", "iso",
];

/// Extension-only check used by the UI (does not touch the filesystem).
pub fn looks_like_archive(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    let Some(ext) = lower.rsplit('.').next() else {
        return false;
    };
    ARCHIVE_EXTENSIONS.contains(&ext)
}

/// Detect the archive format using the extension first and magic bytes second.
pub fn detect_format(path: &Path) -> Option<Format> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();

    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        return Some(Format::TarGz);
    }
    if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") || lower.ends_with(".tbz") {
        return Some(Format::TarBz2);
    }
    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        return Some(Format::TarXz);
    }
    if lower.ends_with(".tar.zst") || lower.ends_with(".tzst") {
        return Some(Format::TarZst);
    }
    if lower.ends_with(".zpx") {
        // .zpx is normally a ZIP container, but a 7z container is allowed when
        // file-name encryption was requested. Sniff the magic to be sure.
        if matches!(sniff(path), Some(Magic::SevenZ)) {
            return Some(Format::SevenZ);
        }
        return Some(Format::Zip);
    }

    let ext = name.rsplit('.').next().unwrap_or("");
    let by_ext = match ext {
        "zip" => Some(Format::Zip),
        "7z" => Some(Format::SevenZ),
        "rar" => Some(Format::Rar),
        "tar" => Some(Format::Tar),
        "gz" | "gzip" => Some(Format::Gz),
        "bz2" | "bzip2" => Some(Format::Bz2),
        "xz" => Some(Format::Xz),
        "zst" | "zstd" => Some(Format::Zst),
        "iso" => Some(Format::Iso),
        _ => None,
    };
    if by_ext.is_some() {
        return by_ext;
    }

    match sniff(path)? {
        Magic::Zip => Some(Format::Zip),
        Magic::SevenZ => Some(Format::SevenZ),
        Magic::Rar => Some(Format::Rar),
        Magic::Gzip => Some(Format::Gz),
        Magic::Bzip2 => Some(Format::Bz2),
        Magic::Xz => Some(Format::Xz),
        Magic::Zstd => Some(Format::Zst),
        Magic::Iso => Some(Format::Iso),
        Magic::Tar => Some(Format::Tar),
    }
}

enum Magic {
    Zip,
    SevenZ,
    Rar,
    Gzip,
    Bzip2,
    Xz,
    Zstd,
    Iso,
    Tar,
}

fn sniff(path: &Path) -> Option<Magic> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 512];
    let n = file.read(&mut head).ok()?;
    let h = &head[..n];
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") || h.starts_with(b"PK\x07\x08")
    {
        return Some(Magic::Zip);
    }
    if h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Some(Magic::SevenZ);
    }
    if h.starts_with(b"Rar!\x1A\x07") {
        return Some(Magic::Rar);
    }
    if h.starts_with(&[0x1F, 0x8B]) {
        return Some(Magic::Gzip);
    }
    if h.starts_with(b"BZh") {
        return Some(Magic::Bzip2);
    }
    if h.starts_with(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00]) {
        return Some(Magic::Xz);
    }
    if h.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        return Some(Magic::Zstd);
    }
    if n >= 262 && &head[257..262] == b"ustar" {
        return Some(Magic::Tar);
    }
    // ISO 9660 signature is at offset 32769 (sector 16).
    let mut iso_sig = [0u8; 5];
    if std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(32769)).is_ok()
        && file.read_exact(&mut iso_sig).is_ok()
        && &iso_sig == b"CD001"
    {
        return Some(Magic::Iso);
    }
    None
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Normalised entry key (forward slashes, no leading/trailing slash).
    pub key: String,
    pub is_dir: bool,
    pub size: u64,
    /// Compressed size when known (0 otherwise).
    pub compressed: u64,
    pub modified: Option<SystemTime>,
}

pub fn normalize_key(name: &str) -> String {
    let s = name.replace('\\', "/");
    let s = s.trim_start_matches('/');
    let s = s.trim_end_matches('/');
    s.to_string()
}

/// Normalise an archive folder prefix so that it either is empty or ends in `/`.
pub fn normalize_prefix(prefix: &str) -> String {
    let mut p = normalize_key(prefix);
    if !p.is_empty() {
        p.push('/');
    }
    p
}

fn matches_prefix(key: &str, prefix: &str) -> bool {
    prefix.is_empty() || key == prefix.trim_end_matches('/') || key.starts_with(prefix)
}

fn relative_to_prefix<'a>(key: &'a str, prefix: &str) -> &'a str {
    if prefix.is_empty() {
        key
    } else if key.len() >= prefix.len() && key.starts_with(prefix) {
        &key[prefix.len()..]
    } else {
        ""
    }
}

/// Relative path inside an archive, or `None` when it would traverse upwards or is malformed.
fn safe_relative(rel: &str) -> Option<PathBuf> {
    if rel.is_empty() {
        return Some(PathBuf::new());
    }
    let mut out = PathBuf::new();
    for component in rel.split(['/', '\\']) {
        match component {
            "" | "." => {}
            ".." => return None,
            c if c.contains(':') || c.contains('\0') => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

fn zip_datetime_to_system(dt: zip::DateTime) -> Option<SystemTime> {
    if dt.year() < 1980 {
        return None;
    }
    let date =
        chrono::NaiveDate::from_ymd_opt(dt.year() as i32, dt.month() as u32, dt.day() as u32)?;
    let time = date.and_hms_opt(dt.hour() as u32, dt.minute() as u32, dt.second() as u32)?;
    Some(Local.from_local_datetime(&time).earliest()?.into())
}

fn system_to_zip_datetime(t: SystemTime) -> zip::DateTime {
    let dt: chrono::DateTime<Local> = t.into();
    let (y, mo, d) = (
        dt.year().clamp(1980, 2107) as u16,
        dt.month() as u8,
        dt.day() as u8,
    );
    zip::DateTime::from_date_and_time(
        y,
        mo,
        d,
        dt.hour() as u8,
        dt.minute() as u8,
        dt.second() as u8,
    )
    .unwrap_or_default()
}

fn strip_single_ext(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    for ext in [".gz", ".gzip", ".bz2", ".bzip2", ".xz", ".zst", ".zstd"] {
        if lower.ends_with(ext) && name.len() > ext.len() {
            return name[..name.len() - ext.len()].to_string();
        }
    }
    name.to_string()
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// List all entries of an archive.
pub fn list(path: &Path, password: Option<&str>) -> Result<Vec<Entry>> {
    let format = detect_format(path)
        .ok_or_else(|| ArchiveError::Unsupported("unknown archive format".into()))?;
    match format {
        Format::Zip => list_zip(path),
        Format::SevenZ => list_7z(path, password),
        Format::Rar => list_rar(path, password),
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz | Format::TarZst => {
            list_tar(path, format)
        }
        Format::Gz | Format::Bz2 | Format::Xz | Format::Zst => list_single(path, format),
        Format::Iso => list_iso(path),
    }
}

/// Test the archive integrity. Returns the number of verified file entries.
pub fn test(path: &Path, password: Option<&str>, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let format = detect_format(path)
        .ok_or_else(|| ArchiveError::Unsupported("unknown archive format".into()))?;
    match format {
        Format::Zip => test_zip(path, password, progress),
        Format::SevenZ => test_7z(path, password, progress),
        Format::Rar => test_rar(path, password, progress),
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz | Format::TarZst => {
            test_tar(path, format, progress)
        }
        Format::Gz | Format::Bz2 | Format::Xz | Format::Zst => test_single(path, format, progress),
        Format::Iso => test_iso(path, progress),
    }
}

/// Extract entries under `prefix` into `dest`. Returns the number of files written.
pub fn extract(
    path: &Path,
    dest: &Path,
    prefix: &str,
    password: Option<&str>,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let format = detect_format(path)
        .ok_or_else(|| ArchiveError::Unsupported("unknown archive format".into()))?;
    let prefix = normalize_prefix(prefix);
    fs::create_dir_all(dest)?;
    match format {
        Format::Zip => extract_zip(path, dest, &prefix, password, progress),
        Format::SevenZ => extract_7z(path, dest, &prefix, password, progress),
        Format::Rar => extract_rar(path, dest, &prefix, password, progress),
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz | Format::TarZst => {
            extract_tar(path, format, dest, &prefix, progress)
        }
        Format::Gz | Format::Bz2 | Format::Xz | Format::Zst => {
            extract_single(path, format, dest, progress)
        }
        Format::Iso => extract_iso(path, dest, &prefix, progress),
    }
}

/// Extract a single entry to `dest/<entry name>`. Used by "Open" on archive entries.
pub fn extract_entry(
    path: &Path,
    entry_key: &str,
    dest: &Path,
    password: Option<&str>,
) -> Result<PathBuf> {
    let format = detect_format(path)
        .ok_or_else(|| ArchiveError::Unsupported("unknown archive format".into()))?;
    let key = normalize_key(entry_key);
    let rel = safe_relative(&key).ok_or_else(|| ArchiveError::Other("Unsafe entry path".into()))?;
    let target = dest.join(&rel);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }

    match format {
        Format::Zip => {
            let mut zip =
                zip::ZipArchive::new(BufReader::with_capacity(IO_BUF, File::open(path)?))?;
            let mut found = None;
            for i in 0..zip.len() {
                let raw = zip
                    .by_index_raw(i)
                    .map_err(|e| zip_err(e, password.is_some()))?;
                let name = raw.name().map_err(|e| zip_err(e, password.is_some()))?;
                if normalize_key(&name) == key {
                    found = Some(i);
                    break;
                }
            }
            let idx = found.ok_or_else(|| ArchiveError::Other("Entry not found".into()))?;
            let mut reader = match password {
                Some(pw) => zip.by_index_decrypt(idx, pw.as_bytes()),
                None => zip.by_index(idx),
            }
            .map_err(|e| zip_err(e, password.is_some()))?;
            let mut out = BufWriter::with_capacity(IO_BUF, File::create(&target)?);
            io::copy(&mut reader, &mut out)?;
            out.flush()?;
        }
        Format::SevenZ => {
            let mut reader = SevenZReader::open(
                path,
                password.map(Password::from).unwrap_or_else(Password::empty),
            )
            .map_err(|e| sevenz_err(e, password.is_some()))?;
            let mut done = false;
            let mut failure: Option<ArchiveError> = None;
            reader
                .for_each_entries(|entry, rd| {
                    if normalize_key(entry.name()) == key {
                        match File::create(&target).and_then(|f| {
                            let mut w = BufWriter::with_capacity(IO_BUF, f);
                            io::copy(rd, &mut w)?;
                            w.flush()
                        }) {
                            Ok(()) => {
                                done = true;
                                Ok(false)
                            }
                            Err(e) => {
                                failure = Some(ArchiveError::Io(e));
                                Ok(false)
                            }
                        }
                    } else {
                        // Keep the solid stream in sync.
                        let _ = io::copy(rd, &mut io::sink());
                        Ok(true)
                    }
                })
                .map_err(|e| sevenz_err(e, password.is_some()))?;
            if let Some(e) = failure {
                return Err(e);
            }
            if !done {
                return Err(ArchiveError::Other("Entry not found".into()));
            }
        }
        _ => {
            // For the remaining formats, extract only the parent prefix then pick our file.
            let parent_prefix = match key.rfind('/') {
                Some(pos) => format!("{}/", &key[..pos]),
                None => String::new(),
            };
            extract(path, dest, &parent_prefix, password, &mut |_| {})?;
            if !target.exists() {
                return Err(ArchiveError::Other("Entry not found".into()));
            }
        }
    }
    Ok(target)
}

// ---------------------------------------------------------------------------
// Listing
// ---------------------------------------------------------------------------

fn list_zip(path: &Path) -> Result<Vec<Entry>> {
    let mut zip = zip::ZipArchive::new(BufReader::with_capacity(IO_BUF, File::open(path)?))?;
    let mut entries = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        let file = zip.by_index_raw(i).map_err(|e| zip_err(e, false))?;
        let raw_name = file.name().map_err(|e| zip_err(e, false))?.to_string();
        let is_dir = file.is_dir() || raw_name.ends_with('/');
        let key = normalize_key(&raw_name);
        if key.is_empty() {
            continue;
        }
        entries.push(Entry {
            key,
            is_dir,
            size: file.size(),
            compressed: file.compressed_size(),
            modified: file.last_modified().and_then(zip_datetime_to_system),
        });
    }
    Ok(entries)
}

fn list_7z(path: &Path, password: Option<&str>) -> Result<Vec<Entry>> {
    let reader = SevenZReader::open(
        path,
        password.map(Password::from).unwrap_or_else(Password::empty),
    )
    .map_err(|e| sevenz_err(e, password.is_some()))?;
    let mut entries = Vec::with_capacity(reader.archive().files.len());
    for file in &reader.archive().files {
        let key = normalize_key(&file.name);
        if key.is_empty() {
            continue;
        }
        let modified = if file.has_last_modified_date {
            Some(SystemTime::from(file.last_modified_date))
        } else {
            None
        };
        entries.push(Entry {
            key,
            is_dir: file.is_directory,
            size: file.size,
            compressed: file.compressed_size,
            modified,
        });
    }
    Ok(entries)
}

fn list_rar(path: &Path, password: Option<&str>) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let list = match password {
        Some(pw) => unrar::Archive::with_password(path, pw).open_for_listing(),
        None => unrar::Archive::new(path).open_for_listing(),
    };
    let list = list.map_err(|e| unrar_err(e, password.is_some()))?;
    for header in list {
        let header = header.map_err(|e| unrar_err(e, password.is_some()))?;
        let raw = header.filename.to_string_lossy().replace('\\', "/");
        let key = normalize_key(&raw);
        if key.is_empty() {
            continue;
        }
        let modified = unrar_time_to_system(header.file_time);
        entries.push(Entry {
            key,
            is_dir: header.is_directory(),
            size: header.unpacked_size,
            compressed: 0,
            modified,
        });
    }
    Ok(entries)
}

fn unrar_time_to_system(t: u32) -> Option<SystemTime> {
    if t == 0 {
        return None;
    }
    // MS-DOS date/time format (local time).
    let sec = (t & 0x1F) * 2;
    let min = (t >> 5) & 0x3F;
    let hour = (t >> 11) & 0x1F;
    let day = (t >> 16) & 0x1F;
    let month = (t >> 21) & 0x0F;
    let year = (((t >> 25) & 0x7F) + 1980) as i32;
    let date = chrono::NaiveDate::from_ymd_opt(year, month, day)?;
    let time = date.and_hms_opt(hour, min, sec)?;
    Some(Local.from_local_datetime(&time).earliest()?.into())
}

fn tar_decoder(path: &Path, format: Format) -> Result<Box<dyn Read>> {
    let file = BufReader::with_capacity(64 * 1024, File::open(path)?);
    let reader: Box<dyn Read> = match format {
        Format::Tar => Box::new(file),
        Format::TarGz => Box::new(flate2::read::MultiGzDecoder::new(file)),
        Format::TarBz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        Format::TarXz => Box::new(xz2::read::XzDecoder::new(file)),
        Format::TarZst => Box::new(zstd::stream::read::Decoder::new(file)?),
        _ => unreachable!(),
    };
    Ok(reader)
}

fn list_tar(path: &Path, format: Format) -> Result<Vec<Entry>> {
    let mut archive = tar::Archive::new(tar_decoder(path, format)?);
    let mut entries = Vec::new();
    for entry in archive.entries()? {
        let entry = entry?;
        let path_bytes = entry.path_bytes();
        let raw = String::from_utf8_lossy(&path_bytes);
        let key = normalize_key(&raw);
        if key.is_empty() {
            continue;
        }
        let is_dir = entry.header().entry_type().is_dir();
        let size = entry.header().size().unwrap_or(0);
        let modified = entry
            .header()
            .mtime()
            .ok()
            .map(|s| UNIX_EPOCH + Duration::from_secs(s));
        entries.push(Entry {
            key,
            is_dir,
            size,
            compressed: 0,
            modified,
        });
    }
    Ok(entries)
}

fn list_single(path: &Path, format: Format) -> Result<Vec<Entry>> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = strip_single_ext(&file_name);
    let mut size = 0u64;
    if format == Format::Gz {
        // The last 4 bytes of a gzip stream hold the uncompressed size (mod 2^32).
        if let Ok(mut f) = File::open(path) {
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            if len >= 4 {
                let mut tail = [0u8; 4];
                if std::io::Seek::seek(&mut f, std::io::SeekFrom::End(-4)).is_ok()
                    && f.read_exact(&mut tail).is_ok()
                {
                    size = u32::from_le_bytes(tail) as u64;
                }
            }
        }
    }
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
    Ok(vec![Entry {
        key: name.clone(),
        is_dir: false,
        size,
        compressed: fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        modified,
    }])
}

fn iso_clean_name(raw: &str) -> String {
    let base = raw.split(';').next().unwrap_or(raw);
    base.trim_end_matches('.').to_string()
}

fn walk_iso_dir(
    dir: &iso9660::ISODirectory<BufReader<File>>,
    prefix: &str,
    out: &mut Vec<Entry>,
) -> Result<()> {
    for item in dir.contents() {
        let item = match item {
            Ok(i) => i,
            Err(_) => break,
        };
        let name = iso_clean_name(item.identifier());
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        match item {
            iso9660::DirectoryEntry::Directory(sub) => {
                out.push(Entry {
                    key: key.clone(),
                    is_dir: true,
                    size: 0,
                    compressed: 0,
                    modified: None,
                });
                walk_iso_dir(&sub, &key, out)?;
            }
            iso9660::DirectoryEntry::File(file) => {
                let modified = unix_secs_to_system(file.time().unix_timestamp());
                out.push(Entry {
                    key,
                    is_dir: false,
                    size: file.size() as u64,
                    compressed: 0,
                    modified,
                });
            }
        }
    }
    Ok(())
}

fn unix_secs_to_system(secs: i64) -> Option<SystemTime> {
    if secs >= 0 {
        Some(UNIX_EPOCH + Duration::from_secs(secs as u64))
    } else {
        UNIX_EPOCH.checked_sub(Duration::from_secs((-secs) as u64))
    }
}

fn open_iso(path: &Path) -> Result<iso9660::ISO9660<BufReader<File>>> {
    let reader = BufReader::with_capacity(64 * 1024, File::open(path)?);
    Ok(iso9660::ISO9660::new(reader)?)
}

fn list_iso(path: &Path) -> Result<Vec<Entry>> {
    let iso = open_iso(path)?;
    let mut entries = Vec::new();
    walk_iso_dir(&iso.root, "", &mut entries)?;
    Ok(entries)
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

fn copy_with_buf<R: Read + ?Sized, W: Write + ?Sized>(
    reader: &mut R,
    writer: &mut W,
) -> io::Result<u64> {
    io::copy(reader, writer)
}

fn extract_zip(
    path: &Path,
    dest: &Path,
    prefix: &str,
    password: Option<&str>,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let mut zip = zip::ZipArchive::new(BufReader::with_capacity(IO_BUF, File::open(path)?))?;
    let mut count = 0usize;
    for i in 0..zip.len() {
        let (raw_name, is_dir) = {
            let file = zip
                .by_index_raw(i)
                .map_err(|e| zip_err(e, password.is_some()))?;
            let name = file
                .name()
                .map_err(|e| zip_err(e, password.is_some()))?
                .replace('\\', "/");
            (name, file.is_dir())
        };
        let key = normalize_key(&raw_name);
        if key.is_empty() || !matches_prefix(&key, prefix) {
            continue;
        }
        let rel = relative_to_prefix(&key, prefix);
        let Some(rel_path) = safe_relative(rel) else {
            continue;
        };
        if rel_path.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(&rel_path);
        if is_dir {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        progress(rel);
        let mut reader = match password {
            Some(pw) => zip.by_index_decrypt(i, pw.as_bytes()),
            None => zip.by_index(i),
        }
        .map_err(|e| zip_err(e, password.is_some()))?;
        let mut out = BufWriter::with_capacity(IO_BUF, File::create(&target)?);
        copy_with_buf(&mut reader, &mut out)?;
        out.flush()?;
        count += 1;
    }
    Ok(count)
}

fn extract_7z(
    path: &Path,
    dest: &Path,
    prefix: &str,
    password: Option<&str>,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let mut reader = SevenZReader::open(
        path,
        password.map(Password::from).unwrap_or_else(Password::empty),
    )
    .map_err(|e| sevenz_err(e, password.is_some()))?;
    let mut count = 0usize;
    let mut failure: Option<ArchiveError> = None;
    let loop_result = reader.for_each_entries(|entry, rd| {
        let key = normalize_key(entry.name());
        if key.is_empty() {
            return Ok(true);
        }
        if entry.is_directory() {
            if matches_prefix(&key, prefix) {
                if let Some(rel) = safe_relative(relative_to_prefix(&key, prefix)) {
                    if !rel.as_os_str().is_empty() {
                        if let Err(e) = fs::create_dir_all(dest.join(&rel)) {
                            failure = Some(ArchiveError::Io(e));
                            return Ok(false);
                        }
                    }
                }
            }
            return Ok(true);
        }
        if !matches_prefix(&key, prefix) {
            let _ = io::copy(rd, &mut io::sink());
            return Ok(true);
        }
        let rel = relative_to_prefix(&key, prefix);
        let Some(rel_path) = safe_relative(rel) else {
            let _ = io::copy(rd, &mut io::sink());
            return Ok(true);
        };
        if rel_path.as_os_str().is_empty() {
            let _ = io::copy(rd, &mut io::sink());
            return Ok(true);
        }
        let target = dest.join(&rel_path);
        if let Some(parent) = target.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                failure = Some(ArchiveError::Io(e));
                return Ok(false);
            }
        }
        progress(rel);
        let write_result = (|| -> io::Result<()> {
            let file = File::create(&target)?;
            let mut out = BufWriter::with_capacity(IO_BUF, file);
            io::copy(rd, &mut out)?;
            out.flush()
        })();
        if let Err(e) = write_result {
            failure = Some(ArchiveError::Io(e));
            return Ok(false);
        }
        count += 1;
        Ok(true)
    });
    if let Some(e) = failure {
        return Err(e);
    }
    loop_result.map_err(|e| sevenz_err(e, password.is_some()))?;
    Ok(count)
}

fn extract_rar(
    path: &Path,
    dest: &Path,
    prefix: &str,
    password: Option<&str>,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let open = match password {
        Some(pw) => unrar::Archive::with_password(path, pw).open_for_processing(),
        None => unrar::Archive::new(path).open_for_processing(),
    };
    let mut archive = open.map_err(|e| unrar_err(e, password.is_some()))?;
    let mut count = 0usize;
    while let Some(header) = archive
        .read_header()
        .map_err(|e| unrar_err(e, password.is_some()))?
    {
        let raw = header.entry().filename.to_string_lossy().replace('\\', "/");
        let key = normalize_key(&raw);
        let is_dir = header.entry().is_directory();
        let skip_or_extract = if key.is_empty() || !matches_prefix(&key, prefix) {
            Err(ArchiveError::Other(String::new()))
        } else {
            let rel = relative_to_prefix(&key, prefix);
            match safe_relative(rel) {
                Some(rel_path) if !rel_path.as_os_str().is_empty() => {
                    Ok((rel.to_string(), rel_path))
                }
                _ => Err(ArchiveError::Other(String::new())),
            }
        };

        match skip_or_extract {
            Ok((rel, rel_path)) => {
                let target = dest.join(&rel_path);
                if is_dir {
                    fs::create_dir_all(&target)?;
                    archive = header
                        .skip()
                        .map_err(|e| unrar_err(e, password.is_some()))?;
                } else {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    progress(&rel);
                    archive = header
                        .extract_to(&target)
                        .map_err(|e| unrar_err(e, password.is_some()))?;
                    count += 1;
                }
            }
            Err(_) => {
                archive = header
                    .skip()
                    .map_err(|e| unrar_err(e, password.is_some()))?;
            }
        }
    }
    Ok(count)
}

fn extract_tar(
    path: &Path,
    format: Format,
    dest: &Path,
    prefix: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let mut archive = tar::Archive::new(tar_decoder(path, format)?);
    let mut count = 0usize;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let raw = String::from_utf8_lossy(&entry.path_bytes()).to_string();
        let key = normalize_key(&raw);
        if key.is_empty() || !matches_prefix(&key, prefix) {
            continue;
        }
        let rel = relative_to_prefix(&key, prefix);
        let Some(rel_path) = safe_relative(rel) else {
            continue;
        };
        if rel_path.as_os_str().is_empty() {
            continue;
        }
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(dest.join(&rel_path))?;
            continue;
        }
        // Only regular files (and contiguous files) are extracted; links are skipped for safety.
        if !kind.is_file() && kind != tar::EntryType::Continuous {
            continue;
        }
        let target = dest.join(&rel_path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        progress(rel);
        let mut out = BufWriter::with_capacity(IO_BUF, File::create(&target)?);
        copy_with_buf(&mut entry, &mut out)?;
        out.flush()?;
        count += 1;
    }
    Ok(count)
}

fn single_decoder(path: &Path, format: Format) -> Result<Box<dyn Read>> {
    let file = BufReader::with_capacity(IO_BUF, File::open(path)?);
    let reader: Box<dyn Read> = match format {
        Format::Gz => Box::new(flate2::read::MultiGzDecoder::new(file)),
        Format::Bz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        Format::Xz => Box::new(xz2::read::XzDecoder::new_multi_decoder(file)),
        Format::Zst => Box::new(zstd::stream::read::Decoder::new(file)?),
        _ => unreachable!(),
    };
    Ok(reader)
}

fn extract_single(
    path: &Path,
    format: Format,
    dest: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let out_name = strip_single_ext(&file_name);
    let target = dest.join(&out_name);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    progress(&out_name);
    let mut reader = single_decoder(path, format)?;
    let mut out = BufWriter::with_capacity(IO_BUF, File::create(&target)?);
    copy_with_buf(&mut reader, &mut out)?;
    out.flush()?;
    Ok(1)
}

fn extract_iso(
    path: &Path,
    dest: &Path,
    prefix: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<usize> {
    let iso = open_iso(path)?;
    let mut count = 0usize;
    extract_iso_dir(&iso.root, "", dest, prefix, progress, &mut count)?;
    Ok(count)
}

fn extract_iso_dir(
    dir: &iso9660::ISODirectory<BufReader<File>>,
    base: &str,
    dest: &Path,
    prefix: &str,
    progress: &mut dyn FnMut(&str),
    count: &mut usize,
) -> Result<()> {
    for item in dir.contents() {
        let item = match item {
            Ok(i) => i,
            Err(_) => break,
        };
        let name = iso_clean_name(item.identifier());
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let key = if base.is_empty() {
            name.clone()
        } else {
            format!("{base}/{name}")
        };
        match item {
            iso9660::DirectoryEntry::Directory(sub) => {
                if matches_prefix(&key, prefix) {
                    if let Some(rel) = safe_relative(relative_to_prefix(&key, prefix)) {
                        if !rel.as_os_str().is_empty() {
                            fs::create_dir_all(dest.join(rel))?;
                        }
                    }
                }
                extract_iso_dir(&sub, &key, dest, prefix, progress, count)?;
            }
            iso9660::DirectoryEntry::File(file) => {
                if !matches_prefix(&key, prefix) {
                    continue;
                }
                let rel = relative_to_prefix(&key, prefix);
                let Some(rel_path) = safe_relative(rel) else {
                    continue;
                };
                if rel_path.as_os_str().is_empty() {
                    continue;
                }
                let target = dest.join(&rel_path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                progress(rel);
                let mut reader = BufReader::with_capacity(64 * 1024, file.read());
                let mut out = BufWriter::with_capacity(IO_BUF, File::create(&target)?);
                copy_with_buf(&mut reader, &mut out)?;
                out.flush()?;
                *count += 1;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Integrity tests
// ---------------------------------------------------------------------------

fn test_zip(path: &Path, password: Option<&str>, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let mut zip = zip::ZipArchive::new(BufReader::with_capacity(IO_BUF, File::open(path)?))?;
    let mut checked = 0usize;
    let mut buf = vec![0u8; 256 * 1024];
    for i in 0..zip.len() {
        let is_dir = {
            let f = zip
                .by_index_raw(i)
                .map_err(|e| zip_err(e, password.is_some()))?;
            f.is_dir()
        };
        if is_dir {
            continue;
        }
        let name = {
            let f = zip
                .by_index_raw(i)
                .map_err(|e| zip_err(e, password.is_some()))?;
            normalize_key(&f.name().map_err(|e| zip_err(e, password.is_some()))?)
        };
        progress(&name);
        let mut reader = match password {
            Some(pw) => zip.by_index_decrypt(i, pw.as_bytes()),
            None => zip.by_index(i),
        }
        .map_err(|e| zip_err(e, password.is_some()))?;
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::InvalidData && password.is_some() => {
                    return Err(ArchiveError::WrongPassword);
                }
                Err(e) => return Err(ArchiveError::Io(e)),
            }
        }
        checked += 1;
    }
    Ok(checked)
}

fn test_7z(path: &Path, password: Option<&str>, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let mut reader = SevenZReader::open(
        path,
        password.map(Password::from).unwrap_or_else(Password::empty),
    )
    .map_err(|e| sevenz_err(e, password.is_some()))?;
    let mut checked = 0usize;
    let mut failure: Option<ArchiveError> = None;
    let result = reader.for_each_entries(|entry, rd| {
        if entry.is_directory() {
            return Ok(true);
        }
        progress(&entry.name);
        match io::copy(rd, &mut io::sink()) {
            Ok(_) => {
                checked += 1;
                Ok(true)
            }
            Err(e) => {
                failure = Some(ArchiveError::Io(e));
                Ok(false)
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    result.map_err(|e| sevenz_err(e, password.is_some()))?;
    Ok(checked)
}

fn test_rar(path: &Path, password: Option<&str>, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let open = match password {
        Some(pw) => unrar::Archive::with_password(path, pw).open_for_processing(),
        None => unrar::Archive::new(path).open_for_processing(),
    };
    let mut archive = open.map_err(|e| unrar_err(e, password.is_some()))?;
    let mut checked = 0usize;
    while let Some(header) = archive
        .read_header()
        .map_err(|e| unrar_err(e, password.is_some()))?
    {
        let name = header.entry().filename.to_string_lossy().to_string();
        if header.entry().is_directory() {
            archive = header
                .skip()
                .map_err(|e| unrar_err(e, password.is_some()))?;
        } else {
            progress(&name);
            archive = header
                .test()
                .map_err(|e| unrar_err(e, password.is_some()))?;
            checked += 1;
        }
    }
    Ok(checked)
}

fn test_tar(path: &Path, format: Format, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let mut archive = tar::Archive::new(tar_decoder(path, format)?);
    let mut checked = 0usize;
    let mut sink = io::sink();
    for entry in archive.entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let raw = String::from_utf8_lossy(&entry.path_bytes()).to_string();
        progress(&raw);
        copy_with_buf(&mut entry, &mut sink)?;
        checked += 1;
    }
    Ok(checked)
}

fn test_single(path: &Path, format: Format, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    progress(&name);
    let mut reader = single_decoder(path, format)?;
    copy_with_buf(&mut reader, &mut io::sink())?;
    Ok(1)
}

fn test_iso(path: &Path, progress: &mut dyn FnMut(&str)) -> Result<usize> {
    let iso = open_iso(path)?;
    let mut count = 0usize;
    test_iso_dir(&iso.root, "", progress, &mut count)?;
    Ok(count)
}

fn test_iso_dir(
    dir: &iso9660::ISODirectory<BufReader<File>>,
    base: &str,
    progress: &mut dyn FnMut(&str),
    count: &mut usize,
) -> Result<()> {
    for item in dir.contents() {
        let item = match item {
            Ok(i) => i,
            Err(_) => break,
        };
        let name = iso_clean_name(item.identifier());
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let key = if base.is_empty() {
            name
        } else {
            format!("{base}/{name}")
        };
        match item {
            iso9660::DirectoryEntry::Directory(sub) => test_iso_dir(&sub, &key, progress, count)?,
            iso9660::DirectoryEntry::File(file) => {
                progress(&key);
                let mut reader = BufReader::with_capacity(64 * 1024, file.read());
                copy_with_buf(&mut reader, &mut io::sink())?;
                *count += 1;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Creation (ZIP / .zpx)
// ---------------------------------------------------------------------------

struct PackItem {
    path: PathBuf,
    rel: String,
    is_dir: bool,
    size: u64,
}

fn push_relative(out: &mut Vec<PackItem>, root: &Path, dir: &Path) -> io::Result<()> {
    let mut children: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    children.sort_by_key(|a| a.file_name().to_string_lossy().to_lowercase());
    for child in children {
        let path = child.path();
        let rel_os = path.strip_prefix(root).unwrap_or(&path);
        let rel = rel_os
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        let meta = match child.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            out.push(PackItem {
                path: path.clone(),
                rel: format!("{rel}/"),
                is_dir: true,
                size: 0,
            });
            push_relative(out, root, &path)?;
        } else if meta.is_file() {
            out.push(PackItem {
                path,
                rel,
                is_dir: false,
                size: meta.len(),
            });
        }
    }
    Ok(())
}

fn collect_sources(sources: &[PathBuf]) -> Result<Vec<PackItem>> {
    let mut items = Vec::new();
    for source in sources {
        let meta = fs::metadata(source).map_err(ArchiveError::Io)?;
        if meta.is_dir() {
            let root = source.canonicalize().unwrap_or_else(|_| source.clone());
            // Archive the folder's contents relative to the folder itself, so
            // extracting `<folder>.zpx` into `<folder>` restores its layout.
            push_relative(&mut items, &root, &root)?;
        } else if meta.is_file() {
            let name = source
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "file".into());
            items.push(PackItem {
                path: source.clone(),
                rel: name,
                is_dir: false,
                size: meta.len(),
            });
        }
    }
    Ok(items)
}

/// Compression level for zip: 0 = store, 1..=9 = deflate levels.
pub fn create_zip(
    sources: &[PathBuf],
    output: &Path,
    level: i64,
    password: Option<&str>,
    is_zpx: bool,
    progress: &mut dyn FnMut(&str, u64, u64),
) -> Result<()> {
    let items = collect_sources(sources)?;
    if !items.iter().any(|i| !i.is_dir) {
        return Err(ArchiveError::Other("No files to archive".into()));
    }
    let total: u64 = items.iter().map(|i| i.size).sum();

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp_path = output.with_extension(format!(
        "{}.tmp",
        output.extension().and_then(|e| e.to_str()).unwrap_or("zpx")
    ));
    let file = File::create(&tmp_path)?;
    let mut zip = zip::ZipWriter::new(BufWriter::with_capacity(IO_BUF, file));
    let level = level.clamp(0, 9);
    let method = if level == 0 {
        zip::CompressionMethod::Stored
    } else {
        zip::CompressionMethod::Deflated
    };

    let mut processed = 0u64;
    let mut buf = vec![0u8; IO_BUF];
    let result = (|| -> Result<()> {
        for item in &items {
            let mut opts = zip::write::SimpleFileOptions::default()
                .compression_method(method)
                .last_modified_time(
                    fs::metadata(&item.path)
                        .and_then(|m| m.modified())
                        .map(system_to_zip_datetime)
                        .unwrap_or_default(),
                );
            if level > 0 {
                opts = opts.compression_level(Some(level));
            }
            if let Some(pw) = password {
                opts = opts.with_aes_encryption(zip::AesMode::Aes256, pw);
            }
            if item.is_dir {
                zip.add_directory(item.rel.trim_end_matches('/'), opts)?;
                continue;
            }
            if item.size >= 4 * 1024 * 1024 * 1024 {
                opts = opts.large_file(true);
            }
            progress(&item.rel, processed, total);
            zip.start_file(item.rel.as_str(), opts)?;
            let mut input = BufReader::with_capacity(IO_BUF, File::open(&item.path)?);
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                zip.write_all(&buf[..n])?;
                processed += n as u64;
                progress(&item.rel, processed, total);
            }
        }

        if is_zpx {
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .last_modified_time(system_to_zip_datetime(SystemTime::now()));
            zip.start_file(".zpx/manifest.txt", opts)?;
            let now = chrono::Utc::now().to_rfc3339();
            zip.write_all(format!("zpX archive\nFormat: ZIP\nCreated: {now}\n").as_bytes())?;
        }

        zip.finish()?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            // Atomic replace of the final archive.
            if output.exists() {
                let _ = fs::remove_file(output);
            }
            fs::rename(&tmp_path, output)?;
            progress("", total, total);
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            Err(e)
        }
    }
}

/// Default archive name for a source path (folder name or file stem).
pub fn default_archive_name(source: &Path) -> String {
    if source.is_dir() {
        source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "archive".into())
    } else {
        source
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "archive".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("zpx-test-{}-{}-{name}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn safe_relative_blocks_traversal() {
        assert_eq!(
            safe_relative("a/b.txt"),
            Some(PathBuf::from("a").join("b.txt"))
        );
        assert_eq!(safe_relative("../evil"), None);
        assert_eq!(safe_relative("a/../../evil"), None);
        assert_eq!(safe_relative("C:/evil"), None);
        assert_eq!(
            safe_relative("/etc/passwd").unwrap(),
            PathBuf::from("etc").join("passwd")
        );
        assert_eq!(safe_relative("").unwrap(), PathBuf::new());
        assert_eq!(safe_relative("a\\..\\b"), None);
    }

    #[test]
    fn zip_roundtrip_plain_and_aes() {
        let dir = temp_dir("zip");
        let src = dir.join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("a.txt"), b"hello zpX").unwrap();
        fs::write(src.join("sub").join("b.bin"), vec![7u8; 200_000]).unwrap();

        for (name, password) in [("plain.zip", None), ("aes.zip", Some("s3cret!"))] {
            let out = dir.join(name);
            create_zip(
                std::slice::from_ref(&src),
                &out,
                6,
                password,
                false,
                &mut |_, _, _| {},
            )
            .unwrap();
            let entries = list(&out, None).unwrap();
            assert!(entries.iter().any(|e| e.key == "a.txt"));
            assert!(entries.iter().any(|e| e.key == "sub/b.bin"));
            assert!(!entries.iter().any(|e| e.key.starts_with("src/")));

            let dest = dir.join(format!("out-{name}"));
            let count = extract(&out, &dest, "", password, &mut |_| {}).unwrap();
            assert_eq!(count, 2);
            assert_eq!(fs::read(dest.join("a.txt")).unwrap(), b"hello zpX");
            assert_eq!(
                fs::read(dest.join("sub/b.bin")).unwrap(),
                vec![7u8; 200_000]
            );

            // Listing without password must require a password on extraction.
            if password.is_some() {
                let dest2 = dir.join(format!("no-pw-{name}"));
                let err = extract(&out, &dest2, "", None, &mut |_| {}).unwrap_err();
                assert!(matches!(err, ArchiveError::PasswordRequired));
                let err =
                    extract(&out, &dir.join("bad-pw"), "", Some("wrong"), &mut |_| {}).unwrap_err();
                assert!(matches!(err, ArchiveError::WrongPassword));
            }

            let checked = test(&out, password, &mut |_| {}).unwrap();
            assert_eq!(checked, 2);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zpx_roundtrip_has_manifest() {
        let dir = temp_dir("zpx");
        let file = dir.join("note.txt");
        fs::write(&file, b"zpx!").unwrap();
        let out = dir.join("archive.zpx");
        create_zip(&[file], &out, 5, None, true, &mut |_, _, _| {}).unwrap();
        let entries = list(&out, None).unwrap();
        assert!(entries.iter().any(|e| e.key == ".zpx/manifest.txt"));
        assert!(entries.iter().any(|e| e.key == "note.txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tar_gz_roundtrip() {
        let dir = temp_dir("targz");
        let content = dir.join("content");
        fs::create_dir_all(content.join("inner")).unwrap();
        fs::write(content.join("inner/hello.txt"), b"tar test").unwrap();
        let tar_path = dir.join("x.tar");
        {
            let f = File::create(&tar_path).unwrap();
            let mut b = tar::Builder::new(f);
            b.append_dir_all("content", &content).unwrap();
            b.finish().unwrap();
        }
        // gzip it
        let gz_path = dir.join("x.tar.gz");
        {
            use flate2::write::GzEncoder;
            let f = File::create(&gz_path).unwrap();
            let mut enc = GzEncoder::new(f, flate2::Compression::default());
            enc.write_all(&fs::read(&tar_path).unwrap()).unwrap();
            enc.finish().unwrap();
        }
        assert_eq!(detect_format(&gz_path), Some(Format::TarGz));
        let entries = list(&gz_path, None).unwrap();
        assert!(entries.iter().any(|e| e.key == "content/inner/hello.txt"));
        let dest = dir.join("out");
        let n = extract(&gz_path, &dest, "content/", None, &mut |_| {}).unwrap();
        assert_eq!(n, 1);
        assert_eq!(fs::read(dest.join("inner/hello.txt")).unwrap(), b"tar test");
        assert_eq!(test(&gz_path, None, &mut |_| {}).unwrap(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_gz_extracts_without_extension() {
        let dir = temp_dir("gz");
        let gz = dir.join("hello.txt.gz");
        {
            use flate2::write::GzEncoder;
            let f = File::create(&gz).unwrap();
            let mut enc = GzEncoder::new(f, flate2::Compression::default());
            enc.write_all(b"single gz payload").unwrap();
            enc.finish().unwrap();
        }
        let dest = dir.join("out");
        assert_eq!(extract(&gz, &dest, "", None, &mut |_| {}).unwrap(), 1);
        assert_eq!(
            fs::read(dest.join("hello.txt")).unwrap(),
            b"single gz payload"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
