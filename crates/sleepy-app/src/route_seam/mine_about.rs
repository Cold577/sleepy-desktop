//! B00 路由接缝预埋: `MineRoute::About` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C06a 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::{show_about_page, AboutUpdateUi};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // P2-4: 版本详情消费基线 about_version_detail 双槽模板,
    // 版本真源 = about.rs VERSION_NAME/VERSION_CODE(基线 v1.1.0/10100)。
    let version = resolve_string("about_version_detail")
        .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
        .replacen(
            "%2$d",
            &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
            1,
        );
    // P2-3: 更新 banner(dismiss 按版本持久化) + 自动检查开关
    // (关闭 → clearCache), 基线 AboutScreen.kt:312/:434 生产接线。
    let mut update_ui = AboutUpdateUi {
        update_version: app
            .update_notice
            .update_available()
            .filter(|_| app.update_notice.visible())
            .map(|u| u.version.clone()),
        update_check_enabled: app.repo.prefs().is_update_check_enabled(),
    };
    let about_action = show_about_page(ui, scheme, settings_style, &version, &mut update_ui);
    app.handle_about_page_action(about_action);
}
