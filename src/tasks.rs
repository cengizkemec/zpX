//! Background workers and the event channel that feeds the UI thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crate::archive::{self, ArchiveError, Entry as ArchiveEntry};
use crate::fsops;
use crate::hash::{self, Hashes};
use crate::model::Item;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsOpKind {
    Delete,
    Rename,
    NewFolder,
    Paste,
    CopyIn,
}

#[derive(Debug)]
pub enum TaskEvent {
    Listing {
        seq: u64,
        result: Result<Vec<Item>, String>,
    },
    ArchiveOpened {
        seq: u64,
        path: PathBuf,
        prefix: String,
        password: Option<String>,
        push_history: bool,
        result: Result<Vec<ArchiveEntry>, ArchiveError>,
    },
    ExtractDone {
        archive: PathBuf,
        dest: PathBuf,
        prefix: String,
        password: Option<String>,
        result: Result<usize, ArchiveError>,
    },
    TestDone {
        archive: PathBuf,
        result: Result<usize, ArchiveError>,
    },
    CreateDone {
        output: PathBuf,
        result: Result<(), String>,
    },
    Progress {
        label: String,
        done: u64,
        total: u64,
    },
    OpenEntryDone {
        result: Result<PathBuf, ArchiveError>,
    },
    FsDone {
        kind: FsOpKind,
        result: Result<(), String>,
        select: Option<String>,
        dir: PathBuf,
    },
    HashesDone {
        path: PathBuf,
        result: Result<Hashes, String>,
    },
    HashListDone {
        id: u64,
        results: Vec<Result<String, String>>,
    },
}

/// A cheap cloneable handle used by worker threads to emit events and wake the UI.
#[derive(Clone)]
pub struct Notifier {
    pub tx: Sender<TaskEvent>,
    pub ctx: egui::Context,
}

impl Notifier {
    pub fn send(&self, event: TaskEvent) {
        let _ = self.tx.send(event);
        self.ctx.request_repaint();
    }

    pub fn spawn<F>(&self, job: F)
    where
        F: FnOnce(Notifier) + Send + 'static,
    {
        let notifier = self.clone();
        std::thread::spawn(move || job(notifier));
    }
}

pub fn list_dir(n: &Notifier, seq: u64, dir: PathBuf, show_hidden: bool) {
    n.spawn(move |n| {
        let result = fsops::list_dir(&dir, show_hidden).map_err(|e| e.to_string());
        n.send(TaskEvent::Listing { seq, result });
    });
}

pub fn list_archive(
    n: &Notifier,
    seq: u64,
    path: PathBuf,
    prefix: String,
    password: Option<String>,
    push_history: bool,
) {
    n.spawn(move |n| {
        let result = archive::list(&path, password.as_deref());
        n.send(TaskEvent::ArchiveOpened {
            seq,
            path,
            prefix,
            password,
            push_history,
            result,
        });
    });
}

fn throttle(last: &mut Instant, interval_ms: u64) -> bool {
    let now = Instant::now();
    if now.duration_since(*last) >= Duration::from_millis(interval_ms) {
        *last = now;
        true
    } else {
        false
    }
}

pub fn extract(
    n: &Notifier,
    archive_path: PathBuf,
    dest: PathBuf,
    prefix: String,
    password: Option<String>,
) {
    n.spawn(move |n| {
        let mut last = Instant::now() - Duration::from_secs(1);
        let result = archive::extract(
            &archive_path,
            &dest,
            &prefix,
            password.as_deref(),
            &mut |label| {
                if throttle(&mut last, 70) {
                    n.send(TaskEvent::Progress {
                        label: label.to_string(),
                        done: 0,
                        total: 0,
                    });
                }
            },
        );
        n.send(TaskEvent::ExtractDone {
            archive: archive_path,
            dest,
            prefix,
            password,
            result,
        });
    });
}

pub fn test(n: &Notifier, path: PathBuf, password: Option<String>) {
    n.spawn(move |n| {
        let mut last = Instant::now() - Duration::from_secs(1);
        let result = archive::test(&path, password.as_deref(), &mut |label| {
            if throttle(&mut last, 70) {
                n.send(TaskEvent::Progress {
                    label: label.to_string(),
                    done: 0,
                    total: 0,
                });
            }
        });
        n.send(TaskEvent::TestDone {
            archive: path,
            result,
        });
    });
}

pub fn create(
    n: &Notifier,
    sources: Vec<PathBuf>,
    output: PathBuf,
    level: i64,
    password: Option<String>,
    is_zpx: bool,
) {
    n.spawn(move |n| {
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut last_done = 0u64;
        let result = archive::create_zip(
            &sources,
            &output,
            level,
            password.as_deref(),
            is_zpx,
            &mut |label, done, total| {
                let big_step = done.saturating_sub(last_done) >= 4 * 1024 * 1024;
                if done == total || big_step || throttle(&mut last, 70) {
                    last_done = done;
                    n.send(TaskEvent::Progress {
                        label: label.to_string(),
                        done,
                        total,
                    });
                }
            },
        )
        .map_err(|e| e.to_string());
        n.send(TaskEvent::CreateDone { output, result });
    });
}

pub fn open_entry(n: &Notifier, archive_path: PathBuf, key: String, password: Option<String>) {
    n.spawn(move |n| {
        let temp_root = std::env::temp_dir().join("zpX");
        let _ = std::fs::create_dir_all(&temp_root);
        let temp_dir = temp_root.join(format!("open-{}-{}", std::process::id(), unique_nanos()));
        let result = archive::extract_entry(&archive_path, &key, &temp_dir, password.as_deref());
        n.send(TaskEvent::OpenEntryDone { result });
    });
}

fn unique_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

pub fn delete(n: &Notifier, paths: Vec<PathBuf>, dir: PathBuf) {
    n.spawn(move |n| {
        let mut result = Ok(());
        for p in &paths {
            if let Err(e) = fsops::remove_path(p) {
                result = Err(format!("{}: {}", p.display(), e));
                break;
            }
        }
        n.send(TaskEvent::FsDone {
            kind: FsOpKind::Delete,
            result,
            select: None,
            dir,
        });
    });
}

/// Returns true when both paths refer to the same file on disk. This makes
/// case-only renames (e.g. `readme.txt` -> `Readme.txt`) work on case-insensitive
/// filesystems, where the target path already "exists".
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
        false
    }
    // On Windows (and other non-Unix targets) compare canonical paths: for a
    // case-only rename on a case-insensitive filesystem both paths resolve to
    // the same on-disk file, while distinct existing files compare unequal.
    // (The stable `MetadataExt` trait does not expose file IDs on Windows.)
    #[cfg(not(unix))]
    {
        matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(x), Ok(y)) if x == y
        )
    }
}

pub fn rename(n: &Notifier, from: PathBuf, to: PathBuf, new_name: String, dir: PathBuf) {
    n.spawn(move |n| {
        let result = if to.exists() && !same_file(&from, &to) {
            Err(format!("{}: already exists", to.display()))
        } else {
            std::fs::rename(&from, &to).map_err(|e| e.to_string())
        };
        let select = if result.is_ok() { Some(new_name) } else { None };
        n.send(TaskEvent::FsDone {
            kind: FsOpKind::Rename,
            result,
            select,
            dir,
        });
    });
}

pub fn new_folder(n: &Notifier, path: PathBuf, name: String, dir: PathBuf) {
    n.spawn(move |n| {
        let result = match std::fs::create_dir(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(format!("{}: already exists", path.display()))
            }
            Err(e) => Err(e.to_string()),
        };
        let select = if result.is_ok() { Some(name) } else { None };
        n.send(TaskEvent::FsDone {
            kind: FsOpKind::NewFolder,
            result,
            select,
            dir,
        });
    });
}

pub fn paste(n: &Notifier, sources: Vec<PathBuf>, cut: bool, dest_dir: PathBuf) {
    n.spawn(move |n| {
        let mut result = Ok(());
        for src in &sources {
            if !src.exists() {
                continue;
            }
            let Some(name) = src.file_name() else {
                continue;
            };
            let dst = dest_dir.join(name);
            if dst == *src {
                continue;
            }
            let step = (|| -> std::io::Result<()> {
                if dst.exists() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        "destination already exists",
                    ));
                }
                if cut {
                    fsops::move_path(src, &dst)
                } else {
                    fsops::copy_path(src, &dst)
                }
            })();
            if let Err(e) = step {
                result = Err(format!("{}: {}", dst.display(), e));
                break;
            }
        }
        n.send(TaskEvent::FsDone {
            kind: FsOpKind::Paste,
            result,
            select: None,
            dir: dest_dir,
        });
    });
}

/// Copy dropped files/folders into `dest_dir`.
pub fn copy_into(n: &Notifier, sources: Vec<PathBuf>, dest_dir: PathBuf) {
    n.spawn(move |n| {
        let mut result = Ok(());
        for src in &sources {
            if !src.exists() {
                continue;
            }
            let Some(name) = src.file_name() else {
                continue;
            };
            let dst = dest_dir.join(name);
            if dst == *src || dst.starts_with(src) {
                continue;
            }
            let step = (|| -> std::io::Result<()> {
                if dst.exists() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        "destination already exists",
                    ));
                }
                fsops::copy_path(src, &dst)
            })();
            if let Err(e) = step {
                result = Err(format!("{}: {}", dst.display(), e));
                break;
            }
        }
        n.send(TaskEvent::FsDone {
            kind: FsOpKind::CopyIn,
            result,
            select: None,
            dir: dest_dir,
        });
    });
}

pub fn hash_all(n: &Notifier, path: PathBuf) {
    n.spawn(move |n| {
        let result = hash::hash_all(&path).map_err(|e| e.to_string());
        n.send(TaskEvent::HashesDone { path, result });
    });
}

pub fn hash_list(n: &Notifier, id: u64, paths: Vec<PathBuf>) {
    n.spawn(move |n| {
        let results = paths
            .iter()
            .map(|p| hash::sha256_file(p).map_err(|e| e.to_string()))
            .collect();
        n.send(TaskEvent::HashListDone { id, results });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_file_detects_identity() {
        let dir = std::env::temp_dir().join(format!("zpx-same-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        assert!(same_file(&a, &a));
        assert!(!same_file(&a, &b));
        assert!(!same_file(&a, &dir.join("missing.txt")));
        std::fs::remove_dir_all(&dir).ok();
    }
}
