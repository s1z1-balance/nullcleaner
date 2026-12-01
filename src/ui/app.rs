use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use egui::{CentralPanel, ScrollArea, SidePanel, TopBottomPanel};

use super::banner::AuditMetrics;
use super::dialogs::Dialog;
use super::header::{self, ViewMode};
use super::i18n::{self, Lang, tr};
use super::model::{self, TargetItem};
use super::sidebar::{self, AppTab, SidebarCounts};
use super::theme::{self, Tokens};
use super::uninstaller_view::{self, UninstallerUiState, UninstallerViewAction};
use super::views::ViewActions;
use super::{bloat_view, logs_view, widgets};

use crate::uninstaller::{UninstallOptions, scan_app_remnants};
use crate::updater::{self, UpdateInfo};

// Re-export worker communication types for seamless subsystem interoperability and unit testing.
#[allow(unused_imports)]
pub(crate) use super::conductor::{TargetReport, WorkerResult};

/// Primary presentation shell for nullcleaner desktop client.
pub struct SystemCleanerApp {
    pub(crate) dark_mode: bool,
    pub(crate) view_mode: ViewMode,
    pub(crate) active_tab: AppTab,
    pub(crate) selected_category: String,
    pub(crate) search_query: String,
    pub(crate) secure_wipe: bool,
    pub(crate) metrics: AuditMetrics,
    pub(crate) targets: Vec<TargetItem>,
    pub(crate) uninstaller_state: UninstallerUiState,
    pub(crate) bloat_state: bloat_view::BloatUiState,
    pub(crate) audit_log: Vec<logs_view::AuditLogEntry>,
    pub(crate) pending_update: Option<UpdateInfo>,
    pub(crate) update_error: Option<String>,
    pub(crate) updating: bool,
    pub(crate) tx: Sender<WorkerResult>,
    pub(crate) rx: Receiver<WorkerResult>,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) worker_gen: u64,
    pub(crate) is_purging: bool,
    pub(crate) lang: Lang,
    window_size: Option<[f32; 2]>,
    applied_dark_mode: Option<bool>,
    theme_transition: Option<Instant>,
    view_transition: Option<Instant>,
}

impl Default for SystemCleanerApp {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            dark_mode: false,
            view_mode: ViewMode::Table,
            active_tab: AppTab::Cleaner,
            selected_category: "all".to_string(),
            search_query: String::new(),
            secure_wipe: false,
            metrics: AuditMetrics::default(),
            targets: model::default_targets(),
            uninstaller_state: UninstallerUiState::default(),
            bloat_state: bloat_view::BloatUiState::default(),
            audit_log: Vec::new(),
            pending_update: None,
            update_error: None,
            updating: false,
            tx,
            rx,
            dialog: None,
            worker_gen: 0,
            is_purging: false,
            lang: Lang::En,
            window_size: None,
            applied_dark_mode: None,
            theme_transition: None,
            view_transition: None,
        }
    }
}

impl SystemCleanerApp {
    /// Initializes application state, custom typography, and triggers background startup scans.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup_custom_fonts(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut app = Self::default();
        app.lang = i18n::load_saved_lang();
        app.run_scan();
        app.run_apps_scan();
        app.run_bloat_scan();

        let tx = app.tx.clone();
        thread::spawn(move || {
            let update = updater::check_for_update();
            let _ = tx.send(WorkerResult::UpdateCheck { update });
        });

        app
    }
}

#[allow(clippy::needless_ifs, clippy::collapsible_match)]
impl eframe::App for SystemCleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.input(|input| {
            let viewport = input.viewport();
            if !viewport.maximized.unwrap_or(false) && !viewport.minimized.unwrap_or(false) {
                if let Some(rect) = viewport.inner_rect {
                    let size = rect.size();
                    if size.x >= 960.0 && size.y >= 600.0 {
                        self.window_size = Some([size.x, size.y]);
                    }
                }
            }
        });
        // Drain and route all telemetry messages from background worker threads
        self.check_worker_messages();

        if self.metrics.is_busy
            || self.uninstaller_state.is_scanning
            || self.uninstaller_state.is_uninstalling
            || self.uninstaller_state.icons_loading
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if self.applied_dark_mode != Some(self.dark_mode) {
            if self.applied_dark_mode.is_some() {
                self.theme_transition = Some(Instant::now());
            }
            theme::apply_visuals(ctx, self.dark_mode);
            self.applied_dark_mode = Some(self.dark_mode);
        }

        let t = Tokens::get(self.dark_mode);
        widgets::window_edges(ctx, self.dark_mode);

        let mut trigger_scan = false;
        let mut trigger_apps_scan = false;
        let mut trigger_bloat_scan = false;
        let mut trigger_purge = false;
        let mut single_purge_id = None;
        let mut rule_details_id = None;

        // 1. Top 48px Frameless Header & Drag Handle
        let previous_view = self.view_mode;
        TopBottomPanel::top("header_panel")
            .exact_height(theme::HEADER_H)
            .frame(egui::Frame::new().fill(t.bg))
            .show(ctx, |ui| {
                if header::render_header(
                    ui,
                    &mut self.view_mode,
                    &mut self.dark_mode,
                    &mut self.lang,
                ) == header::HeaderAction::Refresh
                {
                    match self.active_tab {
                        AppTab::Uninstaller => trigger_apps_scan = true,
                        AppTab::Bloatware => trigger_bloat_scan = true,
                        _ => trigger_scan = true,
                    }
                }
            });
        if self.view_mode != previous_view {
            self.view_transition = Some(Instant::now());
        }

        // 2. Bottom 34px Status HUD Footer
        TopBottomPanel::bottom("footer_panel")
            .exact_height(theme::FOOTER_H)
            .frame(egui::Frame::new().fill(t.bg).stroke(t.hairline()))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(16.0);
                    let footer_str = format!(
                        "{}  ·  {}",
                        tr(self.lang, "CHECKED JUST NOW", "ПРОВЕРЕНО ТОЛЬКО ЧТО"),
                        i18n::text(self.lang, &self.metrics.status_text)
                    );
                    widgets::hud(ui, &footer_str, t.faint);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(16.0);
                        if widgets::nav_link(ui, "GitHub ↗", theme::FOOTER_H, false, self.dark_mode)
                            .clicked()
                        {
                            let _ = std::process::Command::new("explorer")
                                .arg("https://github.com/s1z1-balance/nullcleaner")
                                .spawn();
                        }
                    });
                });
            });

        // 3. Left Navigation Rail (240px)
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
        let sidebar_counts = SidebarCounts {
            cleaner_count,
            registry_count,
            uninstaller_count: self.uninstaller_state.apps.len(),
            bloat_count: self.bloat_state.items.len(),
            logs_count: 1 + self.audit_log.len(),
        };

        SidePanel::left("sidebar_panel")
            .exact_width(240.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(t.bg))
            .show(ctx, |ui| {
                let prev_tab = self.active_tab;
                sidebar::render_sidebar(
                    ui,
                    &mut self.active_tab,
                    &sidebar_counts,
                    self.dark_mode,
                    self.lang,
                );

                // Auto-sync category and manage Uninstaller icon memory on tab switch
                if self.active_tab != prev_tab {
                    if prev_tab == AppTab::Uninstaller {
                        self.uninstaller_state.icon_cache.clear();
                        self.uninstaller_state.icon_cache.shrink_to_fit();
                        self.uninstaller_state.icons_loaded = false;
                        for app in &mut self.uninstaller_state.apps {
                            app.icon_image = None;
                        }
                    }
                    match self.active_tab {
                        AppTab::Registry => self.selected_category = "registry".to_string(),
                        AppTab::Cleaner => {
                            if self.selected_category == "registry" {
                                self.selected_category = "all".to_string();
                            }
                        }
                        AppTab::Uninstaller => {
                            if self.uninstaller_state.apps.is_empty() {
                                trigger_apps_scan = true;
                            } else if !self.uninstaller_state.icons_loaded {
                                self.run_apps_icon_load();
                            }
                        }
                        _ => {}
                    }
                }
            });

        // 4. Central Workspace Area
        CentralPanel::default()
            .frame(egui::Frame::new().fill(t.bg))
            .show(ctx, |ui| {
                if let Some(started) = self.view_transition {
                    let progress = (started.elapsed().as_secs_f32() / 0.18).min(1.0);
                    ui.multiply_opacity(0.7 + 0.3 * progress);
                    if progress < 1.0 {
                        ctx.request_repaint();
                    } else {
                        self.view_transition = None;
                    }
                }
                match self.active_tab {
                    AppTab::Cleaner => {
                        let actions: ViewActions = self.render_cleaner_tab(ui);
                        trigger_scan |= actions.trigger_scan;
                        trigger_purge |= actions.trigger_purge;
                        if actions.single_purge_id.is_some() {
                            single_purge_id = actions.single_purge_id;
                        }
                        if actions.rule_details_id.is_some() {
                            rule_details_id = actions.rule_details_id;
                        }
                    }
                    AppTab::Registry => {
                        let actions: ViewActions = self.render_registry_tab(ui);
                        trigger_scan |= actions.trigger_scan;
                        trigger_purge |= actions.trigger_purge;
                        if actions.single_purge_id.is_some() {
                            single_purge_id = actions.single_purge_id;
                        }
                        if actions.rule_details_id.is_some() {
                            rule_details_id = actions.rule_details_id;
                        }
                    }
                    AppTab::Uninstaller => {
                        let view_action = uninstaller_view::render_uninstaller_view(
                            ui,
                            &mut self.uninstaller_state,
                            self.view_mode,
                            self.dark_mode,
                            self.lang,
                        );
                        uninstaller_view::release_uploaded_icon_buffers(
                            &mut self.uninstaller_state,
                        );
                        match view_action {
                            UninstallerViewAction::RescanApps => {
                                trigger_apps_scan = true;
                            }
                            UninstallerViewAction::OpenUninstallModal(app) => {
                                let remnants = scan_app_remnants(&app);
                                self.uninstaller_state.modal_remnants = remnants;
                                self.uninstaller_state.modal_options = UninstallOptions::default();
                                self.uninstaller_state.modal_app = Some(*app);
                            }
                            UninstallerViewAction::None => {}
                        }
                    }
                    AppTab::Bloatware => {
                        match bloat_view::render_bloat_view(
                            ui,
                            &mut self.bloat_state,
                            self.view_mode,
                            self.dark_mode,
                            self.lang,
                        ) {
                            bloat_view::BloatViewAction::Rescan => trigger_bloat_scan = true,
                            bloat_view::BloatViewAction::RequestConsent => {
                                self.bloat_state.consent_requested = true;
                                self.bloat_state.consent_ack = false;
                            }
                            bloat_view::BloatViewAction::None => {}
                        }
                    }
                    AppTab::AuditLogs => {
                        ScrollArea::vertical()
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                logs_view::render_logs_view(
                                    ui,
                                    &self.metrics.status_text,
                                    &self.audit_log,
                                    self.dark_mode,
                                    self.lang,
                                );
                            });
                    }
                }
            });

        // 5. Route collected workspace actions
        if trigger_scan {
            self.run_scan();
        }
        if trigger_apps_scan {
            self.run_apps_scan();
        }
        if trigger_bloat_scan {
            self.run_bloat_scan();
        }
        if trigger_purge {
            let sel_cat = self.selected_category.clone();
            let checked_ids: Vec<String> = self
                .targets
                .iter()
                .filter(|t| t.checked && (sel_cat == "all" || t.category == sel_cat))
                .map(|t| t.id.to_string())
                .collect();
            if !checked_ids.is_empty() {
                self.dialog = Some(Dialog::PurgeConfirmation(checked_ids));
            }
        }
        if let Some(target_id) = single_purge_id {
            self.dialog = Some(Dialog::PurgeConfirmation(vec![target_id]));
        }
        if let Some(target_id) = rule_details_id {
            self.dialog = Some(Dialog::RuleSpecification(target_id));
        }

        // 6. Unified Modal Dialog Layer
        self.render_dialogs(ctx);

        if let Some(started) = self.theme_transition {
            let progress = (started.elapsed().as_secs_f32() / 0.2).min(1.0);
            if progress < 1.0 {
                let alpha = ((1.0 - progress) * 100.0) as u8;
                let color = if self.dark_mode {
                    egui::Color32::from_white_alpha(alpha)
                } else {
                    egui::Color32::from_black_alpha(alpha)
                };
                ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("theme-transition"),
                ))
                .rect_filled(ctx.screen_rect(), egui::CornerRadius::ZERO, color);
                ctx.request_repaint();
            } else {
                self.theme_transition = None;
            }
        }
    }

    fn on_exit(&mut self) {
        if let (Some(size), Some(path)) = (self.window_size, super::window_size_path()) {
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_ok() {
                    if let Ok(data) = serde_json::to_vec(&size) {
                        let _ = std::fs::write(path, data);
                    }
                }
            }
        }
    }
}
