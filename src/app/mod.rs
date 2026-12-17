//! Application state, background-task handling and actions.

mod dialogs;
mod ui;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Context, Key, Modifiers};

use crate::archive::{self, ArchiveError, Entry as ArchiveEntry};
use crate::hash::Hashes;
use crate::loc::{format1, t, Lang};
use crate::model::{self, Item, Location};
use crate::platform;
use crate::settings::Settings;
use crate::tasks::{self, FsOpKind, Notifier, TaskEvent};
use crate::theme::{self, Palette};

pub const LEVELS: [i64; 6] = [0, 1, 3, 5, 7, 9];
pub const LEVEL_KEYS: [&str; 6] = [
    "LevelStore",
    "LevelFastest",
    "LevelFast",
    "LevelNormal",
    "LevelMaximum",
    "LevelUltra",
];
const DEFAULT_LEVEL_IDX: usize = 3; // 5 - Normal

/// What to open when the application starts.
#[derive(Debug, Clone, Default)]
pub struct Startup {
    pub open_path: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompressFormat {
    Zpx,
    Zip,
}

impl CompressFormat {
    pub fn ext(self) -> &'static str {
        match self {
            CompressFormat::Zpx => ".zpx",
            CompressFormat::Zip => ".zip",
        }
    }

    pub fn is_zpx(self) -> bool {
        self == CompressFormat::Zpx
    }
}

pub struct CompressState {
    pub sources: Vec<PathBuf>,
    pub suggested: String,
    pub format: CompressFormat,
    pub level_idx: usize,
    pub password: String,
    pub confirm: String,
    pub encrypt_names: bool,
    pub error: Option<&'static str>,
}

pub struct PropertiesState {
    pub item: Item,
    pub is_archive: bool,
    pub location: String,
    pub full_path: Option<PathBuf>,
    pub created: String,
    pub attributes: String,
    pub hashes: Option<Result<Hashes, String>>,
    pub hashing: bool,
    pub tab: u8,
}

pub struct HashRow {
    pub path: PathBuf,
    pub name: String,
    pub result: Option<Result<String, String>>,
}

pub struct HashState {
    pub id: u64,
    pub rows: Vec<HashRow>,
    pub copied: bool,
}

pub enum PasswordPurpose {
    Open {
        prefix: String,
        push: bool,
    },
    Extract {
        archive: PathBuf,
        dest: PathBuf,
        prefix: String,
    },
    OpenEntry {
        archive: PathBuf,
        key: String,
    },
    Test {
        archive: PathBuf,
    },
}

pub struct PasswordState {
    pub archive: PathBuf,
    pub purpose: PasswordPurpose,
    pub input: String,
    pub error: bool,
}

pub enum Modal {
    NewFolder {
        name: String,
    },
    Rename {
        old_path: PathBuf,
        original: String,
        name: String,
    },
    DeleteConfirm {
        paths: Vec<PathBuf>,
        names: Vec<String>,
    },
    Compress(CompressState),
    Properties(Box<PropertiesState>),
    Hash(HashState),
    Password(PasswordState),
    TestResult {
        ok: bool,
        message: String,
    },
    Message {
        title: String,
        text: String,
        error: bool,
    },
    About,
    Settings,
}

pub enum Status {
    Ready,
    Done,
    Opening,
    Items(usize),
    ExtractDone(usize),
    CreateDone(String),
    TestOk(usize),
    TestFailed(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub enum Action {
    NavigateFs(PathBuf),
    OpenItem(usize),
    OpenEntry { archive: PathBuf, key: String },
    OpenPath(PathBuf),
    OpenDialog,
    GoUp,
    GoBack,
    GoForward,
    Refresh,
    Home,
    ThisPc,
    ExtractPick,
    ExtractHere,
    TestArchive,
    AddFiles,
    AddFolder,
    CompressSelected(Option<CompressFormat>),
    Copy,
    Cut,
    Paste,
    RequestDelete,
    RequestRename,
    RequestNewFolder,
    RequestProperties,
    RequestHash,
    SelectAll,
    SwitchLanguage(Lang),
    ToggleTheme,
    OpenSettings,
    OpenAbout,
    ConfirmNewFolder,
    ConfirmRename,
    ConfirmDelete,
    ConfirmCompress,
    ConfirmPassword,
    ComputeHashes,
    CopyHashes,
    ClearSearch,
    FocusSearch,
    FocusPath,
}

pub struct App {
    pub(crate) settings: Settings,
    pub(crate) pal: Palette,
    pub(crate) lang: Lang,
    pub(crate) notifier: Notifier,
    rx: Receiver<TaskEvent>,
    pub(crate) location: Location,
    pub(crate) items_all: Vec<Item>,
    pub(crate) view: Vec<usize>,
    pub(crate) selected: BTreeSet<usize>,
    pub(crate) anchor: Option<usize>,
    back: Vec<Location>,
    forward: Vec<Location>,
    archive_entries: Vec<ArchiveEntry>,
    loaded_archive: Option<PathBuf>,
    archive_password: Option<String>,
    pub(crate) search: String,
    pub(crate) path_text: String,
    pub(crate) path_editing: bool,
    pub(crate) status: Status,
    pub(crate) busy: bool,
    pub(crate) busy_verb: Option<&'static str>,
    pub(crate) busy_detail: Option<String>,
    pub(crate) progress: Option<(u64, u64)>,
    pub(crate) drop_hover: bool,
    pub(crate) drop_open: bool,
    clipboard: Vec<PathBuf>,
    clipboard_cut: bool,
    pub(crate) modal: Option<Modal>,
    req_seq: u64,
    pending_fs: Option<(u64, PathBuf)>,
    pending_select: Option<String>,
    pending_open_entry: Option<(PathBuf, String)>,
    pub(crate) scroll_top: bool,
    pub(crate) scroll_to_item: Option<usize>,
    pub(crate) list_scroll_offset: f32,
    hash_id: u64,
    actions: Vec<Action>,
    settings_dirty: bool,
    dirty_since: Option<Instant>,
    pub(crate) frame_time: f64,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, startup: Startup) -> Self {
        let mut settings = Settings::load();
        settings.normalize();
        let lang = settings.lang();
        let pal = theme::build_palette(settings.is_dark(), &settings.accent);
        theme::setup_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &pal);

        let (tx, rx) = mpsc::channel::<TaskEvent>();
        let notifier = Notifier {
            tx,
            ctx: cc.egui_ctx.clone(),
        };

        let home = home_dir();
        let mut app = App {
            settings,
            pal,
            lang,
            notifier,
            rx,
            location: Location::Fs(home.clone()),
            items_all: Vec::new(),
            view: Vec::new(),
            selected: BTreeSet::new(),
            anchor: None,
            back: Vec::new(),
            forward: Vec::new(),
            archive_entries: Vec::new(),
            loaded_archive: None,
            archive_password: None,
            search: String::new(),
            path_text: home.display().to_string(),
            path_editing: false,
            status: Status::Ready,
            busy: false,
            busy_verb: None,
            busy_detail: None,
            progress: None,
            drop_hover: false,
            drop_open: false,
            clipboard: Vec::new(),
            clipboard_cut: false,
            modal: None,
            req_seq: 0,
            pending_fs: None,
            pending_select: None,
            pending_open_entry: None,
            scroll_top: false,
            scroll_to_item: None,
            list_scroll_offset: 0.0,
            hash_id: 0,
            actions: Vec::new(),
            settings_dirty: false,
            dirty_since: None,
            frame_time: 0.0,
        };

        if app.settings.shell_integration {
            app.sync_shell_integration();
        }

        app.start_fs_listing(home.clone());
        app.reconcile_path_text();

        if let Some(path) = startup.open_path {
            if path.is_dir() {
                app.navigate_fs(path, false);
            } else if path.is_file() {
                if archive::looks_like_archive(&path) {
                    app.load_archive(path, String::new(), true, None, true);
                } else {
                    let parent = path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(home_dir);
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string());
                    app.navigate_fs(parent, false);
                    app.pending_select = name;
                }
            } else {
                app.show_error_modal(t(app.lang, "PathNotFound").to_string());
            }
        }
        app
    }

    // ------------------------------------------------------------------
    // Settings / chrome helpers
    // ------------------------------------------------------------------

    pub(crate) fn persist(&mut self) {
        self.settings.normalize();
        self.settings.save();
        self.settings_dirty = false;
    }

    pub(crate) fn mark_settings_dirty(&mut self) {
        self.settings_dirty = true;
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    fn apply_visuals(&mut self, ctx: &Context) {
        self.pal = theme::build_palette(self.settings.is_dark(), &self.settings.accent);
        theme::apply(ctx, &self.pal);
    }

    pub(crate) fn sync_shell_integration(&self) {
        if cfg!(windows) {
            if self.settings.shell_integration {
                if let Ok(exe) = std::env::current_exe() {
                    platform::register_shell_integration(&exe, self.lang);
                }
            } else {
                platform::remove_shell_integration();
            }
        }
    }

    fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
        self.settings.language = lang.code().to_string();
        self.sync_shell_integration();
        if !self.path_editing {
            self.path_text = self.display_path();
        }
        self.persist();
    }

    fn toggle_theme(&mut self, ctx: &Context) {
        self.settings.theme = if self.settings.is_dark() {
            "Light".into()
        } else {
            "Dark".into()
        };
        self.apply_visuals(ctx);
        self.persist();
    }

    // ------------------------------------------------------------------
    // Location / listing
    // ------------------------------------------------------------------

    pub(crate) fn display_path(&self) -> String {
        if self.path_editing {
            return self.path_text.clone();
        }
        match &self.location {
            Location::ThisPc => t(self.lang, "ThisPC").to_string(),
            Location::Fs(p) => p.display().to_string(),
            Location::Archive { path, prefix } => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                let p = prefix.trim_end_matches('/');
                if p.is_empty() {
                    name
                } else {
                    format!("{} › {}", name, p.replace('/', " › "))
                }
            }
        }
    }

    fn reconcile_path_text(&mut self) {
        if !self.path_editing {
            self.path_text = self.display_path();
        }
    }

    fn is_fs(&self) -> bool {
        self.location.is_fs()
    }

    fn is_archive(&self) -> bool {
        self.location.is_archive()
    }

    fn fs_dir(&self) -> Option<PathBuf> {
        self.location.fs_path().map(|p| p.to_path_buf())
    }

    fn push_history(&mut self) {
        self.back.push(self.location.clone());
        self.forward.clear();
    }

    fn start_fs_listing(&mut self, path: PathBuf) {
        self.req_seq += 1;
        let seq = self.req_seq;
        self.pending_fs = Some((seq, path.clone()));
        tasks::list_dir(&self.notifier, seq, path, self.settings.show_hidden_files);
    }

    fn exit_archive(&mut self) {
        self.archive_entries.clear();
        self.loaded_archive = None;
        self.archive_password = None;
        self.pending_open_entry = None;
    }

    fn navigate_fs(&mut self, path: PathBuf, push: bool) {
        if self.busy {
            return;
        }
        if push {
            self.push_history();
        }
        if !path.exists() || !path.is_dir() {
            self.show_error_modal(format1(
                self.lang,
                "FolderNotFound",
                &path.display().to_string(),
            ));
            if push {
                self.back.pop();
            }
            return;
        }
        self.exit_archive();
        self.location = Location::Fs(path.clone());
        self.items_all.clear();
        self.view.clear();
        self.selected.clear();
        self.anchor = None;
        self.search.clear();
        self.pending_select = None;
        self.scroll_top = true;
        self.scroll_to_item = None;
        self.progress = None;
        self.reconcile_path_text();
        self.start_fs_listing(path);
    }

    fn go_this_pc(&mut self, push: bool) {
        if self.busy {
            return;
        }
        if push {
            self.push_history();
        }
        self.req_seq += 1;
        self.pending_fs = None;
        self.progress = None;
        self.exit_archive();
        self.location = Location::ThisPc;
        self.items_all = platform::list_drives(self.lang);
        self.selected.clear();
        self.anchor = None;
        self.search.clear();
        self.pending_select = None;
        self.scroll_top = true;
        self.scroll_to_item = None;
        self.rebuild_view();
        self.status = Status::Items(self.view.len());
        self.reconcile_path_text();
    }

    fn apply_archive_prefix(&mut self, prefix: &str) {
        let prefix = archive::normalize_prefix(prefix);
        self.items_all = build_archive_items(&self.archive_entries, &prefix);
        self.selected.clear();
        self.anchor = None;
        self.search.clear();
        self.pending_select = None;
        self.rebuild_view();
        self.status = Status::Items(self.view.len());
        self.scroll_top = true;
        self.scroll_to_item = None;
        self.reconcile_path_text();
    }

    fn load_archive(
        &mut self,
        path: PathBuf,
        prefix: String,
        push: bool,
        password: Option<String>,
        busy: bool,
    ) {
        if busy && self.busy {
            return;
        }
        if !path.is_file() {
            self.show_error_modal(format1(
                self.lang,
                "ArchiveNotFound",
                &path.display().to_string(),
            ));
            return;
        }
        self.req_seq += 1;
        let seq = self.req_seq;
        self.pending_fs = None;
        let prefix = archive::normalize_prefix(&prefix);
        if busy {
            self.busy = true;
            self.busy_verb = Some("Opening");
            self.busy_detail = None;
            self.progress = None;
            self.status = Status::Opening;
        }
        tasks::list_archive(&self.notifier, seq, path, prefix, password, push);
    }

    fn navigate_archive(&mut self, path: PathBuf, prefix: String, push: bool) {
        if self.busy {
            return;
        }
        let prefix = archive::normalize_prefix(&prefix);
        let loaded = self.loaded_archive.as_deref() == Some(path.as_path())
            && !self.archive_entries.is_empty();
        if loaded {
            if push {
                self.push_history();
            }
            self.location = Location::Archive {
                path: path.clone(),
                prefix: prefix.clone(),
            };
            self.apply_archive_prefix(&prefix);
        } else {
            let password = if self.loaded_archive.as_deref() == Some(path.as_path()) {
                self.archive_password.clone()
            } else {
                None
            };
            self.load_archive(path, prefix, push, password, true);
        }
    }

    fn restore_location(&mut self, loc: Location) {
        match loc {
            Location::ThisPc => {
                self.req_seq += 1;
                self.pending_fs = None;
                self.progress = None;
                self.exit_archive();
                self.location = Location::ThisPc;
                self.items_all = platform::list_drives(self.lang);
                self.selected.clear();
                self.anchor = None;
                self.search.clear();
                self.scroll_top = true;
                self.scroll_to_item = None;
                self.rebuild_view();
                self.status = Status::Items(self.view.len());
                self.reconcile_path_text();
            }
            Location::Fs(p) => {
                self.exit_archive();
                self.location = Location::Fs(p.clone());
                self.items_all.clear();
                self.view.clear();
                self.selected.clear();
                self.anchor = None;
                self.search.clear();
                self.pending_select = None;
                self.scroll_top = true;
                self.scroll_to_item = None;
                self.reconcile_path_text();
                self.start_fs_listing(p);
            }
            Location::Archive { path, prefix } => {
                let loaded = self.loaded_archive.as_deref() == Some(path.as_path())
                    && !self.archive_entries.is_empty();
                if loaded {
                    self.location = Location::Archive {
                        path,
                        prefix: prefix.clone(),
                    };
                    self.apply_archive_prefix(&prefix);
                } else {
                    let password = if self.loaded_archive.as_deref() == Some(path.as_path()) {
                        self.archive_password.clone()
                    } else {
                        None
                    };
                    self.load_archive(path, prefix, false, password, true);
                }
            }
        }
    }

    fn go_back(&mut self) {
        if self.busy {
            return;
        }
        if let Some(prev) = self.back.pop() {
            self.forward.push(self.location.clone());
            self.restore_location(prev);
        }
    }

    fn go_forward(&mut self) {
        if self.busy {
            return;
        }
        if let Some(next) = self.forward.pop() {
            self.back.push(self.location.clone());
            self.restore_location(next);
        }
    }

    fn go_up(&mut self) {
        if self.busy {
            return;
        }
        match self.location.clone() {
            Location::ThisPc => {}
            Location::Fs(p) => match p.parent() {
                Some(parent) => {
                    let parent = parent.to_path_buf();
                    self.navigate_fs(parent, true);
                }
                None => self.go_this_pc(true),
            },
            Location::Archive { path, prefix } => {
                let trimmed = prefix.trim_end_matches('/');
                if trimmed.is_empty() {
                    let parent = path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(home_dir);
                    self.exit_archive();
                    self.navigate_fs(parent, true);
                } else {
                    let parent = match trimmed.rfind('/') {
                        Some(i) => format!("{}/", &trimmed[..i]),
                        None => String::new(),
                    };
                    self.navigate_archive(path, parent, true);
                }
            }
        }
    }

    fn refresh_current(&mut self) {
        if self.busy {
            return;
        }
        match self.location.clone() {
            Location::ThisPc => self.go_this_pc(false),
            Location::Fs(p) => {
                if !p.exists() {
                    self.navigate_fs(home_dir(), true);
                    return;
                }
                self.start_fs_listing(p);
            }
            Location::Archive { path, prefix } => {
                let password = self.archive_password.clone();
                self.load_archive(path, prefix, false, password, false);
            }
        }
    }

    fn rebuild_view(&mut self) {
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            self.view = (0..self.items_all.len()).collect();
        } else {
            self.view = self
                .items_all
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    it.name_lower.contains(&q) || it.full_name.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect();
        }
        let visible: BTreeSet<usize> = self.view.iter().copied().collect();
        self.selected.retain(|i| visible.contains(i));
        if let Some(a) = self.anchor {
            if !visible.contains(&a) {
                self.anchor = None;
            }
        }
    }

    // ------------------------------------------------------------------
    // Selection helpers
    // ------------------------------------------------------------------

    pub(crate) fn selected_items(&self) -> Vec<Item> {
        self.selected
            .iter()
            .filter_map(|&i| self.items_all.get(i).cloned())
            .collect()
    }

    fn selected_single(&self) -> Option<Item> {
        if self.selected.len() == 1 {
            self.selected
                .iter()
                .next()
                .and_then(|&i| self.items_all.get(i).cloned())
        } else {
            None
        }
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        if !self.is_fs() {
            return Vec::new();
        }
        self.selected
            .iter()
            .filter_map(|&i| self.items_all.get(i))
            .map(|it| PathBuf::from(&it.full_name))
            .collect()
    }

    fn selected_has_files(&self) -> bool {
        self.selected
            .iter()
            .filter_map(|&i| self.items_all.get(i))
            .any(|it| !it.is_dir && !it.is_drive)
    }

    pub(crate) fn select_only(&mut self, idx: usize) {
        self.selected.clear();
        self.selected.insert(idx);
        self.anchor = Some(idx);
    }

    fn select_range_to(&mut self, idx: usize, additive: bool) {
        let clicked_pos = match self.view.iter().position(|&i| i == idx) {
            Some(p) => p,
            None => return,
        };
        let anchor_pos = self
            .anchor
            .and_then(|a| self.view.iter().position(|&i| i == a))
            .unwrap_or(clicked_pos);
        let (lo, hi) = if anchor_pos <= clicked_pos {
            (anchor_pos, clicked_pos)
        } else {
            (clicked_pos, anchor_pos)
        };
        if !additive {
            self.selected.clear();
        }
        for pos in lo..=hi {
            if let Some(&item_idx) = self.view.get(pos) {
                self.selected.insert(item_idx);
            }
        }
    }

    fn select_all(&mut self) {
        self.selected = self.view.iter().copied().collect();
    }

    fn move_selection(&mut self, delta: i32, extend: bool) {
        if self.view.is_empty() {
            return;
        }
        let positions: Vec<usize> = self
            .selected
            .iter()
            .filter_map(|&i| self.view.iter().position(|&v| v == i))
            .collect();
        let current_pos = if extend {
            if delta > 0 {
                positions.iter().copied().max()
            } else {
                positions.iter().copied().min()
            }
        } else {
            positions.iter().copied().min()
        };
        let new_pos = match current_pos {
            Some(pos) => (pos as i32 + delta).clamp(0, self.view.len() as i32 - 1) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    self.view.len() - 1
                }
            }
        };
        let item_idx = self.view[new_pos];
        if extend {
            if self.anchor.is_none() {
                let anchor_idx = current_pos
                    .and_then(|pos| self.view.get(pos).copied())
                    .unwrap_or(item_idx);
                self.anchor = Some(anchor_idx);
            }
            self.select_range_to(item_idx, false);
        } else {
            self.select_only(item_idx);
        }
        self.scroll_to_item = Some(item_idx);
    }

    // ------------------------------------------------------------------
    // Tasks: spawn + poll
    // ------------------------------------------------------------------

    fn start_busy(&mut self, verb: Option<&'static str>) {
        self.busy = true;
        self.busy_verb = verb;
        self.busy_detail = None;
        self.progress = None;
        self.status = Status::Ready;
    }

    fn start_extract(
        &mut self,
        archive_path: PathBuf,
        dest: PathBuf,
        prefix: String,
        password: Option<String>,
    ) {
        self.start_busy(Some("Extracting"));
        tasks::extract(&self.notifier, archive_path, dest, prefix, password);
    }

    fn start_test(&mut self, archive_path: PathBuf, password: Option<String>) {
        self.start_busy(Some("Testing"));
        tasks::test(&self.notifier, archive_path, password);
    }

    fn start_open_entry(&mut self, archive_path: PathBuf, key: String, password: Option<String>) {
        self.start_busy(Some("Opening"));
        self.pending_open_entry = Some((archive_path.clone(), key.clone()));
        tasks::open_entry(&self.notifier, archive_path, key, password);
    }

    fn poll_tasks(&mut self, ctx: &Context) {
        while let Ok(event) = self.rx.try_recv() {
            self.handle_event(ctx, event);
        }
    }

    fn handle_event(&mut self, _ctx: &Context, event: TaskEvent) {
        match event {
            TaskEvent::Listing { seq, result } => {
                if seq != self.req_seq {
                    return;
                }
                self.pending_fs = None;
                match result {
                    Ok(items) => {
                        self.items_all = items;
                        self.selected.clear();
                        self.anchor = None;
                        self.rebuild_view();
                        if let Some(name) = self.pending_select.take() {
                            if let Some(idx) = self.items_all.iter().position(|it| it.name == name)
                            {
                                self.selected.insert(idx);
                                self.anchor = Some(idx);
                                self.scroll_to_item = Some(idx);
                            }
                        }
                        self.status = Status::Items(self.view.len());
                    }
                    Err(e) => {
                        self.items_all.clear();
                        self.view.clear();
                        self.selected.clear();
                        self.pending_select = None;
                        self.show_error_modal(e);
                    }
                }
            }
            TaskEvent::ArchiveOpened {
                seq,
                path,
                prefix,
                password,
                push_history,
                result,
            } => {
                if seq != self.req_seq {
                    return;
                }
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                match result {
                    Ok(entries) => {
                        if push_history {
                            self.push_history();
                        }
                        self.archive_entries = entries;
                        self.loaded_archive = Some(path.clone());
                        self.archive_password = password;
                        self.location = Location::Archive {
                            path,
                            prefix: prefix.clone(),
                        };
                        self.apply_archive_prefix(&prefix);
                    }
                    Err(e) => match e {
                        ArchiveError::PasswordRequired | ArchiveError::WrongPassword => {
                            let wrong =
                                matches!(e, ArchiveError::WrongPassword) || password.is_some();
                            self.modal = Some(Modal::Password(PasswordState {
                                archive: path,
                                purpose: PasswordPurpose::Open {
                                    prefix,
                                    push: push_history,
                                },
                                input: String::new(),
                                error: wrong,
                            }));
                        }
                        other => self.show_error_modal(other.to_string()),
                    },
                }
            }
            TaskEvent::ExtractDone {
                archive,
                dest,
                prefix,
                password,
                result,
            } => {
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                match result {
                    Ok(count) => {
                        self.status = Status::ExtractDone(count);
                    }
                    Err(e) => self.handle_archive_password_error(
                        e,
                        password.is_some(),
                        PasswordPurpose::Extract {
                            archive,
                            dest,
                            prefix,
                        },
                    ),
                }
            }
            TaskEvent::TestDone { archive, result } => {
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                let password_was_set = self.archive_password.is_some();
                match result {
                    Ok(count) => {
                        let msg = format1(self.lang, "TestOk", &count.to_string());
                        self.status = Status::TestOk(count);
                        self.modal = Some(Modal::TestResult {
                            ok: true,
                            message: msg,
                        });
                    }
                    Err(e) => match e {
                        ArchiveError::PasswordRequired | ArchiveError::WrongPassword => {
                            let wrong =
                                matches!(e, ArchiveError::WrongPassword) || password_was_set;
                            self.modal = Some(Modal::Password(PasswordState {
                                archive: archive.clone(),
                                purpose: PasswordPurpose::Test { archive },
                                input: String::new(),
                                error: wrong,
                            }));
                        }
                        other => {
                            let msg = format1(self.lang, "TestFailed", &other.to_string());
                            self.status = Status::TestFailed(other.to_string());
                            self.modal = Some(Modal::TestResult {
                                ok: false,
                                message: msg,
                            });
                        }
                    },
                }
            }
            TaskEvent::CreateDone { output, result } => {
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                match result {
                    Ok(()) => {
                        let name = output
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.status = Status::CreateDone(name.clone());
                        if self.location.is_fs() {
                            self.pending_select = Some(name);
                            self.refresh_current();
                        }
                    }
                    Err(e) => self.show_error_modal(e),
                }
            }
            TaskEvent::Progress { label, done, total } => {
                self.busy_detail = Some(label);
                if total > 0 {
                    self.progress = Some((done, total));
                }
            }
            TaskEvent::OpenEntryDone { result } => {
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                let pending = self.pending_open_entry.take();
                match result {
                    Ok(path) => {
                        self.status = Status::Ready;
                        if let Err(e) = platform::open_path(&path) {
                            self.show_error_modal(e.to_string());
                        }
                    }
                    Err(ArchiveError::PasswordRequired) | Err(ArchiveError::WrongPassword) => {
                        let wrong = matches!(result, Err(ArchiveError::WrongPassword));
                        if let Some((archive, key)) = pending {
                            let archive_for_purpose = archive.clone();
                            self.modal = Some(Modal::Password(PasswordState {
                                archive,
                                purpose: PasswordPurpose::OpenEntry {
                                    archive: archive_for_purpose,
                                    key,
                                },
                                input: String::new(),
                                error: wrong,
                            }));
                        }
                    }
                    Err(e) => self.show_error_modal(e.to_string()),
                }
            }
            TaskEvent::FsDone {
                kind,
                result,
                select,
                dir,
            } => {
                self.busy = false;
                self.busy_verb = None;
                self.busy_detail = None;
                self.progress = None;
                match result {
                    Ok(()) => {
                        self.status = Status::Done;
                        if kind == FsOpKind::Paste && self.clipboard_cut {
                            self.clipboard.clear();
                            self.clipboard_cut = false;
                        }
                    }
                    Err(e) => self.show_error_modal(e),
                }
                if let Some(sel) = select {
                    self.pending_select = Some(sel);
                }
                if self.location.fs_path() == Some(dir.as_path()) {
                    self.refresh_current();
                }
            }
            TaskEvent::HashesDone { path, result } => {
                if let Some(Modal::Properties(p)) = &mut self.modal {
                    if p.full_path.as_deref() == Some(path.as_path()) {
                        p.hashes = Some(result);
                        p.hashing = false;
                    }
                }
            }
            TaskEvent::HashListDone { id, results } => {
                if let Some(Modal::Hash(h)) = &mut self.modal {
                    if h.id == id {
                        for (row, res) in h.rows.iter_mut().zip(results) {
                            row.result = Some(res);
                        }
                    }
                }
            }
        }
    }

    fn handle_archive_password_error(
        &mut self,
        e: ArchiveError,
        had_password: bool,
        purpose: PasswordPurpose,
    ) {
        match e {
            ArchiveError::PasswordRequired | ArchiveError::WrongPassword => {
                let wrong = matches!(e, ArchiveError::WrongPassword) || had_password;
                let archive = match &purpose {
                    PasswordPurpose::Extract { archive, .. } => Some(archive.clone()),
                    PasswordPurpose::OpenEntry { archive, .. } => Some(archive.clone()),
                    PasswordPurpose::Test { archive } => Some(archive.clone()),
                    PasswordPurpose::Open { .. } => None,
                };
                if let Some(archive) = archive {
                    self.modal = Some(Modal::Password(PasswordState {
                        archive,
                        purpose,
                        input: String::new(),
                        error: wrong,
                    }));
                } else {
                    self.show_error_modal(t(self.lang, "WrongPassword").to_string());
                }
            }
            other => self.show_error_modal(other.to_string()),
        }
    }

    // ------------------------------------------------------------------
    // Errors
    // ------------------------------------------------------------------

    pub(crate) fn show_error_modal(&mut self, text: String) {
        self.status = Status::Error(text.clone());
        self.modal = Some(Modal::Message {
            title: t(self.lang, "ErrorTitle").to_string(),
            text,
            error: true,
        });
    }

    // ------------------------------------------------------------------
    // Actions
    // ------------------------------------------------------------------

    pub(crate) fn queue(&mut self, action: Action) {
        self.actions.push(action);
    }

    fn process_actions(&mut self, ctx: &Context) {
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            self.handle_action(ctx, action);
        }
        if !self.actions.is_empty() {
            ctx.request_repaint();
        }
    }

    fn handle_action(&mut self, ctx: &Context, action: Action) {
        match action {
            Action::NavigateFs(p) => self.navigate_fs(p, true),
            Action::OpenItem(idx) => self.open_item(idx),
            Action::OpenEntry { archive, key } => {
                let password = if self.loaded_archive.as_deref() == Some(archive.as_path()) {
                    self.archive_password.clone()
                } else {
                    None
                };
                self.start_open_entry(archive, key, password);
            }
            Action::OpenPath(p) => {
                if let Err(e) = platform::open_path(&p) {
                    self.show_error_modal(e.to_string());
                }
            }
            Action::OpenDialog => match self.location.clone() {
                Location::Archive { .. } => self.open_selected(),
                _ => self.open_archive_dialog(),
            },
            Action::GoUp => self.go_up(),
            Action::GoBack => self.go_back(),
            Action::GoForward => self.go_forward(),
            Action::Refresh => self.refresh_current(),
            Action::Home => {
                let home = home_dir();
                self.navigate_fs(home, true);
            }
            Action::ThisPc => self.go_this_pc(true),
            Action::ExtractPick => self.extract_pick(),
            Action::ExtractHere => self.extract_here(),
            Action::TestArchive => {
                if let Location::Archive { path, .. } = self.location.clone() {
                    let pw = self.archive_password.clone();
                    self.start_test(path, pw);
                }
            }
            Action::AddFiles => self.add_files_dialog(),
            Action::AddFolder => self.add_folder_dialog(),
            Action::CompressSelected(fmt) => self.open_compress_modal(fmt),
            Action::Copy => self.copy_selection(false),
            Action::Cut => self.copy_selection(true),
            Action::Paste => self.paste(),
            Action::RequestDelete => self.request_delete(),
            Action::RequestRename => self.request_rename(),
            Action::RequestNewFolder => self.request_new_folder(),
            Action::RequestProperties => self.request_properties(),
            Action::RequestHash => self.request_hash(),
            Action::SelectAll => self.select_all(),
            Action::SwitchLanguage(lang) => self.set_language(lang),
            Action::ToggleTheme => self.toggle_theme(ctx),
            Action::OpenSettings => self.modal = Some(Modal::Settings),
            Action::OpenAbout => self.modal = Some(Modal::About),
            Action::ConfirmNewFolder => self.confirm_new_folder(),
            Action::ConfirmRename => self.confirm_rename(),
            Action::ConfirmDelete => self.confirm_delete(),
            Action::ConfirmCompress => self.confirm_compress(),
            Action::ConfirmPassword => self.confirm_password(),
            Action::ComputeHashes => self.compute_hashes(),
            Action::CopyHashes => self.copy_hashes(ctx),
            Action::ClearSearch => {
                if !self.search.is_empty() {
                    self.search.clear();
                    self.rebuild_view();
                    self.status = Status::Items(self.view.len());
                }
            }
            Action::FocusSearch => {
                ctx.memory_mut(|m| m.request_focus(egui::Id::unique("zpx_search")));
            }
            Action::FocusPath => {
                if !self.location.is_archive() && !self.location.is_this_pc() {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("zpx_path")));
                }
            }
        }
    }

    fn open_selected(&mut self) {
        if self.selected.len() == 1 {
            if let Some(&idx) = self.selected.iter().next() {
                self.open_item(idx);
            }
        } else if self.is_archive() {
            // Nothing (or multiple): keep current folder.
        }
    }

    fn open_item(&mut self, idx: usize) {
        let Some(item) = self.items_all.get(idx).cloned() else {
            return;
        };
        match self.location.clone() {
            Location::ThisPc => {
                if item.is_dir {
                    self.navigate_fs(PathBuf::from(&item.full_name), true);
                }
            }
            Location::Archive { path, .. } => {
                if item.is_dir {
                    self.navigate_archive(path, item.full_name.clone(), true);
                } else {
                    self.queue(Action::OpenEntry {
                        archive: path,
                        key: item.full_name.clone(),
                    });
                }
            }
            Location::Fs(_) => {
                if item.is_dir {
                    self.navigate_fs(PathBuf::from(&item.full_name), true);
                } else if archive::looks_like_archive(Path::new(&item.full_name)) {
                    self.load_archive(
                        PathBuf::from(&item.full_name),
                        String::new(),
                        true,
                        None,
                        true,
                    );
                } else {
                    self.queue(Action::OpenPath(PathBuf::from(&item.full_name)));
                }
            }
        }
    }

    fn open_archive_dialog(&mut self) {
        if self.busy {
            return;
        }
        let title = t(self.lang, "OpenArchiveTitle");
        let filter_name = t(self.lang, "ArchiveFilter");
        let all_name = t(self.lang, "AllFiles");
        let picked = rfd::FileDialog::new()
            .set_title(title)
            .add_filter(
                filter_name,
                &[
                    "zpx", "zip", "7z", "rar", "tar", "tgz", "gz", "bz2", "xz", "zst", "iso",
                ],
            )
            .add_filter(all_name, &["*"])
            .pick_file();
        if let Some(path) = picked {
            if archive::looks_like_archive(&path) || archive::detect_format(&path).is_some() {
                self.load_archive(path, String::new(), true, None, true);
            } else if path.is_file() {
                self.queue(Action::OpenPath(path));
            } else if path.is_dir() {
                self.navigate_fs(path, true);
            }
        }
    }

    fn extract_here(&mut self) {
        if self.busy {
            return;
        }
        let Location::Archive { path, prefix } = self.location.clone() else {
            return;
        };
        let Some(parent) = path.parent().map(|p| p.to_path_buf()) else {
            return;
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".into());
        let mut target = parent.join(stem);
        let trimmed = prefix.trim_end_matches('/');
        if !trimmed.is_empty() {
            for part in trimmed.split('/') {
                if !part.is_empty() {
                    target = target.join(part);
                }
            }
        }
        let pw = self.archive_password.clone();
        self.start_extract(path, target, prefix, pw);
    }

    fn extract_pick(&mut self) {
        let Location::Archive { path, prefix } = self.location.clone() else {
            return;
        };
        if self.busy {
            return;
        }
        let title = t(self.lang, "ExtractTitle");
        let Some(folder) = rfd::FileDialog::new().set_title(title).pick_folder() else {
            return;
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".into());
        let mut target = folder.join(stem);
        let trimmed = prefix.trim_end_matches('/');
        if !trimmed.is_empty() {
            for part in trimmed.split('/') {
                if !part.is_empty() {
                    target = target.join(part);
                }
            }
        }
        let pw = self.archive_password.clone();
        self.start_extract(path, target, prefix, pw);
    }

    fn add_files_dialog(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let title = t(self.lang, "CreateTitle");
        let all = t(self.lang, "AllFiles");
        let Some(files) = rfd::FileDialog::new()
            .set_title(title)
            .add_filter(all, &["*"])
            .pick_files()
        else {
            return;
        };
        if files.is_empty() {
            return;
        }
        let suggested = archive::default_archive_name(&files[0]);
        self.modal = Some(Modal::Compress(CompressState {
            sources: files,
            suggested,
            format: CompressFormat::Zpx,
            level_idx: DEFAULT_LEVEL_IDX,
            password: String::new(),
            confirm: String::new(),
            encrypt_names: false,
            error: None,
        }));
    }

    fn add_folder_dialog(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let title = t(self.lang, "AddFolder");
        let Some(folder) = rfd::FileDialog::new().set_title(title).pick_folder() else {
            return;
        };
        let suggested = archive::default_archive_name(&folder);
        self.modal = Some(Modal::Compress(CompressState {
            sources: vec![folder],
            suggested,
            format: CompressFormat::Zpx,
            level_idx: DEFAULT_LEVEL_IDX,
            password: String::new(),
            confirm: String::new(),
            encrypt_names: false,
            error: None,
        }));
    }

    fn open_compress_modal(&mut self, fmt: Option<CompressFormat>) {
        if !self.is_fs() || self.busy {
            return;
        }
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let suggested = archive::default_archive_name(&paths[0]);
        self.modal = Some(Modal::Compress(CompressState {
            sources: paths,
            suggested,
            format: fmt.unwrap_or(CompressFormat::Zpx),
            level_idx: DEFAULT_LEVEL_IDX,
            password: String::new(),
            confirm: String::new(),
            encrypt_names: false,
            error: None,
        }));
    }

    fn copy_selection(&mut self, cut: bool) {
        if !self.is_fs() || self.busy {
            return;
        }
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        self.clipboard = paths;
        self.clipboard_cut = cut;
        self.status = Status::Ready;
    }

    fn paste(&mut self) {
        if !self.is_fs() || self.busy || self.clipboard.is_empty() {
            return;
        }
        let Some(dir) = self.fs_dir() else { return };
        self.start_busy(None);
        tasks::paste(
            &self.notifier,
            self.clipboard.clone(),
            self.clipboard_cut,
            dir,
        );
    }

    fn request_delete(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let items = self.selected_items();
        if items.is_empty() {
            return;
        }
        let paths: Vec<PathBuf> = items
            .iter()
            .map(|it| PathBuf::from(&it.full_name))
            .collect();
        let names: Vec<String> = items.iter().map(|it| it.name.clone()).collect();
        self.modal = Some(Modal::DeleteConfirm { paths, names });
    }

    fn request_rename(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let Some(item) = self.selected_single() else {
            return;
        };
        let old_path = PathBuf::from(&item.full_name);
        let original = item.name.clone();
        self.modal = Some(Modal::Rename {
            old_path,
            original: original.clone(),
            name: original,
        });
    }

    fn request_new_folder(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let default = t(self.lang, "NewFolderName").to_string();
        self.modal = Some(Modal::NewFolder { name: default });
    }

    fn request_properties(&mut self) {
        let Some(item) = self.selected_single() else {
            return;
        };
        let is_archive = self.is_archive();
        let location = match &self.location {
            Location::Archive { path, .. } => path.display().to_string(),
            Location::Fs(p) => p.display().to_string(),
            Location::ThisPc => t(self.lang, "ThisPC").to_string(),
        };
        let mut created = "—".to_string();
        let mut attributes = "—".to_string();
        let mut full_path = None;
        if !is_archive && !item.is_drive {
            let p = PathBuf::from(&item.full_name);
            if let Ok(meta) = std::fs::symlink_metadata(&p) {
                attributes = crate::fsops::describe_attributes(&meta);
                if let Ok(c) = meta.created() {
                    created = model::format_datetime_full(c, self.lang);
                }
            }
            full_path = Some(p);
        }
        self.modal = Some(Modal::Properties(Box::new(PropertiesState {
            item,
            is_archive,
            location,
            full_path,
            created,
            attributes,
            hashes: None,
            hashing: false,
            tab: 0,
        })));
    }

    fn request_hash(&mut self) {
        if !self.is_fs() || self.busy {
            return;
        }
        let paths: Vec<PathBuf> = self
            .selected_paths()
            .into_iter()
            .filter(|p| p.is_file())
            .collect();
        if paths.is_empty() {
            return;
        }
        self.hash_id += 1;
        let id = self.hash_id;
        let rows: Vec<HashRow> = paths
            .iter()
            .map(|p| HashRow {
                path: p.clone(),
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                result: None,
            })
            .collect();
        self.modal = Some(Modal::Hash(HashState {
            id,
            rows,
            copied: false,
        }));
        tasks::hash_list(&self.notifier, id, paths);
    }

    fn compute_hashes(&mut self) {
        let path = match &mut self.modal {
            Some(Modal::Properties(p)) => {
                if p.hashing || p.is_archive || p.item.is_dir {
                    None
                } else {
                    p.hashing = true;
                    p.full_path.clone()
                }
            }
            _ => None,
        };
        if let Some(path) = path {
            tasks::hash_all(&self.notifier, path);
        }
    }

    fn copy_hashes(&mut self, ctx: &Context) {
        if let Some(Modal::Hash(h)) = &mut self.modal {
            let text = h
                .rows
                .iter()
                .map(|r| {
                    let hash = match &r.result {
                        Some(Ok(hash)) => hash.as_str(),
                        Some(Err(_)) => "error",
                        None => "—",
                    };
                    format!("{}  {}", r.path.display(), hash)
                })
                .collect::<Vec<_>>()
                .join("\n");
            ctx.copy_text(text);
            h.copied = true;
        }
    }

    fn confirm_new_folder(&mut self) {
        let Some(Modal::NewFolder { name }) = &self.modal else {
            return;
        };
        let name = name.trim().to_string();
        let Some(dir) = self.fs_dir() else { return };
        if self.name_error(&name, &dir, None, None).is_some() {
            return;
        }
        self.modal = None;
        self.start_busy(None);
        tasks::new_folder(&self.notifier, dir.join(&name), name, dir);
    }

    fn confirm_rename(&mut self) {
        let Some(Modal::Rename {
            old_path,
            original,
            name,
        }) = &self.modal
        else {
            return;
        };
        let old_path = old_path.clone();
        let original = original.clone();
        let new_name = name.trim().to_string();
        if new_name == original {
            self.modal = None;
            return;
        }
        let Some(parent) = old_path.parent().map(|p| p.to_path_buf()) else {
            return;
        };
        if self
            .name_error(&new_name, &parent, Some(&original), Some(&old_path))
            .is_some()
        {
            return;
        }
        let target = parent.join(&new_name);
        self.modal = None;
        self.start_busy(None);
        tasks::rename(&self.notifier, old_path, target, new_name, parent);
    }

    /// Live validation for the New folder / Rename dialogs.
    pub(crate) fn name_error(
        &self,
        name: &str,
        dir: &Path,
        original: Option<&str>,
        old_path: Option<&Path>,
    ) -> Option<String> {
        if let Some(orig) = original {
            if name == orig {
                return None;
            }
        }
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
        {
            return Some(t(self.lang, "InvalidName").to_string());
        }
        if cfg!(windows)
            && (name
                .chars()
                .any(|c| c.is_control() || "<>:\"|?*".contains(c))
                || name.ends_with(' ')
                || name.ends_with('.'))
        {
            return Some(t(self.lang, "InvalidName").to_string());
        }
        let target = dir.join(name);
        if std::fs::symlink_metadata(&target).is_ok() {
            if let (Some(orig), Some(old)) = (original, old_path) {
                let same_ci = orig.to_lowercase() == name.to_lowercase();
                if same_ci && (cfg!(windows) || target_is_same_file(old, &target)) {
                    return None;
                }
            }
            return Some(format1(self.lang, "AlreadyExists", name));
        }
        None
    }

    fn confirm_delete(&mut self) {
        let Some(Modal::DeleteConfirm { paths, .. }) = &self.modal else {
            return;
        };
        let paths = paths.clone();
        let Some(dir) = self.fs_dir() else { return };
        self.modal = None;
        self.start_busy(None);
        tasks::delete(&self.notifier, paths, dir);
    }

    fn confirm_compress(&mut self) {
        let Some(Modal::Compress(c)) = &mut self.modal else {
            return;
        };
        let password = if c.password.trim().is_empty() {
            None
        } else {
            Some(c.password.clone())
        };
        if c.password != c.confirm {
            c.error = Some("PasswordMismatch");
            return;
        }
        let fmt = c.format;
        let ext = fmt.ext();
        let level = LEVELS[c.level_idx.min(LEVELS.len() - 1)];
        let suggested = c.suggested.clone();
        let sources = c.sources.clone();
        c.error = None;

        let title = t(self.lang, "SaveTitle");
        let filter_name = match fmt {
            CompressFormat::Zpx => "zpX (*.zpx)",
            CompressFormat::Zip => "ZIP (*.zip)",
        };
        let exts = [ext.trim_start_matches('.')];
        let picked = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(format!("{}{}", suggested, ext))
            .add_filter(filter_name, &exts)
            .save_file();
        let Some(output) = picked else { return };
        let output = ensure_ext(&output, ext);
        self.modal = None;
        self.start_busy(Some("Creating"));
        tasks::create(
            &self.notifier,
            sources,
            output,
            level,
            password,
            fmt.is_zpx(),
        );
    }

    fn confirm_password(&mut self) {
        let Some(Modal::Password(p)) = &self.modal else {
            return;
        };
        let archive = p.archive.clone();
        let input = p.input.clone();
        let purpose = match &p.purpose {
            PasswordPurpose::Open { prefix, push } => PasswordPurpose::Open {
                prefix: prefix.clone(),
                push: *push,
            },
            PasswordPurpose::Extract {
                archive,
                dest,
                prefix,
            } => PasswordPurpose::Extract {
                archive: archive.clone(),
                dest: dest.clone(),
                prefix: prefix.clone(),
            },
            PasswordPurpose::OpenEntry { archive, key } => PasswordPurpose::OpenEntry {
                archive: archive.clone(),
                key: key.clone(),
            },
            PasswordPurpose::Test { archive } => PasswordPurpose::Test {
                archive: archive.clone(),
            },
        };
        self.modal = None;
        match purpose {
            PasswordPurpose::Open { prefix, push } => {
                self.load_archive(archive, prefix, push, Some(input), true);
            }
            PasswordPurpose::Extract {
                archive,
                dest,
                prefix,
            } => {
                self.start_extract(archive, dest, prefix, Some(input));
            }
            PasswordPurpose::OpenEntry { archive, key } => {
                self.start_open_entry(archive, key, Some(input));
            }
            PasswordPurpose::Test { archive } => {
                self.start_test(archive, Some(input));
            }
        }
    }

    // ------------------------------------------------------------------
    // Keyboard / drag & drop
    // ------------------------------------------------------------------

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if self.modal.is_some() {
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                if !self.search.is_empty() {
                    self.queue(Action::ClearSearch);
                }
                ctx.memory_mut(|m| m.stop_text_input());
            }
            return;
        }
        if self.busy {
            return;
        }
        let command = Modifiers::COMMAND;
        let alt = Modifiers::ALT;

        if ctx.input_mut(|i| i.consume_key(command, Key::O)) {
            self.queue(Action::OpenDialog);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::N)) {
            self.queue(Action::AddFiles);
        }
        if ctx.input_mut(|i| i.consume_key(command | Modifiers::SHIFT, Key::N)) {
            self.queue(Action::RequestNewFolder);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::C)) {
            self.queue(Action::Copy);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::X)) {
            self.queue(Action::Cut);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::V)) {
            self.queue(Action::Paste);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::A)) {
            self.queue(Action::SelectAll);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::F)) {
            self.queue(Action::FocusSearch);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::L)) {
            self.queue(Action::FocusPath);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::R)) {
            self.queue(Action::Refresh);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2)) {
            self.queue(Action::RequestRename);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            if self.is_archive() {
                self.queue(Action::TestArchive);
            } else {
                self.queue(Action::Refresh);
            }
        }
        if ctx.input_mut(|i| i.consume_key(alt, Key::ArrowUp) || i.consume_key(alt, Key::Backspace))
        {
            self.queue(Action::GoUp);
        }
        if ctx.input_mut(|i| i.consume_key(alt, Key::ArrowLeft)) {
            self.queue(Action::GoBack);
        }
        if ctx.input_mut(|i| i.consume_key(alt, Key::ArrowRight)) {
            self.queue(Action::GoForward);
        }
        let delete_pressed = ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Delete)
                || (cfg!(target_os = "macos") && i.consume_key(Modifiers::COMMAND, Key::Backspace))
        });
        if delete_pressed {
            self.queue(Action::RequestDelete);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            let shift = ctx.input(|i| i.modifiers.shift);
            self.move_selection(1, shift);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            let shift = ctx.input(|i| i.modifiers.shift);
            self.move_selection(-1, shift);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) && self.selected.len() == 1
        {
            if let Some(&idx) = self.selected.iter().next() {
                self.open_item(idx);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if !self.search.is_empty() {
                self.queue(Action::ClearSearch);
            } else if !self.selected.is_empty() {
                self.selected.clear();
                self.anchor = None;
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        let (hovered, dropped) = ctx.input(|i| {
            let hovered = !i.raw.hovered_files.is_empty();
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            (hovered, dropped)
        });
        let single_archive = dropped.len() == 1
            && dropped[0].is_file()
            && (archive::looks_like_archive(&dropped[0])
                || archive::detect_format(&dropped[0]).is_some());
        self.drop_hover =
            hovered && self.modal.is_none() && !self.busy && (single_archive || self.is_fs());
        self.drop_open = single_archive;
        if dropped.is_empty() || self.busy || self.modal.is_some() {
            return;
        }
        if single_archive {
            self.load_archive(dropped[0].clone(), String::new(), true, None, true);
            return;
        }
        if let Some(dir) = self.fs_dir() {
            self.start_busy(None);
            tasks::copy_into(&self.notifier, dropped, dir);
        }
    }

    fn persist_window_state(&mut self, ctx: &Context) {
        let (rect, maximized) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.inner_rect, vp.maximized)
        });
        if let Some(maximized) = maximized {
            if self.settings.maximized != maximized {
                self.settings.maximized = maximized;
                self.mark_settings_dirty();
            }
        }
        if let Some(rect) = rect {
            if maximized == Some(false) {
                let w = rect.width();
                let h = rect.height();
                if w >= 480.0
                    && h >= 360.0
                    && ((self.settings.window_width - w).abs() > 1.0
                        || (self.settings.window_height - h).abs() > 1.0)
                {
                    self.settings.window_width = w;
                    self.settings.window_height = h;
                    self.mark_settings_dirty();
                }
            }
        }
    }
}

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR.to_string()))
}

fn ensure_ext(path: &Path, ext: &str) -> PathBuf {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(ext) {
        path.to_path_buf()
    } else {
        let mut s = path.as_os_str().to_os_string();
        s.push(ext);
        PathBuf::from(s)
    }
}

fn target_is_same_file(src: &Path, dst: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (
            std::fs::symlink_metadata(src),
            std::fs::symlink_metadata(dst),
        ) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (src, dst);
        false
    }
}

fn build_archive_items(entries: &[ArchiveEntry], prefix: &str) -> Vec<Item> {
    let prefix = archive::normalize_prefix(prefix);
    // lower-cased leaf name -> (display name, is_dir, Option<&Entry>)
    let mut map: HashMap<String, (String, bool, Option<&ArchiveEntry>)> = HashMap::new();
    for entry in entries {
        let key = &entry.key;
        if key.len() <= prefix.len() || !key.is_char_boundary(prefix.len()) {
            continue;
        }
        if !key[..prefix.len()].eq_ignore_ascii_case(&prefix) {
            continue;
        }
        let rest = key[prefix.len()..].trim_start_matches('/');
        if rest.is_empty() {
            continue;
        }
        let (name, is_dir, file_entry) = match rest.find('/') {
            Some(slash) => (&rest[..slash], true, None),
            None => (
                rest,
                entry.is_dir,
                if entry.is_dir { None } else { Some(entry) },
            ),
        };
        if name.is_empty() {
            continue;
        }
        let lower = name.to_lowercase();
        let slot = map
            .entry(lower)
            .or_insert_with(|| (name.to_string(), is_dir, file_entry));
        if is_dir {
            slot.1 = true;
            slot.2 = None;
        }
    }

    let mut items: Vec<Item> = Vec::with_capacity(map.len());
    for (display, is_dir, entry) in map.into_values() {
        let full = format!("{}{}{}", prefix, display, if is_dir { "/" } else { "" });
        if is_dir {
            items.push(Item::dir(display, full, None));
        } else {
            let size = entry.map(|e| e.size).unwrap_or(0);
            let compressed = entry.map(|e| e.compressed).unwrap_or(0);
            let modified = entry.and_then(|e| e.modified);
            let mut item = Item::file(display, full, size, modified);
            item.compressed = compressed;
            items.push(item);
        }
    }
    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name_lower.cmp(&b.name_lower))
    });
    items
}

/// Launch the GUI. Returns the eframe result.
pub fn run_gui(startup: Startup) -> eframe::Result {
    let settings = Settings::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("zpX")
        .with_app_id("zpx")
        .with_decorations(false)
        .with_inner_size([settings.window_width, settings.window_height])
        .with_min_inner_size([860.0, 560.0])
        .with_maximized(settings.maximized);
    if let Some(icon) = theme::load_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "zpX",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, startup)))),
    )
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_tasks(ctx);
        self.persist_window_state(ctx);
        if self.busy {
            ctx.set_cursor_icon(egui::CursorIcon::Progress);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_time = ctx.input(|i| i.time);

        self.handle_shortcuts(&ctx);
        self.handle_dropped_files(&ctx);

        ui::render(self, ui, &ctx);

        self.process_actions(&ctx);
        self.poll_tasks(&ctx);

        if self.drop_hover {
            ctx.request_repaint();
        }
        if self.busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.settings_dirty {
            if let Some(since) = self.dirty_since {
                if since.elapsed() > Duration::from_millis(1200) {
                    self.persist();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(400));
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}
