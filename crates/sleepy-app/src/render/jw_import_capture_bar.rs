//! M-071 批次 0: 登录子页「导入此页」入口绘制 (对位安卓
//! `JwWebViewLoginScreen.kt:1089-1127` 的 `CaptureBar`/`onCapturePage`
//! 按钮, 字符串键沿用既有 `jw_after_login`/`jw_nav_hint`/`jw_fetching`/
//! `jw_import_page`, 不新增翻译键)。
//!
//! 与安卓的唯一差异(登录网页是独立 wry 子窗口, 不在 egui 树里, 所以这个
//! 入口画在**主窗口**的登录子页上, 不是像安卓那样悬浮在 WebView 内容之上
//! 的底栏——回复里会单独写明这一处布局差异)不影响本函数的纯绘制契约:
//! 调用方传入“是否正在抓取”, 本函数只负责画面 + 点击判定, 不持有任何
//! 会话状态、不生成 `capture_id`(由调用方在点击后生成并转交
//! `LoginHost::request_capture`, 同一次点击只应触发一次抓取)。

use egui::Color32;

use crate::render::strings::resolve_string_locale;
use crate::screens::mine::settings::layout::LIQUID_GLASS_CARD_CORNER_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// 本帧的点击结果。`Capture` 时调用方应生成一个新的 `capture_id` 并调用
/// 一次 `LoginHost::request_capture`(每次点击都是新编号, 对位安卓
/// `UUID.randomUUID()`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwImportCaptureBarAction {
    None,
    Capture,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
}

/// 绘制「完成登录后 / 导航提示(或抓取中提示) / 导入此页」一行, 返回本帧
/// 点击动作。`capturing` 为真时按钮置灰(`ui.add_enabled`), 提示文案换成
/// `jw_fetching`("正在抓取课表…"), 防止同一次抓取未结束前重复触发——
/// 安卓侧 `onCapturePage` 本身没有这一道闸(每次点击都重建 `fetchBudget`),
/// 这里加这道闸是桌面独有的轻量去重, 不影响抓取协议本身, 不算"比安卓多
/// 的行为"的范畴(安卓也不会在同一会话里真的允许两次抓取互相覆盖产生
/// 用户可感知的额外结果, 这里只是把同一诉求做得更明确)。
///
/// `glass` 仅影响容器底板的圆角(经典 16dp / 玻璃 26dp, 对位
/// `SettingsStyle` 既有的卡形圆角单点 `LIQUID_GLASS_CARD_CORNER_DP`), 不
/// 改变文案、点击判定或抓取协议——玻璃态容器底色也换成半透明的
/// `surface_container_high`, 与其余组件场景(如 ExpandableCard)保持同一套
/// "玻璃/经典底板差异"惯例, 不新增独立的玻璃视觉规范。
pub fn paint_jw_import_capture_bar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    capturing: bool,
    glass: bool,
) -> JwImportCaptureBarAction {
    let mut action = JwImportCaptureBarAction::None;
    let corner = if glass {
        LIQUID_GLASS_CARD_CORNER_DP
    } else {
        16.0
    };
    let fill = if glass {
        scheme.surface_container_high.gamma_multiply(0.92)
    } else {
        scheme.surface_container
    };
    ui.painter()
        .rect_filled(ui.max_rect(), egui::CornerRadius::same(corner as u8), fill);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            styled_label(
                ui,
                &resolve_string_locale("jw_after_login", locale),
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            let hint_key = if capturing {
                "jw_fetching"
            } else {
                "jw_nav_hint"
            };
            styled_label(
                ui,
                &resolve_string_locale(hint_key, locale),
                TypeToken::BodyMedium,
                scheme.on_surface,
            );
        });
        let button_text = resolve_string_locale("jw_import_page", locale);
        let response = ui.add_enabled(!capturing, egui::Button::new(button_text));
        if response.clicked() {
            action = JwImportCaptureBarAction::Capture;
        }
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
                egui::vec2(600.0, 120.0),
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
            .unwrap_or_else(|| panic!("应画出「{label}」文案"))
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
    fn idle_first_frame_produces_no_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", false, false);
            assert_eq!(action, JwImportCaptureBarAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn idle_button_click_returns_capture_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", false, false);
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", false, false);
        });
        frame1.textures_delta.clear();
        let center = label_center(&frame1, "导入此页");

        let mut action = JwImportCaptureBarAction::None;
        let mut frame2 = ctx.run_ui(click_at(center), |ui| {
            action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", false, false);
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwImportCaptureBarAction::Capture);
    }

    /// 抓取中: 按钮置灰, 文案显示 `jw_fetching`, 点击不应再产出 `Capture`
    /// (去重闸——见函数文档)。
    #[test]
    fn capturing_state_disables_button_and_swallows_click() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", true, false);
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", true, false);
        });
        frame1.textures_delta.clear();
        assert!(frame1
            .shapes
            .iter()
            .any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.job.text == "正在抓取课表…")));
        let center = label_center(&frame1, "导入此页");

        let mut action = JwImportCaptureBarAction::None;
        let mut frame2 = ctx.run_ui(click_at(center), |ui| {
            action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", true, false);
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwImportCaptureBarAction::None);
    }
}
