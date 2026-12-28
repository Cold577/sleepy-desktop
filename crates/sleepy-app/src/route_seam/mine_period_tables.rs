//! B00 路由接缝预埋: `MineRoute::PeriodTables` 分支绘制体原样搬迁。
//! C09g 接线完: 列表帧动作(编辑/新建)接到 `main.rs` 的 PeriodEdit 子页入口;
//! 复制(Copy)这一步不接, 动作先丢弃(PeriodTablesScreen.kt 复制流程归后续批次)。
use crate::ShellApp;
use sleepy_app::render::manage::{show_period_tables, PeriodsPageAction};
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
    let action = show_period_tables(ui, scheme, ui_style, &periods, &tables);
    match action {
        Some(PeriodsPageAction::Edit(id)) => app.open_period_edit(id),
        Some(PeriodsPageAction::CreateNew) => app.create_period_table_and_edit(),
        Some(PeriodsPageAction::Copy(_)) | None => {}
    }
}
