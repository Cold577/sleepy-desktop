//! 批 9(parity-export-target): `ExportScreen.kt` 顶部目标卡 + 课表七项集合落地
//! (G10-050 整页外壳/空态/顶部目标卡/选择框, G10-051 课表七项集合与顺序)。
//! 基线冻结 b356e2349:
//! - :104-119 目标本地选择(exportTableId/exportPeriodTableId, 不污染全局
//!   selectedTableId); effectiveId = periodTable 选中时 null, 否则
//!   exportTableId ?: state.selectedTableId。
//! - :121-134 课程来源: 当前表直接用已观察 state.courses; 其它表在选中时
//!   现读一次 repository.getCourses(id)。
//! - :173-186 空态三条件同时成立(table==null && selectedPeriodTable==null
//!   && allPeriodTables.isEmpty())才显示 export_no_table。
//! - :186-243 顶部目标卡(经典/液态玻璃形态; Glasmio 分支本机不表达):
//!   标题取当前目标名, 副标题课表分支「N 门课程 · 开学 yyyy-MM-dd」,
//!   作息表分支「作息表 · N 节/天」。
//! - :286-394 settings_export_sharing 四项(网页链接/原生文件/分享文本/JSON);
//!   :396-447 settings_export_calendar_assistants 三项(日历导入/ICS/小爱)。
//! - :461-523 选择框(全部课表, 分隔线, 全部作息表; PickerRow 选中态)。
//!
//! 不在本批: G10-052(作息表导出两项的落盘通道, 核心生成器
//! `export_period_table_share_text`/`export_period_table_json` 已在
//! `sleepy-core` 就位, 本批只接读; 真正落盘/分享通道归 G10-055)、
//! G10-053(系统日历导入权限状态机, 按 MASTER_LEDGER_v2:251 有意不移植,
//! 入口文案保留但点击只提示改走 ICS)、G10-054(小爱课程表深链, 入口保留,
//! 点击提示待实现)。
//!
//! main.rs/jw_login/school_select.rs/sleepy-jw 本批禁止触碰: `Subpage::Export`
//! 分发点与 `paint_mine_route`→ 本页的入口已由既有代码接好(main.rs:3610),
//! 但 `MineRoute` 尚无 `Export` 变体、我的页菜单也没有对应入口项
//! (model.rs/main.rs 菜单渲染均不在本批范围), 因此本页当前只能被测试或
//! 其它已持有 `Subpage` 入栈能力的调用方直接 push 到达, 还缺“我的页菜单
//! 入口”这一处接线。

use crate::{styled_label, ShellApp};
use sleepy_app::screens::today::share::{
    share_file_name, share_payload, share_stamp, ShareError, ShareFormat, ShareLinkEncoder,
    SharePayload,
};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::TypeToken;
use sleepy_core::model::{Course, PeriodTable, TimeTable};

/// strings.xml:348。
const EXPORT_TITLE: &str = "导出课表/作息表";
/// strings.xml:349。
const EXPORT_NO_TABLE: &str = "暂无可导出的课表";
/// strings.xml:350。
const EXPORT_PICK_TABLE: &str = "选择要导出的课表";
/// strings.xml:351。
const EXPORT_CURRENT_TABLE_BADGE: &str = "当前课表";
/// strings.xml:1004。
const PERIOD_TABLES_TITLE: &str = "作息表";
/// strings.xml:1027 `%1$d 节/天`。
fn period_table_nodes_count(n: i32) -> String {
    format!("{n} 节/天")
}
/// strings.xml:352 `%1$d 门课程`。
fn export_course_count(n: usize) -> String {
    format!("{n} 门课程")
}
/// strings.xml:353 `开学 %1$s`。
fn export_start_date(date: &str) -> String {
    format!("开学 {date}")
}

/// settings_widget_misc.xml:8。
const SETTINGS_EXPORT_SHARING: &str = "分享";
/// settings_widget_misc.xml:9。
const SETTINGS_EXPORT_CALENDAR_ASSISTANTS: &str = "日历与助手";

/// 课表七项(G10-051): 分享组四项 + 日历与助手组三项, 顺序为安卓源序。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleExportEntry {
    /// :286-312 export_web_link_title/subtitle。
    WebLink,
    /// :313-345 settings_export_native_file_title/sub。
    NativeFile,
    /// :346-362 export_share_title/subtitle。
    ShareText,
    /// :363-378 export_json_title/subtitle。
    WakeUpJson,
    /// :396-421 calendar_import_title + subtitle/loading。
    CalendarImport,
    /// :422-436 export_ics_title/subtitle。
    Ics,
    /// :437-452 export_xiaoai_title/subtitle。
    Xiaoai,
}

/// 作息表两项(G10-052 范围之外, 本批只登记条目集, 核心生成器已就位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodTableExportEntry {
    /// :245-263 period_table_share_native_title/sub。
    NativeShare,
    /// :264-283 period_table_share_json_title/sub。
    Json,
}

/// 入口展示文案(标题/副标题, 分组标题归调用方按顺序插入)。
pub struct EntryText {
    pub title: &'static str,
    pub subtitle: &'static str,
}

impl ScheduleExportEntry {
    /// 顺序不变量(:286-447): 先分享组四项, 再日历与助手组三项。
    pub const ORDER: [ScheduleExportEntry; 7] = [
        ScheduleExportEntry::WebLink,
        ScheduleExportEntry::NativeFile,
        ScheduleExportEntry::ShareText,
        ScheduleExportEntry::WakeUpJson,
        ScheduleExportEntry::CalendarImport,
        ScheduleExportEntry::Ics,
        ScheduleExportEntry::Xiaoai,
    ];

    /// 分组标题(settingsSection 分段; 第一项前插入对应组标题)。
    pub fn group_title(self) -> Option<&'static str> {
        match self {
            ScheduleExportEntry::WebLink => Some(SETTINGS_EXPORT_SHARING),
            ScheduleExportEntry::CalendarImport => Some(SETTINGS_EXPORT_CALENDAR_ASSISTANTS),
            _ => None,
        }
    }

    /// 文案(strings.xml :242-370; calendar_import 副标题按加载态二态, 这里
    /// 取非加载稳态 calendar_import_subtitle, 加载态由调用方按需覆盖)。
    pub fn text(self) -> EntryText {
        match self {
            ScheduleExportEntry::WebLink => EntryText {
                title: "分享网页预览链接",
                subtitle: "生成加密链接，打开即在 Sleepy Web 预览课表",
            },
            ScheduleExportEntry::NativeFile => EntryText {
                title: "课表原生文件",
                subtitle:
                    "分享这张课表及其作息；如需全部课表、偏好与小组件配置，请使用备份与恢复。",
            },
            ScheduleExportEntry::ShareText => EntryText {
                title: "分享文本",
                subtitle: "短文本格式，可粘贴到任何聊天工具",
            },
            ScheduleExportEntry::WakeUpJson => EntryText {
                title: "WakeUp 兼容 JSON",
                subtitle: "完整课表结构，可被 WakeUp 课表等同类 App 直接导入",
            },
            ScheduleExportEntry::CalendarImport => EntryText {
                title: "添加到系统日历",
                subtitle: "选择日历与课程范围，预览后添加",
            },
            ScheduleExportEntry::Ics => EntryText {
                title: "ICS 日历",
                subtitle: "标准 iCalendar 格式，可导入系统日历 / Google / Apple Calendar",
            },
            ScheduleExportEntry::Xiaoai => EntryText {
                title: "小爱课程表",
                subtitle: "本地准备课表后交给小爱 App 预览并导入",
            },
        }
    }
}

impl PeriodTableExportEntry {
    pub const ORDER: [PeriodTableExportEntry; 2] = [
        PeriodTableExportEntry::NativeShare,
        PeriodTableExportEntry::Json,
    ];

    pub fn text(self) -> EntryText {
        match self {
            PeriodTableExportEntry::NativeShare => EntryText {
                title: "Sleepy 原生格式",
                subtitle: "纯作息分享·其他 Sleepy 可导入",
            },
            PeriodTableExportEntry::Json => EntryText {
                title: "JSON 格式",
                subtitle: "节次时间数据·通用格式",
            },
        }
    }
}

/// 顶部目标卡当前目标(:104-119 effectiveId 决策的桌面对位)。
#[derive(Debug, Clone, PartialEq)]
pub enum ExportTarget {
    Schedule(TimeTable),
    PeriodTable(PeriodTable),
    None,
}

/// effectiveId 决策(:108): periodTable 选中时课表分支恒 null。
pub fn resolve_effective_table_id(
    export_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    selected_table_id: Option<i64>,
) -> Option<i64> {
    if export_period_table_id.is_some() {
        None
    } else {
        export_table_id.or(selected_table_id)
    }
}

/// 目标解析(:109-119 table/selectedPeriodTable)。
pub fn resolve_target(
    tables: &[TimeTable],
    period_tables: &[PeriodTable],
    effective_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    current_table: Option<&TimeTable>,
) -> ExportTarget {
    if let Some(pid) = export_period_table_id {
        if let Some(pt) = period_tables.iter().find(|p| p.id == pid) {
            return ExportTarget::PeriodTable(pt.clone());
        }
    }
    let table = effective_table_id
        .and_then(|id| tables.iter().find(|t| t.id == id))
        .or(current_table);
    match table {
        Some(t) => ExportTarget::Schedule(t.clone()),
        None => ExportTarget::None,
    }
}

/// 空态条件(:173): 课表与作息表均不存在。
pub fn is_empty_state(target: &ExportTarget, period_tables: &[PeriodTable]) -> bool {
    matches!(target, ExportTarget::None) && period_tables.is_empty()
}

/// 顶部目标卡副标题(:196-235)。
pub fn top_card_subtitle(target: &ExportTarget, courses_len: usize) -> String {
    match target {
        ExportTarget::PeriodTable(pt) => format!(
            "{PERIOD_TABLES_TITLE} · {}",
            period_table_nodes_count(pt.nodes_per_day)
        ),
        ExportTarget::Schedule(t) => format!(
            "{} · {}",
            export_course_count(courses_len),
            export_start_date(&t.start_date)
        ),
        ExportTarget::None => String::new(),
    }
}

/// 顶部目标卡标题(:188/:213)。
pub fn top_card_title(target: &ExportTarget) -> &str {
    match target {
        ExportTarget::PeriodTable(pt) => &pt.name,
        ExportTarget::Schedule(t) => &t.name,
        ExportTarget::None => "",
    }
}

/// 会话态(egui 持久内存持有, 不写入 ShellApp, 对位 Compose 本地 remember)。
#[derive(Debug, Clone, Default, PartialEq)]
struct ExportPageState {
    export_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    show_picker: bool,
    /// 最近一次导出结果的只读展示(文本载荷直接展示可复制; 文件载荷展示
    /// 待写路径, 写盘通道归 G10-055, 本批仅提供路径输入+写入动作)。
    pending: Option<PendingExport>,
    pending_path: String,
    status: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum PendingExport {
    Text { content: String },
    File { file_name: String, content: String },
}

fn state_id() -> egui::Id {
    egui::Id::unique("route_seam_export_page_state")
}

fn load_state(ctx: &egui::Context) -> ExportPageState {
    ctx.data_mut(|d| {
        d.get_temp::<ExportPageState>(state_id())
            .unwrap_or_default()
    })
}

fn store_state(ctx: &egui::Context, state: ExportPageState) {
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
}

/// core::share::encode_link 注入接缝实现(main.rs::run_share 同款单点,
/// 本页独立持有一份避免跨文件依赖 main.rs 私有项)。
struct CoreLinkEncoder;
impl ShareLinkEncoder for CoreLinkEncoder {
    fn encode_link(&self, raw_body: &str) -> Result<String, String> {
        sleepy_core::share::encode_link(raw_body, sleepy_core::share::SHARE_LINK_BASE_URL)
            .map_err(|e| e.to_string())
    }
}

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let mut state = load_state(ui.ctx());

    let tables = app.pipeline.tables().to_vec();
    let period_tables = app.repo.get_all_period_tables();
    let selected_table_id = app.pipeline.selected_table_id();

    let effective_id = resolve_effective_table_id(
        state.export_table_id,
        state.export_period_table_id,
        selected_table_id,
    );
    let target = resolve_target(
        &tables,
        &period_tables,
        effective_id,
        state.export_period_table_id,
        app.pipeline.current_table(),
    );

    // :121-134 课程来源: 当前表用已观察数据, 其它表现读一次(无网络, 纯本地
    // 数据库读, 与 Compose 版 withContext(Dispatchers.IO) 效果等价)。
    let courses: Vec<Course> = match &target {
        ExportTarget::Schedule(t) => {
            if Some(t.id) == selected_table_id {
                app.pipeline.courses().to_vec()
            } else {
                app.repo.get_courses(t.id)
            }
        }
        _ => Vec::new(),
    };

    styled_label(ui, EXPORT_TITLE, TypeToken::TitleMedium, scheme.on_surface);
    ui.add_space(8.0);

    if is_empty_state(&target, &period_tables) {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            styled_label(
                ui,
                EXPORT_NO_TABLE,
                TypeToken::BodyMedium,
                scheme.on_surface_variant,
            );
        });
        store_state(ui.ctx(), state);
        return;
    }

    // 顶部目标卡(:186-243 经典形态; 液态玻璃视觉差异本批不表达)。
    egui::Frame::NONE
        .fill(scheme.primary_container)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                styled_label(
                    ui,
                    top_card_title(&target),
                    TypeToken::TitleMedium,
                    scheme.on_primary_container,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Label::new("⌄").sense(egui::Sense::click()))
                        .on_hover_text(EXPORT_PICK_TABLE)
                        .clicked()
                    {
                        state.show_picker = true;
                    }
                });
            });
            ui.add_space(4.0);
            styled_label(
                ui,
                &top_card_subtitle(&target, courses.len()),
                TypeToken::BodyMedium,
                scheme.on_primary_container,
            );
        });
    if ui
        .interact(
            ui.min_rect(),
            ui.scope_id().with("export_top_card_click"),
            egui::Sense::click(),
        )
        .clicked()
    {
        state.show_picker = true;
    }

    ui.add_space(12.0);

    match &target {
        ExportTarget::PeriodTable(pt) => {
            paint_period_table_group(ui, scheme, &mut state, pt, app.data_now());
        }
        ExportTarget::Schedule(table) => {
            paint_schedule_groups(ui, scheme, app, &mut state, table, &courses, &period_tables);
        }
        ExportTarget::None => {}
    }

    if let Some(status) = state.status.clone() {
        ui.add_space(8.0);
        styled_label(ui, &status, TypeToken::BodySmall, scheme.on_surface_variant);
    }

    if let Some(pending) = state.pending.clone() {
        paint_pending_export(ui, scheme, &mut state, &pending);
    }

    if state.show_picker {
        paint_table_picker(
            ui,
            scheme,
            &mut state,
            &tables,
            &period_tables,
            selected_table_id,
            effective_id,
        );
    }

    store_state(ui.ctx(), state);
}

fn paint_period_table_group(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ExportPageState,
    pt: &PeriodTable,
    now_local: chrono::NaiveDateTime,
) {
    egui::Frame::NONE
        .fill(scheme.surface_container)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (idx, entry) in PeriodTableExportEntry::ORDER.into_iter().enumerate() {
                if idx > 0 {
                    ui.separator();
                }
                let text = entry.text();
                if paint_item_row(ui, scheme, text.title, text.subtitle) {
                    let stamp = share_stamp(now_local);
                    let (file_name, content) = period_table_export_payload(entry, pt, &stamp);
                    state.pending = Some(PendingExport::File { file_name, content });
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn paint_schedule_groups(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    app: &ShellApp,
    state: &mut ExportPageState,
    table: &TimeTable,
    courses: &[Course],
    period_tables: &[PeriodTable],
) {
    let now_local = app.data_now();
    let now_utc = chrono::Utc::now();
    let transfers = app.pipeline.transfers().to_vec();
    let bound_period = table
        .period_table_id
        .and_then(|id| period_tables.iter().find(|p| p.id == id));

    for entry in ScheduleExportEntry::ORDER {
        if let Some(title) = entry.group_title() {
            ui.add_space(4.0);
            styled_label(ui, title, TypeToken::LabelSmall, scheme.on_surface_variant);
            ui.add_space(4.0);
        }
        let text = entry.text();
        let clicked = paint_item_row(ui, scheme, text.title, text.subtitle);
        if !clicked {
            continue;
        }
        match entry {
            ScheduleExportEntry::WebLink => {
                match share_payload(
                    ShareFormat::WebLink,
                    table,
                    courses,
                    &[],
                    now_local,
                    now_utc,
                    Some(&CoreLinkEncoder),
                ) {
                    Ok(SharePayload::Text { content, .. }) => {
                        state.pending = Some(PendingExport::Text { content });
                        state.status = None;
                    }
                    Ok(SharePayload::File { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::NativeFile => {
                let content = sleepy_core::format::native_exporter::export_file(
                    &table.name,
                    &table.start_date,
                    table.max_week,
                    table.nodes_per_day,
                    &table.time_json,
                    courses,
                    bound_period
                        .map(
                            |p| sleepy_core::format::native_exporter::PeriodTableExport {
                                id: p.id,
                                name: p.name.clone(),
                                nodes_per_day: p.nodes_per_day,
                                time_json: p.time_json.clone(),
                            },
                        )
                        .as_ref(),
                    &table.import_source_json,
                    &table.jw_school_source_json,
                );
                let stamp = share_stamp(now_local);
                state.pending = Some(PendingExport::File {
                    file_name: share_file_name(&table.name, &stamp, "sleepy"),
                    content,
                });
                state.status = None;
            }
            ScheduleExportEntry::ShareText => {
                match share_payload(
                    ShareFormat::ShareText,
                    table,
                    courses,
                    &[],
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::Text { content, .. }) => {
                        state.pending = Some(PendingExport::Text { content });
                        state.status = None;
                    }
                    Ok(SharePayload::File { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::WakeUpJson => {
                match share_payload(
                    ShareFormat::WakeUpJson,
                    table,
                    courses,
                    &[],
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::File {
                        file_name, content, ..
                    }) => {
                        state.pending = Some(PendingExport::File { file_name, content });
                        state.status = None;
                    }
                    Ok(SharePayload::Text { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::CalendarImport => {
                // G10-053: 有意不移植(MASTER_LEDGER_v2:251), 改走 ICS 导出。
                state.status =
                    Some("系统日历导入未迁移，请改用下方「ICS 日历」导出后手动导入。".to_string());
            }
            ScheduleExportEntry::Ics => {
                match share_payload(
                    ShareFormat::Ics,
                    table,
                    courses,
                    &transfers,
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::File {
                        file_name, content, ..
                    }) => {
                        state.pending = Some(PendingExport::File { file_name, content });
                        state.status = None;
                    }
                    Ok(SharePayload::Text { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::Xiaoai => {
                // G10-054: 小爱课程表深链待实现(不在本批范围)。
                state.status = Some("小爱课程表导入尚未实现(G10-054, 待后续批次)。".to_string());
            }
        }
    }
}

fn format_share_error(err: &ShareError) -> String {
    err.to_string()
}

/// 由条目生成待导出内容(作息表两项共用, C09g 第 5 步): 文件名走
/// `share_file_name`, 内容走 `sleepy_core::format::native_exporter` 对应
/// 导出器。本列表页的作息表导出组与编辑页分享面板
/// (`route_seam::period_edit`)共用本函数, 不各自一份。
pub(super) fn period_table_export_payload(
    entry: PeriodTableExportEntry,
    pt: &PeriodTable,
    stamp: &str,
) -> (String, String) {
    match entry {
        PeriodTableExportEntry::NativeShare => {
            let content = sleepy_core::format::native_exporter::export_period_table_share_text(pt);
            (share_file_name(&pt.name, stamp, "sleepy"), content)
        }
        PeriodTableExportEntry::Json => {
            let content = sleepy_core::format::native_exporter::export_period_table_json(pt);
            (share_file_name(&pt.name, stamp, "json"), content)
        }
    }
}

/// 待导出文件写入结果(成功/失败两态); 取消不经过本函数, 不产生提示
/// (与安卓 PeriodTableShareSheet 同口径: 面板不自动关闭, 用户主动取消零提示)。
pub(super) enum PendingExportWriteOutcome {
    Saved(String),
    Failed(String),
}

/// 处理待导出内容(落盘, C09g 第 5 步共用点): `paint_pending_export` 的
/// "写入文件"按钮与编辑页分享面板共用同一条写入路径, 提示文案口径一致。
pub(super) fn write_pending_export_file(path: &str, content: &str) -> PendingExportWriteOutcome {
    match write_export_file(path, content) {
        Ok(()) => PendingExportWriteOutcome::Saved(format!("已保存到 {path}")),
        Err(err) => PendingExportWriteOutcome::Failed(format!("导出失败：{err}")),
    }
}

/// 待导出文件的默认落盘路径(Downloads 目录对位); `pub(super)` 供分享面板
/// 预填路径框, 同 `default_save_path` 口径。
pub(super) fn default_pending_save_path(file_name: &str) -> String {
    default_save_path(file_name)
}

/// 条目行(:583-629 经典形态 Row); 返回是否本帧被点击。`pub(super)`:
/// `route_seam::period_edit` 分享面板复用同一行绘制(C09g 第 5 步), 避免
/// 另起一份。
pub(super) fn paint_item_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    subtitle: &str,
) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                styled_label(ui, title, TypeToken::BodyMedium, scheme.on_surface);
                styled_label(
                    ui,
                    subtitle,
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            });
            let resp = ui.interact(
                ui.min_rect(),
                ui.scope_id().with(("export_item", title)),
                egui::Sense::click(),
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    clicked
}

fn paint_pending_export(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ExportPageState,
    pending: &PendingExport,
) {
    ui.add_space(8.0);
    egui::Frame::NONE
        .fill(scheme.surface_container_high)
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match pending {
                PendingExport::Text { content } => {
                    styled_label(
                        ui,
                        "导出内容(可全选复制)：",
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    let mut text = content.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .desired_rows(6)
                            .interactive(false),
                    );
                    if ui.button("关闭").clicked() {
                        state.pending = None;
                    }
                }
                PendingExport::File { file_name, content } => {
                    styled_label(
                        ui,
                        &format!("已生成文件：{file_name}（{} 字节）", content.len()),
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    sleepy_app::render::filled_text_field::filled_text_field(
                        ui,
                        scheme,
                        &mut state.pending_path,
                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                            label: Some(&sleepy_app::render::strings::resolve_string(
                                "desktop_save_path",
                            )),
                            width: Some(360.0),
                            ..Default::default()
                        },
                    );
                    if state.pending_path.trim().is_empty() {
                        state.pending_path = default_save_path(file_name);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("写入文件").clicked() {
                            match write_pending_export_file(&state.pending_path, content) {
                                PendingExportWriteOutcome::Saved(msg) => {
                                    state.status = Some(msg);
                                    state.pending = None;
                                    state.pending_path.clear();
                                }
                                PendingExportWriteOutcome::Failed(msg) => {
                                    state.status = Some(msg);
                                }
                            }
                        }
                        if ui.button("取消").clicked() {
                            state.pending = None;
                            state.pending_path.clear();
                        }
                    });
                }
            }
        });
}

/// export_saved_to(%1$s=文件名) 的桌面落盘默认路径(Downloads 目录对位)。
fn default_save_path(file_name: &str) -> String {
    let dir = dirs::download_dir()
        .filter(|p| p.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_default();
    dir.join(file_name).display().to_string()
}

/// 通用文件写入(export_failed 对位错误通道)。本机专用小函数, 不复用
/// `CalendarSave`(其字段语义限定日历事件计数, 对非日历文件不适配)。
fn write_export_file(path: &str, content: &str) -> std::io::Result<()> {
    use std::io::Write;
    let path = std::path::Path::new(path);
    if !path.is_absolute() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "请输入完整路径",
        ));
    }
    let mut file = std::fs::File::create(path)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()
}

#[allow(clippy::too_many_arguments)]
fn paint_table_picker(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ExportPageState,
    tables: &[TimeTable],
    period_tables: &[PeriodTable],
    selected_table_id: Option<i64>,
    effective_id: Option<i64>,
) {
    let mut open = true;
    egui::Window::new(EXPORT_PICK_TABLE)
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for t in tables {
                        let is_selected =
                            state.export_period_table_id.is_none() && Some(t.id) == effective_id;
                        let badge =
                            (Some(t.id) == selected_table_id).then_some(EXPORT_CURRENT_TABLE_BADGE);
                        if paint_picker_row(ui, scheme, &t.name, badge, is_selected) {
                            state.export_period_table_id = None;
                            state.export_table_id = Some(t.id);
                            state.show_picker = false;
                        }
                    }
                    if !period_tables.is_empty() {
                        ui.separator();
                    }
                    for pt in period_tables {
                        let is_selected = state.export_period_table_id == Some(pt.id);
                        if paint_picker_row(
                            ui,
                            scheme,
                            &pt.name,
                            Some(PERIOD_TABLES_TITLE),
                            is_selected,
                        ) {
                            state.export_period_table_id = Some(pt.id);
                            state.export_table_id = None;
                            state.show_picker = false;
                        }
                    }
                });
        });
    if !open {
        state.show_picker = false;
    }
}

/// PickerRow(:530-567)。
fn paint_picker_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    subtitle: Option<&str>,
    is_selected: bool,
) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .fill(if is_selected {
            scheme.primary_container
        } else {
            scheme.surface_container
        })
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(8, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    styled_label(
                        ui,
                        title,
                        TypeToken::BodyMedium,
                        if is_selected {
                            scheme.on_primary_container
                        } else {
                            scheme.on_surface
                        },
                    );
                    if let Some(subtitle) = subtitle {
                        styled_label(
                            ui,
                            subtitle,
                            TypeToken::LabelSmall,
                            if is_selected {
                                scheme.on_primary_container
                            } else {
                                scheme.on_surface_variant
                            },
                        );
                    }
                });
                if is_selected {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        styled_label(ui, "✓", TypeToken::BodyMedium, scheme.primary);
                    });
                }
            });
            let resp = ui.interact(
                ui.min_rect(),
                ui.scope_id().with(("export_picker_row", title)),
                egui::Sense::click(),
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(id: i64, name: &str) -> TimeTable {
        TimeTable {
            id,
            name: name.into(),
            start_date: "2026-09-07".into(),
            max_week: 18,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
            ..TimeTable::default()
        }
    }

    fn period(id: i64, name: &str) -> PeriodTable {
        PeriodTable {
            id,
            name: name.into(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
            ..PeriodTable::default()
        }
    }

    /// :108 effectiveId: periodTable 选中时课表分支恒 null。
    #[test]
    fn effective_table_id_null_when_period_table_selected() {
        assert_eq!(None, resolve_effective_table_id(Some(3), Some(9), Some(1)));
    }

    /// :108 effectiveId: 未选 periodTable 时按 exportTableId ?: selectedTableId。
    #[test]
    fn effective_table_id_falls_back_to_selected() {
        assert_eq!(Some(1), resolve_effective_table_id(None, None, Some(1)));
        assert_eq!(Some(3), resolve_effective_table_id(Some(3), None, Some(1)));
    }

    /// :173 空态三条件同时成立才算空态; 无课表但有作息表时不算空态
    /// (G10-056 已核对一致的边界)。
    #[test]
    fn empty_state_requires_no_table_and_no_period_tables() {
        let periods = vec![period(1, "作息 A")];
        assert!(is_empty_state(&ExportTarget::None, &[]));
        assert!(!is_empty_state(&ExportTarget::None, &periods));
    }

    #[test]
    fn resolve_target_prefers_period_table_when_selected() {
        let tables = vec![table(1, "G5")];
        let periods = vec![period(9, "作息 A")];
        let target = resolve_target(&tables, &periods, None, Some(9), None);
        assert_eq!(ExportTarget::PeriodTable(periods[0].clone()), target);
    }

    #[test]
    fn resolve_target_falls_back_to_current_table() {
        let tables = vec![table(1, "G5")];
        let current = table(1, "G5");
        let target = resolve_target(&tables, &[], None, None, Some(&current));
        assert_eq!(ExportTarget::Schedule(table(1, "G5")), target);
    }

    #[test]
    fn resolve_target_none_when_nothing_matches() {
        let target = resolve_target(&[], &[], None, None, None);
        assert_eq!(ExportTarget::None, target);
    }

    /// :196-235 顶部目标卡副标题: 课表分支 vs 作息表分支。
    #[test]
    fn top_card_subtitle_schedule_branch() {
        let t = ExportTarget::Schedule(table(1, "G5"));
        assert_eq!("3 门课程 · 开学 2026-09-07", top_card_subtitle(&t, 3));
    }

    #[test]
    fn top_card_subtitle_period_table_branch() {
        let t = ExportTarget::PeriodTable(period(9, "作息 A"));
        assert_eq!("作息表 · 8 节/天", top_card_subtitle(&t, 0));
    }

    /// G10-051: 课表七项集合与顺序(分享组四项在前, 日历与助手组三项在后),
    /// 与顶栏分享 Sheet 五项是不同集合(ShareFormat 枚举只覆盖其中四项,
    /// 日历导入/小爱为导出页独有)。
    #[test]
    fn schedule_export_entry_order_matches_android_grouping() {
        assert_eq!(
            [
                ScheduleExportEntry::WebLink,
                ScheduleExportEntry::NativeFile,
                ScheduleExportEntry::ShareText,
                ScheduleExportEntry::WakeUpJson,
                ScheduleExportEntry::CalendarImport,
                ScheduleExportEntry::Ics,
                ScheduleExportEntry::Xiaoai,
            ],
            ScheduleExportEntry::ORDER
        );
        assert_eq!(
            Some(SETTINGS_EXPORT_SHARING),
            ScheduleExportEntry::WebLink.group_title()
        );
        assert_eq!(None, ScheduleExportEntry::NativeFile.group_title());
        assert_eq!(None, ScheduleExportEntry::ShareText.group_title());
        assert_eq!(None, ScheduleExportEntry::WakeUpJson.group_title());
        assert_eq!(
            Some(SETTINGS_EXPORT_CALENDAR_ASSISTANTS),
            ScheduleExportEntry::CalendarImport.group_title()
        );
        assert_eq!(None, ScheduleExportEntry::Ics.group_title());
        assert_eq!(None, ScheduleExportEntry::Xiaoai.group_title());
    }

    /// :286-388 条目文案逐项核对(strings.xml :242-378 / settings_widget_misc.xml :8-11)。
    #[test]
    fn schedule_export_entry_text_matches_strings_xml() {
        assert_eq!(
            "分享网页预览链接",
            ScheduleExportEntry::WebLink.text().title
        );
        assert_eq!("课表原生文件", ScheduleExportEntry::NativeFile.text().title);
        assert_eq!("分享文本", ScheduleExportEntry::ShareText.text().title);
        assert_eq!(
            "WakeUp 兼容 JSON",
            ScheduleExportEntry::WakeUpJson.text().title
        );
        assert_eq!(
            "添加到系统日历",
            ScheduleExportEntry::CalendarImport.text().title
        );
        assert_eq!("ICS 日历", ScheduleExportEntry::Ics.text().title);
        assert_eq!("小爱课程表", ScheduleExportEntry::Xiaoai.text().title);
    }

    /// :245-283 作息表两项文案(period_table_share_native_title/sub,
    /// period_table_share_json_title/sub)。
    #[test]
    fn period_table_export_entry_text_matches_strings_xml() {
        assert_eq!(
            "Sleepy 原生格式",
            PeriodTableExportEntry::NativeShare.text().title
        );
        assert_eq!(
            "纯作息分享·其他 Sleepy 可导入",
            PeriodTableExportEntry::NativeShare.text().subtitle
        );
        assert_eq!("JSON 格式", PeriodTableExportEntry::Json.text().title);
        assert_eq!(
            "节次时间数据·通用格式",
            PeriodTableExportEntry::Json.text().subtitle
        );
    }

    /// G10-052 核心生成器已在 sleepy-core 就位, 本页读取其输出字节不漂移。
    #[test]
    fn period_table_generators_are_reachable_from_export_page() {
        let pt = period(9, "作息 A");
        let text = sleepy_core::format::native_exporter::export_period_table_share_text(&pt);
        assert!(text.starts_with("【来自Sleepy】\n作息分享："));
        let json = sleepy_core::format::native_exporter::export_period_table_json(&pt);
        assert!(json.contains("startTime"));
    }

    /// C09g 第 5 步: `period_table_export_payload` 是编辑页分享面板与本页
    /// 列表组共用的唯一生成点——两项各自拿到扩展名正确的文件名, 内容与
    /// 核心生成器直接产出的字节一致(不在共用函数里二次加工)。
    #[test]
    fn period_table_export_payload_matches_core_generators_by_entry() {
        let pt = period(9, "作息 A");
        let stamp = "20261229_000000";

        let (native_name, native_content) =
            period_table_export_payload(PeriodTableExportEntry::NativeShare, &pt, stamp);
        assert!(native_name.ends_with(".sleepy"), "{native_name}");
        assert_eq!(
            native_content,
            sleepy_core::format::native_exporter::export_period_table_share_text(&pt)
        );

        let (json_name, json_content) =
            period_table_export_payload(PeriodTableExportEntry::Json, &pt, stamp);
        assert!(json_name.ends_with(".json"), "{json_name}");
        assert_eq!(
            json_content,
            sleepy_core::format::native_exporter::export_period_table_json(&pt)
        );
    }
}
