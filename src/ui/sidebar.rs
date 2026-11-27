use egui::{Align2, CornerRadius, FontId, Rect, Sense, StrokeKind, Ui, pos2, vec2};

use super::theme::{self, Tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Cleaner,
    Registry,
    Uninstaller,
    Bloatware,
    AuditLogs,
}

pub struct SidebarCounts {
    pub cleaner_count: usize,
    pub registry_count: usize,
    pub uninstaller_count: usize,
    pub bloat_count: usize,
    pub logs_count: usize,
}

pub fn render_sidebar(
    ui: &mut Ui,
    active_tab: &mut AppTab,
    counts: &SidebarCounts,
    dark_mode: bool,
) {
    let t = Tokens::get(dark_mode);
    let sidebar_rect = ui.available_rect_before_wrap();
    ui.add_space(20.0);

    let items = [
        (
            AppTab::Cleaner,
            "01",
            "Cleaner",
            "Files and privacy",
            counts.cleaner_count,
        ),
        (
            AppTab::Registry,
            "02",
            "Registry",
            "Integrity checks",
            counts.registry_count,
        ),
        (
            AppTab::Uninstaller,
            "03",
            "Uninstaller",
            "Installed apps",
            counts.uninstaller_count,
        ),
        (
            AppTab::Bloatware,
            "04",
            "Bloatware",
            "Apps and policies",
            counts.bloat_count,
        ),
        (
            AppTab::AuditLogs,
            "05",
            "Audit logs",
            "Session activity",
            counts.logs_count,
        ),
    ];

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (tab, number, label, subtitle, count) in items {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(12.0);
                    let (rect, response) = ui.allocate_exact_size(
                        vec2((ui.available_width() - 12.0).max(0.0), 64.0),
                        Sense::click(),
                    );
                    let active = *active_tab == tab;
                    if active || response.hovered() {
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(8),
                            t.sunken,
                            t.hairline(),
                            StrokeKind::Inside,
                        );
                    }
                    if active {
                        let marker = Rect::from_min_size(
                            pos2(rect.left() + 1.0, rect.top() + 16.0),
                            vec2(3.0, 32.0),
                        );
                        ui.painter()
                            .rect_filled(marker, CornerRadius::same(2), t.accent);
                    }
                    let p = ui.painter();
                    p.text(
                        pos2(rect.left() + 14.0, rect.top() + 16.0),
                        Align2::LEFT_CENTER,
                        number,
                        FontId::new(11.0, theme::mono()),
                        if active { t.accent_ink } else { t.faint },
                    );
                    p.text(
                        pos2(rect.left() + 42.0, rect.top() + 17.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::new(14.0, egui::FontFamily::Proportional),
                        if active { t.ink_strong } else { t.ink },
                    );
                    p.text(
                        pos2(rect.left() + 42.0, rect.top() + 43.0),
                        Align2::LEFT_CENTER,
                        subtitle,
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        t.muted,
                    );
                    p.text(
                        pos2(rect.right() - 12.0, rect.top() + 17.0),
                        Align2::RIGHT_CENTER,
                        count.to_string(),
                        FontId::new(11.0, theme::mono()),
                        t.muted,
                    );
                    if response.clicked() {
                        *active_tab = tab;
                    }
                });
                ui.add_space(4.0);
            }
        });
    ui.painter().vline(
        sidebar_rect.right() - 0.5,
        sidebar_rect.y_range(),
        t.hairline(),
    );
}
