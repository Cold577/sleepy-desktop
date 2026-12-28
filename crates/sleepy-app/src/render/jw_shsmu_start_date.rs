//! jw-shsmu-start-date 批: 上海交大医学院(shsmu)按日期排课、尚无可确认
//! 开学日期时的第一周日期弹框, 对位 `JwImportActivity.kt:1288-1315`
//! `shsmuStartReply?.let { ... AlertDialog(...) }`:
//! - 标题/日期字段标签均为 `import_week_start`, 正文
//!   `jw_dated_calendar_required`, 两段之间间距 12dp(Column
//!   `spacedBy(12.dp)`)。
//! - 确定(`import_confirm`): 日期经 `calendar::shsmu::date` 校验, 无效
//!   只把输入框标红、不关闭弹框(:1312-1313); 任何改动(`onValueChange`)
//!   清掉错误态(:1290)。有效才产出 `Confirmed`, 由调用方
//!   `bind`(:1313 同款)。
//! - 取消(`cancel`): 产出 `Cancelled`, 对位 :1314 `dismissButton`——
//!   安卓侧点弹框外部(`onDismissRequest`)同样落 `reply(null)`, 桌面本批
//!   仅接住显式「取消」键(与 `jw_catalog_notice.rs` 同一写法, 均未实现
//!   点击遮罩外关闭, 不是本批新增的差异)。
//!
//! 遮罩/圆角/按钮样式照搬 `render::jw_catalog_notice`(同一套
//! `Area`+`Frame`+`dialog_action_buttons` 骨架), 不重写一份。

use egui::{Align2, Area, Color32, Frame, Margin};

use crate::render::import::{dialog_action_buttons, DialogButton};
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
const DIALOG_TEXT_BOTTOM_DP: f32 = 24.0;
/// Column(verticalArrangement = Arrangement.spacedBy(12.dp)) 对位
/// (:1291) 正文与日期输入框之间的间距。
const DIALOG_FIELD_GAP_DP: f32 = 12.0;

/// 弹框帧动作。`None` = 本帧无点击。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwShsmuStartDateAction {
    None,
    /// 「确定」且日期校验通过(对位 :1313 `reply(firstWeekDate)`), 携带
    /// 输入框原文(`yyyy-MM-dd`), 调用方自行 `bind`。
    Confirmed(String),
    /// 「取消」(对位 :1314 `reply(null)`)。
    Cancelled,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 绘制 + 动作消费。`value`/`is_error` 由调用方(main.rs)持有跨帧(对位
/// `remember(reply) { mutableStateOf(...) }` 的桌面投影), 本函数每帧
/// 原地改写, 不自行缓存。
pub fn show_jw_shsmu_start_date(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    value: &mut String,
    is_error: &mut bool,
    locale: &str,
) -> JwShsmuStartDateAction {
    let mut action = JwShsmuStartDateAction::None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    Area::new(egui::Id::unique("jw_shsmu_start_date"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = resolve_string_locale("import_week_start", locale);
                    styled_label(ui, &title, TypeToken::HeadlineSmall, scheme.on_surface);
                    ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                    let body = resolve_string_locale("jw_dated_calendar_required", locale);
                    styled_label(ui, &body, TypeToken::BodyMedium, scheme.on_surface_variant);
                    ui.add_space(DIALOG_FIELD_GAP_DP);
                    let field_label = resolve_string_locale("import_week_start", locale);
                    let label_color = if *is_error {
                        scheme.error
                    } else {
                        scheme.on_surface_variant
                    };
                    styled_label(ui, &field_label, TypeToken::BodySmall, label_color);
                    ui.add_space(4.0);
                    let border_color = if *is_error {
                        scheme.error
                    } else {
                        scheme.surface_container_highest
                    };
                    Frame::new()
                        .stroke(egui::Stroke::new(1.0, border_color))
                        .corner_radius(corner_radius(ShapeToken::Medium))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(content_width - 24.0);
                            let mut edit = egui::TextEdit::singleline(value)
                                .frame(egui::Frame::NONE)
                                .hint_text("yyyy-MM-dd")
                                .desired_width(f32::INFINITY);
                            if *is_error {
                                edit = edit.text_color(scheme.error);
                            }
                            if ui.add(edit).changed() {
                                *is_error = false;
                            }
                        });
                    ui.add_space(20.0);
                    let cancel = resolve_string_locale("cancel", locale);
                    let confirm = resolve_string_locale("import_confirm", locale);
                    match dialog_action_buttons(ui, scheme, &cancel, &confirm, content_width) {
                        Some(DialogButton::Third) => action = JwShsmuStartDateAction::Cancelled,
                        Some(DialogButton::Confirm) => {
                            if sleepy_jw::calendar::shsmu::date(value.as_str()).is_some() {
                                action = JwShsmuStartDateAction::Confirmed(value.clone());
                            } else {
                                *is_error = true;
                            }
                        }
                        None => {}
                    }
                    ui.add_space(DIALOG_TEXT_BOTTOM_DP);
                });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // Area 首帧之后有淡入动画, egui 默认的动画时长会让 frame1(垫场后
        // 的第二帧)取到的仍是未完全不透明的中间态——文字 galley 本身
        // 已经在正确位置, 但保险起见把动画时长清零, 与仓库其余 Area
        // 测试同一手法对齐(不升级/不新增依赖)。
        ctx.options_mut(|opt| opt.animation_time = 0.0);
        ctx
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        }
    }

    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹框应画出「{label}」文案"))
    }

    fn click_at(pos: egui::Pos2) -> RawInput {
        RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        }
    }

    /// Area 第一帧不可见(量尺寸帧), 真实点击定位要等垫场之后的 frame1
    /// (与 `jw_catalog_notice.rs`/`settings.rs` 既有测试同一手法)。
    fn primed_frames(ctx: &Context, value: &mut String, is_error: &mut bool) -> egui::FullOutput {
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_shsmu_start_date(ui.ctx(), &scheme(), value, is_error, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_shsmu_start_date(ui.ctx(), &scheme(), value, is_error, "zh-CN");
        });
        frame1.textures_delta.clear();
        frame1
    }

    #[test]
    fn first_frame_without_click_produces_no_action() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
            assert_eq!(action, JwShsmuStartDateAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn invalid_date_confirm_sets_error_without_action() {
        let ctx = app_ctx();
        let mut value = "not-a-date".to_string();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let confirm_center = label_center(&frame1, "确认");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::None);
        assert!(is_error);
    }

    #[test]
    fn editing_after_error_clears_it() {
        let ctx = app_ctx();
        let mut value = "not-a-date".to_string();
        let mut is_error = true;
        let mut frame = ctx.run_ui(base_input(), |ui| {
            let _ =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
        });
        frame.textures_delta.clear();
        // `changed()` 需要真实文本变更事件, egui 的 `TextEdit` 在没有
        // 焦点/光标事件时不会自行判定"改动"; 以 egui 既有做法直接改写
        // 底层字符串再跑一帧等价于 `onValueChange` 被调用一次(本弹框的
        // 清错判据只认 `changed()`, 不认值本身), 故这里改用 egui 提供
        // 的 `Event::Text` 让 widget 自己产生一次真实变更。
        let mut edit_input = base_input();
        edit_input.events.push(Event::Text("x".to_string()));
        let mut frame2 = ctx.run_ui(edit_input, |ui| {
            let _ =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert!(!is_error);
    }

    #[test]
    fn valid_date_confirm_produces_confirmed_action() {
        let ctx = app_ctx();
        let mut value = "2026-09-01".to_string();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let confirm_center = label_center(&frame1, "确认");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            action,
            JwShsmuStartDateAction::Confirmed("2026-09-01".to_string())
        );
    }

    #[test]
    fn cancel_click_produces_cancelled_action() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let cancel_center = label_center(&frame1, "取消");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(cancel_center), |ui| {
            action =
                show_jw_shsmu_start_date(ui.ctx(), &scheme(), &mut value, &mut is_error, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::Cancelled);
    }
}
