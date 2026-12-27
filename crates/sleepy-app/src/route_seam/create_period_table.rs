//! B00 路由接缝预埋: `Subpage::CreatePeriodTable` 占位实现。
//! 安卓 SleepyNavHost.kt:517-555 `CreatePeriodTable(requestId)` → 新建作息表页,
//! 桌面等价页归 G01, 本批只预埋变体与分派点, 无入口可达。
use crate::ShellApp;
use sleepy_app::theme::palette::WakeUpColorScheme;

#[allow(unused_variables)]
pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    ui.label("CreatePeriodTable: 待实现 (G01)");
}
