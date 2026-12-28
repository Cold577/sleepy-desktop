//! C05a 续批: 选校未通过准入时的 catalogNotice 提示弹窗 (对位
//! `JwImportActivity.kt:1325-1349` 的 `AlertDialog`: 标题 = 学校名,
//! 正文按 `mayTry` 分流文案。
//!
//! jw-outcomes 批补齐 `mayTry` 为真时的二次确认通道(:1327 `mayTry`/
//! :1334-1346): 确认键文案随 `mayTry` 切成「仍要尝试」(`jw_catalog_try`),
//! 并新增一个「关闭」次键(dismissButton, 仅 `mayTry` 时渲染, :1346);
//! `mayTry` 为假时保留本批此前的单键「关闭」布局, 不产生比安卓多的行为。
//! 两键布局复用 `render::import::dialog_action_buttons`(第三键
//! secondaryContainer 在左对位 dismissButton「关闭」, 确认键 primary 在右
//! 对位 confirmButton「仍要尝试」, 与安卓 Compose AlertDialog 的
//! dismiss-左/confirm-右顺序一致), 不重写一份按钮测宽/排布逻辑。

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
/// 安卓 AlertDialog 正文下方 24dp 接按钮行(`DIALOG_PADDING_DP` 同值, 独立
/// 具名避免把"正文接按钮"的间距跟"弹框四边内边距"混为一谈)。按钮下方不再
/// 额外加高——`Frame::inner_margin(DIALOG_PADDING_DP)` 已经是弹框自身的
/// 底部内边距, 对位安卓同一个 AlertDialog 的 contentPadding, 叠加会比
/// 安卓多留一份 24dp。
const DIALOG_BUTTON_TOP_DP: f32 = 24.0;

/// 弹窗帧动作。`None` = 本帧无点击。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwCatalogNoticeAction {
    None,
    /// 「关闭」: 对位 :1328 `onDismissRequest`/非 `mayTry` 的 :1341 分支,
    /// 以及 `mayTry` 为真时的 :1346 `dismissButton`——两处文案与落位相同,
    /// 调用方一律清空通知态、不跳转。
    Dismissed,
    /// 「仍要尝试」: 仅 `mayTry` 为真时可能产生, 对位 :1334-1340——调用方
    /// 应走与准入通过相同的开窗请求 (`login_shell_config_for` 装配同款
    /// `LoginShellConfig`)。
    TryAnyway,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 绘制 + 动作消费。`may_try` 对位 :1327 `mayTry = school.isUnverified &&
/// school.canImport`, 由调用方(`decide_school_select_outcome` 已算出)传入。
pub fn show_jw_catalog_notice(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    school_name: &str,
    message_key: &str,
    may_try: bool,
    locale: &str,
) -> JwCatalogNoticeAction {
    let mut action = JwCatalogNoticeAction::None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    Area::new(egui::Id::unique("jw_catalog_notice"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    styled_label(ui, school_name, TypeToken::HeadlineSmall, scheme.on_surface);
                    ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                    let message = resolve_string_locale(message_key, locale);
                    styled_label(
                        ui,
                        &message,
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                    ui.add_space(DIALOG_BUTTON_TOP_DP);
                    let close = resolve_string_locale("jw_pending_close", locale);
                    if may_try {
                        let try_anyway = resolve_string_locale("jw_catalog_try", locale);
                        match dialog_action_buttons(ui, scheme, &close, &try_anyway, content_width)
                        {
                            Some(DialogButton::Third) => action = JwCatalogNoticeAction::Dismissed,
                            Some(DialogButton::Confirm) => {
                                action = JwCatalogNoticeAction::TryAnyway
                            }
                            None => {}
                        }
                    } else {
                        ui.allocate_ui_with_layout(
                            egui::vec2(content_width, 0.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button(&close).clicked() {
                                    action = JwCatalogNoticeAction::Dismissed;
                                }
                            },
                        );
                    }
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

    /// 给定一帧渲染产物, 按文字命中对应按钮标签的几何中心(与 settings.rs
    /// 语言菜单点击测试同一手法: 扫 `frame.shapes` 找目标文案的 `Shape::Text`,
    /// 点它的中心即点中承载它的按钮)。
    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹窗应画出「{label}」按钮文案"))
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

    #[test]
    fn first_frame_without_click_produces_no_action_not_may_try() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
            assert_eq!(action, JwCatalogNoticeAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn first_frame_without_click_produces_no_action_may_try() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
            assert_eq!(action, JwCatalogNoticeAction::None);
        });
        out.textures_delta.clear();
    }

    /// 非 `mayTry`: 唯一的「关闭」键点击应产出 `Dismissed`(对位 :1341)。
    #[test]
    fn close_only_button_click_dismisses() {
        let ctx = app_ctx();
        let scheme = scheme();

        // Area 首次使用的那一帧是量尺寸帧(隐形、不可交互), 真实尺寸要到
        // 下一帧才确定——先垫一帧(同 settings.rs 语言菜单测试手法), 真正
        // 用来定位按钮文字的是垫场之后的 frame1。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let close_center = label_center(&frame1, "关闭");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(close_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::Dismissed);
    }

    /// `mayTry`: 点「仍要尝试」应产出 `TryAnyway`(对位 :1334-1340)。
    #[test]
    fn may_try_confirm_button_click_returns_try_anyway() {
        let ctx = app_ctx();
        let scheme = scheme();

        // 同上: 先垫一帧量尺寸帧, 再用下一帧定位按钮文字。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let try_center = label_center(&frame1, "仍要尝试");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(try_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::TryAnyway);
    }

    /// `mayTry`: 点第二个「关闭」键(dismissButton)应产出 `Dismissed`,
    /// 不是 `TryAnyway`(对位 :1346)。
    #[test]
    fn may_try_dismiss_button_click_returns_dismissed() {
        let ctx = app_ctx();
        let scheme = scheme();

        // 同上: 先垫一帧量尺寸帧, 再用下一帧定位按钮文字。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let close_center = label_center(&frame1, "关闭");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(close_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::Dismissed);
    }
}
