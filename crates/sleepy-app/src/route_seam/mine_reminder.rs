//! B00 路由接缝预埋: `MineRoute::Reminder` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C05c/C07a 落地时只改本文件, 不再触碰 main.rs。
//!
//! C07a 第 1 步: 按日期设置提醒卡(ReminderScreen.kt:1087-1190)接线真实设置。
//! 总开关与四个子开关均读写 `AppPrefs` 的 `is_holiday_reminder_*_enabled` /
//! `set_holiday_reminder_*_enabled`(对位 Android `AppPrefs.setHolidayReminderRulesEnabled`
//! 等), 每帧按入参变化立即写穿, 不缓冲。安卓此处还会 `ReminderRescheduler.request()`,
//! 桌面重排由另一分支按设置变化触发(不在本文件做, 也不留空函数占位)。
//! advanced 按钮点击 → 导航到既有节假日页(`MineRoute::Holiday`), 对位
//! Android `onOpenHoliday`; 只有总开关开时才会画出该按钮。
use crate::{ShellApp, Subpage};
use sleepy_app::render::settings::show_reminder_page;
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let mut date_rules_enabled = app.repo.prefs().is_holiday_reminder_rules_enabled();
    let mut public_holiday = app
        .repo
        .prefs()
        .is_holiday_reminder_public_holiday_enabled();
    let mut transfer_holiday = app
        .repo
        .prefs()
        .is_holiday_reminder_transfer_holiday_enabled();
    let mut makeup_workday = app
        .repo
        .prefs()
        .is_holiday_reminder_makeup_workday_enabled();
    let mut ordinary_weekend = app
        .repo
        .prefs()
        .is_holiday_reminder_ordinary_weekend_enabled();

    let gates = ReminderGatesSnapshot {
        master_enabled: app.reminder_master,
        before_class_enabled: false,
        fluid_enabled: false,
        daily_enabled: false,
        date_rules_enabled,
    };
    let clicked = show_reminder_page(
        ui,
        scheme,
        settings_style,
        &gates,
        false,
        &mut app.reminder_master,
        &mut date_rules_enabled,
        &mut public_holiday,
        &mut transfer_holiday,
        &mut makeup_workday,
        &mut ordinary_weekend,
    );

    let prefs = app.repo.prefs_mut();
    if date_rules_enabled != prefs.is_holiday_reminder_rules_enabled() {
        prefs.set_holiday_reminder_rules_enabled(date_rules_enabled);
    }
    if public_holiday != prefs.is_holiday_reminder_public_holiday_enabled() {
        prefs.set_holiday_reminder_public_holiday_enabled(public_holiday);
    }
    if transfer_holiday != prefs.is_holiday_reminder_transfer_holiday_enabled() {
        prefs.set_holiday_reminder_transfer_holiday_enabled(transfer_holiday);
    }
    if makeup_workday != prefs.is_holiday_reminder_makeup_workday_enabled() {
        prefs.set_holiday_reminder_makeup_workday_enabled(makeup_workday);
    }
    if ordinary_weekend != prefs.is_holiday_reminder_ordinary_weekend_enabled() {
        prefs.set_holiday_reminder_ordinary_weekend_enabled(ordinary_weekend);
    }

    if clicked == Some("reminder_date_rules_advanced_button") {
        app.push_subpage(Subpage::Mine(MineRoute::Holiday));
    }
}
