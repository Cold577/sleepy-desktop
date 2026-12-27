//! B00 路由接缝预埋: `MineRoute::Appearance` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C09c 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::show_appearance_sections;
use sleepy_app::screens::mine::settings::appearance::theme_mode_options;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let current = app.appearance_mode.clone();
    let mut picked: Option<&'static str> = None;
    show_appearance_sections(ui, scheme, settings_style, |ui, key| {
        if key == "appearance_section_theme" {
            for (mode_key, label) in theme_mode_options() {
                if ui
                    .selectable_label(mode_key == current.as_str(), label)
                    .clicked()
                {
                    picked = Some(mode_key);
                }
            }
        }
    });
    if let Some(mode) = picked {
        app.appearance_mode = mode.to_owned();
    }
}
