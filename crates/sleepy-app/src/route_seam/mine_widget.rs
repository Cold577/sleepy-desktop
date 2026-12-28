//! B00 路由接缝预埋: `MineRoute::Widget` 分支绘制体原样搬迁, 行为零变化。
use crate::{ShellApp, Subpage};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let clicked = show_widget_page(
        ui,
        scheme,
        settings_style,
        false,
        &mut app.widget_global_card,
        &mut app.widget_colorless,
        &mut app.widget_separator,
        &mut app.widget_vert_punct,
    );
    if clicked == Some("widget_manage_entry") {
        app.push_subpage(Subpage::WidgetManagement);
    }
}
