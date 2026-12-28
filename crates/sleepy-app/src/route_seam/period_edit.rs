//! C09g 接线完: `Subpage::PeriodEdit` 绘制体。进入(编辑/新建)、退出(返回键/
//! Esc)、表找不到兜底在 main.rs(open_period_edit / create_period_table_and_edit /
//! handle_period_edit_back)。第 3 步新增: 节次编辑(直接走
//! render::period_edit::draw_period_edit_page 内部复用的 show_time_slot_editor,
//! 本文件不用再单独处理 RowsChanged)、保存前预览弹窗、删除确认弹窗 ——
//! 两个弹窗都用 `egui::Modal` 包裹(遮罩/居中/宽度 ≤560, 参照
//! render/time_picker_field.rs 的既有用法), 挡板点击与 Esc 等价取消
//! (Esc 优先级已在 main.rs::dismiss_period_edit_dialog_on_back 排在
//! handle_subpage_esc 之前, 不会连带退出整页)。
//! 复制(Copy)这一步仍不接, 动作先丢弃(PeriodTablesScreen.kt 复制流程归
//! 后续批次)。
use crate::ShellApp;
use sleepy_app::render::period_edit::{
    draw_period_delete_dialog, draw_period_edit_page, draw_period_preview_dialog, PeriodEditAction,
};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::shape::{corner_radius, ShapeToken};

/// 弹窗宽度上限/下限/内边距, 与 `render/time_picker_field.rs` 的
/// `DIALOG_MIN/MAX_WIDTH_DP`/`DIALOG_PADDING_DP` 同值同用途(该文件常量未
/// 导出, 本处按同一约定值独立声明, 不跨 crate 边界引入耦合)。
const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let lang = app.repo.prefs().get_language();
    let mut request_save = false;
    let mut request_delete = false;
    {
        let Some(state) = app.period_edit.as_mut() else {
            // PeriodTableEditScreen.kt:87-112: 非新建场景表找不到 → 提示
            // 文案, 不崩溃(新建场景走管理页落库再进页, 本层恒有表, 这里
            // 只兜底异常)。
            ui.label(resolve_string_locale("edit_table_not_found", &lang));
            return;
        };
        let actions = draw_period_edit_page(ui, scheme, state);
        for action in actions {
            match action {
                PeriodEditAction::NameChanged(name) => state.form.name = name,
                PeriodEditAction::ToggleTimeSlots => {
                    state.time_slots_expanded = !state.time_slots_expanded;
                }
                PeriodEditAction::RequestSave => request_save = true,
                PeriodEditAction::RequestDelete => request_delete = true,
                // 节次区改行已由 show_time_slot_editor 直接写回 state.form,
                // 这里不会再收到 RowsChanged; 保存/删除确认在下方弹窗专属
                // 处理; 复制/分享/Back 本批不接。
                PeriodEditAction::RowsChanged(rows) => state.form.rows = rows,
                PeriodEditAction::Back
                | PeriodEditAction::ConfirmSave
                | PeriodEditAction::CancelSave
                | PeriodEditAction::ConfirmDelete
                | PeriodEditAction::CancelDelete
                | PeriodEditAction::RequestCopy
                | PeriodEditAction::CopyNameChanged(_)
                | PeriodEditAction::ConfirmCopy
                | PeriodEditAction::CancelCopy
                | PeriodEditAction::Share => {}
            }
        }
    }
    if request_save {
        app.period_edit_request_save();
    }
    if request_delete {
        app.period_edit_request_delete();
    }
    paint_save_preview_modal(app, ui, scheme);
    paint_delete_confirm_modal(app, ui, scheme);
}

fn dialog_content_width(ui: &egui::Ui) -> f32 {
    ui.ctx()
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP)
        - 2.0 * DIALOG_PADDING_DP
}

fn dialog_frame(scheme: &WakeUpColorScheme) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(egui::Margin::same(DIALOG_PADDING_DP as i8))
}

/// 保存前预览弹窗(:366-436)。`pending` 双槽都非空才显示, 确认/取消通过
/// main.rs 的 `period_edit_confirm_save`/`period_edit_cancel_save` 落库或清槽;
/// 挡板点击与 Esc 未命中按钮时一律按 `should_close()` 归为取消。
fn paint_save_preview_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    let (period_id, preview) = match (&state.pending.table, &state.pending.preview) {
        (Some(_), Some(preview)) => (state.table.id, preview.clone()),
        _ => return,
    };
    let bound_count = app
        .repo
        .get_all_tables()
        .iter()
        .filter(|t| t.period_table_id == Some(period_id))
        .count();
    let content_width = dialog_content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_save_preview"))
        .frame(dialog_frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(content_width);
            draw_period_preview_dialog(ui, scheme, bound_count, &preview)
        });
    match modal.inner {
        Some(PeriodEditAction::ConfirmSave) => app.period_edit_confirm_save(),
        Some(PeriodEditAction::CancelSave) => app.period_edit_cancel_save(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_save();
            }
        }
    }
}

/// 删除确认弹窗(:439-478)。`show_delete_confirm` 为真才显示; 确认走
/// `period_edit_confirm_delete`(带绑定删除, 共享作息先冻结进各绑定课表),
/// 取消/挡板/Esc 走 `period_edit_cancel_delete`。
fn paint_delete_confirm_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    if !state.show_delete_confirm {
        return;
    }
    let table = state.table.clone();
    let unsaved_new = state.unsaved_new;
    let tables = app.repo.get_all_tables();
    let content_width = dialog_content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_delete_confirm"))
        .frame(dialog_frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(content_width);
            draw_period_delete_dialog(ui, &table, &tables, unsaved_new)
        });
    match modal.inner {
        Some(PeriodEditAction::ConfirmDelete) => app.period_edit_confirm_delete(),
        Some(PeriodEditAction::CancelDelete) => app.period_edit_cancel_delete(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_delete();
            }
        }
    }
}
