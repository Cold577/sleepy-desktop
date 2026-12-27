//! B00 路由接缝预埋: `MineRoute::Backup` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::render::settings::show_backup_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // 义务 11: 双 busy 真值 + 行点击路由(BackupScreen.kt:322-400)。
    let clicked = show_backup_page(
        ui,
        scheme,
        settings_style,
        app.backup_chain.migration_busy(),
        app.backup_chain.webdav_busy(),
    );
    match clicked {
        Some("backup_local_create") => app.on_backup_export_click(),
        Some("backup_local_restore") => {
            // importLauncher 文件对话框平台面归 CI; 通道字节
            // 已在 consume_channel_pending 进 stage, 此处无平台
            // 选择器时空操作(基线 launcher.launch 对位)。
        }
        _ => {}
    }
    // app-closeout 义务 1: WebDav 卡真行序消费 + 三弹窗
    // (BackupScreen.kt:400-407/:412-463)。
    app.paint_webdav_card(ui, scheme, settings_style);
    app.paint_webdav_settings_dialog(ui, scheme);
    app.paint_webdav_upload_confirm(ui, scheme);
    app.paint_webdav_remote_dialog(ui, scheme);
    app.paint_backup_import_dialog(ui, scheme, settings_style);
    app.drain_backup_toasts();
    app.drain_webdav_toasts();
}
