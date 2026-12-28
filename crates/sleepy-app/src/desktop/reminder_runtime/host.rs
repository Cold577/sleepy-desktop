//! 批次 8②: 宿主层变更检测 + 300ms 合并 (plan_REMINDER_RUNTIME.md 批次 8,
//! 第二步——只写宿主, 不接 `main.rs`, 对位 `ReminderRescheduler.request()`
//! 的调用时机: 课表仓库写入后 (`ScheduleRepository.kt:905`)、提醒设置页、
//! 节假日设置页, 外加该类本身的 300ms 合并)。
//!
//! 批次 8①的 [`super::facade::ReminderRuntime`] 要求"数据变了必须重建
//! `CoursesSource` 快照再 `request_recalc`", 但调用方 (真实仓库/UI) 不一定
//! 在每个保存点都记得显式通知。本模块反过来, 由宿主自己按"数据版本"轮询
//! 判断是否变了:
//!
//! - 数据库一侧: 同一连接的累计写入行数 (`rusqlite::Connection::total_changes`,
//!   0.44 版本自带该方法, 直接用, 不必退化到 `SELECT total_changes()`) 只覆盖
//!   "本连接自己写的", 另加 `PRAGMA data_version` (覆盖其它连接/其它进程写入,
//!   同连接内自己写入后该值不一定变, 两者互补, 缺一都会漏判)。
//! - 偏好一侧: 对提醒/免打扰/节假日相关设置取值做一次快照, 整体 `PartialEq`
//!   比较, 任意一项变了就算变。
//!
//! 合并: 版本变化后启动/重置一个 300ms 计时器, 计时器到期时若版本仍与
//! "触发那一刻"相同 (期间没有再变) 才真正输出一次 [`HostAction::Rebuild`];
//! 期间又变则重新计时, 连续抖动只换来最后一次真正的重建。时间统一走注入的
//! [`Clock`], 不碰墙钟, 可测。
//!
//! 频率: [`ReminderHost::poll`] 允许宿主每帧调用, 但版本探测 (db/prefs 两次
//! 读) 每 [`ReminderHost::DEFAULT_CHECK_INTERVAL_MS`] 才真正做一次, 期间的
//! 调用原样跳过、不碰任何探针; 真正需要重建课程表快照 (读课表/课程, 较贵)
//! 这一步留给调用方——本模块只返回 [`HostAction::Rebuild`] 这个决定, 不持有
//! 任何 `CoursesSource`/真实仓库, 天然满足"没有变化时不读课表"(调用方只在
//! 收到 `Rebuild` 时才去读)。
//!
//! 跨天: 当天日期 (`Clock::today`) 变化与数据版本变化同等对待, 也要经过同一
//! 条合并计时器 (而不是跳过防抖立即重建), 与"连续多次变化只重算一次"同一套
//! 机制, 不另开一条路径。
//!
//! 本文件不改 `main.rs`、不接真实 `rusqlite::Connection`/真实 `AppPrefs` 的
//! 生产适配 (调用方 (批次 8 接线那一步) 自行给具体连接/`AppPrefs` 实现下面
//! 两个探针 trait, 本文件只验证纯逻辑)。

use chrono::NaiveDate;

use crate::desktop::reminder::Clock;

/// 数据库一侧的版本号: 本连接累计写入行数 + 覆盖其它连接写入的
/// `PRAGMA data_version`。两者任一变化都代表"数据库被写过"。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DbVersion {
    /// `Connection::total_changes()`: 本连接自身累计 INSERT/UPDATE/DELETE
    /// 影响的行数, 只覆盖同一连接自己做的写入。
    pub total_changes: i64,
    /// `PRAGMA data_version`: 覆盖其它连接 (含其它进程) 对同一数据库文件的
    /// 写入, 同连接内自己写入后该值不一定递增 (SQLite 文档: 本连接发起的
    /// 修改不保证反映在自己看到的 `data_version` 上), 因此必须与
    /// `total_changes` 两者并用, 缺一都会漏判某一类写入。
    pub data_version: i64,
}

/// 数据库版本探针, 由调用方 (批次 8 接线) 实现, 内部持有真实
/// `rusqlite::Connection`, 读 `total_changes()` + `PRAGMA data_version`。
/// 本 trait 不规定具体连接类型, 测试用假数据源计数验证"没有变化时不重复读"。
pub trait DbVersionProbe {
    fn db_version(&self) -> DbVersion;
}

/// 提醒/免打扰/节假日相关设置的一份可比较快照。字段选取对位
/// `AlarmPort`/`BeforeClassEnv`/课前提醒/节假日提醒适配器实际读取的开关集合
/// (课表选中项不在这里, 课表变更走数据库一侧 [`DbVersion`])。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefsSnapshot {
    pub reminder_enabled: bool,
    pub daily_reminder_enabled: bool,
    pub daily_reminder_time: String,
    pub today_reminder_enabled: bool,
    pub tomorrow_reminder_enabled: bool,
    pub tomorrow_reminder_time: String,
    pub before_class_enabled: bool,
    pub before_class_minutes: i32,
    pub class_dnd_enabled: bool,
    pub holiday_grey_holiday: bool,
    pub holiday_grey_weekend: bool,
    pub holiday_ignore_workday: bool,
    pub holiday_reminder_rules_enabled: bool,
    pub holiday_reminder_public_holiday_enabled: bool,
    pub holiday_reminder_transfer_holiday_enabled: bool,
    pub holiday_reminder_makeup_workday_enabled: bool,
    pub holiday_reminder_ordinary_weekend_enabled: bool,
}

/// 偏好版本探针, 由调用方实现, 内部读真实 `AppPrefs` 拍一份
/// [`PrefsSnapshot`]。
pub trait PrefsVersionProbe {
    fn prefs_version(&self) -> PrefsSnapshot;
}

/// 一次 [`ReminderHost::poll`] 给调用方的决定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    /// 什么都不用做 (没到探测节流间隔, 或版本没变, 或还在 300ms 合并窗口内)。
    None,
    /// 版本变化已稳定 300ms (期间没再变)/跨天, 调用方应: 重新从真实仓库/
    /// `AppPrefs` 构造 `CoursesSource`/`BeforeClassEnv` 快照、换入
    /// `ReminderRuntime::source_mut`/`env_mut`、再调一次
    /// `ReminderRuntime::request_recalc` (本模块不持有 `ReminderRuntime`,
    /// 不越俎代庖去调)。
    Rebuild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    db: DbVersion,
    prefs: PrefsSnapshot,
    day: NaiveDate,
}

/// 宿主层变更检测 + 300ms 合并状态机 (对位 `ReminderRescheduler` 的合并窗口,
/// 见文件头)。本结构体不持有时钟/探针 (每次 `poll` 注入), 只持有检测节流/
/// 合并计时所需的最小状态, 可被多套不同探针反复复用、也方便测试注入假时钟。
pub struct ReminderHost {
    check_interval_ms: i64,
    debounce_ms: i64,
    /// 上一次真正做了探测 (读 db/prefs 版本) 的墙钟时刻; `None` = 还没探测过,
    /// 下一次 `poll` 无条件探测一次 (对位冷启动, 不能永远跳过)。
    last_probe_epoch_ms: Option<i64>,
    /// 上一次探测到的版本。`None` 时下一次探测只用于"确立基线", 不触发
    /// 合并计时器 (不然冷启动第一次探测会被当成"从无到有的变化")。
    last_version: Option<Version>,
    /// 当前合并计时器的起点 (最近一次观测到"与计时器启动时基线不同"的版本
    /// 变化的时刻); `None` = 没有在等待中的变化。
    pending_since_epoch_ms: Option<i64>,
}

impl ReminderHost {
    /// 变更检测节流间隔 (任务书: 每 250ms 最多探测一次)。
    pub const DEFAULT_CHECK_INTERVAL_MS: i64 = 250;
    /// 合并窗口 (任务书: 等 300ms 没有新变化才重建)。
    pub const DEFAULT_DEBOUNCE_MS: i64 = 300;

    pub fn new() -> Self {
        Self::with_intervals(Self::DEFAULT_CHECK_INTERVAL_MS, Self::DEFAULT_DEBOUNCE_MS)
    }

    pub fn with_intervals(check_interval_ms: i64, debounce_ms: i64) -> Self {
        Self {
            check_interval_ms,
            debounce_ms,
            last_probe_epoch_ms: None,
            last_version: None,
            pending_since_epoch_ms: None,
        }
    }

    /// 每帧可调用; 内部按 `check_interval_ms` 节流真正的探测。
    /// 返回本次调用的决定, 见 [`HostAction`]。
    pub fn poll<C, Db, P>(&mut self, clock: &C, db: &Db, prefs: &P) -> HostAction
    where
        C: Clock,
        Db: DbVersionProbe,
        P: PrefsVersionProbe,
    {
        let now = clock.now_epoch_ms();

        // 探测节流: 未到间隔原样跳过, 不碰 db/prefs 探针 (对应"没有变化时
        // 不读课表"——这里更早一步, 连版本探针都不读); 但正在等待中的合并
        // 计时器需要独立于探测节流继续被检查, 不然节流间隔 (250ms) 可能
        // 晚于合并窗口 (300ms) 到期的那一刻, 导致 `Rebuild` 被延后而不是
        // 漏判 (两者数值接近, 必须分开判断, 不能合并成一次判断)。
        let should_probe = match self.last_probe_epoch_ms {
            None => true,
            Some(last) => now - last >= self.check_interval_ms,
        };

        if !should_probe {
            return self.check_pending_expiry(now, None);
        }

        self.last_probe_epoch_ms = Some(now);
        let current = Version {
            db: db.db_version(),
            prefs: prefs.prefs_version(),
            day: clock.today(),
        };

        let changed = match &self.last_version {
            None => false, // 冷启动首次探测只确立基线, 不算"变化"。
            Some(prev) => *prev != current,
        };

        if changed {
            // 期间又变: 不论原先是否已有在等待的计时器, 都以这一刻重新计时
            // (对位"连续三次变化只重算一次"——第三次变化把前两次的计时器
            // 都作废, 只有最后这次之后静默 debounce_ms 才真正重建)。
            self.pending_since_epoch_ms = Some(now);
        }
        self.last_version = Some(current);

        self.check_pending_expiry(now, Some(changed))
    }

    /// 合并计时器是否到期。`just_changed` 为 `None` 表示本次调用被探测节流
    /// 跳过 (未读新版本), 仍需检查已有计时器是否到期; `Some(_)` 表示本次
    /// 调用确实做了探测, 用来避免"同一帧刚启动计时器又立刻判定到期"
    /// (两者时刻相同, `now - pending_since == 0 < debounce_ms`, 天然不会
    /// 误判, 这里显式区分只是让语义更清楚)。
    fn check_pending_expiry(&mut self, now: i64, _just_changed: Option<bool>) -> HostAction {
        match self.pending_since_epoch_ms {
            Some(since) if now - since >= self.debounce_ms => {
                self.pending_since_epoch_ms = None;
                HostAction::Rebuild
            }
            _ => HostAction::None,
        }
    }

    /// 下一次最晚应被唤醒的时刻 (epoch ms), 供调用方在空闲时安排下一次
    /// 重绘/`poll` 调用。取"合并计时器到期时刻"与"下一次允许探测的时刻"
    /// 两者中较早的一个 (哪个先到就该醒来做哪件事); 从未探测过时返回
    /// `None` (= 应立即调用一次 `poll`, 不必等待)。
    pub fn next_wake_epoch_ms(&self) -> Option<i64> {
        let next_probe = self
            .last_probe_epoch_ms
            .map(|last| last + self.check_interval_ms)?;
        match self.pending_since_epoch_ms {
            Some(since) => Some(next_probe.min(since + self.debounce_ms)),
            None => Some(next_probe),
        }
    }
}

impl Default for ReminderHost {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeClock {
        epoch_ms: Cell<i64>,
        today: Cell<NaiveDate>,
    }

    impl FakeClock {
        fn new(epoch_ms: i64, today: NaiveDate) -> Self {
            Self {
                epoch_ms: Cell::new(epoch_ms),
                today: Cell::new(today),
            }
        }
        fn advance(&self, delta_ms: i64) {
            self.epoch_ms.set(self.epoch_ms.get() + delta_ms);
        }
        fn set_today(&self, day: NaiveDate) {
            self.today.set(day);
        }
    }

    impl Clock for FakeClock {
        fn now_epoch_ms(&self) -> i64 {
            self.epoch_ms.get()
        }
        fn today(&self) -> NaiveDate {
            self.today.get()
        }
    }

    /// 假数据库探针: 可外部设置版本, 同时计数被真正读取 (`db_version`)
    /// 的次数, 用来验证"探测节流"/"没有变化时不重复读"。
    struct CountingDbProbe {
        version: Cell<DbVersion>,
        reads: Cell<u32>,
    }

    impl CountingDbProbe {
        fn new() -> Self {
            Self {
                version: Cell::new(DbVersion::default()),
                reads: Cell::new(0),
            }
        }
        fn bump_total_changes(&self) {
            let mut v = self.version.get();
            v.total_changes += 1;
            self.version.set(v);
        }
        fn reads(&self) -> u32 {
            self.reads.get()
        }
    }

    impl DbVersionProbe for CountingDbProbe {
        fn db_version(&self) -> DbVersion {
            self.reads.set(self.reads.get() + 1);
            self.version.get()
        }
    }

    fn fixed_prefs() -> PrefsSnapshot {
        PrefsSnapshot {
            reminder_enabled: true,
            daily_reminder_enabled: false,
            daily_reminder_time: "07:30".to_string(),
            today_reminder_enabled: false,
            tomorrow_reminder_enabled: true,
            tomorrow_reminder_time: "21:00".to_string(),
            before_class_enabled: true,
            before_class_minutes: 10,
            class_dnd_enabled: false,
            holiday_grey_holiday: true,
            holiday_grey_weekend: true,
            holiday_ignore_workday: false,
            holiday_reminder_rules_enabled: true,
            holiday_reminder_public_holiday_enabled: true,
            holiday_reminder_transfer_holiday_enabled: true,
            holiday_reminder_makeup_workday_enabled: true,
            holiday_reminder_ordinary_weekend_enabled: true,
        }
    }

    struct CountingPrefsProbe {
        snapshot: Cell<Option<()>>, // 占位, 真正状态在 FakeHarness 里按需覆盖
        value: std::cell::RefCell<PrefsSnapshot>,
        reads: Cell<u32>,
    }

    impl CountingPrefsProbe {
        fn new(initial: PrefsSnapshot) -> Self {
            Self {
                snapshot: Cell::new(None),
                value: std::cell::RefCell::new(initial),
                reads: Cell::new(0),
            }
        }
        fn set(&self, v: PrefsSnapshot) {
            *self.value.borrow_mut() = v;
        }
        fn reads(&self) -> u32 {
            self.reads.get()
        }
    }

    impl PrefsVersionProbe for CountingPrefsProbe {
        fn prefs_version(&self) -> PrefsSnapshot {
            self.reads.set(self.reads.get() + 1);
            let _ = &self.snapshot;
            self.value.borrow().clone()
        }
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// 连续三次变化 (每次间隔小于合并窗口) 只重算一次: 第三次变化之后
    /// 静默满 300ms 才应该看到唯一一次 `Rebuild`。
    #[test]
    fn three_quick_changes_rebuild_once() {
        let clock = FakeClock::new(0, day(2026, 10, 7));
        let db = CountingDbProbe::new();
        let prefs = CountingPrefsProbe::new(fixed_prefs());
        let mut host = ReminderHost::new();

        // 基线探测 (冷启动, 不算变化)。
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        // 第一次变化。
        clock.advance(260);
        db.bump_total_changes();
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        // 第二次变化, 在第一次的 300ms 合并窗口内 (重置计时)。
        clock.advance(260);
        db.bump_total_changes();
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        // 第三次变化, 同样在窗口内 (再次重置计时)。
        clock.advance(260);
        db.bump_total_changes();
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        // 第三次之后只过了 260ms (< 300ms), 还不该重建。
        clock.advance(260);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        // 再过 50ms, 累计 310ms >= 300ms, 且期间没有新变化, 应该重建一次。
        clock.advance(50);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::Rebuild);

        // 之后保持不变, 不应该再次重建。
        clock.advance(1000);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);
    }

    /// 没有变化时, 探测本身仍按 250ms 节流 (不是每帧都读), 且全程不触发
    /// `Rebuild`, 用计数验证探针没有被过度读取。
    #[test]
    fn no_change_throttles_probing_and_never_rebuilds() {
        let clock = FakeClock::new(0, day(2026, 10, 7));
        let db = CountingDbProbe::new();
        let prefs = CountingPrefsProbe::new(fixed_prefs());
        let mut host = ReminderHost::new();

        // 10 次 "每帧调用" (每次只过 10ms, 远小于 250ms 探测间隔)。
        for _ in 0..10 {
            clock.advance(10);
            assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);
        }
        // 10 次 * 10ms = 100ms < 250ms, 除了冷启动那一次基线探测, 不应该再
        // 真正读过 db/prefs 探针。
        assert_eq!(db.reads(), 1);
        assert_eq!(prefs.reads(), 1);

        // 再过去到第 250ms 边界之外, 触发第二次真正探测, 但版本仍未变,
        // 依旧不重建。
        clock.advance(200); // 累计 300ms
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);
        assert_eq!(db.reads(), 2);
        assert_eq!(prefs.reads(), 2);
    }

    /// 跨天 (`Clock::today` 变化) 与数据版本变化同等对待, 经过同一条合并
    /// 计时器后触发一次重建。
    #[test]
    fn day_rollover_triggers_rebuild() {
        let clock = FakeClock::new(0, day(2026, 10, 7));
        let db = CountingDbProbe::new();
        let prefs = CountingPrefsProbe::new(fixed_prefs());
        let mut host = ReminderHost::new();

        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None); // 基线

        clock.advance(260);
        clock.set_today(day(2026, 10, 8)); // 跨天, 数据库/偏好都没变。
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        clock.advance(300);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::Rebuild);
    }

    /// 设置 (偏好快照) 变化触发重算, 与数据库变化走同一条合并路径。
    #[test]
    fn prefs_change_triggers_rebuild() {
        let clock = FakeClock::new(0, day(2026, 10, 7));
        let db = CountingDbProbe::new();
        let prefs = CountingPrefsProbe::new(fixed_prefs());
        let mut host = ReminderHost::new();

        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None); // 基线

        clock.advance(260);
        let mut changed = fixed_prefs();
        changed.before_class_minutes = 15; // 提醒设置页修改分钟数。
        prefs.set(changed);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);

        clock.advance(300);
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::Rebuild);
    }

    /// `next_wake_epoch_ms`: 有在等待中的合并计时器时, 应该早于下一次
    /// 探测间隔就被唤醒 (取两者较早者)。
    #[test]
    fn next_wake_prefers_earlier_of_probe_and_debounce() {
        let clock = FakeClock::new(0, day(2026, 10, 7));
        let db = CountingDbProbe::new();
        let prefs = CountingPrefsProbe::new(fixed_prefs());
        let mut host = ReminderHost::new();

        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);
        assert_eq!(host.next_wake_epoch_ms(), Some(250)); // 还没有变化。

        clock.advance(260);
        db.bump_total_changes();
        assert_eq!(host.poll(&clock, &db, &prefs), HostAction::None);
        // 合并窗口到期时刻 260+300=560, 早于下一次探测时刻 260+250=510?
        // 510 < 560, 取较早者 510。
        assert_eq!(host.next_wake_epoch_ms(), Some(510));
    }
}
