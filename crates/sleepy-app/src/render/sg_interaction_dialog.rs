//! jw-sg-asset 第 2 步: `JwSgAssetInteraction.kt`(:93-170) 三种原生
//! `AlertDialog`(alert/prompt/singleSelection)的桌面绘制面。
//!
//! 本文件只画弹窗、消费一帧内的点击/输入并把动作回传给调用方;
//! 不持有 `SgInteraction` 状态机, 不接入登录流程(留给后续批次按
//! 断点 A/B 接线), 因此调用方自行决定何时据 `InteractionRequest`
//! 建起始编辑态、何时据动作更新/回灌 `sleepy_jw::parsers::sg_bridge
//! ::interaction::SgInteraction`。
//!
//! 安卓行号对照(JwSgAssetInteraction.kt, 冻结 b356e2349):
//! - :104-111 builder = `setTitle(request.title)` + 确认键文案
//!   `confirmText.ifBlank { android.R.string.ok }` + 取消键固定
//!   `android.R.string.cancel`(桌面取 strings 表 `ok`/`cancel` 键,
//!   与系统默认文案逐 locale 对齐, 见 `strings_locales.rs`);
//! - :113 `Kind.ALERT`: `setMessage(request.content).setView(error)`,
//!   `setTitle` 保留(标准标题区), 无输入控件;
//! - :114-123 `Kind.PROMPT`: `setMessage(request.tip)`(不是 content)
//!   + 自定义 view = 输入框(默认文本 `defaultText`, 光标置尾) + 下方
//!     错误文案, `setTitle` 同样保留;
//! - :125-145 `Kind.SELECTION`: `setCustomTitle(title)` 整体替换标准
//!   标题区(标题文字 + 错误文案都挪进这个自定义 view, 不再有
//!   `setMessage` 正文), 下方是原生单选列表
//!   `setSingleChoiceItems(items, selected ?: -1)`;
//! - :147-154 按钮可用性 `updateControls`: 正键 `!submitting &&
//!   (kind != SELECTION || selectedIndex != null)`, 负键恒可点;
//! - :130-136 点选项即清错误文案可见性(`error.visibility = GONE`),
//!   提交中禁止改选;
//! - :163-171 `submit`: ALERT → `true`; PROMPT → 当前输入框文本(控件
//!   缺失则静默不提交, 不是提交空串); SELECTION → 当前选中下标(越界
//!   或未选则不提交)。
//!
//! 测试策略: 本模块的全部样本(标题/正文/items/默认值)均为测试里手写
//! 的合成请求, 不对应任何真实抓包存档——只核验布局分支与动作编码,
//! 不含业务数据, 记档为合成。

use egui::{Align2, Area, Color32, Frame, Margin};

use crate::render::import::{dialog_action_buttons, DialogButton};
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::parsers::sg_bridge::eval::RespondValue;
use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind};

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
const DIALOG_TEXT_BOTTOM_DP: f32 = 24.0;

/// 编辑中的弹窗态(对位 `Active` 的显示面, :29-37 + :93-99)。调用方在
/// `handle_request`/`handle_acknowledged` 产出新请求或新错误时重建,
/// 帧内的文本/选中变化由本模块原地改写同一个值。
#[derive(Debug, Clone, PartialEq)]
pub struct SgDialogEditState {
    /// `Kind::Prompt` 专用, 初始 = `request.default_text`(:117 `setText` +
    /// `setSelection` 置尾, 桌面文本框天然光标在尾, 不单独处理)。
    pub input_text: String,
    /// `Kind::Selection` 专用, 初始 = `request.default_selected_index`
    /// 落在 `items` 范围内的值, 否则 `None`(对应 :126 `checkedItem ?: -1`)。
    pub selected_index: Option<i32>,
    /// :59-67 `handleAcknowledged` false 分支写入的服务端错误文案。
    pub error_text: String,
    pub error_visible: bool,
    /// :147-149 `!submitting` 之外的那一半由调用方据 ack 等待态维护。
    pub submitting: bool,
}

impl SgDialogEditState {
    /// 对位 `showNext`(:93-99)为一个新请求建起始态。
    pub fn initial(request: &InteractionRequest) -> Self {
        let selected = request
            .default_selected_index
            .filter(|index| (0..request.items.len() as i32).contains(index));
        Self {
            input_text: request.default_text.clone(),
            selected_index: selected,
            error_text: String::new(),
            error_visible: false,
            submitting: false,
        }
    }
}

/// 确认键携带的答案值(对位 `submit`:163-171 的编码面)。
#[derive(Debug, Clone, PartialEq)]
pub enum SgDialogAction {
    /// 本帧无点击。
    None,
    /// 正键点击且通过 :147-154 可用性闸(`submit` 内 `return` 的分支本层
    /// 直接不产出 `Confirmed`, 与安卓点了也不会真正提交一致)。
    Confirmed(RespondValue),
    /// 负键 / 对位宿主 `onCancel`/`onDismiss`(本层只给按钮, 背景点击
    /// 与返回键收尾留给接线批次)。
    Cancelled,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// M3 RadioButton 折算(同 `render::sheets::paint_radio` 的画法, 本文件
/// 独立持有避免跨模块暴露私有函数)。
fn paint_radio(ui: &mut egui::Ui, selected: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter()
        .circle_stroke(center, 9.0, egui::Stroke::new(2.0, color));
    if selected {
        ui.painter().circle_filled(center, 5.0, color);
    }
}

/// 正键可用性(:147-149): 提交中恒禁用; 否则仅 `Selection` 要求已选中。
fn positive_enabled(request: &InteractionRequest, state: &SgDialogEditState) -> bool {
    !state.submitting && (request.kind != Kind::Selection || state.selected_index.is_some())
}

/// 绘制弹窗一帧并消费本帧点击/输入, 原地改写 `state`, 返回终态动作。
///
/// - `alert`/`prompt`/`singleSelection` 三分支齐全(对位 :113-145);
/// - 标题/按钮文案/默认值/校验/默认选中项均照安卓(见模块头行号表);
/// - 不做取消时的回传值编码(那是 `SgInteraction::cancel_session` 的
///   职责), 本函数的 `Cancelled` 只代表"用户点了取消键"这个动作本身。
pub fn show_sg_interaction_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    request: &InteractionRequest,
    state: &mut SgDialogEditState,
    locale: &str,
) -> SgDialogAction {
    let mut action = SgDialogAction::None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    Area::new(egui::Id::unique("sg_interaction_dialog"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    if request.kind == Kind::Selection {
                        // :125-145 setCustomTitle: 标题文字 + 错误文案
                        // 一并挪进自定义标题区, 不再画标准标题/正文。
                        styled_label(
                            ui,
                            &request.title,
                            TypeToken::HeadlineSmall,
                            scheme.on_surface,
                        );
                        if state.error_visible {
                            ui.add_space(8.0);
                            styled_label(
                                ui,
                                &state.error_text,
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                        }
                    } else {
                        styled_label(
                            ui,
                            &request.title,
                            TypeToken::HeadlineSmall,
                            scheme.on_surface,
                        );
                        ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                        let message = if request.kind == Kind::Prompt {
                            &request.tip
                        } else {
                            &request.content
                        };
                        styled_label(
                            ui,
                            message,
                            TypeToken::BodyMedium,
                            scheme.on_surface_variant,
                        );
                    }
                    ui.add_space(20.0);

                    match request.kind {
                        Kind::Alert => {
                            if state.error_visible {
                                styled_label(
                                    ui,
                                    &state.error_text,
                                    TypeToken::BodyMedium,
                                    scheme.on_surface_variant,
                                );
                                ui.add_space(20.0);
                            }
                        }
                        Kind::Prompt => {
                            ui.add_enabled_ui(!state.submitting, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.input_text)
                                        .desired_width(content_width),
                                );
                            });
                            if state.error_visible {
                                ui.add_space(8.0);
                                styled_label(
                                    ui,
                                    &state.error_text,
                                    TypeToken::BodyMedium,
                                    scheme.on_surface_variant,
                                );
                            }
                            ui.add_space(20.0);
                        }
                        Kind::Selection => {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                for (index, item) in request.items.iter().enumerate() {
                                    let index = index as i32;
                                    let is_selected = state.selected_index == Some(index);
                                    let row_response = ui
                                        .horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let radio_color = if is_selected {
                                                scheme.primary
                                            } else {
                                                scheme.on_surface_variant
                                            };
                                            paint_radio(ui, is_selected, radio_color);
                                            styled_label(
                                                ui,
                                                item,
                                                TypeToken::BodyMedium,
                                                scheme.on_surface,
                                            );
                                        })
                                        .response;
                                    if !state.submitting {
                                        let interact = ui.interact(
                                            row_response.rect,
                                            ui.scope_id().with(("sg_interaction_item", index)),
                                            egui::Sense::click(),
                                        );
                                        if interact.clicked() {
                                            // :130-136 click_item: 改选即清错误。
                                            state.selected_index = Some(index);
                                            state.error_visible = false;
                                        }
                                    }
                                }
                            });
                            ui.add_space(20.0);
                        }
                    }

                    let confirm_text = if request.confirm_text.trim().is_empty() {
                        resolve_string_locale("ok", locale)
                    } else {
                        request.confirm_text.clone()
                    };
                    let cancel_text = resolve_string_locale("cancel", locale);
                    let can_confirm = positive_enabled(request, state);
                    ui.add_enabled_ui(true, |ui| {
                        if let Some(clicked) = dialog_action_buttons(
                            ui,
                            scheme,
                            &cancel_text,
                            &confirm_text,
                            content_width,
                        ) {
                            match clicked {
                                DialogButton::Third => action = SgDialogAction::Cancelled,
                                DialogButton::Confirm if can_confirm => {
                                    let answer = match request.kind {
                                        Kind::Alert => RespondValue::Bool(true),
                                        Kind::Prompt => {
                                            RespondValue::Text(state.input_text.clone())
                                        }
                                        Kind::Selection => RespondValue::Int(
                                            state.selected_index.expect("can_confirm 已核验已选中")
                                                as i64,
                                        ),
                                    };
                                    action = SgDialogAction::Confirmed(answer);
                                }
                                DialogButton::Confirm => {}
                            }
                        }
                    });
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
            .unwrap_or_else(|| panic!("弹窗应画出「{label}」文案"))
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

    /// 合成样本: 本测试模块里手写的请求/选项均为测试夹具, 不对应任何
    /// 真实抓包存档, 只核验分支与编码, 不含业务数据。
    fn alert_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 1,
            kind: Kind::Alert,
            title: "标题".to_string(),
            content: "正文内容".to_string(),
            confirm_text: String::new(),
            tip: String::new(),
            default_text: String::new(),
            items: Vec::new(),
            default_selected_index: None,
        }
    }

    fn prompt_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 2,
            kind: Kind::Prompt,
            title: "输入标题".to_string(),
            content: String::new(),
            confirm_text: "提交".to_string(),
            tip: "请输入学号".to_string(),
            default_text: "2021001".to_string(),
            items: Vec::new(),
            default_selected_index: None,
        }
    }

    fn selection_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 3,
            kind: Kind::Selection,
            title: "选择校区".to_string(),
            content: String::new(),
            confirm_text: String::new(),
            tip: String::new(),
            default_text: String::new(),
            items: vec!["九龙湖校区".to_string(), "丁家桥校区".to_string()],
            default_selected_index: Some(0),
        }
    }

    #[test]
    fn alert_first_frame_without_click_produces_no_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action =
                show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
            assert_eq!(action, SgDialogAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn alert_confirm_click_submits_true() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let confirm_center = label_center(&frame1, "确定");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Confirmed(RespondValue::Bool(true)));
    }

    #[test]
    fn alert_cancel_click_produces_cancelled() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let cancel_center = label_center(&frame1, "取消");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(cancel_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Cancelled);
    }

    #[test]
    fn prompt_uses_tip_as_message_and_default_text_as_initial_input() {
        let request = prompt_request();
        let state = SgDialogEditState::initial(&request);
        assert_eq!(state.input_text, "2021001");
        let ctx = app_ctx();
        let scheme = scheme();
        let mut state = state;
        // 与其余点击类用例一致先跑一帧热身(Area 首帧无记忆尺寸, 文案帧
        // 以第二帧为准), 热身帧的纹理增量在断言前先行清空, 避免中途
        // panic 时因 unwind 丢弃未清空的 TexturesDelta 触发二次 panic
        // 升级为 abort, 掩盖断言本身的失败信息。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();
        let message_shown = out.shapes.iter().any(|c| {
            matches!(
                &c.shape,
                Shape::Text(t) if t.galley.job.text == request.tip
            )
        });
        assert!(message_shown, "prompt 应显示 tip 而不是 content");
    }

    #[test]
    fn prompt_confirm_submits_edited_text() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = prompt_request();
        let mut state = SgDialogEditState::initial(&request);
        state.input_text = "2022002".to_string();

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let confirm_center = label_center(&frame1, "提交");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            action,
            SgDialogAction::Confirmed(RespondValue::Text("2022002".to_string()))
        );
    }

    #[test]
    fn selection_initial_state_honors_default_selected_index() {
        let request = selection_request();
        let state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, Some(0));
    }

    #[test]
    fn selection_default_selected_index_out_of_range_is_dropped() {
        let mut request = selection_request();
        request.default_selected_index = Some(9);
        let state = SgDialogEditState::initial(&request);
        assert_eq!(
            state.selected_index, None,
            "越界默认选中按安卓 checkedItem=-1 对位丢弃"
        );
    }

    #[test]
    fn selection_positive_disabled_without_selection() {
        let mut request = selection_request();
        request.default_selected_index = None;
        let state = SgDialogEditState::initial(&request);
        assert!(!positive_enabled(&request, &state));
    }

    #[test]
    fn selection_item_click_then_confirm_submits_chosen_index() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut request = selection_request();
        request.default_selected_index = None;
        let mut state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, None);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let item_center = label_center(&frame1, "丁家桥校区");

        let mut frame2 = ctx.run_ui(click_at(item_center), |ui| {
            let action =
                show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
            assert_eq!(action, SgDialogAction::None, "点选项本帧不应提交");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            state.selected_index,
            Some(1),
            ":130-136 click_item 应写入选中下标"
        );

        let mut frame3 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame3.textures_delta.clear();
        let confirm_center = label_center(&frame3, "确定");

        let mut action = SgDialogAction::None;
        let mut frame4 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame4.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Confirmed(RespondValue::Int(1)));
    }

    #[test]
    fn submitting_disables_positive_even_for_alert() {
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        state.submitting = true;
        assert!(!positive_enabled(&request, &state));
    }
}
