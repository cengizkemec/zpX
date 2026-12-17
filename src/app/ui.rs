//! Main window rendering: title bar, toolbar, path bar, file list and status bar.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Galley, Id,
    Key, Layout, Margin, Painter, Panel, Rect, Response, RichText, ScrollArea, Sense, Spinner,
    Stroke, StrokeKind, TextEdit, Ui, Vec2, ViewportCommand,
};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui_phosphor::regular as ph;

use super::{Action, App, Status};
use crate::archive;
use crate::loc::{format1, t, Lang};
use crate::model::{self, Item, Location};
use crate::theme::Palette;

const ROW_H: f32 = 36.0;
const HEADER_H: f32 = 34.0;

pub(super) fn ph_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("phosphor".into()))
}

pub(super) fn ellipsis(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: max_width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

pub(super) fn icon_rich(icon: &str, size: f32, color: Color32) -> RichText {
    RichText::new(icon.to_owned())
        .font(ph_font(size))
        .color(color)
}

pub(super) fn vsep(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, pal.border);
}

pub(super) fn icon_button(
    ui: &mut Ui,
    pal: &Palette,
    icon: &str,
    enabled: bool,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(30.0, 30.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let fill = if !enabled {
        Color32::TRANSPARENT
    } else if pressed {
        pal.pressed
    } else if hovered {
        pal.hover
    } else if active {
        pal.selected
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(6), fill);
    }
    let color = if !enabled {
        pal.text_secondary.gamma_multiply(0.45)
    } else if hovered || active {
        pal.accent
    } else {
        pal.text
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        ph_font(15.0),
        color,
    );
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

pub(super) fn small_icon_button(ui: &mut Ui, pal: &Palette, icon: &str, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), pal.hover);
    }
    let color = if hovered {
        pal.text
    } else {
        pal.text_secondary
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        ph_font(11.0),
        color,
    );
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

fn labeled_button(
    ui: &mut Ui,
    pal: &Palette,
    icon: &str,
    label: &str,
    enabled: bool,
    primary: bool,
    tooltip: &str,
) -> Response {
    let font = FontId::proportional(13.5);
    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let icon_w = 16.0;
    let pad_l = 12.0;
    let pad_r = 13.0;
    let gap = 7.0;
    let w = pad_l + icon_w + gap + label_w + pad_r;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 32.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (bg, fg, icon_col) = if primary {
        let bg = if !enabled {
            pal.accent.gamma_multiply(0.45)
        } else if pressed {
            pal.accent_pressed
        } else if hovered {
            pal.accent_hover
        } else {
            pal.accent
        };
        let fg = Color32::from_white_alpha(if enabled { 255 } else { 170 });
        (bg, fg, fg)
    } else {
        let bg = if !enabled {
            Color32::TRANSPARENT
        } else if pressed {
            pal.pressed
        } else if hovered {
            pal.hover
        } else {
            Color32::TRANSPARENT
        };
        let fg = if enabled {
            pal.text
        } else {
            pal.text_secondary.gamma_multiply(0.5)
        };
        let icon_col = if !enabled {
            pal.text_secondary.gamma_multiply(0.5)
        } else if hovered {
            pal.text
        } else {
            pal.text_secondary
        };
        (bg, fg, icon_col)
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(7), bg);
    }
    painter.text(
        pos2(rect.left() + pad_l + icon_w / 2.0, rect.center().y),
        Align2::CENTER_CENTER,
        icon,
        ph_font(14.5),
        icon_col,
    );
    painter.text(
        pos2(rect.left() + pad_l + icon_w + gap, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// A row inside a popup / context menu.
pub(super) fn menu_row(
    ui: &mut Ui,
    pal: &Palette,
    icon: Option<&str>,
    text: &str,
    enabled: bool,
    danger: bool,
    shortcut: Option<&str>,
) -> bool {
    let width = ui.available_width().max(170.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter().rect_filled(
            rect.shrink2(vec2(4.0, 1.0)),
            CornerRadius::same(5),
            pal.hover,
        );
    }
    let color = if !enabled {
        pal.text_secondary.gamma_multiply(0.5)
    } else if danger {
        pal.danger
    } else {
        pal.text
    };
    let painter = ui.painter();
    let mut x = rect.left() + 12.0;
    if let Some(icon) = icon {
        painter.text(
            pos2(x + 7.0, rect.center().y),
            Align2::CENTER_CENTER,
            icon,
            ph_font(13.5),
            if enabled { pal.text_secondary } else { color },
        );
        x += 24.0;
    }
    painter.text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.0),
        color,
    );
    if let Some(sc) = shortcut {
        painter.text(
            pos2(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            sc,
            FontId::proportional(11.0),
            pal.text_secondary,
        );
    }
    enabled && resp.clicked()
}

// ---------------------------------------------------------------------------
// Render entry point
// ---------------------------------------------------------------------------

pub(super) fn render(app: &mut App, ui: &mut Ui, ctx: &egui::Context) {
    let pal = app.pal;
    let lang = app.lang;

    title_bar(app, ui, ctx);
    toolbar(app, ui, ctx);
    path_bar(app, ui, ctx);
    status_bar(app, ui);
    central(app, ui, ctx, pal, lang);

    if app.drop_hover {
        paint_drop_overlay(app, ctx);
    }

    super::dialogs::render(app, ctx);

    resize_handles(ui, ctx);
}

// ---------------------------------------------------------------------------
// Title bar
// ---------------------------------------------------------------------------

fn title_bar(app: &mut App, ui: &mut Ui, ctx: &egui::Context) {
    let pal = app.pal;
    let lang = app.lang;
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let full = ui.available_rect_before_wrap();
    let bar_rect = Rect::from_min_size(full.min, vec2(full.width(), 40.0));
    let drag = ui.interact(
        bar_rect,
        Id::unique("zpx_title_drag"),
        Sense::click_and_drag(),
    );

    let frame = Frame::new().fill(pal.toolbar).inner_margin(Margin::same(0));
    let mac = cfg!(target_os = "macos");
    Panel::top("zpx_titlebar")
        .exact_size(40.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.horizontal_centered(|ui| {
                if mac {
                    ui.add_space(10.0);
                    mac_traffic_lights(ui, &pal, lang, ctx, maximized);
                    ui.add_space(10.0);
                } else {
                    ui.add_space(14.0);
                }
                ui.label(RichText::new("zp").strong().size(17.0).color(pal.text));
                ui.label(RichText::new("X").strong().size(17.0).color(pal.accent));
                ui.add_space(12.0);
                let (sep, _) = ui.allocate_exact_size(vec2(1.0, 14.0), Sense::hover());
                ui.painter()
                    .rect_filled(sep, CornerRadius::ZERO, pal.border);
                ui.add_space(12.0);
                ui.label(
                    RichText::new(t(lang, "ArchiveManager"))
                        .size(12.0)
                        .color(pal.text_secondary),
                );
                if !mac {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if title_button(ui, &pal, ph::X, true, t(lang, "Close")) {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        let max_icon = if maximized { ph::COPY } else { ph::SQUARE };
                        let max_tip = if maximized {
                            t(lang, "Restore")
                        } else {
                            t(lang, "Maximize")
                        };
                        if title_button(ui, &pal, max_icon, false, max_tip) {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        if title_button(ui, &pal, ph::MINUS, false, t(lang, "Minimize")) {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                    });
                }
            });
        });
    ui.painter().hline(
        bar_rect.x_range(),
        bar_rect.bottom() - 0.5,
        Stroke::new(1.0, pal.border),
    );

    if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
}

fn title_button(ui: &mut Ui, pal: &Palette, icon: &str, close_kind: bool, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 40.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        let bg = if close_kind { pal.danger } else { pal.hover };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
    }
    let color = if close_kind && hovered {
        Color32::WHITE
    } else if hovered {
        pal.text
    } else {
        pal.text_secondary
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        ph_font(13.0),
        color,
    );
    let resp = if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    };
    resp.clicked()
}

/// macOS-style window controls: red (close), yellow (minimize) and green
/// (zoom/maximize) circles. The glyphs appear on hover, like native macOS.
fn mac_traffic_lights(
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    ctx: &egui::Context,
    maximized: bool,
) {
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let rest = [
        Color32::from_rgb(0xFF, 0x5F, 0x57),
        Color32::from_rgb(0xFE, 0xBC, 0x2E),
        Color32::from_rgb(0x28, 0xC8, 0x40),
    ];
    let glyph_colors = [
        Color32::from_rgba_unmultiplied(96, 8, 4, 210),
        Color32::from_rgba_unmultiplied(112, 72, 0, 210),
        Color32::from_rgba_unmultiplied(0, 82, 22, 210),
    ];
    let tips = [
        t(lang, "Close"),
        t(lang, "Minimize"),
        if maximized {
            t(lang, "Restore")
        } else {
            t(lang, "Maximize")
        },
    ];
    let inactive = if pal.dark {
        Color32::from_rgb(86, 92, 102)
    } else {
        Color32::from_rgb(196, 198, 202)
    };

    for i in 0..3 {
        let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 40.0), Sense::click());
        let hovered = resp.hovered();
        let center = pos2(rect.center().x, rect.center().y);
        let base = if focused { rest[i] } else { inactive };
        let fill = if hovered {
            crate::theme::lighten(base, if focused { 0.12 } else { 0.18 })
        } else {
            base
        };
        let painter = ui.painter();
        painter.circle_filled(center, 6.0, fill);
        painter.circle_stroke(
            center,
            6.0,
            Stroke::new(0.6, Color32::from_rgba_unmultiplied(0, 0, 0, 46)),
        );
        if hovered {
            draw_mac_traffic_glyph(painter, i, center, glyph_colors[i], maximized);
        }
        let resp = resp.on_hover_text(tips[i]);
        if resp.clicked() {
            match i {
                0 => ctx.send_viewport_cmd(ViewportCommand::Close),
                1 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                _ => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
            }
        }
    }
}

fn draw_mac_traffic_glyph(
    painter: &Painter,
    kind: usize,
    center: egui::Pos2,
    color: Color32,
    maximized: bool,
) {
    let stroke = Stroke::new(1.35, color);
    match kind {
        0 => {
            let d = 2.6;
            painter.line_segment([center + vec2(-d, -d), center + vec2(d, d)], stroke);
            painter.line_segment([center + vec2(-d, d), center + vec2(d, -d)], stroke);
        }
        1 => {
            painter.line_segment([center + vec2(-3.1, 0.0), center + vec2(3.1, 0.0)], stroke);
        }
        _ => {
            let s = 2.8;
            if maximized {
                // Compress: two arrows pointing towards the centre.
                let tip_a = center + vec2(0.7, 0.7);
                painter.line_segment([center + vec2(s, s), tip_a], stroke);
                painter.line_segment([tip_a, tip_a + vec2(-2.1, 0.0)], stroke);
                painter.line_segment([tip_a, tip_a + vec2(0.0, -2.1)], stroke);
                let tip_b = center + vec2(-0.7, -0.7);
                painter.line_segment([center + vec2(-s, -s), tip_b], stroke);
                painter.line_segment([tip_b, tip_b + vec2(2.1, 0.0)], stroke);
                painter.line_segment([tip_b, tip_b + vec2(0.0, 2.1)], stroke);
            } else {
                // Zoom: diagonal double arrow pointing outwards.
                painter.line_segment([center + vec2(-s, s), center + vec2(s, -s)], stroke);
                let b = center + vec2(s, -s);
                painter.line_segment([b, b + vec2(-2.0, 0.0)], stroke);
                painter.line_segment([b, b + vec2(0.0, 2.0)], stroke);
                let a = center + vec2(-s, s);
                painter.line_segment([a, a + vec2(2.0, 0.0)], stroke);
                painter.line_segment([a, a + vec2(0.0, -2.0)], stroke);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Toolbar
// ---------------------------------------------------------------------------

fn toolbar(app: &mut App, ui: &mut Ui, ctx: &egui::Context) {
    let pal = app.pal;
    let lang = app.lang;
    let frame = Frame::new()
        .fill(pal.toolbar)
        .inner_margin(Margin::symmetric(12, 0));

    Panel::top("zpx_toolbar")
        .exact_size(56.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let compact = ui.available_width() < 1100.0;
                ui.spacing_mut().item_spacing.x = if compact { 1.5 } else { 3.0 };
                let fs = app.location.is_fs();
                let archive = app.location.is_archive();
                let busy = app.busy;
                let has_selection = !app.selected.is_empty();
                let single = app.selected.len() == 1;
                let has_files = app.selected_has_files();
                let has_clipboard = !app.clipboard.is_empty();

                // New (primary) with popup
                let new_resp = labeled_button(
                    ui,
                    &pal,
                    ph::FILE_PLUS,
                    t(lang, "Create"),
                    !busy && fs,
                    true,
                    "",
                );
                let mut new_action: Option<Action> = None;
                egui::Popup::menu(&new_resp).width(190.0).show(|ui| {
                    ui.set_min_width(180.0);
                    if menu_row(
                        ui,
                        &pal,
                        Some(ph::FILE_PLUS),
                        t(lang, "AddFiles"),
                        true,
                        false,
                        None,
                    ) {
                        new_action = Some(Action::AddFiles);
                        ui.close();
                    }
                    if menu_row(
                        ui,
                        &pal,
                        Some(ph::FOLDER_PLUS),
                        t(lang, "AddFolder"),
                        true,
                        false,
                        None,
                    ) {
                        new_action = Some(Action::AddFolder);
                        ui.close();
                    }
                });
                if let Some(a) = new_action {
                    app.queue(a);
                }

                if compact {
                    if icon_button(
                        ui,
                        &pal,
                        ph::FOLDER_OPEN,
                        !busy,
                        false,
                        t(lang, "OpenArchiveTitle"),
                    )
                    .clicked()
                    {
                        app.queue(Action::OpenDialog);
                    }
                    if icon_button(
                        ui,
                        &pal,
                        ph::DOWNLOAD_SIMPLE,
                        !busy && archive,
                        false,
                        t(lang, "Extract"),
                    )
                    .clicked()
                    {
                        app.queue(Action::ExtractPick);
                    }
                    if icon_button(
                        ui,
                        &pal,
                        ph::CHECK_CIRCLE,
                        !busy && archive,
                        false,
                        t(lang, "Test"),
                    )
                    .clicked()
                    {
                        app.queue(Action::TestArchive);
                    }
                } else {
                    if labeled_button(ui, &pal, ph::FOLDER_OPEN, t(lang, "Open"), !busy, false, "")
                        .clicked()
                    {
                        app.queue(Action::OpenDialog);
                    }
                    if labeled_button(
                        ui,
                        &pal,
                        ph::DOWNLOAD_SIMPLE,
                        t(lang, "Extract"),
                        !busy && archive,
                        false,
                        "",
                    )
                    .clicked()
                    {
                        app.queue(Action::ExtractPick);
                    }
                    if labeled_button(
                        ui,
                        &pal,
                        ph::CHECK_CIRCLE,
                        t(lang, "Test"),
                        !busy && archive,
                        false,
                        "",
                    )
                    .clicked()
                    {
                        app.queue(Action::TestArchive);
                    }
                }

                ui.add_space(3.0);
                vsep(ui, &pal);
                ui.add_space(3.0);

                if icon_button(
                    ui,
                    &pal,
                    ph::COPY,
                    !busy && fs && has_selection,
                    false,
                    t(lang, "Copy"),
                )
                .clicked()
                {
                    app.queue(Action::Copy);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::SCISSORS,
                    !busy && fs && has_selection,
                    false,
                    t(lang, "Cut"),
                )
                .clicked()
                {
                    app.queue(Action::Cut);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::CLIPBOARD,
                    !busy && fs && has_clipboard,
                    false,
                    t(lang, "Paste"),
                )
                .clicked()
                {
                    app.queue(Action::Paste);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::TRASH,
                    !busy && fs && has_selection,
                    false,
                    t(lang, "Delete"),
                )
                .clicked()
                {
                    app.queue(Action::RequestDelete);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::PENCIL_SIMPLE,
                    !busy && fs && single,
                    false,
                    t(lang, "Rename"),
                )
                .clicked()
                {
                    app.queue(Action::RequestRename);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::FOLDER_PLUS,
                    !busy && fs,
                    false,
                    t(lang, "NewFolder"),
                )
                .clicked()
                {
                    app.queue(Action::RequestNewFolder);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::INFO,
                    !busy && single,
                    false,
                    t(lang, "Properties"),
                )
                .clicked()
                {
                    app.queue(Action::RequestProperties);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::HASH,
                    !busy && fs && has_files,
                    false,
                    t(lang, "Hash"),
                )
                .clicked()
                {
                    app.queue(Action::RequestHash);
                }

                ui.add_space(3.0);
                vsep(ui, &pal);
                ui.add_space(3.0);

                let theme_icon = if app.settings.is_dark() {
                    ph::SUN
                } else {
                    ph::MOON
                };
                if icon_button(ui, &pal, theme_icon, !busy, false, t(lang, "Theme")).clicked() {
                    app.queue(Action::ToggleTheme);
                }

                // Language selector
                let lang_code = lang.code().to_uppercase();
                let lang_resp = if compact {
                    icon_button(ui, &pal, ph::GLOBE, !busy, false, t(lang, "Language"))
                } else {
                    labeled_button(
                        ui,
                        &pal,
                        ph::GLOBE,
                        &lang_code,
                        !busy,
                        false,
                        t(lang, "Language"),
                    )
                };
                let mut switch: Option<Lang> = None;
                egui::Popup::menu(&lang_resp).width(190.0).show(|ui| {
                    ui.set_min_width(180.0);
                    ui.label(
                        RichText::new(t(lang, "Language"))
                            .size(11.0)
                            .color(pal.text_secondary),
                    );
                    ui.add_space(2.0);
                    for l in Lang::ALL {
                        let selected = l == lang;
                        let text = format!("{}   {}", l.native_name(), l.code().to_uppercase());
                        let row =
                            ui.selectable_label(selected, RichText::new(text).color(pal.text));
                        if row.clicked() {
                            switch = Some(l);
                            ui.close();
                        }
                    }
                });
                if let Some(l) = switch {
                    app.queue(Action::SwitchLanguage(l));
                }

                if icon_button(ui, &pal, ph::GEAR, !busy, false, t(lang, "Settings")).clicked() {
                    app.queue(Action::OpenSettings);
                }
                if icon_button(ui, &pal, ph::INFO, false, false, t(lang, "About")).clicked() {
                    app.queue(Action::OpenAbout);
                }

                // Search box on the right
                let search_w = if compact { 116.0 } else { 196.0 };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::new()
                        .fill(pal.input_bg)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.horizontal(|ui| {
                                ui.label(icon_rich(ph::MAGNIFYING_GLASS, 13.0, pal.text_secondary));
                                let text_w = if app.search.is_empty() {
                                    search_w
                                } else {
                                    search_w - 18.0
                                };
                                let resp = ui.add(
                                    TextEdit::singleline(&mut app.search)
                                        .id(Id::unique("zpx_search"))
                                        .frame(egui::Frame::NONE)
                                        .desired_width(text_w)
                                        .hint_text(
                                            RichText::new(t(lang, "Search"))
                                                .color(pal.text_secondary),
                                        )
                                        .text_color(pal.text)
                                        .font(FontId::proportional(13.0)),
                                );
                                if resp.changed() {
                                    app.rebuild_view();
                                    app.status = Status::Items(app.view.len());
                                }
                                if !app.search.is_empty()
                                    && small_icon_button(ui, &pal, ph::X, t(lang, "Close"))
                                        .clicked()
                                {
                                    app.queue(Action::ClearSearch);
                                }
                            });
                        });
                });
            });
        });
    let _ = ctx;
}

// ---------------------------------------------------------------------------
// Path bar
// ---------------------------------------------------------------------------

fn archive_info(app: &App) -> String {
    if let Location::Archive { path, .. } = &app.location {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        match std::fs::metadata(path) {
            Ok(meta) => format!("{}  ·  {}", name, model::format_size(meta.len(), app.lang)),
            Err(_) => name,
        }
    } else {
        String::new()
    }
}

fn path_bar(app: &mut App, ui: &mut Ui, ctx: &egui::Context) {
    let pal = app.pal;
    let lang = app.lang;
    let frame = Frame::new()
        .fill(pal.panel)
        .inner_margin(Margin::symmetric(12, 0));

    Panel::top("zpx_pathbar")
        .exact_size(44.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let busy = app.busy;
                if icon_button(
                    ui,
                    &pal,
                    ph::ARROW_LEFT,
                    !app.back.is_empty() && !busy,
                    false,
                    t(lang, "Back"),
                )
                .clicked()
                {
                    app.queue(Action::GoBack);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::ARROW_RIGHT,
                    !app.forward.is_empty() && !busy,
                    false,
                    t(lang, "Forward"),
                )
                .clicked()
                {
                    app.queue(Action::GoForward);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::ARROW_UP,
                    !app.location.is_this_pc() && !busy,
                    false,
                    t(lang, "Up"),
                )
                .clicked()
                {
                    app.queue(Action::GoUp);
                }
                if icon_button(ui, &pal, ph::HOUSE, !busy, false, t(lang, "Home")).clicked() {
                    app.queue(Action::Home);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::HARD_DRIVES,
                    !busy && !app.location.is_this_pc(),
                    false,
                    t(lang, "ThisPC"),
                )
                .clicked()
                {
                    app.queue(Action::ThisPc);
                }
                if icon_button(
                    ui,
                    &pal,
                    ph::ARROW_CLOCKWISE,
                    !busy,
                    false,
                    t(lang, "Refresh"),
                )
                .clicked()
                {
                    app.queue(Action::Refresh);
                }
                ui.add_space(6.0);

                let info = archive_info(app);
                let info_w = if info.is_empty() {
                    0.0
                } else {
                    let w = ui
                        .painter()
                        .layout_no_wrap(
                            info.clone(),
                            FontId::proportional(11.5),
                            pal.text_secondary,
                        )
                        .size()
                        .x;
                    w.clamp(0.0, 250.0) + 12.0
                };
                let avail = ui.available_width();
                let path_w = (avail - info_w).max(120.0);
                let editable = app.location.is_fs() && !busy;

                if editable {
                    let editing = app.path_editing;
                    let box_frame = Frame::new()
                        .fill(pal.input_bg)
                        .corner_radius(CornerRadius::same(7))
                        .stroke(Stroke::new(
                            1.0,
                            if editing { pal.accent } else { pal.input_bg },
                        ))
                        .inner_margin(Margin::symmetric(10, 4));
                    let resp = box_frame
                        .show(ui, |ui| {
                            ui.set_width((path_w - 20.0).max(40.0));
                            ui.add(
                                TextEdit::singleline(&mut app.path_text)
                                    .id(Id::unique("zpx_path"))
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY)
                                    .text_color(pal.text)
                                    .font(FontId::proportional(13.0)),
                            )
                        })
                        .inner;
                    if resp.has_focus() {
                        app.path_editing = true;
                    }
                    if resp.lost_focus() {
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        app.path_editing = false;
                        if enter {
                            let text = app.path_text.trim().to_string();
                            if !text.is_empty() {
                                let p = PathBuf::from(&text);
                                if p.is_dir() {
                                    app.queue(Action::NavigateFs(p));
                                } else {
                                    app.modal = Some(super::Modal::Message {
                                        title: t(lang, "ErrorTitle").to_string(),
                                        text: t(lang, "PathNotFound").to_string(),
                                        error: true,
                                    });
                                }
                            }
                        }
                        app.path_text = app.display_path();
                    }
                } else {
                    let (rect, _) = ui.allocate_exact_size(vec2(path_w, 28.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(7), pal.input_bg);
                    let text = app.display_path();
                    let galley = ellipsis(
                        ui.painter(),
                        &text,
                        FontId::proportional(13.0),
                        pal.text,
                        rect.width() - 20.0,
                    );
                    let pos = pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0);
                    ui.painter().galley(pos, galley, pal.text);
                }

                if info_w > 0.0 {
                    let (rect, _) = ui.allocate_exact_size(vec2(info_w, 28.0), Sense::hover());
                    let galley = ellipsis(
                        ui.painter(),
                        &info,
                        FontId::proportional(11.5),
                        pal.text_secondary,
                        rect.width() - 12.0,
                    );
                    let pos = pos2(
                        rect.right() - galley.size().x,
                        rect.center().y - galley.size().y / 2.0,
                    );
                    ui.painter().galley(pos, galley, pal.text_secondary);
                }
            });
        });
    let _ = ctx;
}

// ---------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------

impl App {
    pub(super) fn status_text(&self) -> (String, bool) {
        let lang = self.lang;
        if self.busy {
            let text = match self.busy_verb {
                Some("Creating") => {
                    let detail = self.busy_detail.clone().unwrap_or_default();
                    let mut s = format1(lang, "Creating", &detail);
                    if let Some((done, total)) = self.progress {
                        if total > 0 {
                            let pct =
                                (done.min(total) as f64 * 100.0 / total as f64).round() as u64;
                            s.push_str(&format!(" ({pct}%)"));
                        }
                    }
                    s
                }
                Some("Extracting") => {
                    let detail = self.busy_detail.clone().unwrap_or_default();
                    format1(lang, "Extracting", &detail)
                }
                Some("Testing") => {
                    let detail = self.busy_detail.clone().unwrap_or_default();
                    format1(lang, "Testing", &detail)
                }
                Some("Opening") | None => t(lang, "Opening").to_string(),
                Some(_) => t(lang, "Ready").to_string(),
            };
            return (text, false);
        }
        match &self.status {
            Status::Ready => (t(lang, "Ready").to_string(), false),
            Status::Done => (t(lang, "Done").to_string(), false),
            Status::Opening => (t(lang, "Opening").to_string(), false),
            Status::Items(n) => (format1(lang, "ItemsCount", &n.to_string()), false),
            Status::ExtractDone(n) => (format1(lang, "ExtractDone", &n.to_string()), false),
            Status::CreateDone(name) => (format1(lang, "CreateDone", name), false),
            Status::TestOk(n) => (format1(lang, "TestOk", &n.to_string()), false),
            Status::TestFailed(e) => (format1(lang, "TestFailed", e), true),
            Status::Error(e) => (e.clone(), true),
        }
    }
}

fn status_bar(app: &App, ui: &mut Ui) {
    let pal = app.pal;
    let lang = app.lang;
    let frame = Frame::new()
        .fill(pal.panel)
        .inner_margin(Margin::symmetric(14, 0));
    let out = Panel::bottom("zpx_status")
        .exact_size(28.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (text, is_error) = app.status_text();
                let (dot_rect, _) = ui.allocate_exact_size(vec2(8.0, 28.0), Sense::hover());
                ui.painter().circle_filled(
                    dot_rect.center(),
                    3.0,
                    if is_error { pal.danger } else { pal.accent },
                );
                let color = if is_error {
                    pal.danger
                } else {
                    pal.text_secondary
                };
                ui.add(egui::Label::new(RichText::new(text).size(11.5).color(color)).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let total: u64 = app
                        .view
                        .iter()
                        .filter_map(|&i| app.items_all.get(i))
                        .filter(|it| !it.is_dir && !it.is_drive)
                        .map(|it| it.size)
                        .sum();
                    if total > 0 {
                        ui.label(
                            RichText::new(model::format_size(total, lang))
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                        let (sep, _) = ui.allocate_exact_size(vec2(1.0, 10.0), Sense::hover());
                        ui.painter()
                            .rect_filled(sep, CornerRadius::ZERO, pal.border);
                        ui.add_space(-2.0);
                    }
                    if !app.view.is_empty() {
                        let count = format1(lang, "ItemsCount", &app.view.len().to_string());
                        ui.label(RichText::new(count).size(11.5).color(pal.text_secondary));
                    }
                    if app.busy {
                        if let Some((done, total)) = app.progress {
                            if total > 0 {
                                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .desired_width(120.0)
                                        .desired_height(4.0)
                                        .fill(pal.accent)
                                        .corner_radius(CornerRadius::same(2)),
                                );
                            }
                        }
                    }
                });
            });
        });
    let rect = out.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, pal.border),
    );
}

// ---------------------------------------------------------------------------
// Central file list
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Columns {
    icon_cx: f32,
    name_x: f32,
    name_w: f32,
    size: Option<(f32, f32)>,
    packed: Option<(f32, f32)>,
    kind: Option<(f32, f32)>,
    modified: Option<(f32, f32)>,
}

impl Columns {
    fn new(rect: Rect) -> Self {
        let w = rect.width();
        let left = rect.left();
        let mut right = rect.right() - 22.0;
        let mut modified = None;
        let mut kind = None;
        let mut packed = None;
        let mut size = None;
        if w >= 640.0 {
            modified = Some((right - 138.0, right));
            right -= 138.0;
        }
        if w >= 660.0 {
            kind = Some((right - 86.0, right));
            right -= 86.0;
        }
        if w >= 780.0 {
            packed = Some((right - 86.0, right));
            right -= 86.0;
        }
        if w >= 480.0 {
            size = Some((right - 86.0, right));
            right -= 86.0;
        }
        let icon_cx = left + 12.0 + 17.0;
        let name_x = left + 12.0 + 34.0;
        let name_w = (right - 10.0 - name_x).max(60.0);
        Columns {
            icon_cx,
            name_x,
            name_w,
            size,
            packed,
            kind,
            modified,
        }
    }
}

fn central(app: &mut App, ui: &mut Ui, ctx: &egui::Context, pal: Palette, lang: Lang) {
    let frame = Frame::new()
        .fill(pal.window_bg)
        .inner_margin(Margin::same(0));
    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let full_w = ui.available_width();
        let full_rect = Rect::from_min_size(ui.available_rect_before_wrap().min, vec2(full_w, 0.0));
        let cols = Columns::new(full_rect);

        // Header
        let (hrect, _) = ui.allocate_exact_size(vec2(full_w, HEADER_H), Sense::hover());
        ui.painter()
            .rect_filled(hrect, CornerRadius::ZERO, pal.header);
        ui.painter().hline(
            hrect.x_range(),
            hrect.bottom() - 0.5,
            Stroke::new(1.0, pal.border),
        );
        let cy = hrect.center().y;
        let hfont = FontId::proportional(11.5);
        let fg = pal.text_secondary;
        let painter = ui.painter();
        painter.text(
            pos2(cols.name_x, cy),
            Align2::LEFT_CENTER,
            t(lang, "Name"),
            hfont.clone(),
            fg,
        );
        if let Some((_, x1)) = cols.size {
            painter.text(
                pos2(x1 - 10.0, cy),
                Align2::RIGHT_CENTER,
                t(lang, "Size"),
                hfont.clone(),
                fg,
            );
        }
        if let Some((_, x1)) = cols.packed {
            painter.text(
                pos2(x1 - 10.0, cy),
                Align2::RIGHT_CENTER,
                t(lang, "Packed"),
                hfont.clone(),
                fg,
            );
        }
        if let Some((x0, _)) = cols.kind {
            painter.text(
                pos2(x0, cy),
                Align2::LEFT_CENTER,
                t(lang, "Type"),
                hfont.clone(),
                fg,
            );
        }
        if let Some((x0, _)) = cols.modified {
            painter.text(
                pos2(x0, cy),
                Align2::LEFT_CENTER,
                t(lang, "Modified"),
                hfont.clone(),
                fg,
            );
        }

        // Body
        let area = ui.available_rect_before_wrap();
        if app.view.is_empty() {
            if app.pending_fs.is_some() && app.items_all.is_empty() {
                let r = Rect::from_center_size(area.center(), vec2(32.0, 32.0));
                ui.put(r, Spinner::new().size(26.0).color(pal.accent));
            } else {
                paint_empty_state(ui, &pal, lang, app, area);
            }
            return;
        }

        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let viewport_h = area.height().max(1.0);
        let max_offset = (app.view.len() as f32 * ROW_H - viewport_h).max(0.0);
        let mut scroll = ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("zpx_file_list");
        let mut target_offset: Option<f32> = None;
        if app.scroll_top {
            app.scroll_top = false;
            app.scroll_to_item = None;
            target_offset = Some(0.0);
        } else if let Some(idx) = app.scroll_to_item.take() {
            if let Some(pos) = app.view.iter().position(|&v| v == idx) {
                let cur = app.list_scroll_offset.clamp(0.0, max_offset);
                let top = pos as f32 * ROW_H;
                let bottom = top + ROW_H;
                let mut target = cur;
                if top < cur {
                    target = top;
                } else if bottom > cur + viewport_h {
                    target = bottom - viewport_h;
                }
                target_offset = Some(target.clamp(0.0, max_offset));
            }
        }
        if let Some(offset) = target_offset {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let out = scroll.show_rows(ui, ROW_H, app.view.len(), |ui, range| {
            for row in range {
                let Some(&idx) = app.view.get(row) else {
                    continue;
                };
                let Some(item) = app.items_all.get(idx).cloned() else {
                    continue;
                };
                draw_row(app, ui, ctx, &pal, lang, &cols, idx, &item);
            }
        });
        app.list_scroll_offset = out.state.clamped_offset().y;
    });
}

fn paint_empty_state(ui: &mut Ui, pal: &Palette, lang: Lang, app: &App, area: Rect) {
    let painter = ui.painter();
    let cx = area.center().x;
    let cy = area.center().y - 16.0;
    let icon_box = Rect::from_center_size(pos2(cx, cy - 34.0), vec2(76.0, 76.0));
    painter.rect_filled(icon_box, CornerRadius::same(20), pal.panel);
    painter.text(
        icon_box.center(),
        Align2::CENTER_CENTER,
        ph::FOLDER_OPEN,
        ph_font(32.0),
        pal.accent,
    );
    let (title, hint) = if app.location.is_archive() {
        (t(lang, "EmptyTitle"), t(lang, "EmptyHint"))
    } else {
        (t(lang, "EmptyFolder"), t(lang, "EmptyFolderHint"))
    };
    let max_w = (area.width() - 60.0).max(100.0);
    let title_g = ellipsis(painter, title, FontId::proportional(19.0), pal.text, max_w);
    painter.galley(
        pos2(
            cx - title_g.size().x / 2.0,
            cy + 16.0 - title_g.size().y / 2.0,
        ),
        title_g.clone(),
        pal.text,
    );
    let hint_g = ellipsis(
        painter,
        hint,
        FontId::proportional(13.0),
        pal.text_secondary,
        max_w,
    );
    painter.galley(
        pos2(
            cx - hint_g.size().x / 2.0,
            cy + 42.0 - hint_g.size().y / 2.0,
        ),
        hint_g.clone(),
        pal.text_secondary,
    );
}

fn file_icon(item: &Item, pal: &Palette) -> (&'static str, Color32, Color32) {
    if item.is_drive {
        (ph::HARD_DRIVES, pal.accent, pal.selected)
    } else if item.is_dir {
        (ph::FOLDER, pal.accent, pal.selected)
    } else if archive::looks_like_archive(std::path::Path::new(&item.name)) {
        (ph::FILE_ZIP, pal.accent, pal.panel)
    } else {
        (ph::FILE, pal.text_secondary, pal.panel)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    app: &mut App,
    ui: &mut Ui,
    ctx: &egui::Context,
    pal: &Palette,
    lang: Lang,
    cols: &Columns,
    idx: usize,
    item: &Item,
) {
    let available_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(available_w, ROW_H), Sense::click());
    let in_archive = app.location.is_archive();
    let selected = app.selected.contains(&idx);

    // Background
    let bg_rect = Rect::from_min_size(
        pos2(rect.left() + 8.0, rect.top() + 1.0),
        vec2(rect.width() - 16.0, ROW_H - 2.0),
    );
    let fill = if selected {
        pal.selected
    } else if resp.hovered() {
        pal.hover
    } else {
        Color32::TRANSPARENT
    };
    let mut resp = resp;
    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(bg_rect, CornerRadius::same(6), fill);
    }

    // Icon
    let (icon, icon_color, icon_bg) = file_icon(item, pal);
    let icon_rect = Rect::from_center_size(pos2(cols.icon_cx, rect.center().y), vec2(26.0, 26.0));
    ui.painter()
        .rect_filled(icon_rect, CornerRadius::same(7), icon_bg);
    ui.painter().text(
        icon_rect.center(),
        Align2::CENTER_CENTER,
        icon,
        ph_font(13.5),
        icon_color,
    );

    // Name
    let name_g = ellipsis(
        ui.painter(),
        &item.name,
        FontId::proportional(13.5),
        pal.text,
        cols.name_w,
    );
    let name_pos = pos2(cols.name_x, rect.center().y - name_g.size().y / 2.0);
    ui.painter().galley(name_pos, name_g.clone(), pal.text);

    // Metadata texts
    let size_text = if item.is_drive {
        if item.drive_total > 0 {
            model::format_size(item.drive_total, lang)
        } else {
            "—".to_string()
        }
    } else if item.is_dir {
        "—".to_string()
    } else {
        model::format_size(item.size, lang)
    };
    let packed_text = if in_archive {
        if item.is_dir {
            "—".to_string()
        } else if item.compressed > 0 {
            model::format_size(item.compressed, lang)
        } else {
            "—".to_string()
        }
    } else {
        String::new()
    };
    let type_text = model::type_label(item, lang);
    let modified_text = item
        .modified
        .map(|t| model::format_time(t, lang))
        .unwrap_or_else(|| "—".to_string());
    let small_font = FontId::proportional(12.0);
    let meta_color = pal.text_secondary;

    if let Some((x0, x1)) = cols.size {
        let g = ellipsis(
            ui.painter(),
            &size_text,
            small_font.clone(),
            meta_color,
            x1 - x0 - 6.0,
        );
        let pos = pos2(x1 - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, meta_color);
    }
    if let Some((x0, x1)) = cols.packed {
        let g = ellipsis(
            ui.painter(),
            &packed_text,
            small_font.clone(),
            meta_color,
            x1 - x0 - 6.0,
        );
        let pos = pos2(x1 - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, meta_color);
    }
    if let Some((x0, x1)) = cols.kind {
        let g = ellipsis(
            ui.painter(),
            &type_text,
            small_font.clone(),
            meta_color,
            x1 - x0 - 8.0,
        );
        let pos = pos2(x0, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, meta_color);
    }
    if let Some((x0, x1)) = cols.modified {
        let g = ellipsis(
            ui.painter(),
            &modified_text,
            small_font.clone(),
            meta_color,
            x1 - x0 - 2.0,
        );
        let pos = pos2(x0, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, meta_color);
    }

    // Tooltip
    let tooltip = if item.is_drive && item.drive_total > 0 {
        Some(model::format_used_of(
            item.drive_used,
            item.drive_total,
            lang,
        ))
    } else if name_g.elided || in_archive {
        Some(item.full_name.clone())
    } else {
        None
    };
    if let Some(tip) = tooltip {
        resp = resp.on_hover_text(tip);
    }

    // Selection handling
    if resp.secondary_clicked() && !app.selected.contains(&idx) {
        app.select_only(idx);
    }
    if resp.double_clicked() {
        app.select_only(idx);
        app.queue(Action::OpenItem(idx));
    } else if resp.clicked() {
        let (shift, command) = ctx.input(|i| (i.modifiers.shift, i.modifiers.command));
        if shift {
            app.select_range_to(idx, command);
        } else if command {
            if !app.selected.remove(&idx) {
                app.selected.insert(idx);
            }
            app.anchor = Some(idx);
        } else {
            app.select_only(idx);
        }
    }

    // Context menu
    let is_archive = in_archive;
    let is_this_pc = app.location.is_this_pc();
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        if is_this_pc {
            if menu_row(
                ui,
                pal,
                Some(ph::FOLDER_OPEN),
                t(lang, "Open"),
                true,
                false,
                None,
            ) {
                app.queue(Action::OpenItem(idx));
                ui.close();
            }
            return;
        }
        if is_archive {
            archive_context_menu(app, ui, pal, lang);
        } else {
            fs_context_menu(app, ui, pal, lang);
        }
    });
}

fn fs_context_menu(app: &mut App, ui: &mut Ui, pal: &Palette, lang: Lang) {
    let busy = app.busy;
    let single = app.selected.len() == 1;
    let has_selection = !app.selected.is_empty();
    let has_files = app.selected_has_files();
    let has_clipboard = !app.clipboard.is_empty();
    let first_idx = app.selected.iter().next().copied().unwrap_or(0);

    if menu_row(
        ui,
        pal,
        Some(ph::FOLDER_OPEN),
        t(lang, "Open"),
        !busy && single,
        false,
        None,
    ) {
        app.queue(Action::OpenItem(first_idx));
        ui.close();
    }
    ui.separator();
    ui.menu_button(
        RichText::new(format!("{}  {}", ph::ARCHIVE, t(lang, "Compress"))).size(13.0),
        |ui| {
            ui.set_min_width(190.0);
            let enabled = !busy && has_selection;
            if menu_row(ui, pal, None, "zpX (.zpx)", enabled, false, None) {
                app.queue(Action::CompressSelected(Some(super::CompressFormat::Zpx)));
                ui.close();
            }
            if menu_row(ui, pal, None, "ZIP (.zip)", enabled, false, None) {
                app.queue(Action::CompressSelected(Some(super::CompressFormat::Zip)));
                ui.close();
            }
            ui.separator();
            if menu_row(
                ui,
                pal,
                Some(ph::GEAR),
                t(lang, "CompressionOptions"),
                enabled,
                false,
                None,
            ) {
                app.queue(Action::CompressSelected(None));
                ui.close();
            }
        },
    );
    ui.separator();
    if menu_row(
        ui,
        pal,
        Some(ph::COPY),
        t(lang, "Copy"),
        !busy && has_selection,
        false,
        None,
    ) {
        app.queue(Action::Copy);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::SCISSORS),
        t(lang, "Cut"),
        !busy && has_selection,
        false,
        None,
    ) {
        app.queue(Action::Cut);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::CLIPBOARD),
        t(lang, "Paste"),
        !busy && has_clipboard,
        false,
        None,
    ) {
        app.queue(Action::Paste);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::TRASH),
        t(lang, "Delete"),
        !busy && has_selection,
        true,
        None,
    ) {
        app.queue(Action::RequestDelete);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::PENCIL_SIMPLE),
        t(lang, "Rename"),
        !busy && single,
        false,
        None,
    ) {
        app.queue(Action::RequestRename);
        ui.close();
    }
    ui.separator();
    if menu_row(
        ui,
        pal,
        Some(ph::FOLDER_PLUS),
        t(lang, "NewFolder"),
        !busy,
        false,
        None,
    ) {
        app.queue(Action::RequestNewFolder);
        ui.close();
    }
    ui.separator();
    if menu_row(
        ui,
        pal,
        Some(ph::INFO),
        t(lang, "Properties"),
        !busy && single,
        false,
        None,
    ) {
        app.queue(Action::RequestProperties);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::HASH),
        t(lang, "Hash"),
        !busy && has_files,
        false,
        None,
    ) {
        app.queue(Action::RequestHash);
        ui.close();
    }
}

fn archive_context_menu(app: &mut App, ui: &mut Ui, pal: &Palette, lang: Lang) {
    let busy = app.busy;
    let single = app.selected.len() == 1;
    let first_idx = app.selected.iter().next().copied().unwrap_or(0);

    if menu_row(
        ui,
        pal,
        Some(ph::FOLDER_OPEN),
        t(lang, "Open"),
        !busy && single,
        false,
        None,
    ) {
        app.queue(Action::OpenItem(first_idx));
        ui.close();
    }
    ui.separator();
    if menu_row(
        ui,
        pal,
        Some(ph::DOWNLOAD_SIMPLE),
        t(lang, "ExtractHere"),
        !busy,
        false,
        None,
    ) {
        app.queue(Action::ExtractHere);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::DOWNLOAD_SIMPLE),
        t(lang, "ExtractTo"),
        !busy,
        false,
        None,
    ) {
        app.queue(Action::ExtractPick);
        ui.close();
    }
    if menu_row(
        ui,
        pal,
        Some(ph::CHECK_CIRCLE),
        t(lang, "Test"),
        !busy,
        false,
        None,
    ) {
        app.queue(Action::TestArchive);
        ui.close();
    }
    ui.separator();
    if menu_row(
        ui,
        pal,
        Some(ph::INFO),
        t(lang, "Properties"),
        !busy && single,
        false,
        None,
    ) {
        app.queue(Action::RequestProperties);
        ui.close();
    }
}

// ---------------------------------------------------------------------------
// Overlays / window resize handles
// ---------------------------------------------------------------------------

fn paint_drop_overlay(app: &App, ctx: &egui::Context) {
    let pal = app.pal;
    let lang = app.lang;
    let rect = ctx.content_rect().shrink(14.0);
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("zpx_drop_overlay"));
    let painter = ctx.layer_painter(layer);
    let bg = Color32::from_rgba_unmultiplied(
        pal.window_bg.r(),
        pal.window_bg.g(),
        pal.window_bg.b(),
        235,
    );
    painter.rect_filled(rect, CornerRadius::same(14), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(2.0, pal.accent),
        StrokeKind::Inside,
    );
    let cx = rect.center().x;
    let cy = rect.center().y;
    painter.text(
        pos2(cx, cy - 30.0),
        Align2::CENTER_CENTER,
        ph::DOWNLOAD_SIMPLE,
        ph_font(38.0),
        pal.accent,
    );
    let text = if app.drop_open {
        t(lang, "DropToOpen")
    } else {
        t(lang, "DropToCopy")
    };
    painter.text(
        pos2(cx, cy + 20.0),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(18.0),
        pal.text,
    );
}

fn resize_handles(ui: &mut Ui, ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    use egui::ResizeDirection as D;
    let r = ctx.content_rect();
    let e = 4.0;
    let c = 10.0;
    // Keep the top resize strip clear of the title-bar window controls:
    // traffic lights on the left under macOS, title buttons on the right elsewhere.
    let (top_left, top_right) = if cfg!(target_os = "macos") {
        (r.left() + 92.0, r.right() - c)
    } else {
        (r.left() + c, r.right() - 150.0)
    };
    let bottom_left = r.left() + c;
    let bottom_right = r.right() - c;
    let top = r.top();
    let bottom = r.bottom();
    let left = r.left();
    let right = r.right();

    let edges: [(Rect, D, &str); 8] = [
        (
            Rect::from_min_max(pos2(top_left, top), pos2(top_right, top + e)),
            D::North,
            "zpx_rz_n",
        ),
        (
            Rect::from_min_max(pos2(bottom_left, bottom - e), pos2(bottom_right, bottom)),
            D::South,
            "zpx_rz_s",
        ),
        (
            Rect::from_min_max(pos2(left, top + c), pos2(left + e, bottom - c)),
            D::West,
            "zpx_rz_w",
        ),
        (
            Rect::from_min_max(pos2(right - e, top + c), pos2(right, bottom - c)),
            D::East,
            "zpx_rz_e",
        ),
        (
            Rect::from_min_max(pos2(left, top), pos2(left + c, top + c)),
            D::NorthWest,
            "zpx_rz_nw",
        ),
        (
            Rect::from_min_max(pos2(right - c, top), pos2(right, top + c)),
            D::NorthEast,
            "zpx_rz_ne",
        ),
        (
            Rect::from_min_max(pos2(left, bottom - c), pos2(left + c, bottom)),
            D::SouthWest,
            "zpx_rz_sw",
        ),
        (
            Rect::from_min_max(pos2(right - c, bottom - c), pos2(right, bottom)),
            D::SouthEast,
            "zpx_rz_se",
        ),
    ];
    for (rect, dir, id) in edges {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            continue;
        }
        let resp = ui.interact(rect, Id::unique(id), Sense::drag());
        if resp.hovered() || resp.dragged() {
            let cursor = match dir {
                D::North | D::South => egui::CursorIcon::ResizeVertical,
                D::East | D::West => egui::CursorIcon::ResizeHorizontal,
                D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
                D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            };
            ctx.set_cursor_icon(cursor);
        }
        if resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}
