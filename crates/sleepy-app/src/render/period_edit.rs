//! 作息表编辑页(PeriodTableEditScreen.kt:95-513)绘制层。
//! 冻结基线 b356e2349。节次区复用 `TimeSlotEditor` 等价消费面
//! (render::manage::show_time_slot_editor, 与编辑课表页同款组件), 本页
//! period_options 传空 / selected_bind 传 None — 本页没有「作息表」第三
//! Tab(2026-09-20 用户拍板, aa23a443: 绑定只存在于课表→作息表单向)。
//!
//! 批次 10(parity-periods-editor)历史记录保留: G10-068/G10-069 判定 +
//! 折叠初值差异(:118 timeSlotsExpanded 默认 true, 与编辑课表页 :134 默认
//! false 不同源, 互不派生)。
//!
//! C09g 第 3 步接线完: 节次编辑(手动/自动两 Tab)、保存前预览
//! (`screens::manage::periods::{preview_scope_course_ids}` +
//! `sleepy_core::time_table::preview_period_table_change`)、删除三处的纯
//! 绘制/状态面在本文件; 仓库写入与弹窗 Modal 包裹留给 `route_seam::period_edit`
//! (main.rs 新增的 period_edit_* 方法持有 repo 访问权)。
//!
//! 分享(`PeriodTableShareSheet`, v1.0.56 T11)依赖平台级分享能力, 桌面尚无对应
//! 通道, 本批只保留 [`PeriodEditAction::Share`] 动作出口, 不绘制底部弹窗内容。
//!
//! C09g 第 4 步接线完: 复制(列表 `Copy(id)` 图标 + 本页复制图标共用本文件的
//! [`draw_period_copy_dialog`], 两处弹窗各自的 egui::Modal 包裹在
//! route_seam 侧); 命名撞名判定复用既有 [`check_period_copy_name`], 但本页
//! 门槛比安卓更严格(用户拍板): 去首尾空白后为空也不可点确认, 不止撞名。

use egui::Color32;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::time_table::{PeriodTablePreview, PeriodValidationResult, TimeSlotRow};
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::manage::{show_period_preview, show_time_slot_editor};
use crate::render::strings::resolve_string;
use crate::screens::manage::edit_table::{EditTableForm, TimeSlotEditorUiState};
use crate::screens::manage::periods::{
    check_period_copy_name, period_back_decision, period_delete_dialog, period_preview_display,
    prepare_period_save, PeriodBackDecision, PeriodCopyCheck, PeriodDeleteDialog,
    PeriodPreviewDisplay, PeriodPreviewPending,
};
use crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 弹窗标题行; 与 `render/time_picker_field.rs` 等文件同款的模块内私有
/// 小工具(各弹窗文件各自一份, 不跨文件共享, 本仓库既有约定)。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 页面状态(PeriodTableEditScreen.kt:106-135 remember 群)。
/// `time_slots_expanded` 默认 `true`(:118), 与编辑课表页的折叠默认 `false`
/// 语义不同, 两者互不共享初值(G10-069)。
/// 节次区复用编辑课表页同款 `EditTableForm`/`TimeSlotEditorUiState`
/// (C09g 第 3 步接线): 本页只用得上 `form.name`/`form.rows`/
/// `form.stored_config` 三个字段, `start_date`/`max_week_text`/
/// `baseline_*` 对作息表无意义, 恒留空。
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodEditState {
    pub table: PeriodTable,
    pub form: EditTableForm,
    pub editor: TimeSlotEditorUiState,
    pub time_slots_expanded: bool,
    pub error: Option<String>,
    pub unsaved_new: bool,
    pub saving: bool,
    pub pending: PeriodPreviewPending<PeriodTablePreview>,
    pub show_delete_confirm: bool,
    pub show_copy_dialog: bool,
    pub copy_name: String,
}

impl PeriodEditState {
    /// 以既有表进入编辑(:106-135); `unsaved_new`=true 对应"新建后直接进入"
    /// (管理页保证已存在于仓库, 本层不负责新建写库)。
    /// 智能配置从 `table.smart_config_json` 解码, 能 derive 当前行则原样
    /// 保留(issue#23 Task 4), 否则按行重推断; 不可推断留给调用方兜底
    /// (此处用最简默认: 总节数=行数下限 1, 起点取首行 start 或 08:00)。
    pub fn new(table: PeriodTable, rows: Vec<TimeSlotRow>, unsaved_new: bool) -> Self {
        let name = table.name.clone();
        let stored: Option<SmartPeriodConfig> = serde_json::from_str(&table.smart_config_json)
            .ok()
            .filter(|_| !table.smart_config_json.is_empty());
        let resolved =
            sleepy_jw::pipeline::smart_config::resolve_auto_period_config(&rows, stored.as_ref())
                .unwrap_or_else(|| SmartPeriodConfig {
                    total_periods: (rows.len() as i32).max(1),
                    start_time: rows
                        .first()
                        .map(|r| r.start.clone())
                        .filter(|s| !sleepy_core::format::kotlin_is_blank(s))
                        .unwrap_or_else(|| "08:00".to_owned()),
                    ..Default::default()
                });
        let form = EditTableForm {
            name,
            start_date: String::new(),
            max_week_text: String::new(),
            rows,
            stored_config: Some(resolved),
            baseline_time_json: String::new(),
            baseline_config_json: String::new(),
        };
        Self {
            table,
            form,
            editor: TimeSlotEditorUiState::default(),
            // :118 — 本页折叠默认展开, 与编辑课表页相反。
            time_slots_expanded: true,
            error: None,
            unsaved_new,
            saving: false,
            pending: PeriodPreviewPending {
                table: None,
                preview: None,
            },
            show_delete_confirm: false,
            show_copy_dialog: false,
            copy_name: String::new(),
        }
    }
}

/// 绘制面动作出口(:166-202、:299-328、:439-478、:488-513)。
/// 全部动作只登记意图, 写库/校验/预览计算仍走 `screens::manage::periods`
/// 已有的纯函数, 由接线批次(main.rs)消费。
#[derive(Debug, Clone, PartialEq)]
pub enum PeriodEditAction {
    Back,
    NameChanged(String),
    ToggleTimeSlots,
    RowsChanged(Vec<TimeSlotRow>),
    /// 保存按钮按下: 校验通过则产出待预览行(:299-328); 校验失败只设错误文案。
    RequestSave,
    ConfirmSave,
    CancelSave,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
    RequestCopy,
    ConfirmCopy,
    CancelCopy,
    /// 分享面板动作出口(v1.0.56 T11): 桌面暂无平台分享通道, 只登记意图。
    Share,
}

/// 整页绘制入口(main.rs 之外的消费面)。返回本帧产生的全部动作, 由调用方
/// (main.rs 的 `period_edit_*` 方法)按顺序应用到 [`PeriodEditState`] 与
/// 仓库副作用。节次区直接复用 `show_time_slot_editor`(写回 `state.form`
/// 内部完成, 本函数不用再单独产出 `RowsChanged`)。
pub fn draw_period_edit_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut PeriodEditState,
) -> Vec<PeriodEditAction> {
    let mut actions = Vec::new();

    egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            // 名称卡(:222-234)。
            let name_label = resolve_string("period_table_name_label");
            ui.label(&name_label);
            let mut name = state.form.name.clone();
            if ui.add(egui::TextEdit::singleline(&mut name)).changed() {
                actions.push(PeriodEditAction::NameChanged(name));
            }

            ui.separator();

            // 节次折叠卡(:238-285)。
            let header_label = format!(
                "{} · {}",
                resolve_string("n_periods").replacen("%1$d", &state.form.rows.len().to_string(), 1),
                if state.time_slots_expanded {
                    resolve_string("collapse")
                } else {
                    resolve_string("expand")
                }
            );
            if ui
                .add(egui::Button::new(header_label).fill(Color32::TRANSPARENT))
                .clicked()
            {
                actions.push(PeriodEditAction::ToggleTimeSlots);
            }
            if state.time_slots_expanded {
                // period_options 传空 + selected_bind 传 None: 本页没有
                // 「作息表」第三 Tab(2026-09-20 用户拍板), 只剩手动/自动两项。
                // 组件内部直接写回 state.form(行/智能配置), 产出的
                // SelectPeriodBind 动作在本页不可能出现, 原样丢弃。
                let _ = show_time_slot_editor(
                    ui,
                    scheme,
                    &mut state.form,
                    &mut state.editor,
                    &[],
                    None,
                );
            }

            if let Some(msg) = &state.error {
                ui.colored_label(scheme.error, msg.clone());
            }

            ui.separator();

            // 保存(:299-328): 安卓此按钮文案复用 edit_table_save, 桌面同口径。
            if ui
                .add(
                    egui::Button::new(resolve_string("edit_table_save"))
                        .fill(scheme.primary)
                        .corner_radius(corner_radius(ShapeToken::Large))
                        .min_size(egui::vec2(ui.available_width(), REGULAR_BUTTON_HEIGHT_DP)),
                )
                .clicked()
            {
                actions.push(PeriodEditAction::RequestSave);
            }

            // 删除(:341-349, 新建未保存不显示)。
            if !state.unsaved_new
                && ui
                    .add(
                        egui::Button::new(resolve_string("period_table_delete_confirm"))
                            .fill(scheme.error_container)
                            .corner_radius(corner_radius(ShapeToken::Large))
                            .min_size(egui::vec2(ui.available_width(), REGULAR_BUTTON_HEIGHT_DP)),
                    )
                    .clicked()
            {
                actions.push(PeriodEditAction::RequestDelete);
            }
        });

    actions
}

/// 保存预览弹窗绘制(:366-436); 展示面沿用既有 [`period_preview_display`]。
/// 调用方(route_seam::period_edit)负责套 `egui::Modal` 遮罩/居中/宽度限制,
/// 本函数只画弹窗内容与确认/取消两个按钮, 不关心外层承载。
pub fn draw_period_preview_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    bound_count: usize,
    preview: &PeriodTablePreview,
) -> Option<PeriodEditAction> {
    let display: PeriodPreviewDisplay = period_preview_display(bound_count, preview);
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        show_period_preview(ui, scheme, &display);
        ui.horizontal(|ui| {
            if ui
                .button(resolve_string("period_table_preview_confirm"))
                .clicked()
            {
                action = Some(PeriodEditAction::ConfirmSave);
            }
            if ui.button(resolve_string("cancel")).clicked() {
                action = Some(PeriodEditAction::CancelSave);
            }
        });
    });
    action
}

/// 删除确认弹窗绘制(:439-478); 展示面沿用既有 [`period_delete_dialog`]。
/// 承载同上, 调用方负责 Modal 包裹。
pub fn draw_period_delete_dialog(
    ui: &mut egui::Ui,
    source: &PeriodTable,
    tables: &[sleepy_core::model::TimeTable],
    unsaved_new: bool,
) -> Option<PeriodEditAction> {
    let dialog: Option<PeriodDeleteDialog> = period_delete_dialog(source, tables, unsaved_new);
    let dialog = dialog?;
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        ui.label(&dialog.body);
        if let Some(hint) = &dialog.bound_hint {
            ui.label(hint);
        }
        ui.horizontal(|ui| {
            if ui.button(resolve_string("delete")).clicked() {
                action = Some(PeriodEditAction::ConfirmDelete);
            }
            if ui.button(resolve_string("cancel")).clicked() {
                action = Some(PeriodEditAction::CancelDelete);
            }
        });
    });
    action
}

/// 复制命名弹窗绘制(CopyNameDialog 对位, 编辑页 :488-513 / 列表页
/// PeriodTablesScreen.kt:228-250, 两处共用本函数, 调用方负责套
/// `egui::Modal` 遮罩/居中/宽度限制)。撞名校验复用既有
/// [`check_period_copy_name`]; 本页门槛比安卓更严格(用户拍板):
/// 去首尾空白后为空也不可点确认, 不止撞名——撞名才显示提示文案,
/// 空白不额外提示(静默禁用)。落库前的"再查一次"在
/// `screens::manage::periods::confirm_period_copy` 里, 不在绘制层重复。
pub fn draw_period_copy_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    name: &mut String,
    source: &PeriodTable,
    tables: &[TimeTable],
    periods: &[PeriodTable],
) -> Option<PeriodEditAction> {
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            styled_label(
                ui,
                &resolve_string("period_table_copy_dialog_title"),
                TypeToken::TitleMedium,
                scheme.on_surface,
            );
            let candidate = sleepy_core::format::kotlin_trim(name).to_string();
            let blank = sleepy_core::format::kotlin_is_blank(&candidate);
            let taken = !blank
                && matches!(
                    check_period_copy_name(&candidate, tables, periods, source),
                    PeriodCopyCheck::NameTaken
                );
            let name_label = resolve_string("period_table_name_label");
            let taken_text = resolve_string("period_table_name_taken");
            filled_text_field(
                ui,
                scheme,
                name,
                FilledTextFieldOptions {
                    label: Some(&name_label),
                    error: taken,
                    supporting_text: if taken { Some(&taken_text) } else { None },
                    ..Default::default()
                },
            );
            ui.horizontal(|ui| {
                let enabled = !blank && !taken;
                if ui
                    .add_enabled(enabled, egui::Button::new(resolve_string("ok")))
                    .clicked()
                {
                    action = Some(PeriodEditAction::ConfirmCopy);
                }
                if ui.button(resolve_string("cancel")).clicked() {
                    action = Some(PeriodEditAction::CancelCopy);
                }
            });
        });
    });
    action
}

/// 返回决策绘制前置消费(:156-165); 纯函数沿用既有 [`period_back_decision`],
/// 本函数只是把动作面接到 [`PeriodEditAction::Back`]。
pub fn period_back_action(unsaved_new: bool, has_discard_pending: bool) -> PeriodBackDecision {
    period_back_decision(unsaved_new, has_discard_pending)
}

/// 保存按钮点击的前半段(:299-317): 校验失败只回填错误文案; 通过则产出待存行
/// 并交给调用方去算受影响课表预览(:319-326, 仓库读取留给接线批次)。
pub fn apply_request_save(state: &mut PeriodEditState) -> Option<PeriodTable> {
    match prepare_period_save(
        &state.table,
        &state.form.name,
        &state.form.rows,
        state.form.stored_config.as_ref(),
    ) {
        Ok(updated) => {
            state.error = None;
            Some(updated)
        }
        Err(validation) => {
            state.error = Some(validation_message(&validation));
            None
        }
    }
}

fn validation_message(validation: &PeriodValidationResult) -> String {
    match validation {
        PeriodValidationResult::Valid => String::new(),
        other => format!("{:?}", other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::model::TimeTable;

    fn sample_table() -> PeriodTable {
        PeriodTable {
            id: 1,
            name: "作息表 A".into(),
            ..PeriodTable::default()
        }
    }

    fn sample_row(node: i32, start: &str, end: &str) -> TimeSlotRow {
        TimeSlotRow {
            node,
            start: start.into(),
            end: end.into(),
            edge_class: None,
        }
    }

    /// G10-069: 本页折叠默认展开为 true, 与编辑课表页默认收起不同。
    #[test]
    fn new_state_defaults_time_slots_expanded_true() {
        let state =
            PeriodEditState::new(sample_table(), vec![sample_row(1, "08:00", "08:45")], false);
        assert!(state.time_slots_expanded);
        assert_eq!(state.form.name, "作息表 A");
        assert!(!state.unsaved_new);
    }

    #[test]
    fn apply_request_save_rejects_invalid_rows_and_sets_error() {
        let mut state = PeriodEditState::new(sample_table(), vec![], false);
        let result = apply_request_save(&mut state);
        assert!(result.is_none());
        assert!(state.error.is_some());
    }

    #[test]
    fn apply_request_save_accepts_valid_rows_and_clears_error() {
        let mut state = PeriodEditState::new(
            sample_table(),
            vec![
                sample_row(1, "08:00", "08:45"),
                sample_row(2, "08:55", "09:40"),
            ],
            false,
        );
        state.error = Some("stale".into());
        let result = apply_request_save(&mut state);
        assert!(result.is_some());
        assert!(state.error.is_none());
    }

    /// 新建未保存表不显示删除键: period_delete_dialog 直接返回 None,
    /// 绘制层 draw_period_edit_page 据此跳过删除按钮(见非测试代码路径)。
    #[test]
    fn delete_dialog_hidden_for_unsaved_new() {
        let table = sample_table();
        let dialog = period_delete_dialog(&table, &[], true);
        assert!(dialog.is_none());
    }

    #[test]
    fn delete_dialog_reports_bound_hint_when_bound() {
        let table = sample_table();
        let bound = TimeTable {
            id: 10,
            period_table_id: Some(table.id),
            ..TimeTable::default()
        };
        let dialog = period_delete_dialog(&table, &[bound], false).expect("dialog visible");
        assert!(dialog.bound_hint.is_some());
    }

    /// 复制命名撞名校验直接委托既有纯函数, 不重复判定逻辑。
    #[test]
    fn copy_name_check_detects_name_taken() {
        let source = sample_table();
        let other = PeriodTable {
            id: 2,
            name: "作息表 B".into(),
            ..PeriodTable::default()
        };
        let result = check_period_copy_name("作息表 B", &[], &[other], &source);
        assert_eq!(result, PeriodCopyCheck::NameTaken);
    }

    /// 返回决策复用既有纯函数, 绘制层只接动作 —— 回归既有行为不变。
    #[test]
    fn back_action_matches_existing_decision_function() {
        let decision = period_back_action(true, true);
        assert!(decision.discard_unsaved);
        assert!(decision.only_if_unbound);
        assert!(!decision.close_after_cleanup);
    }

    /// C09g 第 3 步: 节次区改行后智能配置按 onRowsChange 规则重算
    /// (resolveAutoPeriodConfig 能 derive 当前行则直接保留原配置)。
    #[test]
    fn new_state_derives_smart_config_from_rows_when_possible() {
        let state = PeriodEditState::new(
            sample_table(),
            vec![
                sample_row(1, "08:00", "08:45"),
                sample_row(2, "08:55", "09:40"),
            ],
            false,
        );
        let config = state.form.stored_config.expect("应能派生智能配置");
        assert!(config.total_periods >= 2);
    }
}
