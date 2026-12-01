//! Primary workspace views: Cleaner and Registry target tables and card grids.

use egui::{ScrollArea, Ui};

use crate::ui::app::SystemCleanerApp;
use crate::ui::header::ViewMode;
use crate::ui::i18n::{target_full_name, target_tagline, tr};
use crate::ui::model::TargetItem;
use crate::ui::theme::Tokens;
use crate::ui::widgets::FilterOption;
use crate::ui::{banner, grid_view, table_view, toolbar, widgets};

/// Actions emitted during target view rendering that request background operations or modal open.
#[derive(Default)]
pub(crate) struct ViewActions {
    pub(crate) trigger_scan: bool,
    pub(crate) trigger_purge: bool,
    pub(crate) single_purge_id: Option<String>,
    pub(crate) rule_details_id: Option<String>,
}

impl SystemCleanerApp {
    /// Renders the multi-category nullcleaner workspace tab.
    pub(crate) fn render_cleaner_tab(&mut self, ui: &mut Ui) -> ViewActions {
        let mut actions = ViewActions::default();
        let t = Tokens::get(self.dark_mode);

        let cleaner_count = self
            .targets
            .iter()
            .filter(|t| t.category != "registry")
            .count();
        let registry_count = self
            .targets
            .iter()
            .filter(|t| t.category == "registry")
            .count();
        let sys_count = self
            .targets
            .iter()
            .filter(|t| t.category == "system")
            .count();
        let br_count = self
            .targets
            .iter()
            .filter(|t| t.category == "browsers")
            .count();
        let apps_count = self.targets.iter().filter(|t| t.category == "apps").count();
        let dev_count = self.targets.iter().filter(|t| t.category == "dev").count();
        let gfx_count = self
            .targets
            .iter()
            .filter(|t| t.category == "graphics")
            .count();
        let priv_count = self
            .targets
            .iter()
            .filter(|t| t.category == "privacy")
            .count();

        let lang = self.lang;
        let options = [
            FilterOption {
                key: "all",
                label: tr(lang, "ALL", "ВСЕ"),
                count: cleaner_count,
            },
            FilterOption {
                key: "system",
                label: tr(lang, "SYSTEM", "СИСТЕМА"),
                count: sys_count,
            },
            FilterOption {
                key: "browsers",
                label: tr(lang, "BROWSERS", "БРАУЗЕРЫ"),
                count: br_count,
            },
            FilterOption {
                key: "apps",
                label: tr(lang, "APPS", "ПРИЛОЖЕНИЯ"),
                count: apps_count,
            },
            FilterOption {
                key: "dev",
                label: tr(lang, "DEV & AI", "DEV И ИИ"),
                count: dev_count,
            },
            FilterOption {
                key: "graphics",
                label: tr(lang, "GRAPHICS", "ГРАФИКА"),
                count: gfx_count,
            },
            FilterOption {
                key: "privacy",
                label: tr(lang, "PRIVACY", "ПРИВАТНОСТЬ"),
                count: priv_count,
            },
            FilterOption {
                key: "registry",
                label: tr(lang, "REGISTRY", "РЕЕСТР"),
                count: registry_count,
            },
        ];

        match toolbar::render_toolbar(
            ui,
            &mut self.selected_category,
            &options,
            &mut self.search_query,
            self.dark_mode,
            lang,
        ) {
            toolbar::ToolbarAction::Analyze => actions.trigger_scan = true,
            toolbar::ToolbarAction::Purge => actions.trigger_purge = true,
            toolbar::ToolbarAction::None => {}
        }

        banner::render_banner(
            ui,
            &self.metrics,
            &mut self.secure_wipe,
            self.dark_mode,
            lang,
        );

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show_viewport(ui, |ui, viewport| {
                let visible = egui::Rect::from_min_size(
                    ui.min_rect().min + viewport.min.to_vec2(),
                    viewport.size(),
                );
                ui.set_clip_rect(ui.clip_rect().intersect(visible));
                ui.add_space(12.0);

                let (sec_idx, sec_title) = match self.selected_category.as_str() {
                    "system" => (
                        "01",
                        tr(
                            lang,
                            "WINDOWS OPERATING SYSTEM CACHES & LOGS",
                            "СИСТЕМНЫЕ КЭШИ И ЛОГИ WINDOWS",
                        ),
                    ),
                    "browsers" => (
                        "02",
                        tr(
                            lang,
                            "BROWSER CACHES & SHADER STORAGE",
                            "КЭШИ БРАУЗЕРОВ И ШЕЙДЕРЫ",
                        ),
                    ),
                    "apps" => (
                        "03",
                        tr(
                            lang,
                            "DESKTOP & UWP APPLICATION CACHES",
                            "КЭШИ ДЕСКТОПНЫХ И UWP ПРИЛОЖЕНИЙ",
                        ),
                    ),
                    "dev" => (
                        "04",
                        tr(
                            lang,
                            "DEVELOPER TOOLS, COMPILERS & AI FRAMEWORKS",
                            "ИНСТРУМЕНТЫ РАЗРАБОТКИ, КОМПИЛЯТОРЫ И ИИ",
                        ),
                    ),
                    "graphics" => (
                        "05",
                        tr(
                            lang,
                            "GPU DRIVER SHADERS, 3D & THUMBNAIL CACHES",
                            "ШЕЙДЕРЫ GPU, 3D И КЭШИ ЭСКИЗОВ",
                        ),
                    ),
                    "privacy" => (
                        "06",
                        tr(
                            lang,
                            "USER ACTIVITY, RECENT DOCS & SHELL TRACES",
                            "АКТИВНОСТЬ ПОЛЬЗОВАТЕЛЯ, НЕДАВНИЕ ФАЙЛЫ И СЛЕДЫ",
                        ),
                    ),
                    "registry" => (
                        "07",
                        tr(
                            lang,
                            "GUARDED REGISTRY INTEGRITY VERIFICATION",
                            "ЗАЩИЩЁННАЯ ПРОВЕРКА ЦЕЛОСТНОСТИ РЕЕСТРА",
                        ),
                    ),
                    _ => (
                        "01",
                        tr(
                            lang,
                            "VERIFIED FILE & PRIVACY PURGE TARGETS",
                            "ПРОВЕРЕННЫЕ ЦЕЛИ ОЧИСТКИ ФАЙЛОВ И ПРИВАТНОСТИ",
                        ),
                    ),
                };

                let q = self.search_query.trim().to_lowercase();
                let sel_cat = self.selected_category.clone();

                let mut filtered: Vec<&mut TargetItem> = self
                    .targets
                    .iter_mut()
                    .filter(|item| {
                        let matches_cat = if sel_cat == "all" {
                            item.category != "registry"
                        } else {
                            item.category == sel_cat
                        };
                        let matches_search = q.is_empty()
                            || item.name_prefix.to_lowercase().contains(&q)
                            || item.name_suffix.to_lowercase().contains(&q)
                            || item.tagline.to_lowercase().contains(&q)
                            || item.scope.to_lowercase().contains(&q)
                            || target_full_name(lang, item.id, item.name_prefix, item.name_suffix)
                                .to_lowercase()
                                .contains(&q)
                            || target_tagline(lang, item.id, item.tagline)
                                .to_lowercase()
                                .contains(&q);
                        matches_cat && matches_search
                    })
                    .collect();

                let visible_count = filtered.len();

                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    widgets::eyebrow(ui, sec_idx, sec_title, self.dark_mode);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(16.0);
                        let cnt_str = format!("{} {}", visible_count, tr(lang, "TARGETS", "ЦЕЛЕЙ"));
                        widgets::hud(ui, &cnt_str, t.faint);
                    });
                });

                ui.add_space(8.0);

                let table_or_grid = match self.view_mode {
                    ViewMode::Table => {
                        table_view::render_table(ui, &mut filtered, self.dark_mode, lang)
                    }
                    ViewMode::Grid => {
                        grid_view::render_grid(ui, &mut filtered, self.dark_mode, lang)
                    }
                };
                actions.single_purge_id = table_or_grid.purge_id;
                actions.rule_details_id = table_or_grid.rule_id;

                ui.add_space(24.0);
            });

        actions
    }

    /// Renders the specialized Registry Integrity workspace tab.
    pub(crate) fn render_registry_tab(&mut self, ui: &mut Ui) -> ViewActions {
        let mut actions = ViewActions::default();
        let t = Tokens::get(self.dark_mode);

        let registry_count = self
            .targets
            .iter()
            .filter(|t| t.category == "registry")
            .count();

        let lang = self.lang;
        let options = [FilterOption {
            key: "registry",
            label: tr(lang, "REGISTRY INTEGRITY", "ЦЕЛОСТНОСТЬ РЕЕСТРА"),
            count: registry_count,
        }];

        match toolbar::render_toolbar(
            ui,
            &mut self.selected_category,
            &options,
            &mut self.search_query,
            self.dark_mode,
            lang,
        ) {
            toolbar::ToolbarAction::Analyze => actions.trigger_scan = true,
            toolbar::ToolbarAction::Purge => actions.trigger_purge = true,
            toolbar::ToolbarAction::None => {}
        }

        banner::render_banner(
            ui,
            &self.metrics,
            &mut self.secure_wipe,
            self.dark_mode,
            lang,
        );

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show_viewport(ui, |ui, viewport| {
                let visible = egui::Rect::from_min_size(
                    ui.min_rect().min + viewport.min.to_vec2(),
                    viewport.size(),
                );
                ui.set_clip_rect(ui.clip_rect().intersect(visible));
                ui.add_space(12.0);

                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    widgets::eyebrow(
                        ui,
                        "02",
                        tr(
                            lang,
                            "GUARDED REGISTRY INTEGRITY VERIFICATION",
                            "ЗАЩИЩЁННАЯ ПРОВЕРКА ЦЕЛОСТНОСТИ РЕЕСТРА",
                        ),
                        self.dark_mode,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(16.0);
                        let cnt_str = format!(
                            "{} {}",
                            registry_count,
                            tr(lang, "KEYS AUDITED", "РАЗДЕЛОВ ПРОВЕРЕНО")
                        );
                        widgets::hud(ui, &cnt_str, t.faint);
                    });
                });

                ui.add_space(8.0);

                let q = self.search_query.trim().to_lowercase();
                let mut filtered: Vec<&mut TargetItem> = self
                    .targets
                    .iter_mut()
                    .filter(|item| item.category == "registry")
                    .filter(|item| {
                        q.is_empty()
                            || item.name_prefix.to_lowercase().contains(&q)
                            || item.name_suffix.to_lowercase().contains(&q)
                            || item.tagline.to_lowercase().contains(&q)
                            || item.scope.to_lowercase().contains(&q)
                            || target_full_name(lang, item.id, item.name_prefix, item.name_suffix)
                                .to_lowercase()
                                .contains(&q)
                            || target_tagline(lang, item.id, item.tagline)
                                .to_lowercase()
                                .contains(&q)
                    })
                    .collect();

                let table_or_grid = match self.view_mode {
                    ViewMode::Table => {
                        table_view::render_table(ui, &mut filtered, self.dark_mode, lang)
                    }
                    ViewMode::Grid => {
                        grid_view::render_grid(ui, &mut filtered, self.dark_mode, lang)
                    }
                };
                actions.single_purge_id = table_or_grid.purge_id;
                actions.rule_details_id = table_or_grid.rule_id;

                ui.add_space(24.0);
            });

        actions
    }
}
