//! B04 时间选择器字段接线胶水（批次 3，对照 `render/time_picker.rs` 的
//! 组件本体与 `DateTimePickers.kt:523-614` `TimePickerField` 行为）。
//!
//! `time_picker.rs` 文件头自述“只做组件，不接入任何页面”；本文件把
//! 字段绘制 + 弹窗开合状态粘合起来给调用点直接用，调用点无需在各自
//! 的 Draft/Editor 结构体（`MeetingBlockDraft`、`OccurrenceEditor`、
//! `SmartPeriodConfig` 等，均不在本批可改文件范围内）里新增持久字段：
//! 弹窗是否打开、表盘编辑中状态全部落在 egui 按 `Id` 索引的帧间临时
//! 内存（`ui.memory()`），页面切换/重启即丢弃，不影响持久化模型，
//! 语义上与既有“新建槽位/编辑槽位”窗口（`editor.new_slot_target` 等）
//! 同属一类弹窗开合状态，只是载体换成了 egui 自带的临时内存。
//!
//! 动作按钮固定走经典态色块（`time_picker::paint_dialog_actions` 的
//! `Classic` 分支）：本批调用点（`edit_paint.rs`/`manage.rs` 现有公开
//! 函数签名）均未接收 `UiStyle`/`glass_host_present`，且上游（`main.rs`）
//! 不在本批可改范围，无法补这两个参数的穿线；与同文件内既有的
//! `show_color_picker` 弹窗（同样只用经典态按钮、不分玻璃态）先例一致，
//! 不构成比安卓多做的行为（安卓玻璃态只是经典态的替代观感，功能等价）。

use egui::{Id, Ui};

use crate::render::strings::resolve_string;
use crate::render::time_picker::{self, TimePickerOutcome, TimePickerState};
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

/// 弹窗帧间临时内存：是否打开 + 当前编辑中的表盘状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DialogMemory {
    open: bool,
    state: Option<TimePickerState>,
}

/// 字段 + 弹窗一体化绘制（`TimePickerField`，`:519-614`）：点字段开弹窗，
/// 弹窗「确定」写回 `value` 并关闭，「取消」只关闭、不改 `value`。
/// 返回 true 表示 `value` 在本帧被写回（供调用点触发联动校验/保存）。
///
/// - `id`：字段的稳定唯一标识（多实例场景如逐块编辑需带上块号）。
/// - `compact`：对应安卓 `compact` 参数（`:552-568` 窄宽时间块）。
pub fn time_field_with_dialog(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: Id,
    value: &mut String,
    label: &str,
    width: f32,
    compact: bool,
) -> bool {
    let open_now = time_picker::paint_time_field(ui, scheme, value, label, width, compact);
    time_dialog_for_field(ui, scheme, id, value, open_now)
}

/// 弹窗开合与绘制部分(原 `time_field_with_dialog` 的后半段, 字段本体改由
/// `open_now` 从外部传入, 不再要求调用点一并画 `paint_time_field` 那种填充
/// 输入框)。供只想要"点一下开弹窗"而字段本体自己画(如
/// `settings::reminder_time_row` 的无填充文字行)的调用点复用, 不复刻一份
/// 弹窗开合状态管理。
///
/// - `id`：字段的稳定唯一标识, 与原函数一致语义。
/// - `open_now`：本帧字段本体是否被点击(调用点自己判定), true 时打开弹窗
///   并把当前 `value` 带入表盘编辑态, 其余与原逻辑一致。
///
/// 返回 true 表示 `value` 在本帧被写回。
pub fn time_dialog_for_field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: Id,
    value: &mut String,
    open_now: bool,
) -> bool {
    let mut memory: DialogMemory = ui.memory(|m| m.data.get_temp(id)).unwrap_or_default();

    if open_now {
        memory.open = true;
        memory.state = Some(TimePickerState::from_value(value));
    }

    let mut changed = false;
    if memory.open {
        let mut state = memory
            .state
            .unwrap_or_else(|| TimePickerState::from_value(value));
        let mut keep_open = true;
        egui::Window::new(resolve_string("select_time"))
            .id(id.with("dialog"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                match time_picker::paint_time_dialog(
                    ui,
                    scheme,
                    &mut state,
                    UiStyle::Classic,
                    false,
                ) {
                    TimePickerOutcome::Confirm(text) => {
                        *value = text;
                        changed = true;
                        keep_open = false;
                    }
                    TimePickerOutcome::Cancel => {
                        keep_open = false;
                    }
                    TimePickerOutcome::None => {}
                }
            });
        memory.open = keep_open;
        memory.state = if keep_open { Some(state) } else { None };
    } else {
        memory.state = None;
    }

    ui.memory_mut(|m| m.data.insert_temp(id, memory));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_memory_default_is_closed() {
        let memory = DialogMemory::default();
        assert!(!memory.open);
        assert_eq!(memory.state, None);
    }
}
