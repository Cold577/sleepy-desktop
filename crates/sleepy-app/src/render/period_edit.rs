//! 作息表编辑页(PeriodTableEditScreen.kt:95-513)绘制层。
//! 冻结基线 b356e2349。纯逻辑消费 `screens::manage::periods`(G10-068/G10-069),
//! 本文件只补绘制面与动作出口, 不新增任何决策/校验逻辑。
//!
//! 批次 10(parity-periods-editor): 台账 G10-068 判定为"整页缺失", G10-069(并入
//! G10-068)记录的是折叠初值差异 —— PeriodTableEditScreen.kt:118
//! `timeSlotsExpanded = remember { true }`, 与 EditTableScreen.kt:134 的
//! `rememberSaveable { false }` 不同源(两页各自初值, 互不派生)。
//!
//! 本批不改 `main.rs`: 这里只导出 [`PeriodEditState`]、[`PeriodEditAction`] 与
//! [`draw_period_edit_page`] 绘制入口。接入 `main.rs` 需要之后的批次补三处:
//! 1. `Subpage` 枚举新增 `PeriodTableEdit(i64, bool)` 分支(id + is_new_unsaved);
//! 2. 路由分派处调用 `draw_period_edit_page` 并把返回的 [`PeriodEditAction`]
//!    接到现有的 `periods.rs` 纯函数(`prepare_period_save` /
//!    `period_delete_dialog` / `period_back_decision` / `period_copy_navigation`
//!    等, 全部已就绪)与仓库写入副作用;
//! 3. 作息表管理列表/编辑课表页的"进入编辑"动作改为导航到该 Subpage(当前仍是
//!    空白, 待接线批次处理)。
//!
//! 分享(`PeriodTableShareSheet`, v1.0.56 T11)依赖平台级分享能力, 桌面尚无对应
//! 通道, 本批只保留 [`PeriodEditAction::Share`] 动作出口, 不绘制底部弹窗内容。

use egui::Color32;
use sleepy_core::model::PeriodTable;
use sleepy_core::time_table::{PeriodTablePreview, PeriodValidationResult, TimeSlotRow};
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

use crate::render::manage::show_period_preview;
use crate::screens::manage::periods::{
    check_period_copy_name, period_back_decision, period_delete_dialog, period_preview_display,
    prepare_period_save, PeriodBackDecision, PeriodCopyCheck, PeriodDeleteDialog,
    PeriodPreviewDisplay, PeriodPreviewPending,
};
use crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};

/// 页面状态(PeriodTableEditScreen.kt:106-135 remember 群)。
/// `time_slots_expanded` 默认 `true`(:118), 与编辑课表页的折叠默认 `false`
/// 语义不同, 两者互不共享初值(G10-069)。
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodEditState {
    pub table: PeriodTable,
    pub name: String,
    pub time_slots_expanded: bool,
    pub rows: Vec<TimeSlotRow>,
    pub smart_config: Option<SmartPeriodConfig>,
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
    pub fn new(table: PeriodTable, rows: Vec<TimeSlotRow>, unsaved_new: bool) -> Self {
        let name = table.name.clone();
        Self {
            table,
            name,
            // :118 — 本页折叠默认展开, 与编辑课表页相反。
            time_slots_expanded: true,
            rows,
            smart_config: None,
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
    CopyNameChanged(String),
    ConfirmCopy,
    CancelCopy,
    /// 分享面板动作出口(v1.0.56 T11): 桌面暂无平台分享通道, 只登记意图。
    Share,
}

/// 整页绘制入口(main.rs 之外的消费面)。返回本帧产生的全部动作, 由调用方
/// (未来的 main.rs 接线批次)按顺序应用到 [`PeriodEditState`] 与仓库副作用。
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
            ui.label("作息表名称");
            let mut name = state.name.clone();
            if ui.add(egui::TextEdit::singleline(&mut name)).changed() {
                actions.push(PeriodEditAction::NameChanged(name));
            }

            ui.separator();

            // 节次折叠卡(:238-285)。
            let header_label = format!(
                "共 {} 节 · {}",
                state.rows.len(),
                if state.time_slots_expanded {
                    "收起"
                } else {
                    "展开"
                }
            );
            if ui
                .add(egui::Button::new(header_label).fill(Color32::TRANSPARENT))
                .clicked()
            {
                actions.push(PeriodEditAction::ToggleTimeSlots);
            }
            if state.time_slots_expanded {
                for row in &state.rows {
                    ui.label(crate::render::manage::time_slot_row_label(row));
                }
            }

            if let Some(msg) = &state.error {
                ui.colored_label(scheme.error, msg.clone());
            }

            ui.separator();

            // 保存(:299-328)。
            if ui
                .add(
                    egui::Button::new("保存")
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
                        egui::Button::new("删除")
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
            if ui.button("确认").clicked() {
                action = Some(PeriodEditAction::ConfirmSave);
            }
            if ui.button("取消").clicked() {
                action = Some(PeriodEditAction::CancelSave);
            }
        });
    });
    action
}

/// 删除确认弹窗绘制(:439-478); 展示面沿用既有 [`period_delete_dialog`]。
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
            if ui.button("删除").clicked() {
                action = Some(PeriodEditAction::ConfirmDelete);
            }
            if ui.button("取消").clicked() {
                action = Some(PeriodEditAction::CancelDelete);
            }
        });
    });
    action
}

/// 复制命名弹窗绘制(CopyNameDialog 消费, :488-513)。撞名校验复用既有
/// [`check_period_copy_name`]; 确认动作只登记意图, 实际建表由接线批次执行。
pub fn draw_period_copy_dialog(
    ui: &mut egui::Ui,
    state: &mut PeriodEditState,
    tables: &[sleepy_core::model::TimeTable],
    periods: &[PeriodTable],
) -> Option<PeriodEditAction> {
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        ui.label("复制作息表为");
        let mut name = state.copy_name.clone();
        if ui.add(egui::TextEdit::singleline(&mut name)).changed() {
            action = Some(PeriodEditAction::CopyNameChanged(name.clone()));
        }
        let name_taken = matches!(
            check_period_copy_name(&name, tables, periods, &state.table),
            PeriodCopyCheck::NameTaken
        );
        if name_taken {
            ui.colored_label(egui::Color32::RED, "名称已被占用");
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!name_taken, egui::Button::new("确认"))
                .clicked()
            {
                action = Some(PeriodEditAction::ConfirmCopy);
            }
            if ui.button("取消").clicked() {
                action = Some(PeriodEditAction::CancelCopy);
            }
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
        &state.name,
        &state.rows,
        state.smart_config.as_ref(),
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
        assert_eq!(state.name, "作息表 A");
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
}
