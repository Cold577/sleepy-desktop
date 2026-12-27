//! B00 路由接缝预埋: `MineRoute::PeriodTables` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::render::manage::show_period_tables;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    let periods = app.repo.get_all_period_tables();
    let tables = app.pipeline.tables().to_vec();
    show_period_tables(ui, scheme, ui_style, &periods, &tables);
}
