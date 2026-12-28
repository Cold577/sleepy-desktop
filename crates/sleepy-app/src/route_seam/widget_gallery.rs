//! B00 路由接缝预埋: `paint_widget_gallery` 原样搬迁到本文件, 行为零变化。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::build_gallery_rows;
use sleepy_app::screens::widgets::ui::show_gallery;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::widgets::gallery::build_groups;

pub(crate) fn paint_widget_gallery(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let groups = build_groups();
    let rows = build_gallery_rows(&groups, app.gallery_expanded.as_deref());
    let interaction = app.gallery_interaction.clone();
    if let Some(key) = show_gallery(ui, scheme, &groups, &rows, &interaction, settings_style) {
        if groups.iter().any(|g| g.key == key) {
            // ExpandGroup: 组 key → 展开/折叠(既有语义)。
            if app.gallery_expanded.as_deref() == Some(key.as_str()) {
                app.gallery_expanded = None;
            } else {
                app.gallery_expanded = Some(key);
            }
        } else if let Some(variant) = sleepy_app::widgets::forms::all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == key)
        {
            // D5 CreateVariant: 唯一创建通路 — build_create_request →
            // pin_outcome → 实例注册(此前该分支被误当组 key 折叠, 生产零创建)。
            let binding = app.pipeline.selected_table_id();
            if let Some(request) =
                sleepy_app::screens::widgets::create::build_create_request(variant, binding)
            {
                let outcome =
                    sleepy_app::screens::widgets::create::pin_outcome(true, true, &request);
                if let sleepy_app::screens::widgets::create::PinOutcome::Requested(request) =
                    outcome
                {
                    let id = app.float_widgets.register(request.clone());
                    sleepy_app::screens::widgets::settings::write(
                        &mut app.float_widget_settings,
                        id,
                        &request.settings,
                    );
                }
            }
        }
    }
}
