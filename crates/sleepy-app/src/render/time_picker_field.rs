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

use egui::{Color32, Id, Ui};

use crate::render::strings::resolve_string;
use crate::render::time_picker::{self, TimePickerOutcome, TimePickerState};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

/// 弹窗标题行（`select_time`，`AlertDialog` 标题槽）。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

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
    let mut memory: DialogMemory = ui.memory(|m| m.data.get_temp(id)).unwrap_or_default();

    if time_picker::paint_time_field(ui, scheme, value, label, width, compact) {
        memory.open = true;
        memory.state = Some(TimePickerState::from_value(value));
    }

    let mut changed = false;
    if memory.open {
        let mut state = memory
            .state
            .unwrap_or_else(|| TimePickerState::from_value(value));
        let mut keep_open = true;
        // `egui::Modal`：带背景挡板的居中弹窗；点挡板（弹窗外）视为取消，
        // `should_close()` 涵盖挡板点击与 Esc（对应 `onDismissRequest`，
        // 值不写回）；点弹窗内部命中挡板之外的区域不触发关闭。
        let modal = egui::Modal::new(id.with("dialog")).show(ui.ctx(), |ui| {
            let mut outcome = TimePickerOutcome::None;
            ui.vertical(|ui| {
                styled_label(
                    ui,
                    &resolve_string("select_time"),
                    TypeToken::HeadlineSmall,
                    scheme.on_surface,
                );
                ui.add_space(8.0);
                outcome =
                    time_picker::paint_time_dialog(ui, scheme, &mut state, UiStyle::Classic, false);
            });
            outcome
        });
        match modal.inner {
            TimePickerOutcome::Confirm(text) => {
                *value = text;
                changed = true;
                keep_open = false;
            }
            TimePickerOutcome::Cancel => {
                keep_open = false;
            }
            TimePickerOutcome::None => {
                if modal.should_close() {
                    keep_open = false;
                }
            }
        }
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
    use egui::{Pos2, Rect};

    #[test]
    fn dialog_memory_default_is_closed() {
        let memory = DialogMemory::default();
        assert!(!memory.open);
        assert_eq!(memory.state, None);
    }

    /// 跑一帧：在无边距、不带标题栏、固定在原点的窗口里画字段+弹窗，
    /// 字段矩形左上角贴在 `(0,0)`（`Frame::NONE`、`fixed_pos(ZERO)`）。
    fn run_field_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        id: Id,
        value: &mut String,
        width: f32,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let mut out = ctx.run_pass(input, |ctx| {
            egui::Window::new("tp_field_test")
                .id(egui::Id::unique("tp_field_test"))
                .fixed_pos(Pos2::ZERO)
                .title_bar(false)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    time_field_with_dialog(ui, scheme, id, value, "label", width, false);
                });
        });
        // 丢弃前必须先清空未应用的纹理增量，否则 epaint Drop 会告警
        // （"Dropped TexturesDelta with N unapplied deltas"），CI 上会导致测试失败。
        out.textures_delta.clear();
        out
    }

    fn screen_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))),
            events,
            ..Default::default()
        }
    }

    /// 移动/按下/抬起各一帧，触发一次真实指针点击。
    fn click_at(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        id: Id,
        value: &mut String,
        width: f32,
        pos: Pos2,
    ) {
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerMoved(pos)]),
        );
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            }]),
        );
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }]),
        );
    }

    #[test]
    fn clicking_outside_modal_closes_without_writing_back() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id = Id::unique("tp_field_outside_test");
        let mut value = "09:00".to_string();
        let width = 120.0;
        // 字段矩形贴在 (0,0)，宽 120、高 56，点字段中心打开弹窗。
        // 首帧是 sizing pass，字段控件还不可点击；连画两帧空输入让窗口尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(width / 2.0, 28.0),
        );
        // 弹窗刚打开，也要走一次 sizing pass；再加一帧让弹窗内控件尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let memory: DialogMemory = ctx
            .memory(|m| m.data.get_temp(id))
            .expect("打开弹窗后应有帧间内存");
        assert!(memory.open, "点字段后弹窗应处于打开状态");
        // 弹窗居中于 400x400 视口（中心 200,200）；挡板覆盖整个视口，取
        // 远离弹窗内容的角落点击，等同「点弹窗外部」。
        click_at(&ctx, &scheme, id, &mut value, width, Pos2::new(390.0, 10.0));
        let memory: DialogMemory = ctx.memory(|m| m.data.get_temp(id)).unwrap_or_default();
        assert!(!memory.open, "点弹窗外部应关闭弹窗");
        assert_eq!(value, "09:00", "点弹窗外部取消，值不写回");
    }

    #[test]
    fn clicking_inside_modal_does_not_close() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id = Id::unique("tp_field_inside_test");
        let mut value = "09:00".to_string();
        let width = 120.0;
        // 首帧是 sizing pass，字段控件还不可点击；连画两帧空输入让窗口尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(width / 2.0, 28.0),
        );
        // 弹窗刚打开，也要走一次 sizing pass；再加一帧让弹窗内控件尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let memory: DialogMemory = ctx
            .memory(|m| m.data.get_temp(id))
            .expect("打开弹窗后应有帧间内存");
        assert!(memory.open);
        // 视口中心落在居中弹窗的内容区域内（标题/表盘所在的竖排列），
        // 属于「点弹窗内部」，不应关闭、不应改动值。
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(200.0, 160.0),
        );
        let memory: DialogMemory = ctx.memory(|m| m.data.get_temp(id)).unwrap_or_default();
        assert!(memory.open, "点弹窗内部不应关闭");
        assert_eq!(value, "09:00");
    }
}
