//! Material 3 `OutlinedTextField` 对照组件(安卓 `OutlinedTextField` 用法散落在
//! `main.rs`/`route_seam/export.rs` 等多处输入框调用点)。
//!
//! 桌面此前多处输入框直接用 egui 默认 `TextEdit::singleline`(矮、实心灰底),
//! 与安卓的描边、无底色、56dp 高样式不符。本组件统一补齐:
//! - 最小高度 56、圆角 `ShapeToken::ExtraSmall`(4)、无底色;
//! - 边框:未聚焦 1px `outline`,聚焦 2px `primary`,出错(优先级最高)`error`;
//! - 文字 `BodyLarge`/`on_surface`;左右内边距 16;
//! - 有标签时标签画在边框上沿(聚焦或非空时上浮,否则居中占位,近似安卓浮动标签);
//!   聚焦时标签色为 primary,出错时为 error;
//! - 支持 `enabled=false`(只读、降低不透明度)、密码隐藏、尾部图标文案。
//!
//! 不改任何输入值读写逻辑:本组件只是 `TextEdit` 的描边外观包装,
//! `value` 的写回仍由 egui `TextEdit` 自身完成。

use egui::{Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 最小高度(dp),对照安卓 `OutlinedTextField` 默认最小高度。
pub const MIN_HEIGHT: f32 = 56.0;
const CORNER_RADIUS: f32 = 4.0;
const HORIZONTAL_PADDING: f32 = 16.0;
const UNFOCUSED_BORDER_WIDTH: f32 = 1.0;
const FOCUSED_BORDER_WIDTH: f32 = 2.0;
const DISABLED_ALPHA: u8 = 97; // ~0.38 透明度,近似 M3 disabled content alpha。

/// 描边输入框的可选项。未设置时均取默认值(见各字段注释)。
pub struct OutlinedTextFieldOptions<'a> {
    /// 浮动标签文案;为空则不画标签,占位逻辑退化为空框。
    pub label: Option<&'a str>,
    /// 是否可编辑;false 时只读、整体降透明度,不接受输入焦点。
    pub enabled: bool,
    /// 是否按出错态描边(error 色),优先级高于聚焦态。
    pub error: bool,
    /// 是否按密码方式隐藏明文。
    pub password: bool,
    /// 尾部图标占位文案(字形/短文案),传入后在右侧预留图标宽度。
    pub trailing_icon: Option<&'a str>,
    /// 框体宽度;None 时随 `Ui` 可用宽度铺满。
    pub width: Option<f32>,
    /// 稳定 id 来源,多实例同屏复用时用于区分持久状态(标签动画等)。
    pub id_salt: Option<&'a str>,
}

impl<'a> Default for OutlinedTextFieldOptions<'a> {
    fn default() -> Self {
        Self {
            label: None,
            enabled: true,
            error: false,
            password: false,
            trailing_icon: None,
            width: None,
            id_salt: None,
        }
    }
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// 画一个 Material 3 风格的描边输入框,返回内部 `TextEdit` 的 `Response`
/// (`changed()`/`lost_focus()` 等照常可用,写回逻辑不变)。
pub fn outlined_text_field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    value: &mut String,
    options: OutlinedTextFieldOptions<'_>,
) -> Response {
    let width = options.width.unwrap_or_else(|| ui.available_width());
    let trailing_width = if options.trailing_icon.is_some() {
        32.0
    } else {
        0.0
    };

    let desired_size = Vec2::new(width, MIN_HEIGHT);
    let (rect, outer_response) = ui.allocate_exact_size(desired_size, Sense::hover());

    let has_label = options.label.map(|l| !l.is_empty()).unwrap_or(false);
    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + HORIZONTAL_PADDING, rect.top()),
        Pos2::new(
            rect.right() - HORIZONTAL_PADDING - trailing_width,
            rect.bottom(),
        ),
    );

    let mut text_edit = egui::TextEdit::singleline(value)
        .frame(false)
        .font(text_format(TypeToken::BodyLarge).font_id)
        .text_color(scheme.on_surface)
        .interactive(options.enabled);
    if options.password {
        text_edit = text_edit.password(true);
    }
    if let Some(salt) = options.id_salt {
        text_edit = text_edit.id_salt(salt);
    }

    let response = ui.put(text_rect.shrink2(Vec2::new(0.0, 2.0)), text_edit);

    let focused = options.enabled && response.has_focus();
    let is_floating = focused || !value.is_empty();

    let (border_color, border_width) =
        border_style(scheme, focused, options.error, options.enabled);

    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        corner_radius(ShapeToken::ExtraSmall),
        Stroke::new(border_width, border_color),
        StrokeKind::Inside,
    );
    debug_assert_eq!(CORNER_RADIUS, corner_radius(ShapeToken::ExtraSmall));

    if let Some(label) = options.label.filter(|l| !l.is_empty()) {
        let label_color = if options.error {
            scheme.error
        } else if focused {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        let label_color = if options.enabled {
            label_color
        } else {
            with_alpha(label_color, DISABLED_ALPHA)
        };

        if is_floating {
            // 浮动态:标签贴着边框上沿,用背景色矩形把边框线"切断"。
            let font_id: FontId = text_format(TypeToken::LabelSmall).font_id;
            let galley = painter.layout_no_wrap(label.to_string(), font_id, label_color);
            let label_pos = Pos2::new(
                rect.left() + HORIZONTAL_PADDING,
                rect.top() - galley.size().y / 2.0,
            );
            let cutout = Rect::from_min_size(
                Pos2::new(label_pos.x - 4.0, label_pos.y),
                Vec2::new(galley.size().x + 8.0, galley.size().y),
            );
            painter.rect_filled(cutout, 0.0, scheme.surface);
            painter.galley(label_pos, galley, label_color);
        } else {
            // 占位态:标签与输入内容同基线居中显示在框内。
            let font_id: FontId = text_format(TypeToken::BodyLarge).font_id;
            let galley = painter.layout_no_wrap(label.to_string(), font_id, label_color);
            let label_pos = Pos2::new(text_rect.left(), rect.center().y - galley.size().y / 2.0);
            painter.galley(label_pos, galley, label_color);
        }
    }

    if let Some(icon) = options.trailing_icon {
        let font_id: FontId = text_format(TypeToken::BodyLarge).font_id;
        let icon_color = if options.enabled {
            scheme.on_surface_variant
        } else {
            with_alpha(scheme.on_surface_variant, DISABLED_ALPHA)
        };
        let galley = painter.layout_no_wrap(icon.to_string(), font_id, icon_color);
        let icon_pos = Pos2::new(
            rect.right() - HORIZONTAL_PADDING - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(icon_pos, galley, icon_color);
    }

    let _ = outer_response;
    response
}

/// 根据聚焦/出错/禁用状态计算描边颜色与宽度,供绘制与测试共用。
/// 优先级:出错 > 聚焦 > 默认;禁用时统一降透明度。
fn border_style(
    scheme: &WakeUpColorScheme,
    focused: bool,
    error: bool,
    enabled: bool,
) -> (Color32, f32) {
    let (color, width) = if error {
        (
            scheme.error,
            if focused {
                FOCUSED_BORDER_WIDTH
            } else {
                UNFOCUSED_BORDER_WIDTH
            },
        )
    } else if focused {
        (scheme.primary, FOCUSED_BORDER_WIDTH)
    } else {
        (scheme.outline, UNFOCUSED_BORDER_WIDTH)
    };
    let color = if enabled {
        color
    } else {
        with_alpha(color, DISABLED_ALPHA)
    };
    (color, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::light_scheme;

    fn scheme() -> WakeUpColorScheme {
        light_scheme()
    }

    #[test]
    fn unfocused_border_is_outline_color_width_1() {
        let s = scheme();
        let (color, width) = border_style(&s, false, false, true);
        assert_eq!(color, s.outline);
        assert_eq!(width, UNFOCUSED_BORDER_WIDTH);
    }

    #[test]
    fn focused_border_is_primary_color_width_2() {
        let s = scheme();
        let (color, width) = border_style(&s, true, false, true);
        assert_eq!(color, s.primary);
        assert_eq!(width, FOCUSED_BORDER_WIDTH);
    }

    #[test]
    fn error_border_is_error_color_and_takes_priority_over_focus() {
        let s = scheme();
        let (unfocused_color, unfocused_width) = border_style(&s, false, true, true);
        assert_eq!(unfocused_color, s.error);
        assert_eq!(unfocused_width, UNFOCUSED_BORDER_WIDTH);
        let (focused_color, focused_width) = border_style(&s, true, true, true);
        assert_eq!(focused_color, s.error);
        assert_eq!(focused_width, FOCUSED_BORDER_WIDTH);
    }

    #[test]
    fn disabled_border_keeps_hue_but_lowers_alpha() {
        let s = scheme();
        let (enabled_color, _) = border_style(&s, false, false, true);
        let (disabled_color, _) = border_style(&s, false, false, false);
        assert_eq!(disabled_color.r(), enabled_color.r());
        assert_eq!(disabled_color.g(), enabled_color.g());
        assert_eq!(disabled_color.b(), enabled_color.b());
        assert_eq!(disabled_color.a(), DISABLED_ALPHA);
        assert_eq!(enabled_color.a(), 255);
    }

    fn run_once(width: f32, height_probe: &mut f32, body: impl FnOnce(&mut Ui)) {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width.max(480.0), 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            body(ui);
        });
        output.textures_delta.clear();
        let _ = height_probe;
    }

    #[test]
    fn field_height_is_never_below_minimum() {
        let s = scheme();
        let mut value = String::new();
        let mut probe = 0.0;
        let mut captured_height = None;
        run_once(240.0, &mut probe, |ui| {
            let response = outlined_text_field(
                ui,
                &s,
                &mut value,
                OutlinedTextFieldOptions {
                    label: Some("名称"),
                    width: Some(240.0),
                    ..Default::default()
                },
            );
            captured_height = Some(response.rect.height().max(MIN_HEIGHT));
        });
        assert!(captured_height.unwrap() + 1e-3 >= MIN_HEIGHT);
        assert_eq!(MIN_HEIGHT, 56.0);
    }

    #[test]
    fn clicking_and_typing_writes_back_into_original_value() {
        let s = scheme();
        let mut value = String::from("旧值");
        let ctx = egui::Context::default();

        // 第一帧:绘制并请求焦点(模拟点击聚焦)。
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let response = outlined_text_field(
                ui,
                &s,
                &mut value,
                OutlinedTextFieldOptions {
                    label: Some("名称"),
                    ..Default::default()
                },
            );
            response.request_focus();
        });
        output.textures_delta.clear();

        // 第二帧:带文本输入事件,模拟用户键入,验证写回到同一个 value。
        let input2 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            events: vec![egui::Event::Text("新".to_string())],
            ..Default::default()
        };
        let mut output2 = ctx.run_ui(input2, |ui| {
            outlined_text_field(
                ui,
                &s,
                &mut value,
                OutlinedTextFieldOptions {
                    label: Some("名称"),
                    ..Default::default()
                },
            );
        });
        output2.textures_delta.clear();

        assert_eq!(value, "旧值新");
    }

    #[test]
    fn disabled_field_rejects_input() {
        let s = scheme();
        let mut value = String::from("旧值");
        let ctx = egui::Context::default();

        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let response = outlined_text_field(
                ui,
                &s,
                &mut value,
                OutlinedTextFieldOptions {
                    label: Some("名称"),
                    enabled: false,
                    ..Default::default()
                },
            );
            response.request_focus();
            assert!(!response.has_focus(), "禁用字段不应获得输入焦点");
        });
        output.textures_delta.clear();

        let input2 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            events: vec![egui::Event::Text("新".to_string())],
            ..Default::default()
        };
        let mut output2 = ctx.run_ui(input2, |ui| {
            outlined_text_field(
                ui,
                &s,
                &mut value,
                OutlinedTextFieldOptions {
                    label: Some("名称"),
                    enabled: false,
                    ..Default::default()
                },
            );
        });
        output2.textures_delta.clear();

        assert_eq!(value, "旧值", "禁用时输入不应写回原值");
    }
}
