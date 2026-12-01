use super::i18n::{Lang, tr};
use super::theme::Tokens;
use super::widgets::{self, ButtonKind, FilterOption};
use egui::{Align, Layout, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarAction {
    None,
    Analyze,
    Purge,
}

pub fn render_toolbar(
    ui: &mut Ui,
    selected_category: &mut String,
    options: &[FilterOption<'_>],
    search_query: &mut String,
    dark_mode: bool,
    lang: Lang,
) -> ToolbarAction {
    let t = Tokens::get(dark_mode);
    let mut action = ToolbarAction::None;
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            egui::ScrollArea::horizontal()
                .id_salt("toolbar_filters")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        widgets::filter_cells(ui, selected_category, options, dark_mode);
                    });
                });
        });
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(16.0);

                // RUN PURGE button (Primary solid invert)
                if widgets::button(
                    ui,
                    tr(lang, "RUN PURGE", "ОЧИСТИТЬ"),
                    ButtonKind::Primary,
                    0.0,
                    dark_mode,
                )
                .clicked()
                {
                    action = ToolbarAction::Purge;
                }

                ui.add_space(8.0);

                // ANALYZE button (Secondary outlined)
                if widgets::button(
                    ui,
                    tr(lang, "ANALYZE", "АНАЛИЗ"),
                    ButtonKind::Secondary,
                    0.0,
                    dark_mode,
                )
                .clicked()
                {
                    action = ToolbarAction::Analyze;
                }

                ui.add_space(8.0);

                // Search target input box
                let text_edit = egui::TextEdit::singleline(search_query)
                    .hint_text(tr(lang, "Search targets", "Поиск целей"))
                    .desired_width(150.0)
                    .margin(egui::Margin::symmetric(10, 8));
                ui.add(text_edit);
            });
        });
        ui.add_space(8.0);
    });
    ui.painter()
        .hline(ui.max_rect().x_range(), ui.cursor().top(), t.hairline());
    action
}
