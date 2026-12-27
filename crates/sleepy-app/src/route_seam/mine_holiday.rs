//! B00 路由接缝预埋: `MineRoute::Holiday` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::display::holiday_rows;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    for row in holiday_rows(true) {
        app.paint_display_row(ui, scheme, settings_style, &row);
    }
}
