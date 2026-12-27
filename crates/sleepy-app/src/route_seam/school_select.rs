//! B00 路由接缝预埋: `Subpage::SchoolSelect` 占位实现。
//! 本批次(B00)只预埋枚举变体与分派点, 当前无任何入口可以 push 到
//! 这个 Subpage, 真实实现与入口接线留给 C05a。
use crate::ShellApp;
use sleepy_app::theme::palette::WakeUpColorScheme;

#[allow(unused_variables)]
pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    ui.label("SchoolSelect: 待实现 (C05a)");
}
