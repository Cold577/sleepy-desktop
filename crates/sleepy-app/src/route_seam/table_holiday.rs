//! B00 路由接缝预埋: `Subpage::TableHoliday` 占位实现。
//! 安卓 SleepyNavHost.kt:436-443 `TableHoliday(tableId)` → HolidaySettingsScreen
//! (带初始表 id), 桌面等价页归 K01, 本批只预埋变体与分派点, 无入口可达。
use crate::ShellApp;
use sleepy_app::theme::palette::WakeUpColorScheme;

#[allow(unused_variables)]
pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    ui.label("TableHoliday: 待实现 (K01)");
}
