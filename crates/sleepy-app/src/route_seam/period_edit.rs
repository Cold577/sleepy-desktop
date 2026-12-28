//! C09g 接线完: `Subpage::PeriodEdit` 绘制体。进入(编辑/新建)、退出(返回键/
//! Esc)、表找不到兜底在 main.rs(open_period_edit / create_period_table_and_edit /
//! handle_period_edit_back)。第 3 步: 节次编辑(直接走
//! render::period_edit::draw_period_edit_page 内部复用的 show_time_slot_editor,
//! 本文件不用再单独处理 RowsChanged)、保存前预览弹窗、删除确认弹窗。
//! 第 4 步新增: 右上角复制图标(与分享图标同行, PeriodTableEditScreen.kt
//! 顶栏 actions 对位) + 复制命名弹窗。三个弹窗(保存预览/删除确认/复制命名)
//! 都用 `egui::Modal` 包裹(遮罩/居中/宽度 ≤560, 公共小工具挪到
//! `route_seam::dialog_shell`, 复制命名框与列表页
//! `route_seam::mine_period_tables` 共用同一个绘制函数
//! `render::period_edit::draw_period_copy_dialog`), 挡板点击与 Esc 等价取消
//! (Esc 优先级已在 main.rs::dismiss_period_edit_dialog_on_back 排在
//! handle_subpage_esc 之前, 不会连带退出整页)。
//! 分享: 桌面已有的 `route_seam::export` 页面本就支持作息表格式(真实落盘
//! 通道, 非占位), 点击图标直接跳转过去——不预选目标表(需要用户在那页的
//! 选择框里自己再选一次本表), 该缝留给后续批次。
use crate::{ShellApp, Subpage};
use sleepy_app::render::period_edit::{
    draw_period_copy_dialog, draw_period_delete_dialog, draw_period_edit_page,
    draw_period_preview_dialog, PeriodEditAction,
};
use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

use super::dialog_shell::{content_width, frame};

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    let lang = app.repo.prefs().get_language();
    let mut request_save = false;
    let mut request_delete = false;
    let mut request_copy = false;
    {
        let Some(state) = app.period_edit.as_mut() else {
            // PeriodTableEditScreen.kt:87-112: 非新建场景表找不到 → 提示
            // 文案, 不崩溃(新建场景走管理页落库再进页, 本层恒有表, 这里
            // 只兜底异常)。
            ui.label(resolve_string_locale("edit_table_not_found", &lang));
            return;
        };
        let actions = draw_period_edit_page(ui, scheme, ui_style, state);
        for action in actions {
            match action {
                PeriodEditAction::NameChanged(name) => state.form.name = name,
                PeriodEditAction::ToggleTimeSlots => {
                    state.time_slots_expanded = !state.time_slots_expanded;
                }
                PeriodEditAction::RequestSave => request_save = true,
                PeriodEditAction::RequestDelete => request_delete = true,
                PeriodEditAction::RequestCopy => request_copy = true,
                // 节次区改行已由 show_time_slot_editor 直接写回 state.form,
                // 这里不会再收到 RowsChanged; 保存/删除/复制确认在下方弹窗
                // 专属处理; 分享/Back 不在这里接(分享是整页跳转, Back 是
                // 返回键链路, 都不经过这个动作列表)。
                PeriodEditAction::RowsChanged(rows) => state.form.rows = rows,
                PeriodEditAction::Back
                | PeriodEditAction::ConfirmSave
                | PeriodEditAction::CancelSave
                | PeriodEditAction::ConfirmDelete
                | PeriodEditAction::CancelDelete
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
    if request_copy {
        app.period_edit_request_copy();
    }
    paint_save_preview_modal(app, ui, scheme);
    paint_delete_confirm_modal(app, ui, scheme);
    paint_copy_dialog_modal(app, ui, scheme);
}

/// 子页标题行右侧两个图标按钮(PeriodTableEditScreen.kt 顶栏 actions:
/// 分享→复制, 本函数由 `main.rs::paint_subpage` 在标题后调用)。
pub(crate) fn paint_header_actions(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let copy_response = icon_button(
            ui,
            &sleepy_app::render::icons::CONTENT_COPY_OUTLINED,
            scheme.on_background,
        );
        let copy_label = resolve_string("period_table_copy");
        copy_response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, copy_label));
        if copy_response.clicked() {
            app.period_edit_request_copy();
        }
        let share_response = icon_button(
            ui,
            &sleepy_app::render::icons::SHARE_OUTLINED,
            scheme.on_background,
        );
        let share_label = resolve_string("period_table_share_sheet_title");
        share_response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, share_label));
        if share_response.clicked() {
            // 桌面已有的导出整页本就认识作息表格式(route_seam::export,
            // PeriodTableExportEntry::{NativeShare, Json} 真能落盘),
            // 不是预留占位; 只是还没有"带预选 id 跳入"的接缝, 用户落地后
            // 需要在那页的选择框里再选一次本表(记在本批报告里)。
            app.push_subpage(Subpage::Export);
        }
    });
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: &sleepy_app::render::icons::Icon,
    tint: egui::Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
    sleepy_app::render::icons::paint_icon(ui.painter(), icon, icon_rect, tint);
    response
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
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_save_preview"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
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
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_delete_confirm"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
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

/// 复制命名弹窗(编辑页右上角复制图标入口, :488-513)。`show_copy_dialog`
/// 为真才显示; 名字编辑直接在弹窗闭包内写 `state.copy_name`(避免再绕一圈
/// action), 确认/取消走 main.rs 的 `period_edit_confirm_copy`/
/// `period_edit_cancel_copy`。
fn paint_copy_dialog_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    if !state.show_copy_dialog {
        return;
    }
    let source = state.table.clone();
    let mut name = state.copy_name.clone();
    let tables = app.repo.get_all_tables();
    let periods = app.repo.get_all_period_tables();
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_copy_dialog"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            draw_period_copy_dialog(ui, scheme, &mut name, &source, &tables, &periods)
        });
    if let Some(state) = app.period_edit.as_mut() {
        state.copy_name = name;
    }
    match modal.inner {
        Some(PeriodEditAction::ConfirmCopy) => app.period_edit_confirm_copy(),
        Some(PeriodEditAction::CancelCopy) => app.period_edit_cancel_copy(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_copy();
            }
        }
    }
}
