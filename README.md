# zpX

<p align="center">
  <img src="assets/app.png" width="128" height="128" alt="zpX application icon">
</p>

**zpX** is a modern, fast and free archive manager and file manager for Windows, macOS and Linux, inspired by 7-Zip and Telegram.

Version **1.0.0** is a complete rewrite in **Rust** using [`egui`](https://github.com/emilk/egui) / `eframe`, bringing native, optimized builds to every major desktop platform.

- **Publisher:** Cengiz Kemeç
- **Website:** https://cengizkemec.com.tr/
- **Repository:** https://github.com/cengizkemec/zpX
- **License:** MIT

---

## Screenshots

**File manager — dark theme**

![zpX file manager in dark theme](docs/screenshots/file-manager-dark.png)

**File manager — light theme**

![zpX file manager in light theme](docs/screenshots/file-manager-light.png)

**Archive browser**

![Browsing a ZIP archive in zpX](docs/screenshots/archive-browser-dark.png)

**Context menu**

![zpX context menu](docs/screenshots/context-menu-dark.png)

<sub>Captured from the macOS build of zpX 1.0.0.</sub>

---

## Download zpX 1.0.0

Get the build for your platform from the [v1.0.0 release](https://github.com/cengizkemec/zpX/releases/tag/v1.0.0):

| Platform | Download | Notes |
| --- | --- | --- |
| **Windows 10/11 (x64)** | [zpX-1.0.0-windows-x64-setup.exe](https://github.com/cengizkemec/zpX/releases/download/v1.0.0/zpX-1.0.0-windows-x64-setup.exe) | Installer (no admin rights required, optional desktop shortcut) |
| **Windows 10/11 (x64)** | [zpX-1.0.0-windows-x64.zip](https://github.com/cengizkemec/zpX/releases/download/v1.0.0/zpX-1.0.0-windows-x64.zip) | Portable — extract and run `zpX.exe` |
| **macOS — Apple Silicon** | [zpX-1.0.0-macos-arm64.zip](https://github.com/cengizkemec/zpX/releases/download/v1.0.0/zpX-1.0.0-macos-arm64.zip) | Native `.app` bundle for M1/M2/M3/M4 Macs |
| **macOS — Intel** | [zpX-1.0.0-macos-x64.zip](https://github.com/cengizkemec/zpX/releases/download/v1.0.0/zpX-1.0.0-macos-x64.zip) | `.app` bundle for Intel Macs |
| **Linux (x86_64)** | [zpX-1.0.0-linux-x64.tar.gz](https://github.com/cengizkemec/zpX/releases/download/v1.0.0/zpX-1.0.0-linux-x64.tar.gz) | Portable binary, desktop entry and icon |

See all releases on the [Releases page](https://github.com/cengizkemec/zpX/releases).

### Installation notes

**Windows**
- Run `zpX-1.0.0-windows-x64-setup.exe` and follow the wizard, or unzip the portable archive and launch `zpX.exe`.
- The optional Explorer context-menu integration adds **Compress with zpX** and **Extract here with zpX** per user (no administrator rights needed).

**macOS**
- Unzip the archive, drag `zpX.app` to **Applications** and open it.
- The app is ad-hoc signed and not notarized, so on first launch use **right-click → Open**, or allow it in **System Settings → Privacy & Security**.
- On Apple Silicon, make sure to download the `arm64` build; Intel Macs use the `x64` build.

**Linux**
```bash
tar -xzf zpX-1.0.0-linux-x64.tar.gz
cd zpX-1.0.0-linux-x64
./zpX
```
- Runtime libraries: a standard GTK/X11/Wayland desktop with OpenGL (Ubuntu 22.04+ or equivalent; e.g. `libxkbcommon0`, `libgl1`, `libx11-6`, `libxcb-*`, `libwayland-client0`).
- Optional desktop integration:
  ```bash
  install -Dm755 zpX ~/.local/bin/zpX
  install -Dm644 zpX.png ~/.local/share/icons/hicolor/512x512/apps/zpX.png
  install -Dm644 zpX.desktop ~/.local/share/applications/zpX.desktop
  ```

---

## Features

- **Modern interface:** Telegram-inspired dark and light themes with selectable accent colour, custom frameless title bar, and native red/yellow/green window controls on macOS.
- **10 languages:** English, Türkçe, Español, Français, Deutsch, Italiano, Português, Русский, 日本語, 中文 — detected automatically from the system locale and changeable at runtime.
- **File manager:**
  - Browse drives and folders, including a **This PC** drive overview with usage bars
  - Open files/folders with the default application
  - Copy, cut, paste, delete, rename and create folders
  - Drag and drop files into the window to copy them into the current folder
  - Instant search/filter, multi-selection, keyboard navigation and shortcuts
  - Properties dialog and “Show hidden files” option
- **Archive support (open, browse, extract, test):**
  - Native **`.zpx`** format (ZIP container with stored `.zpx/manifest.txt`)
  - **ZIP** (Store, Deflate, Deflate64, XZ, Zstd, PPMd), including AES-256 encrypted archives with password prompt
  - **7Z** (including encrypted archives), **RAR** (RAR4/RAR5), **TAR**, **GZ**, **BZ2**, **XZ**, **ZST**, **ISO**
  - Compound archives: `.tar.gz` / `.tgz`, `.tar.bz2` / `.tbz2` / `.tbz`, `.tar.xz` / `.txz`, `.tar.zst` / `.tzst`
  - Single-file compression formats (`.gz`, `.bz2`, `.xz`, `.zst`) can be opened and extracted
  - Extract here / extract to…; open files directly from an archive; path-traversal-safe extraction
  - Archive test (integrity check) with progress and detailed results
- **Create archives:**
  - Create **`.zpx`** or **`.zip`** with compression levels 0 (Store), 1 (Fastest), 3 (Fast), 5 (Normal), 7 (Maximum), 9 (Ultra)
  - Optional **AES-256** password protection for both `.zpx` and `.zip`
- **Hashing tools:** MD5, SHA-1, SHA-256 and SHA-512 for one or more selected files.
- **Windows Explorer integration:** per-user context-menu entries for compressing and extracting, including silent CLI-driven operations.
- **Command-line interface** for automation and context-menu actions (see below).

---

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Arrow Up` / `Arrow Down` | Move selection (`Shift` extends the selection) |
| `Enter` | Open selected folder, archive or file |
| `Alt+Up` / `Alt+Backspace` | Go to parent folder |
| `Alt+Left` / `Alt+Right` | Go back / go forward |
| `F2` | Rename |
| `Delete` (or `Cmd+Backspace` on macOS) | Delete |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / cut / paste |
| `Ctrl+A` | Select all |
| `Ctrl+F` | Focus search |
| `Ctrl+L` | Focus path bar |
| `Ctrl+N` | Add files to a new archive |
| `Ctrl+Shift+N` | New folder |
| `Ctrl+O` | Open an archive / open selected archive entry |
| `Ctrl+R` / `F5` | Refresh (`F5` tests the open archive instead) |
| `Escape` | Clear search / selection |

---

## Command-line usage

```text
zpX [path]                      Open the app at a folder, archive or file
zpX --compress <path>...        Create a .zpx archive next to each path
zpX --extract-here <archive>    Extract an archive into a folder next to it
zpX --version                   Print the version
zpX --help                      Show this help
```

- `--compress` and `--extract-here` are used by the Windows Explorer context-menu entries; `--extract-here foo.zip` extracts into a sibling `foo/` folder and merges into it if it already exists.
- `--compress` skips creating an archive that already exists by generating a unique name (`name (1).zpx`, …).

---

## Build from source

### Prerequisites

- [Rust](https://rustup.rs/) 1.92 or newer (stable recommended)
- Standard platform build tools:
  - **Windows:** Visual Studio Build Tools (MSVC)
  - **macOS:** Xcode Command Line Tools (`xcode-select --install`)
  - **Linux (Debian/Ubuntu):**
    ```bash
    sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
      libxkbcommon-dev libssl-dev libgtk-3-dev libx11-dev libwayland-dev \
      libgl1-mesa-dev libegl1-mesa-dev pkg-config
    ```

### Compile and run

```bash
git clone https://github.com/cengizkemec/zpX.git
cd zpX
cargo run --release
```

Build a standalone optimized binary:

```bash
cargo build --release
```

### Platform builds

```bash
# Windows x64 (on Windows)
cargo build --release --target x86_64-pc-windows-msvc
# -> target/x86_64-pc-windows-msvc/release/zpX.exe

# macOS Apple Silicon
cargo build --release --target aarch64-apple-darwin
scripts/make_macos_app.sh target/aarch64-apple-darwin/release/zpX dist/zpX.app 1.0.0

# macOS Intel
cargo build --release --target x86_64-apple-darwin
scripts/make_macos_app.sh target/x86_64-apple-darwin/release/zpX dist/zpX.app 1.0.0

# Linux x64
cargo build --release --target x86_64-unknown-linux-gnu
```

The release workflow in [`.github/workflows/release.yml`](.github/workflows/release.yml) builds all five artifacts (Windows installer + portable zip, macOS `arm64` + `x64` app bundles, Linux `x64` tarball) when a `v*` tag is pushed, and publishes them to GitHub Releases. Continuous integration runs formatting, Clippy (`-D warnings`) and unit tests on Linux, Windows and macOS.

### Tests and quality checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

### Project layout

```text
src/               Rust application
  main.rs          Entry point and CLI
  app/             Application state, UI rendering, dialogs
  archive.rs       Archive detection, listing, extraction, testing, creation
  fsops.rs         File manager operations (list, copy, move, delete)
  hash.rs          MD5 / SHA-1 / SHA-256 / SHA-512 hashing
  loc.rs           Generated localization tables (10 languages)
  platform.rs      Drives, hidden files, Windows Explorer integration
  settings.rs      Persistent settings (JSON)
  tasks.rs         Background worker threads and event channel
  theme.rs         Palette, fonts and window icon
assets/            Multi-resolution app icon (.ico, .icns, .png)
installer/         Inno Setup script and Linux .desktop entry
scripts/           Icon generator, localization generator, macOS bundler
legacy-dotnet/     Original C#/WPF implementation (v0.10.2, reference only)
docs/screenshots/  Application screenshots used in this README
.github/workflows/ CI and release pipelines
```

---

## Localization

All UI strings are available in 10 languages. The localization tables in `src/loc.rs` are generated from the legacy `.resx` resources plus new Rust strings:

```bash
python3 scripts/gen_loc.py
```

---

## Credits

- Developed by **Cengiz Kemeç** — [cengizkemec.com.tr](https://cengizkemec.com.tr/)
- Built with [Rust](https://www.rust-lang.org/), [egui/eframe](https://github.com/emilk/egui), [egui-phosphor](https://github.com/AmityWilder/egui-phosphor) and the [zip](https://github.com/zip-rs/zip2), [sevenz-rust](https://github.com/dyz1990/sevenz-rust), [unrar](https://github.com/muja/unrar.rs), [tar](https://github.com/alexcrichton/tar-rs), [flate2](https://github.com/rust-lang/flate2-rs), [bzip2](https://github.com/alexcrichton/bzip2-rs), [xz2](https://github.com/alexcrichton/xz2-rs), [zstd](https://github.com/gyscos/zstd-rs) and [iso9660](https://github.com/wcampbell0x2a/iso9660-rs) crates.
- Legacy C#/WPF sources (v0.10.2) are preserved in [`legacy-dotnet/`](legacy-dotnet/) for reference.

## License

This project is licensed under the [MIT License](LICENSE).
