//! C09g 接线完: `Subpage::PeriodEdit` 绘制体。进入(编辑/新建)、退出(返回键/
//! Esc)、表找不到兜底三处已接(main.rs::open_period_edit /
//! create_period_table_and_edit / handle_period_edit_back); 名称/节次折叠/
//! 行编辑三个动作出口应用到会话态。保存/删除/复制/分享动作仍只登记意图,
//! 留给后续批次接仓库写入(draw_period_edit_page 已产出, 本批不消费)。
use crate::ShellApp;
use sleepy_app::render::period_edit::{draw_period_edit_page, PeriodEditAction};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_mut() else {
        // PeriodTableEditScreen.kt:87-112: 非新建场景表找不到 → 提示文案,
        // 不崩溃(新建场景走管理页落库再进页, 本层恒有表, 这里只兜底异常)。
        ui.label(resolve_string_locale(
            "edit_table_not_found",
            &app.repo.prefs().get_language(),
        ));
        return;
    };
    let actions = draw_period_edit_page(ui, scheme, state);
    for action in actions {
        match action {
            PeriodEditAction::NameChanged(name) => state.name = name,
            PeriodEditAction::ToggleTimeSlots => {
                state.time_slots_expanded = !state.time_slots_expanded;
            }
            PeriodEditAction::RowsChanged(rows) => state.rows = rows,
            // 保存/删除/复制/分享/返回: 留给后续接线批次, 本批不接。
            PeriodEditAction::Back
            | PeriodEditAction::RequestSave
            | PeriodEditAction::ConfirmSave
            | PeriodEditAction::CancelSave
            | PeriodEditAction::RequestDelete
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
