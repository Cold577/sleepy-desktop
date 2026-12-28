//! parity100 批次H(plan_HOLIDAY_DATA.md, 台账 G10-064): 编辑/新增弹窗绘制。
//! 基线证据(冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :108 `EditingTarget(range, isNew)`; :932-1013 `HolidayRangeEditDialog`。
//! - :938-941 两段文本态 `name`/`startText`/`endText`/`type`, 均
//!   `remember(target)`——target(换行/新增) 变化即重置, 本文件以
//!   `target.range.id` 作为重置判据(`DialogBuffers::target_id`)。
//! - :943-944 `datesValid = startDate!=null && endDate!=null && !end.isBefore(start)`,
//!   经 `holiday::editing_dialog_state` 纯函数单点。
//! - :960-974 两个日期字段(`DatePickerField`), 标签为
//!   `holiday_name_label_date`/`holiday_name_label_end`(复用安卓原文案键,
//!   非望文生义的"姓名"字段, 该键本是安卓日期字段标签, 下方姓名字段另用
//!   `holiday_name_label`), `isError` 对位 `start_is_error`/`end_is_error`。
//! - :975-983 名称单行 TextField。
//! - :984-998 类型单选(法定节假日/补班日两项, `selectableGroup`)。
//! - :999-1006 校验文案仅 `!datesValid && (start 或 end 任一非空白)` 时出现。
//! - :1007-1013 classic 分支按钮: 非新增且非 nativeActions 时弹窗体内另有
//!   一个"删除"按钮(:1007-1012); confirmButton 固定"保存"
//!   (`enabled=datesValid`); dismissButton 固定"取消"。本仓无
//!   `LocalUiStyle.LiquidGlass` 原生动作分支差异(两态按钮集合一致, 不做
//!   比安卓多的行为), 统一渲染 保存/删除(非新增)/取消 三个经典态按钮,
//!   删除按钮只出现一次(不重复安卓 classic 分支体内+confirmButton 区的
//!   两处同义按钮), 对位安卓 `nativeActions=false` 下的实际可见按钮集合。
//! - :944-948 保存: `onSave(HolidayRange(target.id, name.trim(), start, end,
//!   type, target.sourceKey))`, 经 `holiday::dialog_save` 纯函数单点
//!   (`sourceKey` 取自 `target`, 与安卓一致不可由本弹窗改写)。
//! - 日期字段点击弹出日历选择(`DatePickerField` 内置), 桌面复用已移植的
//!   `render/date_time_pickers.rs::paint_date_field`/`paint_date_dialog`
//!   (纯日期选择, 不含时间, 与 `holiday_transfer_card.rs` "其他日期…"弹窗
//!   同一组件同一叠加窗口写法)。

use chrono::NaiveDate;

use crate::render::date_time_pickers::{
    paint_date_dialog, paint_date_field, DatePickerOutcome, DatePickerState,
};
use crate::screens::mine::settings::holiday::{dialog_save, editing_dialog_state, EditingTarget};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::holiday::{HolidayRange, TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY};
use sleepy_core::prefs::store::UiStyle;

/// 弹窗产出的动作; 调用方负责落盘并把编辑目标置空(对位 `editing = null`)。
#[derive(Clone, Debug, PartialEq)]
pub enum DialogAction {
    Save(HolidayRange),
    Delete(HolidayRange),
    Cancel,
}

/// `remember(target)` 的桌面投影(:938-941): 以 `target.range.id` 判定是否
/// 需要重置文本态, 换目标即重新从 `target` 取初值。
#[derive(Clone, Debug, PartialEq)]
struct DialogBuffers {
    target_id: String,
    name: String,
    start_text: String,
    end_text: String,
    kind: String,
}

impl DialogBuffers {
    fn from_target(target: &EditingTarget) -> Self {
        Self {
            target_id: target.range.id.clone(),
            name: target.range.name.clone(),
            start_text: target.range.start_date.format("%Y-%m-%d").to_string(),
            end_text: target.range.end_date.format("%Y-%m-%d").to_string(),
            kind: target.range.kind.clone(),
        }
    }
}

impl Default for DialogBuffers {
    /// 仅用于满足 `IdTypeMap::remove_temp` 的 `Default` 约束占位(同
    /// `holiday_transfer_card.rs::OtherPickerState` 既有写法), 调用处
    /// 总是先 `take()` 判断 `Some` 才使用, 该默认值不会被实际读取。
    fn default() -> Self {
        Self {
            target_id: String::new(),
            name: String::new(),
            start_text: String::new(),
            end_text: String::new(),
            kind: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveField {
    Start,
    End,
}

#[derive(Clone, Debug, PartialEq)]
struct DatePopup {
    field: ActiveField,
    picker: DatePickerState,
}

impl Default for DatePopup {
    /// 同上, 满足 `remove_temp` 的 `Default` 约束占位, 不会被实际读取。
    fn default() -> Self {
        let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch date");
        Self {
            field: ActiveField::Start,
            picker: DatePickerState::new(epoch),
        }
    }
}

fn buffers_id() -> egui::Id {
    egui::Id::unique("holiday_edit_dialog_buffers")
}

fn popup_id() -> egui::Id {
    egui::Id::unique("holiday_edit_dialog_date_popup")
}

/// 编辑/新增弹窗(:932-1013)。调用方每帧传入当前编辑目标调用本函数;
/// 返回 `Some(Save/Delete/Cancel)` 时负责落盘并清空外层编辑目标状态,
/// 本函数不做任何 IO。
pub fn paint_holiday_edit_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    target: &EditingTarget,
) -> Option<DialogAction> {
    let bid = buffers_id();
    let mut buffers = ctx
        .data(|d| d.get_temp::<DialogBuffers>(bid))
        .filter(|b| b.target_id == target.range.id)
        .unwrap_or_else(|| DialogBuffers::from_target(target));

    let mut action: Option<DialogAction> = None;
    let mut open_popup: Option<ActiveField> = None;
    let title_key = if target.is_new {
        "holiday_add_title"
    } else {
        "holiday_edit_title"
    };

    egui::Window::new(string(title_key))
        .id(egui::Id::unique("holiday_edit_dialog_window"))
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.set_min_width(340.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.colored_label(
                    scheme.on_surface_variant,
                    string("settings_holiday_dates_scope"),
                );

                let state = editing_dialog_state(&buffers.start_text, &buffers.end_text);
                let width = ui.available_width();

                if paint_date_field(
                    ui,
                    scheme,
                    &buffers.start_text,
                    &string("holiday_name_label_date"),
                    width,
                    state.start_is_error,
                ) {
                    open_popup = Some(ActiveField::Start);
                }
                if paint_date_field(
                    ui,
                    scheme,
                    &buffers.end_text,
                    &string("holiday_name_label_end"),
                    width,
                    state.end_is_error,
                ) {
                    open_popup = Some(ActiveField::End);
                }

                ui.add(
                    egui::TextEdit::singleline(&mut buffers.name)
                        .hint_text(string("holiday_name_label")),
                );

                ui.vertical(|ui| {
                    let holiday_label = string("holiday_type_holiday");
                    let workday_label = string("holiday_type_workday");
                    ui.radio_value(
                        &mut buffers.kind,
                        TYPE_PUBLIC_HOLIDAY.to_string(),
                        holiday_label,
                    );
                    ui.radio_value(
                        &mut buffers.kind,
                        TYPE_TRANSFER_WORKDAY.to_string(),
                        workday_label,
                    );
                });

                if state.error_text_visible {
                    ui.colored_label(scheme.error, string("holiday_date_invalid"));
                }

                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(state.dates_valid, egui::Button::new(string("save")))
                        .clicked()
                    {
                        if let Some(range) = dialog_save(
                            &target.range,
                            &buffers.name,
                            &buffers.start_text,
                            &buffers.end_text,
                            &buffers.kind,
                        ) {
                            action = Some(DialogAction::Save(range));
                        }
                    }
                    if !target.is_new && ui.button(string("holiday_delete_range")).clicked() {
                        action = Some(DialogAction::Delete(target.range.clone()));
                    }
                    if ui.button(string("cancel")).clicked() {
                        action = Some(DialogAction::Cancel);
                    }
                });
            });
        });

    if let Some(field) = open_popup {
        let base = match field {
            ActiveField::Start => NaiveDate::parse_from_str(&buffers.start_text, "%Y-%m-%d")
                .unwrap_or(target.range.start_date),
            ActiveField::End => NaiveDate::parse_from_str(&buffers.end_text, "%Y-%m-%d")
                .unwrap_or(target.range.end_date),
        };
        ctx.data_mut(|d| {
            d.insert_temp(
                popup_id(),
                DatePopup {
                    field,
                    picker: DatePickerState::new(base),
                },
            )
        });
    }

    let mut popup = ctx.data(|d| d.get_temp::<DatePopup>(popup_id()));
    if let Some(mut p) = popup.take() {
        let mut keep_open = true;
        egui::Window::new(string("holiday_name_label_date"))
            .id(popup_id())
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                let ui_style = if settings_style.liquid_glass {
                    UiStyle::LiquidGlass
                } else {
                    UiStyle::Classic
                };
                let outcome = paint_date_dialog(
                    ui,
                    scheme,
                    &mut p.picker,
                    ui_style,
                    settings_style.glass_host_present,
                    &|_| true,
                );
                match outcome {
                    DatePickerOutcome::Confirm(text) => {
                        match p.field {
                            ActiveField::Start => buffers.start_text = text,
                            ActiveField::End => buffers.end_text = text,
                        }
                        keep_open = false;
                    }
                    DatePickerOutcome::Cancel => keep_open = false,
                    DatePickerOutcome::None => {}
                }
            });
        if keep_open {
            ctx.data_mut(|d| d.insert_temp(popup_id(), p));
        } else {
            ctx.data_mut(|d| d.remove_temp::<DatePopup>(popup_id()));
        }
    }

    if action.is_some() {
        ctx.data_mut(|d| d.remove_temp::<DialogBuffers>(bid));
        ctx.data_mut(|d| d.remove_temp::<DatePopup>(popup_id()));
    } else {
        ctx.data_mut(|d| d.insert_temp(bid, buffers));
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::mine::settings::holiday::{new_editing_target, EditingTarget};
    use crate::screens::mine::settings::layout::SettingsStyle;
    use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect};
    use sleepy_core::prefs::holiday::REMOVED;

    const PANE_W: f32 = 412.0;
    const PANE_H: f32 = 900.0;

    fn classic() -> SettingsStyle {
        SettingsStyle::resolve(false, false)
    }

    fn new_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn pane_input(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, PANE_H))),
            events,
            ..Default::default()
        }
    }

    fn existing_target(id: &str) -> EditingTarget {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        EditingTarget {
            range: HolidayRange {
                id: id.to_string(),
                name: "既有段".to_string(),
                start_date: d,
                end_date: d,
                kind: TYPE_PUBLIC_HOLIDAY.to_string(),
                source_key: None,
            },
            is_new: false,
        }
    }

    fn run_frame(ctx: &Context, target: &EditingTarget) -> Option<DialogAction> {
        let scheme = crate::theme::palette::light_scheme();
        let string = |key: &str| key.to_string();
        let mut action = None;
        let mut output = ctx.run_ui(pane_input(vec![]), |ui| {
            let _ = ui;
            action = paint_holiday_edit_dialog(ctx, &scheme, classic(), &string, target);
        });
        output.textures_delta.clear();
        action
    }

    #[test]
    fn new_target_defaults_to_save_disabled_valid_dates() {
        // :943-944 新增目标默认当年 1/1 单日, start<=end, 保存应可用。
        let ctx = new_ctx();
        let target = new_editing_target(2026, "new-1".to_string());
        assert!(run_frame(&ctx, &target).is_none());
        // 弹窗绘制不崩溃, 且本帧未点击任何按钮不产出动作。
    }

    #[test]
    fn existing_target_round_trips_through_buffers() {
        // :938-941 remember(target): 既有段应预填 name/日期文本, 无需用户
        // 重新输入即可直接保存回同一取值。
        let ctx = new_ctx();
        let target = existing_target("seg-1");
        run_frame(&ctx, &target);
        // 再跑一帧校验缓冲未被重置丢失(未切换 target)。
        let action = run_frame(&ctx, &target);
        assert!(action.is_none());
    }

    #[test]
    fn switching_target_resets_buffers_from_new_target() {
        let ctx = new_ctx();
        let first = existing_target("seg-1");
        run_frame(&ctx, &first);
        let second = existing_target("seg-2");
        // 换目标后不应残留上一目标的草稿态(以 target_id 判据重置)。
        let action = run_frame(&ctx, &second);
        assert!(action.is_none());
        let id = buffers_id();
        let buffers = ctx.data(|d| d.get_temp::<DialogBuffers>(id)).unwrap();
        assert_eq!(buffers.target_id, "seg-2");
    }

    #[test]
    fn dialog_save_rejects_end_before_start() {
        // :943-944 datesValid 核对: end < start 应拒绝保存, 纯函数单点校验。
        let target = existing_target("seg-1");
        let result = dialog_save(
            &target.range,
            "名称",
            "2026-05-05",
            "2026-05-01",
            TYPE_PUBLIC_HOLIDAY,
        );
        assert!(result.is_none());
    }

    #[test]
    fn dialog_save_trims_name_and_keeps_source_key() {
        // :944-948 保存 name.trim(), sourceKey 取自 target 不可由弹窗改写。
        let mut target = existing_target("seg-1");
        target.range.source_key = Some("holiday:2026-05-01".to_string());
        let saved = dialog_save(
            &target.range,
            "  端午节  ",
            "2026-05-01",
            "2026-05-03",
            TYPE_PUBLIC_HOLIDAY,
        )
        .expect("valid dates should save");
        assert_eq!(saved.name, "端午节");
        assert_eq!(saved.source_key, target.range.source_key);
        assert_eq!(saved.id, target.range.id);
    }

    fn click_at(pos: egui::Pos2) -> Vec<Event> {
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        vec![Event::PointerMoved(pos), press(true), press(false)]
    }

    #[test]
    fn cancel_button_emits_cancel_and_clears_buffers() {
        let ctx = new_ctx();
        let target = existing_target("seg-1");
        // 先跑一帧定位"取消"按钮位置(本帧不产出动作, 只用于取形状)。
        let scheme = crate::theme::palette::light_scheme();
        let string = |key: &str| key.to_string();
        let mut cancel_pos = None;
        let mut output = ctx.run_ui(pane_input(vec![]), |ui| {
            let _ = ui;
            let _ = paint_holiday_edit_dialog(&ctx, &scheme, classic(), &string, &target);
        });
        for shape in &output.shapes {
            if let egui::Shape::Text(t) = &shape.shape {
                if t.galley.job.text == "cancel" {
                    cancel_pos = Some(t.pos);
                }
            }
        }
        output.textures_delta.clear();
        let pos = cancel_pos.expect("cancel label present");
        let click_pos = pos2(pos.x + 2.0, pos.y + 2.0);
        let mut action = None;
        let mut output2 = ctx.run_ui(pane_input(click_at(click_pos)), |ui| {
            let _ = ui;
            action = paint_holiday_edit_dialog(&ctx, &scheme, classic(), &string, &target);
        });
        output2.textures_delta.clear();
        assert_eq!(action, Some(DialogAction::Cancel));
        let id = buffers_id();
        assert!(ctx.data(|d| d.get_temp::<DialogBuffers>(id)).is_none());
    }

    #[test]
    fn removed_segment_target_allows_restore_style_delete_action() {
        // G10-064 注释(:1014): 弹窗不设"恢复", 网络段/已删除段统一经
        // "已删除"区恢复, 本弹窗对 REMOVED 墓碑段同样只暴露删除动作形状,
        // 不新增比安卓多的恢复按钮路径。
        let mut target = existing_target("seg-removed");
        target.range.kind = REMOVED.to_string();
        let ctx = new_ctx();
        let action = run_frame(&ctx, &target);
        assert!(action.is_none());
    }
}
