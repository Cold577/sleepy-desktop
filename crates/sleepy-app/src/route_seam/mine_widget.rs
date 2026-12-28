//! B00 路由接缝预埋: `MineRoute::Widget` 分支绘制体原样搬迁, 行为零变化。
//! 刷新按钮入口/课表显示导航接通: WidgetSettingsScreen.kt:89-91 items_non_empty
//! 取自与「添加或管理」页同一个已放置实例源(float_widgets.instances), 不另写
//! 一份查询; :166-170/:177-181/:203-207 三开关 onCheckedChange 都
//! notifyDataChanged(不弹提示); :212-231 刷新按钮点击 notifyDataChanged +
//! mine_refresh_widgets_done 提示(单槽 widget_toast, 同 edit_toast 先例); :190
//! onOpenScheduleDisplay 对位本页 push Subpage::Mine(MineRoute::ScheduleDisplay)
//! (写法照抄 mine_reminder.rs 的 reminder_date_rules_advanced_button 先例)。
use crate::{styled_label, ShellApp, Subpage};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::TypeToken;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // 刷新按钮存在条件/items_non_empty: 与管理页 build_placed_items 同一个
    // 已放置实例源(float_widgets.instances), 不另写查询。
    let items_non_empty = !app.float_widgets.instances().is_empty();
    let before = (
        app.widget_colorless,
        app.widget_separator,
        app.widget_vert_punct,
    );
    let clicked = show_widget_page(
        ui,
        scheme,
        settings_style,
        items_non_empty,
        &mut app.widget_global_card,
        &mut app.widget_colorless,
        &mut app.widget_separator,
        &mut app.widget_vert_punct,
    );
    // 三开关任一改变即刷新小组件(:166-170/:177-181/:203-207), 不弹提示;
    // 开关落盘沿用既有写入, 本处只补刷新信号。
    let after = (
        app.widget_colorless,
        app.widget_separator,
        app.widget_vert_punct,
    );
    if before != after {
        app.repo.notify_data_changed();
    }
    match clicked {
        Some("widget_manage_entry") => {
            app.push_subpage(Subpage::WidgetManagement);
        }
        Some("settings_widget_shared_display") => {
            app.push_subpage(Subpage::Mine(MineRoute::ScheduleDisplay));
        }
        Some("mine_refresh_widgets") => {
            app.repo.notify_data_changed();
            app.widget_toast = Some(resolve_string("mine_refresh_widgets_done"));
            // 重新计时: 再次点击刷新应让提示重新显示满 4 秒, 不沿用上一次的到期点。
            app.widget_toast_until = None;
        }
        _ => {}
    }
    // 提示短时自动消失(Material3 SnackbarDuration.Short, 对位 WidgetSettingsScreen.kt
    // :212-231 snackbar), 写法同 main.rs 的 paint_import_message/import_toast_until:
    // get_or_insert(now + 4.0), 到时清空; 离开该页期间也按时间过期, 不另加清理入口。
    if let Some(msg) = app.widget_toast.clone() {
        let now = ui.input(|input| input.time);
        let until = *app.widget_toast_until.get_or_insert(now + 4.0);
        if now >= until {
            app.widget_toast = None;
            app.widget_toast_until = None;
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
            styled_label(ui, &msg, TypeToken::BodySmall, scheme.on_surface_variant);
        }
    }
}
