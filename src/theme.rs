//! Telegram-inspired colour palette, typography and window icon for zpX.

use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke,
    TextStyle, Theme, ThemePreference, Visuals,
};

use crate::settings;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub window_bg: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub toolbar: Color32,
    pub header: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub border: Color32,
    pub danger: Color32,
    pub input_bg: Color32,
}

/// Linear blend of two sRGB colours (`t = 0` returns `a`, `t = 1` returns `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

pub fn lighten(c: Color32, amount: f32) -> Color32 {
    mix(c, Color32::from_rgb(255, 255, 255), amount)
}

pub fn darken(c: Color32, amount: f32) -> Color32 {
    mix(c, Color32::from_rgb(0, 0, 0), amount)
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn build_palette(dark: bool, accent_hex: &str) -> Palette {
    let [ar, ag, ab] = settings::parse_hex_color(accent_hex).unwrap_or([0x33, 0x90, 0xEC]);
    let accent = Color32::from_rgb(ar, ag, ab);
    let accent_hover = lighten(accent, 0.16);
    let accent_pressed = darken(accent, 0.16);

    if dark {
        let window_bg = rgb(0x17212B);
        let panel = rgb(0x1B2733);
        Palette {
            dark: true,
            window_bg,
            panel,
            surface: rgb(0x232E3C),
            toolbar: rgb(0x17212B),
            header: rgb(0x1B2733),
            hover: rgb(0x202B36),
            pressed: rgb(0x2A3948),
            selected: mix(window_bg, accent, 0.45),
            accent,
            accent_hover,
            accent_pressed,
            text: rgb(0xF5F8FA),
            text_secondary: rgb(0x8095A8),
            border: rgb(0x25313D),
            danger: rgb(0xE5534B),
            input_bg: rgb(0x232E3C),
        }
    } else {
        let window_bg = rgb(0xFFFFFF);
        Palette {
            dark: false,
            window_bg,
            panel: rgb(0xF5F6F8),
            surface: rgb(0xFFFFFF),
            toolbar: rgb(0xFFFFFF),
            header: rgb(0xF1F2F4),
            hover: rgb(0xF0F4F8),
            pressed: rgb(0xE4ECF4),
            selected: mix(window_bg, accent, 0.20),
            accent,
            accent_hover,
            accent_pressed,
            text: rgb(0x0F1419),
            text_secondary: rgb(0x707579),
            border: rgb(0xE3E5E8),
            danger: rgb(0xD9443C),
            input_bg: rgb(0xF3F4F6),
        }
    }
}

/// Install fonts: Phosphor icons + (on desktop) a native UI font as the primary
/// proportional face, while egui's bundled fonts and the system font provider
/// remain as fallbacks for emoji and CJK scripts.
pub fn setup_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    if let Some(data) = load_ui_font() {
        let name = "zpX UI".to_owned();
        fonts.font_data.insert(name.clone(), Arc::new(data));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, name);
        }
    }
    ctx.set_fonts(fonts);
}

fn load_ui_font() -> Option<FontData> {
    let candidates: &[(&str, u32)] = if cfg!(windows) {
        &[
            (r"C:\Windows\Fonts\segoeui.ttf", 0),
            (r"C:\Windows\Fonts\segoeuib.ttf", 0),
        ]
    } else if cfg!(target_os = "macos") {
        &[
            ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
            ("/System/Library/Fonts/Helvetica.ttc", 0),
            ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
        ]
    } else {
        &[
            ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
            (
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                0,
            ),
            ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
        ]
    };
    for (path, index) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() < 4096 {
                continue;
            }
            let mut data = FontData::from_owned(bytes);
            data.index = *index;
            return Some(data);
        }
    }
    None
}

fn style_visuals(pal: &Palette) -> Visuals {
    let mut v = if pal.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let none = Stroke::NONE;

    v.panel_fill = pal.window_bg;
    v.window_fill = pal.surface;
    v.window_stroke = Stroke::new(1.0, pal.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = pal.input_bg;
    v.faint_bg_color = pal.hover;
    v.hyperlink_color = pal.accent;
    v.warn_fg_color = pal.danger;
    v.error_fg_color = pal.danger;
    v.selection.bg_fill = pal.selected;
    v.selection.stroke = Stroke::new(1.0, pal.text);

    v.widgets.noninteractive.bg_fill = pal.panel;
    v.widgets.noninteractive.weak_bg_fill = pal.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = pal.surface;
    v.widgets.inactive.weak_bg_fill = pal.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = pal.hover;
    v.widgets.hovered.weak_bg_fill = pal.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = pal.accent_pressed;
    v.widgets.active.weak_bg_fill = pal.pressed;
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent_pressed);
    v.widgets.active.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    v.widgets.open.bg_fill = pal.pressed;
    v.widgets.open.weak_bg_fill = pal.pressed;
    v.widgets.open.bg_stroke = Stroke::new(1.0, pal.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.open.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.expansion = 0.0;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.expansion = 0.0;
    let _ = none;
    v
}

/// Apply the palette and typography to the egui context.
pub fn apply(ctx: &Context, pal: &Palette) {
    let theme = if pal.dark { Theme::Dark } else { Theme::Light };
    ctx.set_theme(if pal.dark {
        ThemePreference::Dark
    } else {
        ThemePreference::Light
    });
    ctx.set_visuals_of(theme, style_visuals(pal));

    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(18.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.window_margin = egui::Margin::same(14);
        style.spacing.menu_width = 200.0;
    });
}

/// Window icon decoded from the bundled multi-resolution `.ico`.
pub fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/app.ico");
    let dir = ico::IconDir::read(std::io::Cursor::new(bytes.as_slice())).ok()?;
    let entry = dir
        .entries()
        .iter()
        .filter(|e| e.width() >= 32)
        .max_by_key(|e| e.width())
        .or_else(|| dir.entries().first())?;
    let image = entry.decode().ok()?;
    Some(egui::IconData {
        rgba: image.rgba_data().to_vec(),
        width: image.width(),
        height: image.height(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_mixes() {
        let p = build_palette(true, "#3390EC");
        assert!(p.dark);
        assert_eq!(p.accent, Color32::from_rgb(0x33, 0x90, 0xEC));
        assert_eq!(p.accent, build_palette(true, "bad").accent);
        let light = build_palette(false, "#3390EC");
        assert!(!light.dark);
        assert_ne!(light.window_bg, p.window_bg);
    }

    #[test]
    fn icon_decodes() {
        let icon = load_icon().expect("bundled ico should decode");
        assert!(icon.width >= 32 && icon.height >= 32);
        assert_eq!(icon.rgba.len() as u32, icon.width * icon.height * 4);
    }
}
