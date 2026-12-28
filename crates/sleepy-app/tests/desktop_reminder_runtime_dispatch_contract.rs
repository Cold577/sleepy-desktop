//! 批次 5 门控聚合契约 (plan_REMINDER_RUNTIME.md 批次 5)。
//! 对位安卓出处: `DailyNotifyReceiver`/`TomorrowNotifyReceiver`/
//! `BeforeClassNotifyReceiver.handle` 的门控与分发顺序
//! (`widget/notification/CourseNotificationScheduler.kt`:590-625, :763-831,
//! 基线 b356e2349e2faa35fb760a9d76a66e573ba207dc)。
//! 用 Fake `NotificationSink` 断言是否调用 `show` 及其内容, 不接任何真实
//! 平台通知 (本机固件禁真通知)。

use chrono::NaiveDate;
use sleepy_app::desktop::agenda::DailyAgenda;
use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
use sleepy_app::desktop::reminder::{AlarmExtras, CHANNEL_BEFORE_CLASS, CHANNEL_FLUID};
use sleepy_app::desktop::reminder_runtime::dispatch::{dispatch, DispatchTrigger};
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 7).unwrap()
}

/// 替身出口: 记录每次 `show` 调用, 断言用; 不弹任何真实系统通知。
#[derive(Default)]
struct FakeSink {
    shown: Vec<DesktopNotification>,
}

impl NotificationSink for FakeSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.shown.push(notification.clone());
        Ok(())
    }
}

fn empty_agenda() -> DailyAgenda {
    DailyAgenda {
        date: today(),
        items: Vec::new(),
        source_tables: Vec::new(),
    }
}

fn extras() -> AlarmExtras {
    AlarmExtras {
        course_name: "高等数学".into(),
        room: "101".into(),
        teacher: "张三".into(),
        start_time: "08:00".into(),
        end_time: "09:40".into(),
        start_node: 1,
        notify_epoch: 0,
        class_epoch: 0,
        table_id: 1,
        reminder_date: "2026-10-07".into(),
    }
}

fn owner() -> TimeTable {
    TimeTable {
        id: 1,
        name: "主课表".into(),
        reminder_enabled: true,
        ..TimeTable::default()
    }
}

fn prefs_daily_all_on() -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_daily_reminder_enabled(true);
    p.set_today_reminder_enabled(true);
    p.set_tomorrow_reminder_enabled(true);
    p
}

fn prefs_before_class(mode: &str) -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_before_class_enabled(true);
    p.set_before_class_mode(mode);
    p
}

fn daily_trigger(agenda: &DailyAgenda) -> DispatchTrigger<'_> {
    DispatchTrigger::Daily {
        is_tomorrow: false,
        agenda,
        enabled_table_count: 0,
        active_table_count: 0,
        notification_date: today(),
    }
}

fn before_class_trigger<'a>(extras: &'a AlarmExtras, owner: &'a TimeTable) -> DispatchTrigger<'a> {
    DispatchTrigger::BeforeClass {
        extras,
        owner: Some(owner),
        current_table_id: Some(owner.id),
        allow_reminder: true,
        source_label: None,
        fallback_date: today(),
    }
}

// ==================== 场景一: 门控全过 ====================

#[test]
fn daily_fires_when_every_gate_passes() {
    let prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(sent);
    assert_eq!(sink.shown.len(), 1);
    assert_eq!(sink.shown[0].title, "今天没有课");
}

#[test]
fn before_class_fires_when_every_gate_passes() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let mut sink = FakeSink::default();
    let sent = dispatch(
        &mut sink,
        &prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(sent);
    assert_eq!(sink.shown.len(), 1);
    assert_eq!(sink.shown[0].channel, CHANNEL_BEFORE_CLASS);
}

// ==================== 场景二: 任一门控拦截即整体静默 ====================

#[test]
fn daily_master_switch_off_blocks_dispatch() {
    let mut prefs = prefs_daily_all_on();
    prefs.set_reminder_enabled(false);
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

#[test]
fn before_class_owner_reminder_disabled_blocks_dispatch() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let mut disabled_owner = owner();
    disabled_owner.reminder_enabled = false;
    let mut sink = FakeSink::default();
    let sent = dispatch(
        &mut sink,
        &prefs,
        &before_class_trigger(&extras, &disabled_owner),
        false,
    )
    .unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

#[test]
fn before_class_holiday_policy_disallow_blocks_dispatch() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let trigger = DispatchTrigger::BeforeClass {
        extras: &extras,
        owner: Some(&owner_table),
        current_table_id: Some(owner_table.id),
        allow_reminder: false,
        source_label: None,
        fallback_date: today(),
    };
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &trigger, false).unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

// ==================== 场景三: 流体云与横幅互斥 ====================

#[test]
fn fluid_and_banner_are_mutually_exclusive() {
    let extras = extras();
    let owner_table = owner();

    // 流体云开启: 走 CHANNEL_FLUID, 即便横幅开关同时关闭也不受影响。
    let mut fluid_prefs = prefs_before_class("fluid");
    let mut fluid_sink = FakeSink::default();
    let fluid_sent = dispatch(
        &mut fluid_sink,
        &fluid_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(fluid_sent);
    assert_eq!(fluid_sink.shown[0].channel, CHANNEL_FLUID);
    assert!(
        fluid_sink.shown[0].ongoing,
        "流体云对位常驻通知 ongoing=true"
    );

    // 横幅开启 (非流体) 且流体 fields 开关被显式关掉也不影响横幅路径:
    // 两种形态二选一, 不会同时产出两条通知。
    let banner_prefs = prefs_before_class("banner");
    let mut banner_sink = FakeSink::default();
    let banner_sent = dispatch(
        &mut banner_sink,
        &banner_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(banner_sent);
    assert_eq!(banner_sink.shown.len(), 1);
    assert_eq!(banner_sink.shown[0].channel, CHANNEL_BEFORE_CLASS);
    assert!(!banner_sink.shown[0].ongoing);

    // 非流体且横幅也关闭 (形态互斥双关): 整体静默, 不会回退成任何一种。
    fluid_prefs = prefs_before_class("off");
    let mut none_sink = FakeSink::default();
    let none_sent = dispatch(
        &mut none_sink,
        &fluid_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(!none_sent);
    assert!(none_sink.shown.is_empty());
}

// ==================== 场景四: 免打扰抑制 (仅自身通知) ====================

#[test]
fn dnd_suppression_silences_both_daily_and_before_class() {
    let daily_prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut daily_sink = FakeSink::default();
    let daily_sent =
        dispatch(&mut daily_sink, &daily_prefs, &daily_trigger(&agenda), true).unwrap();
    assert!(!daily_sent);
    assert!(daily_sink.shown.is_empty());

    let before_prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let mut before_sink = FakeSink::default();
    let before_sent = dispatch(
        &mut before_sink,
        &before_prefs,
        &before_class_trigger(&extras, &owner_table),
        true,
    )
    .unwrap();
    assert!(!before_sent);
    assert!(before_sink.shown.is_empty());
}

#[test]
fn dnd_not_suppressing_still_allows_dispatch() {
    let prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(sent);
}
