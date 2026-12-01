use super::theme::{self, Tokens};
use egui::{Color32, CornerRadius, Galley, Rect, Response, Sense, Stroke, Ui, vec2};
use std::sync::Arc;

pub fn caps(
    ui: &Ui,
    text: &str,
    size: f32,
    family: egui::FontFamily,
    spacing: f32,
    color: Color32,
) -> Arc<Galley> {
    let format = egui::TextFormat {
        font_id: egui::FontId::new(size, family),
        color,
        extra_letter_spacing: spacing,
        ..Default::default()
    };
    ui.painter()
        .layout_job(egui::text::LayoutJob::single_section(
            if text.chars().any(|c| c.is_lowercase() || c.is_ascii_digit()) {
                text.to_owned()
            } else {
                let mut chars = text.chars();
                chars
                    .next()
                    .map(|c| c.to_string() + &chars.as_str().to_lowercase())
                    .unwrap_or_default()
            },
            format,
        ))
}

pub fn hud_galley(ui: &Ui, text: &str, color: Color32) -> Arc<Galley> {
    caps(
        ui,
        text,
        theme::HUD_SIZE,
        egui::FontFamily::Proportional,
        theme::HUD_SPACING,
        color,
    )
}

pub fn paint_left(ui: &Ui, rect: Rect, galley: Arc<Galley>, color: Color32) {
    let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter()
        .galley_with_override_text_color(pos, galley, color);
}

pub fn paint_centred(ui: &Ui, rect: Rect, galley: Arc<Galley>, color: Color32) {
    ui.painter().galley_with_override_text_color(
        rect.center() - galley.size() / 2.0,
        galley,
        color,
    );
}

pub fn hud(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = hud_galley(ui, text, color);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    paint_left(ui, rect, galley, color);
    resp
}

pub fn eyebrow(ui: &mut Ui, index: &str, label: &str, dark: bool) {
    let t = Tokens::get(dark);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        hud(ui, index, t.faint);
        hud(ui, " / ", t.faint);
        hud(ui, label, t.muted);
    });
}

pub fn tag(ui: &mut Ui, text: &str, fill: Color32, ink: Color32) -> Response {
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_bold(),
        theme::HUD_SPACING,
        ink,
    );
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(16.0, 8.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    paint_centred(ui, rect, galley, ink);
    resp
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let galley = caps(ui, text, 12.0, egui::FontFamily::Proportional, 0.0, color);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        t.sunken,
        t.hairline(),
        egui::StrokeKind::Inside,
    );
    paint_centred(ui, rect, galley, color);
    resp
}

pub fn rule(ui: &mut Ui, height: f32, dark: bool) {
    let t = Tokens::get(dark);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), t.hairline());
}

pub fn nav_link(ui: &mut Ui, text: &str, height: f32, active: bool, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let galley = hud_galley(ui, text, t.muted);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, height), Sense::click());
    let on = active || resp.hovered();

    if on {
        let span = Rect::from_center_size(rect.center(), galley.size() + vec2(12.0, 6.0));
        ui.painter()
            .rect_filled(span, CornerRadius::same(6), t.invert_bg);
    }
    paint_centred(ui, rect, galley, if on { t.invert_fg } else { t.muted });
    resp
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
}

pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind, width: f32, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let enabled = ui.is_enabled();

    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_bold(),
        theme::BUTTON_SPACING,
        t.ink,
    );
    let final_w = (galley.size().x + 28.0).max(width);
    let (rect, resp) = ui.allocate_exact_size(vec2(final_w, theme::CONTROL_H), Sense::click());
    let hovered = resp.hovered() && enabled;

    let (fill, stroke, text_color) = if !enabled {
        // Disabled state: match the app surface, never the inverted (white) primary fill.
        (t.sunken, t.hairline(), t.faint)
    } else {
        match kind {
            ButtonKind::Primary => (
                t.invert_bg.gamma_multiply(if hovered { 0.85 } else { 1.0 }),
                Stroke::NONE,
                t.invert_fg,
            ),
            ButtonKind::Secondary if hovered => (t.sunken, t.hairline(), t.ink_strong),
            ButtonKind::Secondary => (t.bg, Stroke::new(1.0_f32, t.line_strong), t.ink),
        }
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    paint_centred(ui, rect, galley, text_color);
    resp
}

pub fn icon_button(ui: &mut Ui, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), Sense::click());
    let hovered = resp.hovered();
    let (fill, stroke, dot_color) = if hovered {
        (t.sunken, t.hairline(), t.ink_strong)
    } else {
        (t.bg, Stroke::new(1.0_f32, t.line_strong), t.muted)
    };
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(6),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );

    // Draw 3 crisp dots
    let center = rect.center();
    let dot_r = 1.6;
    p.circle_filled(center + vec2(-5.0, 0.0), dot_r, dot_color);
    p.circle_filled(center, dot_r, dot_color);
    p.circle_filled(center + vec2(5.0, 0.0), dot_r, dot_color);
    resp
}

pub fn theme_toggle_button(ui: &mut Ui, height: f32, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let (rect, resp) = ui.allocate_exact_size(vec2(height, height), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        p.rect_filled(rect, CornerRadius::ZERO, t.invert_bg);
    }
    p.vline(rect.left() + 0.5, rect.y_range(), t.hairline());
    let icon_color = if hovered { t.invert_fg } else { t.muted };
    let (uri, bytes): (&str, &'static [u8]) = if dark {
        (
            "bytes://sun.svg",
            include_bytes!("../../assets/icons/sun.svg"),
        )
    } else {
        (
            "bytes://moon.svg",
            include_bytes!("../../assets/icons/moon.svg"),
        )
    };
    egui::Image::from_bytes(uri, bytes)
        .tint(icon_color)
        .paint_at(ui, Rect::from_center_size(rect.center(), vec2(18.0, 18.0)));

    resp.on_hover_text(if dark {
        "Switch to light mode"
    } else {
        "Switch to dark mode"
    })
}

pub fn refresh_button(ui: &mut Ui, height: f32, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let (rect, resp) = ui.allocate_exact_size(vec2(height, height), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        p.rect_filled(rect, CornerRadius::ZERO, t.invert_bg);
    }
    p.vline(rect.left() + 0.5, rect.y_range(), t.hairline());
    let icon_color = if hovered { t.invert_fg } else { t.muted };
    egui::Image::from_bytes(
        "bytes://refresh-cw.svg",
        include_bytes!("../../assets/icons/refresh-cw.svg").as_slice(),
    )
    .tint(icon_color)
    .paint_at(ui, Rect::from_center_size(rect.center(), vec2(18.0, 18.0)));

    resp.on_hover_text("Audit / Refresh targets")
}

/// Compact EN/RU language toggle button matching the header icon buttons.
pub fn lang_toggle_button(
    ui: &mut Ui,
    height: f32,
    lang: super::i18n::Lang,
    dark: bool,
) -> Response {
    let t = Tokens::get(dark);
    let (slot, resp) = ui.allocate_exact_size(vec2(88.0, height), Sense::click());
    let popup_id = resp.id.with("languages");
    let hovered = resp.hovered();
    let open = ui.memory(|mem| mem.is_popup_open(popup_id));
    let active = hovered || resp.has_focus() || open;
    let expanded = ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("expanded"),
        open,
        0.16,
        egui::emath::easing::quadratic_out,
    );
    let hover = ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("hover"),
        active,
        0.16,
        egui::emath::easing::quadratic_out,
    );
    let press = ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("press"),
        resp.is_pointer_button_down_on(),
        0.12,
        egui::emath::easing::quadratic_out,
    );
    let scale = 1.0 - 0.03 * press;
    let rect = Rect::from_center_size(slot.center(), vec2(80.0, 28.0) * scale);
    let ink = t.ink.lerp_to_gamma(t.ink_strong, hover);
    let stroke = if resp.has_focus() {
        Stroke::new(1.0_f32, t.accent)
    } else {
        Stroke::new(1.0_f32, t.line.lerp_to_gamma(t.line_strong, hover))
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        t.bg.lerp_to_gamma(t.sunken, hover),
        stroke,
        egui::StrokeKind::Inside,
    );

    let icon_rect = Rect::from_center_size(
        rect.center() - vec2(24.0, 0.0) * scale,
        vec2(16.0, 16.0) * scale,
    );
    egui::Image::from_bytes(
        "bytes://globe.svg",
        include_bytes!("../../assets/icons/globe.svg"),
    )
    .tint(t.muted.lerp_to_gamma(t.ink_strong, hover))
    .paint_at(ui, icon_rect);

    let g = ui.painter().layout_no_wrap(
        lang.code().to_owned(),
        egui::FontId::new(12.0 * scale, theme::mono()),
        ink,
    );
    let label_rect = Rect::from_center_size(rect.center(), vec2(16.0, 20.0));
    paint_centred(ui, label_rect, g, ink);
    let c = rect.center() + vec2(24.0, 0.0) * scale;
    let dy = (1.5 - 3.0 * expanded) * scale;
    ui.painter().add(egui::Shape::line(
        vec![
            c + vec2(-3.0 * scale, -dy),
            c + vec2(0.0, dy),
            c + vec2(3.0 * scale, -dy),
        ],
        Stroke::new(1.25_f32, t.muted.lerp_to_gamma(t.ink_strong, hover)),
    ));
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), lang.tooltip())
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(lang.tooltip())
}

pub fn language_menu(ui: &mut Ui, height: f32, lang: &mut super::i18n::Lang, dark: bool) {
    let t = Tokens::get(dark);
    let resp = lang_toggle_button(ui, height, *lang, dark);
    let popup_id = resp.id.with("languages");
    if resp.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(popup_id));
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui.memory_mut(|mem| mem.close_popup());
    }
    let open = ui.memory(|mem| mem.is_popup_open(popup_id));
    let progress = ui.ctx().animate_bool_with_time_and_easing(
        popup_id.with("visibility"),
        open,
        0.18,
        egui::emath::easing::quadratic_out,
    );
    if progress <= 0.0 {
        return;
    }

    let menu = egui::Area::new(popup_id)
        .kind(egui::UiKind::Popup)
        .order(egui::Order::Foreground)
        .fixed_pos(resp.rect.left_bottom() + vec2(4.0, -6.0 * (1.0 - progress)))
        .interactable(open)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.set_opacity(progress);
            if !open {
                ui.disable();
            }
            egui::Frame::new()
                .fill(t.bg)
                .stroke(t.hairline())
                .corner_radius(8)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(200.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for option in super::i18n::Lang::ALL {
                        let selected = *lang == option;
                        let (rect, row) = ui.allocate_exact_size(vec2(200.0, 36.0), Sense::click());
                        let hover = ui.ctx().animate_bool_with_time_and_easing(
                            row.id.with("hover"),
                            row.hovered() || row.has_focus(),
                            0.12,
                            egui::emath::easing::quadratic_out,
                        );
                        let fill = if selected {
                            t.sunken
                        } else {
                            t.bg.lerp_to_gamma(t.sunken, hover)
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                        if row.has_focus() {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(4),
                                Stroke::new(1.0_f32, t.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let c = egui::pos2(rect.left() + 16.0, rect.center().y);
                        if selected {
                            ui.painter().add(egui::Shape::line(
                                vec![
                                    c + vec2(-4.0, 0.0),
                                    c + vec2(-1.0, 3.0),
                                    c + vec2(5.0, -3.0),
                                ],
                                Stroke::new(1.5_f32, t.accent_ink),
                            ));
                        }
                        ui.painter().text(
                            egui::pos2(rect.left() + 36.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            option.name(),
                            egui::FontId::proportional(13.0),
                            t.ink,
                        );
                        ui.painter().text(
                            egui::pos2(rect.right() - 12.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            option.code(),
                            egui::FontId::new(11.0, theme::mono()),
                            t.muted,
                        );
                        row.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                ui.is_enabled(),
                                selected,
                                option.name(),
                            )
                        });
                        if row
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            if !selected {
                                *lang = option;
                                super::i18n::save_lang(option);
                            }
                            ui.memory_mut(|mem| mem.close_popup());
                        }
                    }
                });
        });
    if open && resp.clicked_elsewhere() && menu.response.clicked_elsewhere() {
        ui.memory_mut(|mem| mem.close_popup());
    }
}

pub struct FilterOption<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub count: usize,
}

pub fn filter_cells(
    ui: &mut Ui,
    selected: &mut String,
    options: &[FilterOption<'_>],
    dark: bool,
) -> bool {
    let t = Tokens::get(dark);
    let mut changed = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for opt in options {
            let is_on = *selected == opt.key;
            let count_str = opt.count.to_string();
            let label_g = hud_galley(ui, opt.label, t.ink);
            let count_g = caps(ui, &count_str, 11.0, theme::mono(), 0.0, t.faint);
            let w = label_g.size().x + count_g.size().x + 36.0;

            let (rect, resp) = ui.allocate_exact_size(vec2(w, theme::CONTROL_H), Sense::click());
            let hovered = resp.hovered();

            let (fill, ink, count_ink) = match (is_on, hovered) {
                (true, _) => (t.sunken, t.ink_strong, t.accent_ink),
                (false, true) => (t.sunken, t.ink_strong, t.muted),
                (false, false) => (Color32::TRANSPARENT, t.muted, t.faint),
            };

            ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
            if is_on {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    t.hairline(),
                    egui::StrokeKind::Inside,
                );
            }

            let text_rect = rect.shrink2(vec2(9.0, 0.0));
            paint_left(ui, text_rect, label_g, ink);

            let pos_c = egui::pos2(
                text_rect.right() - count_g.size().x,
                text_rect.center().y - count_g.size().y / 2.0,
            );
            ui.painter()
                .galley_with_override_text_color(pos_c, count_g, count_ink);

            if resp.clicked() && !is_on {
                *selected = opt.key.to_string();
                changed = true;
            }
        }
    });

    changed
}

// ---------------------------------------------------------------------------
// Custom Frameless Window Controls (Title Bar)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowBtnKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub fn window_controls(ui: &mut Ui, height: f32, dark: bool) {
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    // IN RIGHT-TO-LEFT LAYOUT:
    // 1st button added goes to the EXTREME RIGHT -> Close
    if window_btn(ui, WindowBtnKind::Close, height, dark).clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    // 2nd button added goes to the left of Close -> Maximize / Restore
    let max_kind = if maximized {
        WindowBtnKind::Restore
    } else {
        WindowBtnKind::Maximize
    };
    if window_btn(ui, max_kind, height, dark).clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }

    // 3rd button added goes to the left of Maximize -> Minimize
    if window_btn(ui, WindowBtnKind::Minimize, height, dark).clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    // Hairline divider to the left of Minimize
    rule(ui, height, dark);
}

fn window_btn(ui: &mut Ui, kind: WindowBtnKind, height: f32, dark: bool) -> Response {
    let t = Tokens::get(dark);
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, height), Sense::click());
    let hovered = resp.hovered();

    let (fill, stroke_color) = match (kind, hovered) {
        (WindowBtnKind::Close, true) => (Color32::from_rgb(0xc4, 0x2b, 0x1c), Color32::WHITE),
        (_, true) => (t.sunken, t.ink_strong),
        (_, false) => (Color32::TRANSPARENT, t.muted),
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, fill);

    let c = rect.center();
    let stroke = Stroke::new(1.1_f32, stroke_color);
    let s = 4.5;

    match kind {
        WindowBtnKind::Minimize => {
            p.hline(c.x - s..=c.x + s, c.y, stroke);
        }
        WindowBtnKind::Maximize => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(2.0 * s, 2.0 * s)),
                CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowBtnKind::Restore => {
            let front =
                Rect::from_min_size(c + vec2(-s, -s + 2.0), vec2(2.0 * s - 2.0, 2.0 * s - 2.0));
            p.rect_stroke(front, CornerRadius::ZERO, stroke, egui::StrokeKind::Inside);
            p.hline(c.x - s + 2.0..=c.x + s, c.y - s, stroke);
            p.vline(c.x + s, c.y - s..=c.y + s - 2.0, stroke);
        }
        WindowBtnKind::Close => {
            p.line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
            p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], stroke);
        }
    }

    let tip = match kind {
        WindowBtnKind::Minimize => "Minimize",
        WindowBtnKind::Maximize => "Maximize",
        WindowBtnKind::Restore => "Restore",
        WindowBtnKind::Close => "Close",
    };
    resp.on_hover_text(tip)
}

const RESIZE_EDGE: f32 = 5.0;

pub fn handle_title_drag(ui: &mut Ui, rect: Rect) {
    let hit = Rect::from_min_max(
        rect.min + vec2(RESIZE_EDGE, RESIZE_EDGE),
        rect.max - vec2(RESIZE_EDGE, 0.0),
    );
    let resp = ui.interact(hit, ui.id().with("title-bar-drag"), Sense::click_and_drag());
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        let is_max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
    }
}

pub fn window_edges(ctx: &egui::Context, dark: bool) {
    use egui::CursorIcon as C;
    use egui::viewport::ResizeDirection as D;
    let (maximized, fullscreen) = ctx.input(|i| {
        (
            i.viewport().maximized.unwrap_or(false),
            i.viewport().fullscreen.unwrap_or(false),
        )
    });
    if maximized || fullscreen {
        return;
    }
    let t = Tokens::get(dark);
    let r = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("window-border"),
    ))
    .rect_stroke(
        r,
        CornerRadius::ZERO,
        t.hairline(),
        egui::StrokeKind::Inside,
    );
    let Some(p) = ctx
        .input(|i| i.pointer.hover_pos())
        .filter(|p| r.contains(*p))
    else {
        return;
    };
    let near = |d: f32| d < RESIZE_EDGE;
    let corner = |d: f32| d < 3.0 * RESIZE_EDGE;
    let (left, right, top, bottom) = (
        p.x - r.left(),
        r.right() - p.x,
        p.y - r.top(),
        r.bottom() - p.y,
    );
    let hit = if (near(top) && corner(left)) || (near(left) && corner(top)) {
        Some((D::NorthWest, C::ResizeNorthWest))
    } else if (near(top) && corner(right)) || (near(right) && corner(top)) {
        Some((D::NorthEast, C::ResizeNorthEast))
    } else if (near(bottom) && corner(left)) || (near(left) && corner(bottom)) {
        Some((D::SouthWest, C::ResizeSouthWest))
    } else if (near(bottom) && corner(right)) || (near(right) && corner(bottom)) {
        Some((D::SouthEast, C::ResizeSouthEast))
    } else if near(top) {
        Some((D::North, C::ResizeNorth))
    } else if near(bottom) {
        Some((D::South, C::ResizeSouth))
    } else if near(left) {
        Some((D::West, C::ResizeWest))
    } else if near(right) {
        Some((D::East, C::ResizeEast))
    } else {
        None
    };
    if let Some((direction, cursor)) = hit {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}
