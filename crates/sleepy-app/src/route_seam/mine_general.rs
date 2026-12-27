//! B00 路由接缝预埋: `MineRoute::General` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C11a 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::show_general_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let language = "简体中文";
    show_general_page(
        ui,
        scheme,
        settings_style,
        language,
        &mut app.general_high_refresh,
        &mut app.general_undo_depth,
    );
}
