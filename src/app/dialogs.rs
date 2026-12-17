//! Modal dialogs: new folder, rename, delete, compress, properties, hashes,
//! password prompt, test result, message, about and settings.

use std::path::Path;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Checkbox, Color32, ComboBox, Context, CornerRadius, FontId,
    Frame, Id, Key, Layout, Margin, RichText, ScrollArea, Sense, Spinner, Stroke, TextEdit, Ui,
};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui_phosphor::regular as ph;

use super::ui::ph_font;
use super::{Action, App, CompressFormat, HashState, Modal, PropertiesState, LEVELS, LEVEL_KEYS};
use crate::hash::Hashes;
use crate::loc::{format1, t, Lang};
use crate::model;
use crate::settings;
use crate::theme::{self, Palette};

enum Flow {
    Keep,
    Close,
}

pub(super) fn render(app: &mut App, ctx: &Context) {
    let Some(mut modal) = app.modal.take() else {
        return;
    };
    let pal = app.pal;
    let lang = app.lang;

    let width = match &modal {
        Modal::NewFolder { .. } | Modal::Rename { .. } | Modal::Password(_) => 420.0,
        Modal::DeleteConfirm { .. } | Modal::TestResult { .. } => 430.0,
        Modal::Message { .. } | Modal::About => 460.0,
        Modal::Compress(_) => 480.0,
        Modal::Settings => 520.0,
        Modal::Properties(_) => 560.0,
        Modal::Hash(_) => 640.0,
    };

    let frame = Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(22))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 130 } else { 46 }),
        });

    let response = egui::Modal::new(Id::unique("zpx_modal"))
        .backdrop_color(Color32::from_black_alpha(if pal.dark { 150 } else { 70 }))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
            match &mut modal {
                Modal::NewFolder { name } => new_folder(app, ui, &pal, lang, name),
                Modal::Rename {
                    old_path,
                    original,
                    name,
                } => rename(app, ui, &pal, lang, old_path, original, name),
                Modal::DeleteConfirm { names, .. } => delete_confirm(app, ui, &pal, lang, names),
                Modal::Compress(c) => compress(app, ui, &pal, lang, c),
                Modal::Properties(p) => properties(app, ui, &pal, lang, p),
                Modal::Hash(h) => hash_dialog(app, ui, &pal, lang, h),
                Modal::Password(p) => password(app, ui, &pal, lang, p),
                Modal::TestResult { ok, message } => test_result(ui, &pal, lang, *ok, message),
                Modal::Message { title, text, error } => {
                    message(ui, &pal, lang, title, text, *error)
                }
                Modal::About => about(ui, &pal, lang),
                Modal::Settings => settings_dialog(app, ui, ctx, &pal, lang),
            }
        });

    let should_close = response.should_close();
    let mut flow = response.inner;
    if should_close {
        flow = Flow::Close;
    }
    if matches!(&modal, Modal::Settings) && matches!(flow, Flow::Close) {
        if !settings::is_valid_hex_color(&app.settings.accent) {
            app.settings.accent = settings::DEFAULT_ACCENT.into();
        }
        app.apply_visuals(ctx);
        app.persist();
    }
    match flow {
        Flow::Keep => app.modal = Some(modal),
        Flow::Close => app.modal = None,
    }
}

// ---------------------------------------------------------------------------
// Shared widgets
// ---------------------------------------------------------------------------

fn wrapped_job(text: &str, font: FontId, color: Color32, max_width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: max_width.max(40.0),
        max_rows: 0,
        break_anywhere: true,
        overflow_character: None,
    };
    job
}

fn paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32, width: f32) {
    let job = wrapped_job(text, FontId::proportional(size), color, width);
    ui.add(egui::Label::new(job).selectable(true));
}

fn mono_paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32, width: f32) {
    let job = wrapped_job(text, FontId::monospace(size), color, width);
    ui.add(egui::Label::new(job).selectable(true));
}

fn one_line(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(size).color(color)).truncate())
        .on_hover_text(text.to_owned());
}

fn header(
    ui: &mut Ui,
    pal: &Palette,
    icon: &str,
    title: &str,
    subtitle: Option<&str>,
    danger: bool,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        let (bg, fg) = if danger {
            (
                Color32::from_rgba_unmultiplied(pal.danger.r(), pal.danger.g(), pal.danger.b(), 36),
                pal.danger,
            )
        } else {
            (pal.selected, pal.accent)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            ph_font(19.0),
            fg,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(RichText::new(title).size(16.5).strong().color(pal.text));
            if let Some(s) = subtitle {
                if !s.is_empty() {
                    one_line(ui, s, 11.5, pal.text_secondary);
                }
            }
        });
    });
    ui.add_space(6.0);
}

fn field_label(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(pal.text_secondary));
}

fn text_field(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    value: &mut String,
    hint: &str,
    password: bool,
    width: f32,
) -> egui::Response {
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = Stroke::new(1.0, if focused { pal.accent } else { pal.border });
    let frame = Frame::new()
        .fill(pal.input_bg)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6));
    frame
        .show(ui, |ui| {
            ui.set_width((width - 22.0).max(40.0));
            ui.add(
                TextEdit::singleline(value)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .password(password)
                    .hint_text(RichText::new(hint).size(13.0).color(pal.text_secondary))
                    .text_color(pal.text)
                    .font(FontId::proportional(13.5)),
            )
        })
        .inner
}

fn request_focus_if_idle(ui: &Ui, resp: &egui::Response) {
    if !resp.has_focus() && ui.memory(|m| m.focused()).is_none() {
        resp.request_focus();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BtnKind {
    Primary,
    Danger,
    Secondary,
}

fn button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    kind: BtnKind,
    enabled: bool,
    icon: Option<&str>,
) -> bool {
    let font = FontId::proportional(13.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let icon_extra = if icon.is_some() { 19.0 } else { 0.0 };
    let w = (text_w + icon_extra + 28.0).max(84.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (bg, fg) = match kind {
        BtnKind::Primary => {
            let bg = if !enabled {
                pal.accent.gamma_multiply(0.45)
            } else if pressed {
                pal.accent_pressed
            } else if hovered {
                pal.accent_hover
            } else {
                pal.accent
            };
            (
                bg,
                Color32::from_white_alpha(if enabled { 255 } else { 170 }),
            )
        }
        BtnKind::Danger => {
            let bg = if !enabled {
                pal.danger.gamma_multiply(0.45)
            } else if pressed {
                theme::darken(pal.danger, 0.16)
            } else if hovered {
                theme::lighten(pal.danger, 0.1)
            } else {
                pal.danger
            };
            (
                bg,
                Color32::from_white_alpha(if enabled { 255 } else { 170 }),
            )
        }
        BtnKind::Secondary => {
            let bg = if !enabled {
                pal.surface
            } else if pressed {
                pal.pressed
            } else if hovered {
                pal.hover
            } else {
                pal.surface
            };
            let fg = if enabled {
                pal.text
            } else {
                pal.text_secondary.gamma_multiply(0.5)
            };
            (bg, fg)
        }
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), bg);
    if kind == BtnKind::Secondary {
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
    }
    let mut x = rect.center().x - (text_w + icon_extra) / 2.0;
    if let Some(icon) = icon {
        painter.text(
            pos2(x + 7.0, rect.center().y),
            Align2::CENTER_CENTER,
            icon,
            ph_font(13.5),
            fg,
        );
        x += icon_extra;
    }
    painter.text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    enabled && resp.clicked()
}

/// Pill-style toggle used for segmented choices (format, theme, tabs, language).
fn choice_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    icon: Option<&str>,
    selected: bool,
    width: f32,
    height: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let bg = if selected {
        pal.selected
    } else if pressed {
        pal.pressed
    } else if hovered {
        pal.hover
    } else {
        pal.input_bg
    };
    let stroke = Stroke::new(
        if selected { 1.5 } else { 1.0 },
        if selected { pal.accent } else { pal.border },
    );
    let fg = if selected { pal.accent } else { pal.text };
    let font = FontId::proportional(13.0);
    let icon_extra = if icon.is_some() { 19.0 } else { 0.0 };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        stroke,
        egui::StrokeKind::Inside,
    );

    let mut job = LayoutJob::single_section(
        label.to_owned(),
        TextFormat {
            font_id: font,
            color: fg,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: (width - icon_extra - 18.0).max(20.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let total = (galley.size().x + icon_extra).min(width - 10.0);
    let mut x = rect.center().x - total / 2.0;
    if let Some(icon) = icon {
        painter.text(
            pos2(x + 7.0, rect.center().y),
            Align2::CENTER_CENTER,
            icon,
            ph_font(13.5),
            fg,
        );
        x += icon_extra;
    }
    let pos = pos2(x, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, fg);
    resp.clicked()
}

fn dialog_buttons(
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    confirm_label: &str,
    confirm_icon: &str,
    confirm_kind: BtnKind,
    enabled: bool,
) -> (bool, bool) {
    let mut confirm = false;
    let mut cancel = false;
    ui.add_space(6.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        confirm = button(
            ui,
            pal,
            confirm_label,
            confirm_kind,
            enabled,
            Some(confirm_icon),
        );
        ui.add_space(2.0);
        cancel = button(ui, pal, t(lang, "Cancel"), BtnKind::Secondary, true, None);
    });
    (confirm, cancel)
}

fn close_button_row(ui: &mut Ui, pal: &Palette, lang: Lang) -> bool {
    let mut close = false;
    ui.add_space(6.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if button(ui, pal, t(lang, "Close"), BtnKind::Primary, true, None) {
            close = true;
        }
    });
    close
}

// ---------------------------------------------------------------------------
// New folder / Rename
// ---------------------------------------------------------------------------

fn new_folder(app: &mut App, ui: &mut Ui, pal: &Palette, lang: Lang, name: &mut String) -> Flow {
    header(ui, pal, ph::FOLDER_PLUS, t(lang, "NewFolder"), None, false);
    let dir = app.fs_dir();
    field_label(ui, pal, t(lang, "Name"));
    let resp = text_field(
        ui,
        pal,
        Id::unique("zpx_newfolder_input"),
        name,
        t(lang, "NewFolderName"),
        false,
        420.0,
    );
    request_focus_if_idle(ui, &resp);
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let trimmed = name.trim().to_string();
    let error = match &dir {
        Some(d) => app.name_error(&trimmed, d, None, None),
        None => None,
    };
    if let Some(err) = &error {
        paragraph(ui, err, 12.0, pal.danger, 400.0);
    } else {
        ui.add_space(4.0);
    }
    let valid = error.is_none() && !trimmed.is_empty();
    let (confirm, cancel) = dialog_buttons(
        ui,
        pal,
        lang,
        t(lang, "OK"),
        ph::CHECK,
        BtnKind::Primary,
        valid,
    );
    if (confirm || (enter && valid)) && valid {
        app.queue(Action::ConfirmNewFolder);
    }
    if cancel {
        return Flow::Close;
    }
    Flow::Keep
}

fn rename(
    app: &mut App,
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    old_path: &Path,
    original: &str,
    name: &mut String,
) -> Flow {
    header(
        ui,
        pal,
        ph::PENCIL_SIMPLE,
        t(lang, "Rename"),
        Some(original),
        false,
    );
    let parent = old_path.parent().map(|p| p.to_path_buf());
    field_label(ui, pal, t(lang, "Name"));
    let resp = text_field(
        ui,
        pal,
        Id::unique("zpx_rename_input"),
        name,
        original,
        false,
        420.0,
    );
    request_focus_if_idle(ui, &resp);
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let trimmed = name.trim().to_string();
    let unchanged = trimmed == original;
    let error = if unchanged {
        None
    } else {
        match &parent {
            Some(p) => app.name_error(&trimmed, p, Some(original), Some(old_path)),
            None => None,
        }
    };
    if let Some(err) = &error {
        paragraph(ui, err, 12.0, pal.danger, 400.0);
    } else {
        ui.add_space(4.0);
    }
    let valid = error.is_none() && !trimmed.is_empty() && !unchanged;
    let (confirm, cancel) = dialog_buttons(
        ui,
        pal,
        lang,
        t(lang, "OK"),
        ph::CHECK,
        BtnKind::Primary,
        valid,
    );
    if confirm || (enter && valid) {
        app.queue(Action::ConfirmRename);
    }
    if cancel {
        return Flow::Close;
    }
    Flow::Keep
}

// ---------------------------------------------------------------------------
// Delete confirmation
// ---------------------------------------------------------------------------

fn delete_confirm(app: &mut App, ui: &mut Ui, pal: &Palette, lang: Lang, names: &[String]) -> Flow {
    let count = names.len();
    header(ui, pal, ph::WARNING, t(lang, "Delete"), None, true);
    paragraph(
        ui,
        &format1(lang, "DeleteConfirm", &count.to_string()),
        14.0,
        pal.text,
        386.0,
    );
    let max_h = (names.len() as f32 * 26.0).clamp(30.0, 168.0);
    Frame::new()
        .fill(pal.input_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("zpx_delete_list")
                .max_height(max_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for name in names {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(ph::FILE)
                                    .font(ph_font(12.0))
                                    .color(pal.text_secondary),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(name).size(12.5).color(pal.text))
                                    .truncate(),
                            )
                            .on_hover_text(name.clone());
                        });
                    }
                });
        });
    let (confirm, cancel) = dialog_buttons(
        ui,
        pal,
        lang,
        t(lang, "Delete"),
        ph::TRASH,
        BtnKind::Danger,
        true,
    );
    if confirm {
        app.queue(Action::ConfirmDelete);
    }
    if cancel {
        return Flow::Close;
    }
    Flow::Keep
}

// ---------------------------------------------------------------------------
// Compression options
// ---------------------------------------------------------------------------

fn compress(
    app: &mut App,
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    c: &mut super::CompressState,
) -> Flow {
    let first_name = c
        .sources
        .first()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let subtitle = if c.sources.len() <= 1 {
        c.sources
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    } else {
        format!(
            "{} · {}",
            first_name,
            format1(lang, "ItemsCount", &c.sources.len().to_string())
        )
    };
    header(
        ui,
        pal,
        ph::ARCHIVE,
        t(lang, "Compress"),
        Some(&subtitle),
        false,
    );
    let w = ui.available_width();

    field_label(ui, pal, t(lang, "Format"));
    let half = (w - 6.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if choice_button(
            ui,
            pal,
            "zpX (.zpx)",
            Some(ph::ARCHIVE),
            c.format == CompressFormat::Zpx,
            half,
            34.0,
        ) {
            c.format = CompressFormat::Zpx;
        }
        if choice_button(
            ui,
            pal,
            "ZIP (.zip)",
            Some(ph::FILE_ZIP),
            c.format == CompressFormat::Zip,
            half,
            34.0,
        ) {
            c.format = CompressFormat::Zip;
        }
    });

    ui.add_space(2.0);
    field_label(ui, pal, t(lang, "SaveTitle"));
    let output_name = format!("{}{}", c.suggested, c.format.ext());
    let out_icon = if c.format == CompressFormat::Zip {
        ph::FILE_ZIP
    } else {
        ph::ARCHIVE
    };
    Frame::new()
        .fill(pal.input_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width((w - 22.0).max(40.0));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(out_icon)
                        .font(ph_font(13.5))
                        .color(pal.accent),
                );
                one_line(ui, &output_name, 13.0, pal.text);
            });
        });

    ui.add_space(2.0);
    field_label(ui, pal, t(lang, "CompressionLevel"));
    ComboBox::from_id_salt("zpx_level")
        .width(w - 4.0)
        .selected_text(
            RichText::new(t(lang, LEVEL_KEYS[c.level_idx.min(LEVEL_KEYS.len() - 1)]))
                .color(pal.text),
        )
        .show_ui(ui, |ui| {
            for (i, key) in LEVEL_KEYS.iter().enumerate() {
                ui.selectable_value(
                    &mut c.level_idx,
                    i,
                    RichText::new(format!("{}  ({})", t(lang, key), LEVELS[i])).color(pal.text),
                );
            }
        });

    ui.add_space(2.0);
    field_label(ui, pal, t(lang, "PasswordAES"));
    let pw_resp = text_field(
        ui,
        pal,
        Id::unique("zpx_compress_pw"),
        &mut c.password,
        t(lang, "Password"),
        true,
        w,
    );
    let pw_enter = pw_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    field_label(ui, pal, t(lang, "PasswordConfirm"));
    let cf_resp = text_field(
        ui,
        pal,
        Id::unique("zpx_compress_confirm"),
        &mut c.confirm,
        t(lang, "PasswordConfirm"),
        true,
        w,
    );
    let cf_enter = cf_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

    let mismatch =
        c.password != c.confirm && (!c.confirm.is_empty() || c.error == Some("PasswordMismatch"));
    if mismatch {
        paragraph(ui, t(lang, "PasswordMismatch"), 12.0, pal.danger, w);
    }

    ui.add_space(2.0);
    ui.add_enabled(
        false,
        Checkbox::new(
            &mut c.encrypt_names,
            RichText::new(t(lang, "EncryptNames")).color(pal.text_secondary),
        ),
    );
    paragraph(ui, t(lang, "EncryptNamesNote"), 11.0, pal.text_secondary, w);

    let valid = !mismatch;
    let (confirm, cancel) = dialog_buttons(
        ui,
        pal,
        lang,
        t(lang, "Compress"),
        ph::ARCHIVE,
        BtnKind::Primary,
        valid,
    );
    if (confirm || ((pw_enter || cf_enter) && valid)) && valid {
        app.queue(Action::ConfirmCompress);
    }
    if cancel {
        return Flow::Close;
    }
    Flow::Keep
}

// ---------------------------------------------------------------------------
// Properties
// ---------------------------------------------------------------------------

fn properties(
    app: &mut App,
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    p: &mut PropertiesState,
) -> Flow {
    let icon = if p.item.is_dir {
        ph::FOLDER
    } else if p.item.is_drive {
        ph::HARD_DRIVES
    } else {
        ph::INFO
    };
    header(
        ui,
        pal,
        icon,
        t(lang, "Properties"),
        Some(&p.item.name),
        false,
    );

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if choice_button(
            ui,
            pal,
            t(lang, "General"),
            Some(ph::INFO),
            p.tab == 0,
            132.0,
            32.0,
        ) {
            p.tab = 0;
        }
        if choice_button(
            ui,
            pal,
            t(lang, "Hashes"),
            Some(ph::HASH),
            p.tab == 1,
            132.0,
            32.0,
        ) {
            p.tab = 1;
        }
    });
    ui.add_space(6.0);
    let w = ui.available_width();

    if p.tab == 0 {
        let size = if p.item.is_drive {
            if p.item.drive_total > 0 {
                model::format_used_of(p.item.drive_used, p.item.drive_total, lang)
            } else {
                "—".to_string()
            }
        } else if p.item.is_dir {
            "—".to_string()
        } else {
            model::format_size(p.item.size, lang)
        };
        let kind = model::type_label(&p.item, lang);
        let modified = p
            .item
            .modified
            .map(|t| model::format_time(t, lang))
            .unwrap_or_else(|| "—".to_string());
        let packed = if p.is_archive && !p.item.is_dir {
            Some(model::format_size(p.item.compressed, lang))
        } else {
            None
        };
        let created = p.created.clone();
        let attributes = p.attributes.clone();
        let location = p.location.clone();

        let rows: Vec<(&str, &str, bool)> = vec![
            (t(lang, "Name"), p.item.name.as_str(), false),
            (t(lang, "Type"), kind.as_str(), false),
            (t(lang, "Location"), location.as_str(), false),
            (t(lang, "Size"), size.as_str(), false),
        ];
        let mut all_rows = rows;
        if let Some(packed) = packed.as_deref() {
            all_rows.push((t(lang, "Packed"), packed, false));
        }
        all_rows.push((t(lang, "Modified"), modified.as_str(), false));
        all_rows.push((t(lang, "Created"), created.as_str(), false));
        all_rows.push((t(lang, "Attributes"), attributes.as_str(), false));

        let hash_values: Vec<(&str, &str)> = match &p.hashes {
            Some(Ok(h)) => vec![
                ("MD5", h.md5.as_str()),
                ("SHA-1", h.sha1.as_str()),
                ("SHA-256", h.sha256.as_str()),
                ("SHA-512", h.sha512.as_str()),
            ],
            _ => Vec::new(),
        };

        egui::Grid::new("zpx_props_grid")
            .num_columns(2)
            .spacing(vec2(14.0, 9.0))
            .show(ui, |ui| {
                let label_w = 118.0;
                let value_w = (w - label_w - 20.0).max(120.0);
                for (label, value, mono) in all_rows
                    .iter()
                    .map(|(l, v, m)| (*l, *v, *m))
                    .chain(hash_values.iter().map(|(l, v)| (*l, *v, true)))
                {
                    ui.allocate_ui_with_layout(
                        vec2(label_w, 18.0),
                        Layout::left_to_right(Align::TOP),
                        |ui| {
                            ui.label(RichText::new(label).size(12.5).color(pal.text_secondary));
                        },
                    );
                    if mono {
                        mono_paragraph(ui, value, 11.5, pal.text, value_w);
                    } else if value.chars().count() > 48 {
                        paragraph(ui, value, 13.0, pal.text, value_w);
                    } else {
                        ui.add(
                            egui::Label::new(RichText::new(value).size(13.0).color(pal.text))
                                .selectable(true),
                        );
                    }
                    ui.end_row();
                }
            });
    } else {
        let can_hash = !p.is_archive && !p.item.is_dir && p.full_path.is_some();
        let mut pressed = false;
        ui.horizontal(|ui| {
            if button(
                ui,
                pal,
                t(lang, "ComputeHashes"),
                BtnKind::Primary,
                can_hash && !p.hashing,
                Some(ph::HASH),
            ) {
                pressed = true;
            }
            if p.hashing {
                ui.add_space(4.0);
                ui.add(Spinner::new().size(15.0).color(pal.accent));
                ui.label(
                    RichText::new(t(lang, "Computing"))
                        .size(12.5)
                        .color(pal.text_secondary),
                );
            }
        });
        if pressed {
            app.queue(Action::ComputeHashes);
        }
        ui.add_space(4.0);
        match &p.hashes {
            Some(Ok(h)) => hashes_view(ui, pal, h, w),
            Some(Err(e)) => paragraph(ui, e, 12.5, pal.danger, w),
            None => {}
        }
    }

    if close_button_row(ui, pal, lang) {
        Flow::Close
    } else {
        Flow::Keep
    }
}

fn hashes_view(ui: &mut Ui, pal: &Palette, h: &Hashes, width: f32) {
    let rows = [
        ("MD5", h.md5.as_str()),
        ("SHA-1", h.sha1.as_str()),
        ("SHA-256", h.sha256.as_str()),
        ("SHA-512", h.sha512.as_str()),
    ];
    for (label, value) in rows {
        Frame::new()
            .fill(pal.input_bg)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_width((width - 22.0).max(60.0));
                ui.label(
                    RichText::new(label)
                        .size(11.0)
                        .strong()
                        .color(pal.text_secondary),
                );
                mono_paragraph(ui, value, 11.5, pal.text, (width - 26.0).max(60.0));
            });
    }
}

// ---------------------------------------------------------------------------
// Hash window
// ---------------------------------------------------------------------------

fn hash_dialog(app: &mut App, ui: &mut Ui, pal: &Palette, lang: Lang, h: &mut HashState) -> Flow {
    let count = h.rows.len();
    let subtitle = format1(lang, "ItemsCount", &count.to_string());
    header(ui, pal, ph::HASH, t(lang, "Hash"), Some(&subtitle), false);
    let w = ui.available_width();

    ScrollArea::vertical()
        .id_salt("zpx_hash_list")
        .max_height(360.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for row in h.rows.iter() {
                Frame::new()
                    .fill(pal.panel)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width((w - 22.0).max(60.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(ph::FILE)
                                    .font(ph_font(13.0))
                                    .color(pal.text_secondary),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&row.name).size(13.0).strong().color(pal.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(row.path.display().to_string());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Ok(meta) = std::fs::metadata(&row.path) {
                                    if meta.is_file() {
                                        ui.label(
                                            RichText::new(model::format_size(meta.len(), lang))
                                                .size(11.5)
                                                .color(pal.text_secondary),
                                        );
                                    }
                                }
                            });
                        });
                        match &row.result {
                            Some(Ok(hash)) => {
                                mono_paragraph(ui, hash, 11.5, pal.text, (w - 26.0).max(60.0));
                            }
                            Some(Err(e)) => {
                                ui.label(
                                    RichText::new(format!("error: {e}"))
                                        .size(12.0)
                                        .color(pal.danger),
                                );
                            }
                            None => {
                                ui.horizontal(|ui| {
                                    ui.add(Spinner::new().size(13.0).color(pal.accent));
                                    ui.label(
                                        RichText::new(t(lang, "Computing"))
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                    );
                                });
                            }
                        }
                    });
            }
        });

    let any_done = h.rows.iter().any(|r| matches!(r.result, Some(Ok(_))));
    let mut copy = false;
    let mut close = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if h.copied {
            ui.label(
                RichText::new(format!("{}  {}", ph::CHECK, t(lang, "Copied")))
                    .size(12.5)
                    .color(pal.accent),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, pal, t(lang, "Close"), BtnKind::Primary, true, None) {
                close = true;
            }
            ui.add_space(2.0);
            if button(
                ui,
                pal,
                t(lang, "CopyAll"),
                BtnKind::Secondary,
                any_done,
                Some(ph::COPY),
            ) {
                copy = true;
            }
        });
    });
    if copy {
        app.queue(Action::CopyHashes);
    }
    if close {
        return Flow::Close;
    }
    Flow::Keep
}

// ---------------------------------------------------------------------------
// Password prompt
// ---------------------------------------------------------------------------

fn password(
    app: &mut App,
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    p: &mut super::PasswordState,
) -> Flow {
    let name = p
        .archive
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.archive.display().to_string());
    header(ui, pal, ph::LOCK, t(lang, "Password"), Some(&name), false);
    paragraph(
        ui,
        if p.error {
            t(lang, "WrongPassword")
        } else {
            t(lang, "PasswordRequired")
        },
        13.0,
        if p.error { pal.danger } else { pal.text },
        376.0,
    );
    ui.add_space(2.0);
    field_label(ui, pal, t(lang, "Password"));
    let resp = text_field(
        ui,
        pal,
        Id::unique("zpx_password_input"),
        &mut p.input,
        t(lang, "Password"),
        true,
        420.0,
    );
    request_focus_if_idle(ui, &resp);
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let (confirm, cancel) = dialog_buttons(
        ui,
        pal,
        lang,
        t(lang, "OK"),
        ph::LOCK_OPEN,
        BtnKind::Primary,
        true,
    );
    if confirm || enter {
        app.queue(Action::ConfirmPassword);
    }
    if cancel {
        return Flow::Close;
    }
    Flow::Keep
}

// ---------------------------------------------------------------------------
// Simple result / message dialogs
// ---------------------------------------------------------------------------

fn test_result(ui: &mut Ui, pal: &Palette, lang: Lang, ok: bool, message: &str) -> Flow {
    header(
        ui,
        pal,
        if ok { ph::CHECK_CIRCLE } else { ph::X_CIRCLE },
        t(lang, "Test"),
        None,
        !ok,
    );
    paragraph(ui, message, 13.5, pal.text, 386.0);
    close_button_row(ui, pal, lang).into()
}

fn message(ui: &mut Ui, pal: &Palette, lang: Lang, title: &str, text: &str, error: bool) -> Flow {
    header(
        ui,
        pal,
        if error { ph::WARNING } else { ph::INFO },
        title,
        None,
        error,
    );
    paragraph(ui, text, 13.5, pal.text, 416.0);
    close_button_row(ui, pal, lang).into()
}

impl From<bool> for Flow {
    fn from(close: bool) -> Self {
        if close {
            Flow::Close
        } else {
            Flow::Keep
        }
    }
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

fn about(ui: &mut Ui, pal: &Palette, lang: Lang) -> Flow {
    let w = ui.available_width();
    ui.vertical_centered(|ui| {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(18), pal.accent);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "zpX",
            FontId::proportional(25.0),
            Color32::WHITE,
        );
        ui.add_space(6.0);
        ui.label(RichText::new("zpX").size(22.0).strong().color(pal.text));
        ui.label(
            RichText::new(format!(
                "{} {}",
                t(lang, "Version"),
                env!("CARGO_PKG_VERSION")
            ))
            .size(12.5)
            .color(pal.accent),
        );
        ui.add_space(6.0);
        paragraph(ui, t(lang, "AboutText"), 13.0, pal.text_secondary, w - 30.0);
    });

    ui.add_space(10.0);
    Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width((w - 30.0).max(100.0));
            egui::Grid::new("zpx_about_grid")
                .num_columns(2)
                .spacing(vec2(14.0, 8.0))
                .show(ui, |ui| {
                    let label_w = 92.0;
                    let row_label = |ui: &mut Ui, text: &str| {
                        ui.allocate_ui_with_layout(
                            vec2(label_w, 18.0),
                            Layout::left_to_right(Align::TOP),
                            |ui| {
                                ui.label(RichText::new(text).size(12.5).color(pal.text_secondary));
                            },
                        );
                    };
                    row_label(ui, t(lang, "Version"));
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .size(13.0)
                            .color(pal.text),
                    );
                    ui.end_row();

                    row_label(ui, t(lang, "Publisher"));
                    ui.label(RichText::new("Cengiz Kemeç").size(13.0).color(pal.text));
                    ui.end_row();

                    row_label(ui, t(lang, "Website"));
                    ui.hyperlink_to(
                        RichText::new("https://cengizkemec.com.tr/")
                            .size(13.0)
                            .color(pal.accent),
                        "https://cengizkemec.com.tr/",
                    );
                    ui.end_row();

                    row_label(ui, t(lang, "Repository"));
                    ui.hyperlink_to(
                        RichText::new("https://github.com/cengizkemec/zpX")
                            .size(13.0)
                            .color(pal.accent),
                        "https://github.com/cengizkemec/zpX",
                    );
                    ui.end_row();
                });
        });
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        paragraph(ui, t(lang, "BuiltWith"), 11.5, pal.text_secondary, w - 20.0);
    });
    if close_button_row(ui, pal, lang) {
        Flow::Close
    } else {
        Flow::Keep
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn section_title(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .size(11.5)
            .strong()
            .color(pal.text_secondary),
    );
    ui.add_space(1.0);
}

const ACCENT_PRESETS: [&str; 8] = [
    "#3390EC", "#8774E1", "#4CAF50", "#FF9800", "#E91E63", "#E53935", "#009688", "#3F51B5",
];

fn settings_dialog(app: &mut App, ui: &mut Ui, ctx: &Context, pal: &Palette, lang: Lang) -> Flow {
    header(ui, pal, ph::GEAR, t(lang, "Settings"), None, false);
    let w = ui.available_width();

    ScrollArea::vertical()
        .id_salt("zpx_settings_scroll")
        .max_height(430.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // --- Appearance ---
            section_title(ui, pal, t(lang, "Appearance"));
            let dark = app.settings.is_dark();
            let half = (w - 6.0) / 2.0;
            let mut new_theme: Option<&'static str> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if choice_button(ui, pal, t(lang, "Dark"), Some(ph::MOON), dark, half, 34.0)
                    && !dark
                {
                    new_theme = Some("Dark");
                }
                if choice_button(ui, pal, t(lang, "Light"), Some(ph::SUN), !dark, half, 34.0)
                    && dark
                {
                    new_theme = Some("Light");
                }
            });
            if let Some(theme_name) = new_theme {
                app.settings.theme = theme_name.into();
                app.apply_visuals(ctx);
                app.persist();
                ctx.request_repaint();
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new(t(lang, "AccentColor"))
                    .size(12.0)
                    .color(pal.text_secondary),
            );
            let current_accent = app.settings.accent.clone();
            let mut accent_changed = false;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                let swatch = settings::parse_hex_color(&current_accent)
                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                    .unwrap_or(pal.text_secondary);
                ui.painter().circle_filled(rect.center(), 9.0, swatch);
                ui.painter()
                    .circle_stroke(rect.center(), 9.5, Stroke::new(1.0, pal.border));
                ui.spacing_mut().item_spacing.x = 8.0;
                let resp = text_field(
                    ui,
                    pal,
                    Id::unique("zpx_accent_input"),
                    &mut app.settings.accent,
                    "#3390EC",
                    false,
                    128.0,
                );
                if resp.changed() {
                    accent_changed = true;
                }
                let valid = settings::is_valid_hex_color(&app.settings.accent);
                ui.label(RichText::new("#RGB / #RRGGBB").size(11.5).color(if valid {
                    pal.text_secondary
                } else {
                    pal.danger
                }));
            });
            let mut picked: Option<&'static str> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for preset in ACCENT_PRESETS {
                    let [r, g, b] = settings::parse_hex_color(preset).unwrap_or([0x33, 0x90, 0xEC]);
                    let col = Color32::from_rgb(r, g, b);
                    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    let selected = current_accent.eq_ignore_ascii_case(preset);
                    let radius = if resp.hovered() { 10.0 } else { 9.0 };
                    ui.painter().circle_filled(rect.center(), radius, col);
                    if selected {
                        ui.painter()
                            .circle_stroke(rect.center(), 11.0, Stroke::new(1.5, pal.text));
                    }
                    if resp.clicked() {
                        picked = Some(preset);
                    }
                    resp.on_hover_text(preset);
                }
            });
            if let Some(p) = picked {
                app.settings.accent = p.into();
                accent_changed = true;
            }
            if accent_changed {
                if settings::is_valid_hex_color(&app.settings.accent) {
                    app.apply_visuals(ctx);
                    app.persist();
                }
                ctx.request_repaint();
            }

            // --- Language ---
            section_title(ui, pal, t(lang, "Language"));
            let mut switch: Option<Lang> = None;
            let col_w = (w - 6.0) / 2.0;
            for pair in Lang::ALL.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for &l in pair {
                        let selected = l == app.lang;
                        let label = format!("{}  ·  {}", l.native_name(), l.code().to_uppercase());
                        if choice_button(ui, pal, &label, None, selected, col_w, 30.0) && !selected
                        {
                            switch = Some(l);
                        }
                    }
                });
            }
            if let Some(l) = switch {
                app.set_language(l);
                ctx.request_repaint();
            }

            // --- Files ---
            section_title(ui, pal, t(lang, "General"));
            if ui
                .add(Checkbox::new(
                    &mut app.settings.show_hidden_files,
                    RichText::new(t(lang, "ShowHiddenFiles")).color(pal.text),
                ))
                .changed()
            {
                app.persist();
                if app.is_fs() && !app.busy {
                    app.refresh_current();
                }
            }

            // --- Shell integration (Windows only) ---
            if cfg!(windows) {
                section_title(ui, pal, t(lang, "ShellIntegration"));
                let mut shell_changed = false;
                if ui
                    .add(Checkbox::new(
                        &mut app.settings.shell_integration,
                        RichText::new(t(lang, "ShellIntegration")).color(pal.text),
                    ))
                    .changed()
                {
                    shell_changed = true;
                }
                paragraph(
                    ui,
                    t(lang, "ShellIntegrationNote"),
                    11.0,
                    pal.text_secondary,
                    w,
                );
                if shell_changed {
                    app.persist();
                    app.sync_shell_integration();
                }
            }
        });

    if close_button_row(ui, pal, lang) {
        Flow::Close
    } else {
        Flow::Keep
    }
}
