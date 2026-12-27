//! B00 路由接缝预埋: `Subpage::WidgetManagement` 分支体原样搬迁, 行为零变化。
use crate::{ShellApp, Subpage};
use sleepy_app::screens::widgets::ui::show_management_page;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    // D5: 实例集真值消费(此前恒空列表, 创建后管理页看不到实例)。
    let items = sleepy_app::widgets::management::build_placed_items(
        sleepy_app::widgets::forms::all_widget_variants(),
        |variant| {
            app.float_widgets
                .instances()
                .iter()
                .filter(|i| i.request.receiver_name == variant.receiver_name)
                .map(|i| i.widget_id)
                .collect()
        },
        |id| {
            app.float_widgets
                .instances()
                .iter()
                .find(|i| i.widget_id == id)
                .and_then(|i| i.request.binding_table_id)
        },
        |table_id| {
            app.pipeline
                .tables()
                .iter()
                .find(|t| t.id == table_id)
                .map(|t| t.name.clone())
        },
    );
    let action = show_management_page(ui, scheme, items);
    if action == sleepy_app::screens::widgets::management::ManagementAction::OpenGallery {
        app.push_subpage(Subpage::WidgetGallery);
    }
}
