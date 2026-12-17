//! Persistent user settings stored in `%APPDATA%/zpX/settings.json`
//! (or the platform equivalent).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::loc::Lang;

pub const DEFAULT_ACCENT: &str = "#3390EC";
pub const DEFAULT_WIDTH: f32 = 1180.0;
pub const DEFAULT_HEIGHT: f32 = 760.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub accent: String,
    pub language: String,
    pub shell_integration: bool,
    pub show_hidden_files: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "Dark".into(),
            accent: DEFAULT_ACCENT.into(),
            language: String::new(),
            shell_integration: true,
            show_hidden_files: false,
            window_width: DEFAULT_WIDTH,
            window_height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

impl Settings {
    pub fn dir() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("zpX"))
    }

    pub fn path() -> Option<PathBuf> {
        Self::dir().map(|d| d.join("settings.json"))
    }

    /// Load settings. A broken or missing file never prevents the app from starting.
    pub fn load() -> Self {
        let mut settings = Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();
        settings.normalize();
        settings
    }

    pub fn normalize(&mut self) {
        self.theme = if self.theme.eq_ignore_ascii_case("light") {
            "Light"
        } else {
            "Dark"
        }
        .into();
        if !is_valid_hex_color(&self.accent) {
            self.accent = DEFAULT_ACCENT.into();
        }
        if let Some(lang) = Lang::from_code(&self.language) {
            self.language = lang.code().into();
        } else {
            self.language = Lang::from_system().code().into();
        }
        if !(480.0..=10000.0).contains(&self.window_width) {
            self.window_width = DEFAULT_WIDTH;
        }
        if !(360.0..=10000.0).contains(&self.window_height) {
            self.window_height = DEFAULT_HEIGHT;
        }
    }

    pub fn save(&self) {
        let Some(dir) = Self::dir() else { return };
        let Some(path) = Self::path() else { return };
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn is_dark(&self) -> bool {
        !self.theme.eq_ignore_ascii_case("light")
    }

    pub fn lang(&self) -> Lang {
        Lang::from_code(&self.language).unwrap_or(Lang::En)
    }
}

/// Accepts `#RGB` or `#RRGGBB`.
pub fn is_valid_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// Parse `#RGB` / `#RRGGBB` into sRGB bytes.
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let mut out = [0u8; 3];
            for (i, ch) in hex.chars().enumerate() {
                out[i] = u8::from_str_radix(&format!("{ch}{ch}"), 16).ok()?;
            }
            Some(out)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_parsing() {
        assert_eq!(parse_hex_color("#3390EC"), Some([0x33, 0x90, 0xEC]));
        assert_eq!(parse_hex_color("#abc"), Some([0xAA, 0xBB, 0xCC]));
        assert_eq!(parse_hex_color("nope"), None);
        assert!(is_valid_hex_color("#3390EC"));
        assert!(!is_valid_hex_color("#3390E"));
    }

    #[test]
    fn normalization() {
        let mut s = Settings {
            theme: "light".into(),
            language: "tr".into(),
            accent: "bad".into(),
            ..Default::default()
        };
        s.normalize();
        assert_eq!(s.theme, "Light");
        assert_eq!(s.accent, DEFAULT_ACCENT);
        assert_eq!(s.language, "tr");
        assert!(!s.is_dark());
    }
}
