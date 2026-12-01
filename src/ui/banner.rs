use super::i18n::{Lang, tr};
use super::theme::{self, Tokens};
use super::widgets;
use egui::{Align, CornerRadius, Layout, RichText, Ui};

pub struct AuditMetrics {
    pub reclaimable_formatted: String,
    pub scanned_count: usize,
    pub locked_count: usize,
    pub duration_secs: f64,
    pub is_busy: bool,
    pub status_text: String,
}

impl Default for AuditMetrics {
    fn default() -> Self {
        Self {
            reclaimable_formatted: "3.69 GB".to_string(),
            scanned_count: 13300,
            locked_count: 375,
            duration_secs: 0.96,
            is_busy: false,
            status_text: "AUDIT COMPLETE".to_string(),
        }
    }
}

pub fn render_banner(
    ui: &mut Ui,
    metrics: &AuditMetrics,
    secure_wipe: &mut bool,
    dark_mode: bool,
    lang: Lang,
) {
    let t = Tokens::get(dark_mode);
    let full_w = ui.available_width() - 32.0;

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(16.0);

        let banner_frame = egui::Frame::new()
            .fill(if dark_mode {
                egui::Color32::from_rgb(0x10, 0x10, 0x12)
            } else {
                t.sunken
            })
            .stroke(t.hairline())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(16));

        banner_frame.show(ui, |ui| {
            ui.set_width((full_w - 32.0).max(0.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    // Metric 1: Reclaimable Storage (Big Display Heading)
                    ui.vertical(|ui| {
                        widgets::hud(
                            ui,
                            tr(lang, "Reclaimable storage", "Можно освободить"),
                            t.muted,
                        );
                        ui.add_space(2.0);
                        let big_text = RichText::new(&metrics.reclaimable_formatted)
                            .font(egui::FontId::new(28.0, theme::display()))
                            .color(t.accent_ink);
                        ui.label(big_text);
                    });

                    ui.add_space(12.0);
                    widgets::rule(ui, 42.0, dark_mode);
                    ui.add_space(12.0);

                    // Metric 2: Scanned Target Objects
                    ui.vertical(|ui| {
                        widgets::hud(
                            ui,
                            tr(lang, "Scanned objects", "Проверено объектов"),
                            t.muted,
                        );
                        ui.add_space(2.0);
                        let count_str = format_thousands(metrics.scanned_count);
                        let mid_text = RichText::new(count_str)
                            .font(egui::FontId::new(24.0, theme::display()))
                            .color(t.ink_strong);
                        ui.label(mid_text);
                    });

                    ui.add_space(12.0);
                    widgets::rule(ui, 42.0, dark_mode);
                    ui.add_space(12.0);

                    // Metric 3: Active Locks / Protected
                    ui.vertical(|ui| {
                        widgets::hud(
                            ui,
                            tr(lang, "Locked / skipped", "Занято / пропущено"),
                            t.muted,
                        );
                        ui.add_space(2.0);
                        let lock_str = format_thousands(metrics.locked_count);
                        let mid_text = RichText::new(lock_str)
                            .font(egui::FontId::new(24.0, theme::display()))
                            .color(t.warn);
                        ui.label(mid_text);
                    });

                    ui.add_space(12.0);
                    widgets::rule(ui, 42.0, dark_mode);
                    ui.add_space(12.0);

                    // Metric 4: Audit Duration
                    ui.vertical(|ui| {
                        widgets::hud(ui, tr(lang, "Audit time", "Время аудита"), t.muted);
                        ui.add_space(2.0);
                        let time_str =
                            format!("{:.2}{}", metrics.duration_secs, tr(lang, "s", "с"));
                        let mid_text = RichText::new(time_str)
                            .font(egui::FontId::new(24.0, theme::display()))
                            .color(t.ink_strong);
                        ui.label(mid_text);
                    });
                });
                ui.add_space(12.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.scope(|ui| {
                        ui.spacing_mut().icon_width = 16.0;
                        ui.spacing_mut().icon_spacing = 8.0;
                        let checked = *secure_wipe;
                        let widgets = &mut ui.visuals_mut().widgets;
                        for visual in [
                            &mut widgets.inactive,
                            &mut widgets.hovered,
                            &mut widgets.active,
                        ] {
                            visual.corner_radius = CornerRadius::same(3);
                            visual.bg_fill = if checked { t.invert_bg } else { t.bg };
                            visual.bg_stroke = egui::Stroke::new(1.0_f32, t.line_strong);
                            visual.fg_stroke = egui::Stroke::new(
                                1.5_f32,
                                if checked { t.invert_fg } else { t.ink },
                            );
                        }
                        let label = RichText::new(tr(
                            lang,
                            "Zero overwrite (best effort)",
                            "Перезапись нулями (по возможности)",
                        ))
                        .font(egui::FontId::new(13.0, egui::FontFamily::Proportional))
                        .color(t.ink);
                        ui.checkbox(secure_wipe, label).on_hover_text(tr(
                            lang,
                            "Attempt to overwrite file contents with zeros before deletion",
                            "Попытаться перезаписать содержимое файлов нулями перед удалением",
                        ));
                    });
                });
            });
        });
    });
}

fn format_thousands(n: usize) -> String {
    let s = n.to_string();
    let mut result = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i) % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result
}
