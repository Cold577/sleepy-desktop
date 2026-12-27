//! B00 路由接缝预埋: `MineRoute::Reminder` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C05c/C07a 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::show_reminder_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let gates = ReminderGatesSnapshot {
        master_enabled: app.reminder_master,
        before_class_enabled: false,
        fluid_enabled: false,
        daily_enabled: false,
        date_rules_enabled: false,
    };
    show_reminder_page(
        ui,
        scheme,
        settings_style,
        &gates,
        false,
        &mut app.reminder_master,
    );
}
