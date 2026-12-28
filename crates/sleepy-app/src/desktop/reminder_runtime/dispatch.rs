//! 批次 5：`NotificationSink` 生产接线封装 + 门控聚合
//! (plan_REMINDER_RUNTIME.md 批次 5, 第 245 行起)。
//!
//! 对位安卓出处 (基线 b356e2349e2faa35fb760a9d76a66e573ba207dc):
//! `DailyNotifyReceiver`/`TomorrowNotifyReceiver`/`BeforeClassNotifyReceiver.handle`
//! 的门控与分发顺序, `widget/notification/CourseNotificationScheduler.kt`
//! :590-625 (两个 Receiver 的 `onReceive` 触发时开关重查) 与 :763-831
//! (`BeforeClassNotifyReceiver.handle` 的 owner/节假日/流体云/形态互斥门控 +
//! 文案组装)。
//!
//! 本文件只新增一层"把已对位的纯函数 (`daily_fire_allowed`/
//! `agenda_suppressed`/`daily_summary_notification`/`before_class_notification`/
//! `suppress_notification`, 均在 `desktop::notify`/`desktop::dnd`) 按安卓同款
//! 顺序串起来, 产出这一刻该发哪些通知"的调度层, 不重复实现任何门控/文案逻辑,
//! 不接 main.rs、不接真实 tick 驱动器 (留给批次 6)。
//!
//! 与计划不符之处 (按任务要求写入, 另在最终回复重申): 计划称本批"若需要"
//! 改 `crates/sleepy-app/src/desktop/platform/notify.rs` 补 `Default`/错误
//! 日志包装; 核实现状后, `NotifyRustSink` 已有 `Default` 实现 (随批次 7③
//! 落地时一并补齐), 本批不再改动该文件——计划"极小改动"项已由现状满足,
//! 不是遗漏。
//!
//! DND 抑制范围: 安卓 `ClassDndScheduler` 走系统 `setInterruptionFilter`,
//! 对系统级通知全局生效, 且两个 Receiver 本身并不在 `onReceive`/`handle`
//! 里重查 DND (系统钩子在通知真正展示那一层拦截, 与业务门控是两条独立路径)。
//! 桌面没有这个系统钩子, 按三节平台差异结论"只抑制自身通知", 本调度层对
//! `Daily`/`BeforeClass` 两类触发统一在"业务门控/文案都通过之后"补一次
//! `suppress_notification` 判定再决定是否真正发送——这是比安卓少一层系统级
//! 能力 (桌面不会去抑制其它应用的通知), 不是比安卓多做, 已在此说明。

use chrono::NaiveDate;
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use super::super::agenda::DailyAgenda;
use super::super::notify::{
    agenda_suppressed, before_class_notification, daily_fire_allowed, daily_summary_notification,
    suppress_notification, DesktopNotification, NotificationSink,
};
use super::super::reminder::AlarmExtras;

/// 一次调度触发所需的输入 (对位两类 Receiver 的 intent extras / 调用参数)。
/// 纯数据, 不持有任何平台句柄; `dispatch`/`decide_notification` 的调用方
/// (批次 6 tick 驱动器) 负责按安卓同款时机 (每日固定时刻 / 课前闹钟到点)
/// 构造出对应取值。
pub enum DispatchTrigger<'a> {
    /// `DailyNotifyReceiver` (:590-606) / `TomorrowNotifyReceiver` (:609-625)。
    Daily {
        is_tomorrow: bool,
        agenda: &'a DailyAgenda,
        /// `DailyAgendaLoader.kt:24` 抑制语义输入; 调用方 (批次 6) 负责按
        /// 当前已启用提醒的课表数/取数后仍有有效议程的课表数填入。
        enabled_table_count: usize,
        active_table_count: usize,
        /// `sendScheduleSummary` 里的触发时业务今天 (:639 `relativeDay` 的
        /// 基准日), 与 `agenda.date` 分开传入 (对位安卓 `targetDate`/
        /// `notificationNow.toLocalDate()` 两个独立取值)。
        notification_date: NaiveDate,
    },
    /// `BeforeClassNotifyReceiver.handle` (:763-831)。
    BeforeClass {
        extras: &'a AlarmExtras,
        /// 闹钟所属课表 (已按 `ReminderTableScope` 解析, :774-776); `None`
        /// 对位安卓 `owner == null` 提前 `return` (:775)。
        owner: Option<&'a TimeTable>,
        current_table_id: Option<i64>,
        /// 节假日策略对该 `reminder_date` 的判定 (:777-779)。
        allow_reminder: bool,
        source_label: Option<&'a str>,
        fallback_date: NaiveDate,
    },
}

/// 门控聚合: 按安卓同款顺序重查开关 → 算内容 → 查桌面自身 DND, 任一步拦截
/// 即整体静默返回 `None`。纯函数, 不做任何 I/O; DND 判定结果由调用方算好
/// (见 `reminder_runtime::dnd_runtime::should_suppress_now`) 后传入
/// `dnd_suppressed`, 本函数不重复持有 `Clock`/`CoursesSource`, 避免与
/// `dnd_runtime` 产生第二条判定路径。
pub fn decide_notification<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    trigger: &DispatchTrigger<'_>,
    dnd_suppressed: bool,
) -> Option<DesktopNotification> {
    let notification = match trigger {
        DispatchTrigger::Daily {
            is_tomorrow,
            agenda,
            enabled_table_count,
            active_table_count,
            notification_date,
        } => {
            // :593-596 / :612-615 触发时开关重查。
            if !daily_fire_allowed(prefs, *is_tomorrow) {
                return None;
            }
            // DailyAgendaLoader.kt:24 抑制语义。
            let suppressed = agenda_suppressed(*enabled_table_count, *active_table_count);
            daily_summary_notification(agenda, suppressed, *is_tomorrow, *notification_date)
        }
        DispatchTrigger::BeforeClass {
            extras,
            owner,
            current_table_id,
            allow_reminder,
            source_label,
            fallback_date,
        } => before_class_notification(
            prefs,
            extras,
            *owner,
            *current_table_id,
            *allow_reminder,
            *source_label,
            *fallback_date,
        ),
    }?;

    if dnd_suppressed {
        return None;
    }
    Some(notification)
}

/// 把 [`decide_notification`] 的结果真正送进 [`NotificationSink`]; 调用方
/// (批次 6 tick 驱动器) 每次触发调用一次本函数, 不直接调用 sink。
/// 返回值: `Ok(false)` = 本次门控/DND 静默, 未调用 `sink.show`;
/// `Ok(true)` = 已调用 `sink.show` 且成功; `Err(_)` = `sink.show` 报错
/// (平台落地失败, 例如通知守护进程不可用), 原样上抛给调用方处理。
pub fn dispatch<S: PrefsStore>(
    sink: &mut dyn NotificationSink,
    prefs: &AppPrefs<S>,
    trigger: &DispatchTrigger<'_>,
    dnd_suppressed: bool,
) -> Result<bool, String> {
    match decide_notification(prefs, trigger, dnd_suppressed) {
        Some(notification) => {
            sink.show(&notification)?;
            Ok(true)
        }
        None => Ok(false),
    }
}
