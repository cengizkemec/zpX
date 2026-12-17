//! zpX — a modern, fast archive manager and file manager.
//!
//! GUI entry point plus a small command-line interface:
//!   zpX [path]
//!   zpX --compress <path>...
//!   zpX --extract-here <archive>

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod archive;
mod fsops;
mod hash;
mod loc;
mod model;
mod platform;
mod settings;
mod tasks;
mod theme;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use app::Startup;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a.starts_with('-')) {
        // Release builds use the Windows GUI subsystem so no console window
        // flashes when launched from Explorer. Reattach to the parent console
        // when invoked from a terminal so CLI output stays visible.
        attach_parent_console();
    }
    if let Some(cmd) = args.first() {
        match cmd.as_str() {
            "--version" | "-V" => {
                println!("zpX {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "--compress" => {
                return cli_compress(&args[1..]);
            }
            "--extract-here" => {
                return cli_extract(&args[1..]);
            }
            other if other.starts_with('-') => {
                eprintln!("zpX: unknown option `{other}`\n");
                print_help();
                return ExitCode::FAILURE;
            }
            _ => {}
        }
    }

    let open_path = args.first().map(PathBuf::from);
    match app::run_gui(Startup { open_path }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zpX: failed to start the interface: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // Fails harmlessly when there is no parent console (e.g. Explorer launch).
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn print_help() {
    println!(
        "zpX {} — a modern, fast archive manager and file manager\n\n\
         Usage:\n  \
           zpX [path]                      Open the app at a folder, archive or file\n  \
           zpX --compress <path>...        Create a .zpx archive next to each path\n  \
           zpX --extract-here <archive>    Extract an archive into a folder next to it\n  \
           zpX --version                   Print the version\n  \
           zpX --help                      Show this help\n\n\
         Supported archives: .zpx, .zip, .7z, .rar, .tar, .gz, .bz2, .xz, .zst, .iso",
        env!("CARGO_PKG_VERSION")
    );
}

fn cli_compress(paths: &[String]) -> ExitCode {
    if paths.is_empty() {
        eprintln!("zpX: --compress needs at least one file or folder\n");
        print_help();
        return ExitCode::FAILURE;
    }
    let sources: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    for source in &sources {
        if !source.exists() {
            eprintln!("zpX: path not found: {}", source.display());
            return ExitCode::FAILURE;
        }
    }
    let first = &sources[0];
    let dir = first
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let base = archive::default_archive_name(first);
    let mut output = dir.join(format!("{base}.zpx"));
    let mut counter = 1u32;
    while output.exists() {
        output = dir.join(format!("{base} ({counter}).zpx"));
        counter += 1;
    }
    let mut last_bucket = u64::MAX;
    let result = archive::create_zip(
        &sources,
        &output,
        5,
        None,
        true,
        &mut |_label, done, total| {
            let bucket = done.saturating_mul(20).checked_div(total).unwrap_or(0);
            if bucket != last_bucket {
                last_bucket = bucket;
                println!("  {}%", (bucket * 5).min(100));
            }
        },
    );
    match result {
        Ok(()) => {
            println!("Created {}", output.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("zpX: could not create {}: {err}", output.display());
            ExitCode::FAILURE
        }
    }
}

fn cli_extract(args: &[String]) -> ExitCode {
    let Some(raw) = args.first() else {
        eprintln!("zpX: --extract-here needs an archive path\n");
        print_help();
        return ExitCode::FAILURE;
    };
    let path = PathBuf::from(raw);
    if !path.is_file() {
        eprintln!("zpX: archive not found: {}", path.display());
        return ExitCode::FAILURE;
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "archive".into());
    let dest = parent.join(&stem);
    let mut last = String::new();
    let result = archive::extract(&path, &dest, "", None, &mut |label| {
        if label != last {
            last = label.to_string();
            println!("  {label}");
        }
    });
    match result {
        Ok(count) => {
            println!("Extracted {count} items to {}", dest.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("zpX: could not extract {}: {err}", path.display());
            ExitCode::FAILURE
        }
    }
}
