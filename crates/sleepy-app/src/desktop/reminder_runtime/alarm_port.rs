//! `BeforeClassEnv` 生产实现 (对位 `AndroidBeforeClassEnv`,
//! widget/notification/CourseNotificationScheduler.kt:495-514, 基线
//! b356e2349)。
//!
//! Android 该类把开关/分钟数转发到 `AppPrefs.isBeforeClassEnabled`/
//! `getBeforeClassMinutes` (随 `sleepy_prefs.xml` 一起持久化、可被云备份/
//! 换机迁移带走), 但已排闹钟代号账本 (`loadArmedCodes`/`saveArmedCodes`)
//! 故意存进另一个独立文件 `sleepy_alarm_ledger` (:501-502 注释明文: "闹钟是
//! 本机状态, 不能跟 sleepy_prefs.xml 一起被云备份/换机迁移带走")。
//!
//! 桌面落地 (计划批次 3): `is_before_class_enabled`/`before_class_minutes`
//! 直接转发现有、已持久化的 [`AppPrefs`]。账本两方法本批先只落地到进程内存
//! (`BTreeSet<i32>`), 不接真实落盘——对位计划 `FIX_PLAN`/`plan_REMINDER_RUNTIME`
//! 批次 3 验收说明里预留的选项("本批账本只在进程内存有效, 重启后 resync 仍
//! 正确 (`resync_before_class` 本身幂等, 见 reminder.rs), 只是会把未来窗口内
//! 课程当全新重排一遍, 不是数据丢失风险")。真正落盘 (且要落到与主设置分开、
//! 不随备份带走的位置, 与 Android 同一决策) 留给后续批次, 这里只把接口和
//! 调用方依赖的类型准备好, 不提前仓促决定存储介质——这是比 Android 少一项
//! "跨进程重启保留账本"的能力, 不是比 Android 多做, 已在此说明。

use std::collections::BTreeSet;

use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::desktop::reminder::BeforeClassEnv;

/// 生产 `BeforeClassEnv`: 开关/分钟数读现有、已持久化的 [`AppPrefs`];
/// 已排闹钟代号账本本批只在进程内存 (见模块文档)。
pub struct ProductionBeforeClassEnv<S: PrefsStore> {
    prefs: AppPrefs<S>,
    armed_codes: BTreeSet<i32>,
}

impl<S: PrefsStore> ProductionBeforeClassEnv<S> {
    /// 从既有 [`AppPrefs`] 构造; 账本初始为空 (对位进程刚启动、尚未排过
    /// 任何闹钟的状态, 与 Android 账本文件首次读取为空集同语义)。
    pub fn new(prefs: AppPrefs<S>) -> Self {
        Self {
            prefs,
            armed_codes: BTreeSet::new(),
        }
    }

    /// 只读取回内部 [`AppPrefs`], 供调用方 (批次 8) 同时读取其余设置字段
    /// (例如 `is_class_dnd_enabled`), 不必重复持有第二份 prefs 实例。
    pub fn prefs(&self) -> &AppPrefs<S> {
        &self.prefs
    }

    /// 可变借用内部 [`AppPrefs`], 供调用方在同一帧写入其它设置字段。
    pub fn prefs_mut(&mut self) -> &mut AppPrefs<S> {
        &mut self.prefs
    }
}

impl<S: PrefsStore> BeforeClassEnv for ProductionBeforeClassEnv<S> {
    fn is_before_class_enabled(&self) -> bool {
        self.prefs.is_before_class_enabled()
    }

    fn before_class_minutes(&self) -> i32 {
        self.prefs.get_before_class_minutes()
    }

    fn load_armed_codes(&self) -> BTreeSet<i32> {
        self.armed_codes.clone()
    }

    fn save_armed_codes(&mut self, codes: BTreeSet<i32>) {
        self.armed_codes = codes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::prefs::store::JsonFilePrefs;

    fn env() -> ProductionBeforeClassEnv<JsonFilePrefs> {
        ProductionBeforeClassEnv::new(AppPrefs::new(JsonFilePrefs::in_memory()))
    }

    #[test]
    fn forwards_enabled_flag_and_minutes_from_app_prefs() {
        let mut e = env();
        assert!(!e.is_before_class_enabled());
        assert_eq!(e.before_class_minutes(), 10);

        e.prefs_mut().set_before_class_enabled(true);
        e.prefs_mut().set_before_class_minutes(15);
        assert!(e.is_before_class_enabled());
        assert_eq!(e.before_class_minutes(), 15);
    }

    #[test]
    fn armed_codes_round_trip_in_memory() {
        let mut e = env();
        assert!(e.load_armed_codes().is_empty());

        let codes: BTreeSet<i32> = [7001, 7002, 7003].into_iter().collect();
        e.save_armed_codes(codes.clone());
        assert_eq!(e.load_armed_codes(), codes);

        // 幂等覆盖: 再次保存更小的集合应完全替换, 不是并集。
        let smaller: BTreeSet<i32> = [7002].into_iter().collect();
        e.save_armed_codes(smaller.clone());
        assert_eq!(e.load_armed_codes(), smaller);
    }

    #[test]
    fn fresh_instance_starts_with_empty_ledger() {
        // 对位 Android 账本文件首次读取为空集 (ledger.getStringSet(..., null)
        // 为 null 时 orEmpty() 落回空集); 桌面新实例 (= 进程刚启动尚未
        // resync) 同样从空集开始。
        let e = env();
        assert!(e.load_armed_codes().is_empty());
    }
}
