use egui::{Align2, CornerRadius, FontId, Rect, Sense, StrokeKind, Ui, pos2, vec2};

use super::i18n::{Lang, tr};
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
    lang: Lang,
) {
    let t = Tokens::get(dark_mode);
    let sidebar_rect = ui.available_rect_before_wrap();
    ui.add_space(20.0);

    let items = [
        (
            AppTab::Cleaner,
            (
                "bytes://hard-drive.svg",
                include_bytes!("../../assets/icons/hard-drive.svg").as_slice(),
            ),
            tr(lang, "Cleaner", "Очистка"),
            tr(lang, "Files and privacy", "Файлы и приватность"),
            counts.cleaner_count,
        ),
        (
            AppTab::Registry,
            (
                "bytes://database.svg",
                include_bytes!("../../assets/icons/database.svg").as_slice(),
            ),
            tr(lang, "Registry", "Реестр"),
            tr(lang, "Integrity checks", "Проверка целостности"),
            counts.registry_count,
        ),
        (
            AppTab::Uninstaller,
            (
                "bytes://app-window.svg",
                include_bytes!("../../assets/icons/app-window.svg").as_slice(),
            ),
            tr(lang, "Uninstaller", "Деинсталлятор"),
            tr(lang, "Installed apps", "Установленные программы"),
            counts.uninstaller_count,
        ),
        (
            AppTab::Bloatware,
            (
                "bytes://shield.svg",
                include_bytes!("../../assets/icons/shield.svg").as_slice(),
            ),
            tr(lang, "Bloatware", "Ненужное ПО"),
            tr(lang, "Apps and policies", "Приложения и политики"),
            counts.bloat_count,
        ),
        (
            AppTab::AuditLogs,
            (
                "bytes://history.svg",
                include_bytes!("../../assets/icons/history.svg").as_slice(),
            ),
            tr(lang, "Audit logs", "Журнал аудита"),
            tr(lang, "Session activity", "Активность сессии"),
            counts.logs_count,
        ),
    ];

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (tab, (icon_uri, icon_bytes), label, subtitle, count) in items {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(12.0);
                    let (rect, response) = ui.allocate_exact_size(
                        vec2((ui.available_width() - 12.0).max(0.0), 60.0),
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
                            vec2(3.0, 28.0),
                        );
                        ui.painter()
                            .rect_filled(marker, CornerRadius::same(2), t.accent);
                    }
                    let p = ui.painter();
                    egui::Image::from_bytes(icon_uri, icon_bytes)
                        .tint(if active { t.accent_ink } else { t.muted })
                        .paint_at(
                            ui,
                            Rect::from_center_size(
                                pos2(rect.left() + 24.0, rect.center().y),
                                vec2(18.0, 18.0),
                            ),
                        );
                    p.text(
                        pos2(rect.left() + 44.0, rect.top() + 18.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::new(14.0, egui::FontFamily::Proportional),
                        if active { t.ink_strong } else { t.ink },
                    );
                    p.text(
                        pos2(rect.left() + 44.0, rect.top() + 41.0),
                        Align2::LEFT_CENTER,
                        subtitle,
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        t.muted,
                    );
                    p.text(
                        pos2(rect.right() - 12.0, rect.top() + 18.0),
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
