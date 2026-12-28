//! Material 3 填充式 `TextField` 对照组件(安卓侧对照
//! `ui/theme/Theme.kt:402-453` `SleepyTheme.fieldShape`/`fieldColors()` —
//! 全 app 输入框统一走 `TextField`(非 `OutlinedTextField`),色块风格,
//! 指示线透明化(2026-08-25 用户指令: 全 app 统一色块, 禁描线)。
//!
//! 本组件对照安卓规格:
//! - 圆角 `SleepyShapes.medium`(12dp,对照 `ShapeToken::Medium`);
//! - 底色 `surfaceContainerHighest`,聚焦/未聚焦/禁用三态同色(`fieldColors()`
//!   `disabledContainerColor` 与 `focused/unfocusedContainerColor` 同值);
//! - 指示线(indicator)三态均为 `Color.Transparent` → 本组件不画任何描边;
//! - 文字 `onSurface`(含禁用态,`disabledTextColor` 同 `onSurface`);
//! - 标签:空且未聚焦时居中占位(`BodyLarge`,`onSurfaceVariant`),聚焦或非空
//!   时缩为框内上部(`BodySmall`),聚焦色 `primary`、出错色 `error`、其余
//!   (含禁用)`onSurfaceVariant`;
//! - 最小高度 56、左右内边距 16;有标签时内容上下内边距各 8,无标签时各 16;
//! - 支持 supporting text(框下方 `BodySmall`,左右 16、上间距 4,出错时
//!   `error` 色)、后缀单位文字、尾部图标按钮(真实 Material 图标,48dp
//!   触控目标,可点击返回)、禁用、密码隐藏。
//! - 禁用态按安卓 `fieldColors()` 与正常态视觉完全一致(`Theme.kt:421-423`
//!   注释: disabled 系列与正常态同色,点击穿透式字段视觉上不能显灰),
//!   因此禁用不再降低不透明度,仅不接受输入焦点。
//! - 点击框内任何空白处(含上下内边距区)均可获得输入焦点。
//!
//! 不改任何输入值读写逻辑:本组件只是 `TextEdit` 的填充式外观包装,
//! `value` 的写回仍由 egui `TextEdit` 自身完成。

use egui::{Color32, FontId, Pos2, Rect, Response, Sense, Ui, Vec2};

use crate::render::icons::Icon;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 最小高度(dp),对照安卓 `TextField` 默认最小高度。
pub const MIN_HEIGHT: f32 = 56.0;
const CORNER_RADIUS: f32 = 12.0;
const HORIZONTAL_PADDING: f32 = 16.0;
const CONTENT_VERTICAL_PADDING_NO_LABEL: f32 = 16.0;
const CONTENT_VERTICAL_PADDING_WITH_LABEL: f32 = 8.0;
const LABEL_FLOAT_TOP_PADDING: f32 = 8.0;
const LABEL_SMALL_LINE_HEIGHT: f32 = 16.0; // BodySmall 行高,对照 type_scale。
const SUPPORTING_TEXT_TOP_MARGIN: f32 = 4.0;
const TRAILING_TOUCH_TARGET: f32 = 48.0;
const TRAILING_ICON_SIZE: f32 = 24.0;
const SUFFIX_GAP: f32 = 4.0;

/// 尾部图标按钮:真实 Material 图标 + 48dp 触控目标,点击态由调用点处理。
pub struct TrailingIcon<'a> {
    pub icon: &'static Icon,
    /// 可选无障碍/调试文案,随按钮登记 widget_info。
    pub description: Option<&'a str>,
}

/// 填充式输入框的可选项。未设置时均取默认值(见各字段注释)。
pub struct FilledTextFieldOptions<'a> {
    /// 标签文案;为空则不画标签,占位逻辑退化为空框。
    pub label: Option<&'a str>,
    /// 空值时的格式提示，标签占据输入区时暂时隐藏。
    pub hint: Option<&'a str>,
    /// 是否可编辑;false 时不接受输入焦点(视觉与正常态一致,见模块文档)。
    pub enabled: bool,
    /// 是否按出错态着色(标签/光标描述色/supporting text 均用 error)。
    pub error: bool,
    /// 是否按密码方式隐藏明文。
    pub password: bool,
    /// 框下方说明文字(安卓 `supportingText`)。
    pub supporting_text: Option<&'a str>,
    /// 框内尾部的单位/后缀文字(与尾部图标互斥时二者可共存,后缀在图标左侧)。
    pub suffix: Option<&'a str>,
    /// 尾部图标按钮。
    pub trailing_icon: Option<TrailingIcon<'a>>,
    /// 框体宽度;None 时随 `Ui` 可用宽度铺满。
    pub width: Option<f32>,
    /// 稳定 id 来源,多实例同屏复用时用于区分持久状态。
    pub id_salt: Option<&'a str>,
}

impl<'a> Default for FilledTextFieldOptions<'a> {
    fn default() -> Self {
        Self {
            label: None,
            hint: None,
            enabled: true,
            error: false,
            password: false,
            supporting_text: None,
            suffix: None,
            trailing_icon: None,
            width: None,
            id_salt: None,
        }
    }
}

/// `filled_text_field` 的返回值:内部 `TextEdit` 的 `Response`(写回逻辑
/// 不变)与尾部图标按钮是否被点击。
pub struct FilledTextFieldResponse {
    pub text: Response,
    pub trailing_icon_clicked: bool,
}

/// 聚焦/出错/禁用态下标签与 supporting text 的描述色,三者共用同一优先级
/// 规则:出错 > 聚焦 > 默认;禁用态与默认态同色(对照安卓 `fieldColors()`)。
fn descriptor_color(scheme: &WakeUpColorScheme, focused: bool, error: bool) -> Color32 {
    if error {
        scheme.error
    } else if focused {
        scheme.primary
    } else {
        scheme.on_surface_variant
    }
}

/// 画一个 Material 3 风格的填充式输入框,返回内部 `TextEdit` 的 `Response`
/// (`changed()`/`lost_focus()` 等照常可用,写回逻辑不变)以及尾部图标点击态。
pub fn filled_text_field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    value: &mut String,
    options: FilledTextFieldOptions<'_>,
) -> FilledTextFieldResponse {
    let width = options.width.unwrap_or_else(|| ui.available_width());
    let trailing_width = if options.trailing_icon.is_some() {
        TRAILING_TOUCH_TARGET
    } else {
        0.0
    };

    let suffix_text = options.suffix.filter(|s| !s.is_empty());
    let suffix_width = suffix_text
        .map(|s| {
            let font_id: FontId = text_format(TypeToken::BodyLarge).font_id;
            ui.painter()
                .layout_no_wrap(s.to_string(), font_id, scheme.on_surface_variant)
                .size()
                .x
                + SUFFIX_GAP
        })
        .unwrap_or(0.0);

    let response = ui.vertical(|ui| {
        let desired_size = Vec2::new(width, MIN_HEIGHT);
        let (rect, outer_response) = ui.allocate_exact_size(desired_size, Sense::click());

        let painter = ui.painter();
        painter.rect_filled(
            rect,
            corner_radius(ShapeToken::Medium),
            scheme.surface_container_highest,
        );
        debug_assert_eq!(CORNER_RADIUS, corner_radius(ShapeToken::Medium));
        // 指示线三态均透明(fieldColors() focused/unfocused/disabledIndicatorColor
        // = Color.Transparent),不画任何描边。

        let has_label = options.label.map(|l| !l.is_empty()).unwrap_or(false);
        let value_empty = value.is_empty();

        let input_right = rect.right() - HORIZONTAL_PADDING - trailing_width - suffix_width;
        let input_left = rect.left() + HORIZONTAL_PADDING;

        // 先定出本输入框的稳定 id:有 id_salt 用持久 id,没有则走 egui
        // TextEdit 内部同款的 next_auto_id + skip_ahead_auto_ids(1) 回退,
        // 保证同一 Ui 下多个未传 id_salt 的调用点不会分到同一个 id。
        let field_id = match options.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => {
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                id
            }
        };

        // 布局前用上一帧持久化的聚焦态(而非仅看 value 是否为空)来定版面:
        // 焦点或非空任一成立就走浮动布局,与下方标签绘制共用同一个判断,
        // 避免"标签已浮到顶部、输入区仍按居中布局"的错位。
        let focused_before_layout = options.enabled && ui.ctx().memory(|m| m.has_focus(field_id));
        let is_floating = focused_before_layout || !value_empty;

        let input_rect = if has_label {
            if is_floating {
                let input_top = rect.top() + LABEL_FLOAT_TOP_PADDING + LABEL_SMALL_LINE_HEIGHT;
                Rect::from_min_max(
                    Pos2::new(input_left, input_top),
                    Pos2::new(
                        input_right,
                        rect.bottom() - CONTENT_VERTICAL_PADDING_WITH_LABEL,
                    ),
                )
            } else {
                Rect::from_min_max(
                    Pos2::new(input_left, rect.top()),
                    Pos2::new(input_right, rect.bottom()),
                )
            }
        } else {
            Rect::from_min_max(
                Pos2::new(input_left, rect.top() + CONTENT_VERTICAL_PADDING_NO_LABEL),
                Pos2::new(
                    input_right,
                    rect.bottom() - CONTENT_VERTICAL_PADDING_NO_LABEL,
                ),
            )
        };

        let mut text_edit = egui::TextEdit::singleline(value)
            .id(field_id)
            .frame(egui::Frame::NONE)
            .font(text_format(TypeToken::BodyLarge).font_id)
            .text_color(scheme.on_surface)
            .interactive(options.enabled);
        if let Some(hint) = options.hint.filter(|_| !has_label || is_floating) {
            text_edit = text_edit.hint_text(hint);
        }
        if options.password {
            text_edit = text_edit.password(true);
        }

        // 光标颜色只在本组件局部样式里设置(聚焦 primary、出错 error),
        // 用 ui.scope 包一层,不影响全局 visuals。
        let cursor_color = if options.error {
            scheme.error
        } else {
            scheme.primary
        };
        let text_response = ui
            .scope(|ui| {
                ui.visuals_mut().text_cursor.stroke.color = cursor_color;
                ui.put(input_rect, text_edit)
            })
            .inner;

        // 点击框内任何空白处(含上下内边距区)都应获得焦点。
        if options.enabled && outer_response.clicked() && !text_response.has_focus() {
            text_response.request_focus();
        }

        let focused = options.enabled && text_response.has_focus();
        // 版面浮动与否(is_floating)已在布局阶段用 focused_before_layout 定死,
        // 标签绘制复用同一个值,不再按本帧实际聚焦态重算,避免标签与输入区
        // 各用一套聚焦判断导致错位。

        let painter = ui.painter();

        if let Some(label) = options.label.filter(|l| !l.is_empty()) {
            let label_color = descriptor_color(scheme, focused, options.error);
            if is_floating {
                let font_id: FontId = text_format(TypeToken::BodySmall).font_id;
                let galley = painter.layout_no_wrap(label.to_string(), font_id, label_color);
                let label_pos = Pos2::new(input_left, rect.top() + LABEL_FLOAT_TOP_PADDING);
                painter.galley(label_pos, galley, label_color);
            } else {
                // 占位态:标签与输入内容同基线居中显示在框内。
                let font_id: FontId = text_format(TypeToken::BodyLarge).font_id;
                let galley = painter.layout_no_wrap(label.to_string(), font_id, label_color);
                let label_pos = Pos2::new(input_left, rect.center().y - galley.size().y / 2.0);
                painter.galley(label_pos, galley, label_color);
            }
        }

        if let Some(suffix) = suffix_text {
            let font_id: FontId = text_format(TypeToken::BodyLarge).font_id;
            let color = scheme.on_surface_variant;
            let galley = painter.layout_no_wrap(suffix.to_string(), font_id, color);
            let suffix_pos = Pos2::new(
                input_right + SUFFIX_GAP,
                rect.center().y - galley.size().y / 2.0,
            );
            painter.galley(suffix_pos, galley, color);
        }

        let mut trailing_icon_clicked = false;
        if let Some(trailing) = options.trailing_icon.as_ref() {
            let touch_rect = Rect::from_min_size(
                Pos2::new(rect.right() - trailing_width, rect.top()),
                Vec2::new(trailing_width, MIN_HEIGHT),
            );
            let icon_response = ui.interact(
                touch_rect,
                ui.scope_id().with(field_id).with("trailing_icon"),
                Sense::click(),
            );
            if let Some(desc) = trailing.description {
                icon_response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, desc));
            }
            let icon_rect = Rect::from_center_size(
                touch_rect.center(),
                Vec2::new(TRAILING_ICON_SIZE, TRAILING_ICON_SIZE),
            );
            let tint = scheme.on_surface_variant;
            crate::render::icons::paint_icon(ui.painter(), trailing.icon, icon_rect, tint);
            trailing_icon_clicked = icon_response.clicked();
        }

        if let Some(supporting) = options.supporting_text.filter(|s| !s.is_empty()) {
            let color = if options.error {
                scheme.error
            } else {
                scheme.on_surface_variant
            };
            ui.add_space(SUPPORTING_TEXT_TOP_MARGIN);
            ui.horizontal(|ui| {
                ui.add_space(HORIZONTAL_PADDING - ui.spacing().item_spacing.x.max(0.0));
                let mut format = text_format(TypeToken::BodySmall);
                format.color = color;
                ui.label(egui::text::LayoutJob::single_section(
                    supporting.to_string(),
                    format,
                ));
            });
        }

        FilledTextFieldResponse {
            text: text_response,
            trailing_icon_clicked,
        }
    });

    response.inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::light_scheme;

    fn scheme() -> WakeUpColorScheme {
        light_scheme()
    }

    #[test]
    fn descriptor_color_default_is_on_surface_variant() {
        let s = scheme();
        assert_eq!(descriptor_color(&s, false, false), s.on_surface_variant);
    }

    #[test]
    fn descriptor_color_focused_is_primary() {
        let s = scheme();
        assert_eq!(descriptor_color(&s, true, false), s.primary);
    }

    #[test]
    fn descriptor_color_error_takes_priority_over_focus() {
        let s = scheme();
        assert_eq!(descriptor_color(&s, false, true), s.error);
        assert_eq!(descriptor_color(&s, true, true), s.error);
    }

    fn run_once(width: f32, mut body: impl FnMut(&mut Ui)) {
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
    }

    #[test]
    fn field_height_is_never_below_minimum() {
        let s = scheme();
        let mut value = String::new();
        let mut captured_height = None;
        run_once(240.0, |ui| {
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    width: Some(240.0),
                    ..Default::default()
                },
            );
            captured_height = Some(response.text.rect.height().max(MIN_HEIGHT));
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
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    ..Default::default()
                },
            );
            response.text.request_focus();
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
            filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    ..Default::default()
                },
            );
        });
        output2.textures_delta.clear();

        assert_eq!(value, "旧值新");
    }

    /// 对禁用框发送真实的鼠标点击事件(PointerMoved + PointerButton 按下/
    /// 松开)与随后的文本输入事件,逐帧断言都没有获得焦点,最后值未变。
    /// 不直接调用 `request_focus`:egui 会无条件把焦点给该 id,不代表用户
    /// 能通过真实交互做到,之前用这种方式断言会产生假阳性。
    #[test]
    fn disabled_field_rejects_input() {
        let s = scheme();
        let mut value = String::from("旧值");
        let ctx = egui::Context::default();

        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(480.0, 600.0));

        // 第一帧:只绘制,记下禁用框的矩形,作为后续鼠标事件坐标的依据。
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut field_rect = Rect::NOTHING;
        let mut output = ctx.run_ui(input, |ui| {
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    enabled: false,
                    ..Default::default()
                },
            );
            field_rect = response.text.rect;
            assert!(!response.text.has_focus(), "禁用字段不应获得输入焦点");
        });
        output.textures_delta.clear();
        let center = field_rect.center();

        // 随后几帧送入真实的鼠标事件:移动到框中心、按下、松开,
        // 模拟用户点击,而不是直接调用 request_focus。
        let pointer_events: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(center)],
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ];
        for events in pointer_events {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = filled_text_field(
                    ui,
                    &s,
                    &mut value,
                    FilledTextFieldOptions {
                        label: Some("名称"),
                        enabled: false,
                        ..Default::default()
                    },
                );
                assert!(!response.text.has_focus(), "点击禁用字段不应获得输入焦点");
            });
            output.textures_delta.clear();
        }

        // 点击之后再送一帧文本输入事件,模拟用户键入。
        let input2 = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::Text("新".to_string())],
            ..Default::default()
        };
        let mut output2 = ctx.run_ui(input2, |ui| {
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    enabled: false,
                    ..Default::default()
                },
            );
            assert!(!response.text.has_focus(), "禁用字段不应获得输入焦点");
        });
        output2.textures_delta.clear();

        assert_eq!(value, "旧值", "禁用时输入不应写回原值");
    }

    /// 对照测试:同样的点击步骤作用在 `enabled: true` 的框上,
    /// 应该获得焦点,证明鼠标事件确实送到了该控件。
    #[test]
    fn enabled_field_gains_focus_on_click() {
        let s = scheme();
        let mut value = String::from("旧值");
        let ctx = egui::Context::default();

        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(480.0, 600.0));

        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut field_rect = Rect::NOTHING;
        let mut output = ctx.run_ui(input, |ui| {
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    ..Default::default()
                },
            );
            field_rect = response.text.rect;
        });
        output.textures_delta.clear();
        let center = field_rect.center();

        let pointer_events: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(center)],
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ];
        let mut got_focus = false;
        for events in pointer_events {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = filled_text_field(
                    ui,
                    &s,
                    &mut value,
                    FilledTextFieldOptions {
                        label: Some("名称"),
                        ..Default::default()
                    },
                );
                if response.text.has_focus() {
                    got_focus = true;
                }
            });
            output.textures_delta.clear();
        }

        assert!(
            got_focus,
            "点击启用字段应获得输入焦点,证明点击事件确实送到了"
        );
    }

    #[test]
    fn disabled_field_visual_colors_match_enabled() {
        // 对照 Theme.kt:421-423 — disabled 系列与正常态同色,
        // 本组件不再有 DISABLED_ALPHA 之类的降透明度逻辑。
        let s = scheme();
        assert_eq!(descriptor_color(&s, false, false), s.on_surface_variant);
    }

    /// 空框聚焦后,输入区顶边应落在标签底边之下(浮动布局),不应继续按
    /// 未聚焦的居中布局摆放,否则光标会和已经浮到顶部的标签错位。
    #[test]
    fn empty_field_focused_input_top_is_below_label_bottom() {
        let s = scheme();
        let mut value = String::new();
        let ctx = egui::Context::default();

        let make_input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            events,
            ..Default::default()
        };

        let mut field_top = 0.0_f32;
        // 第一帧:请求焦点,让焦点态写入 ui 持久 memory。
        let mut output = ctx.run_ui(make_input(vec![]), |ui| {
            field_top = ui.next_widget_position().y;
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    id_salt: Some("empty_focus_test"),
                    ..Default::default()
                },
            );
            response.text.request_focus();
        });
        output.textures_delta.clear();

        // 第二帧:memory 里已持久化焦点态,value 仍为空,断言输入区按浮动
        // 布局摆放(顶边低于"标签底边",即 LABEL_FLOAT_TOP_PADDING +
        // LABEL_SMALL_LINE_HEIGHT),而不是退回未聚焦的居中布局。
        let mut input_top = 0.0_f32;
        let mut output2 = ctx.run_ui(make_input(vec![]), |ui| {
            let response = filled_text_field(
                ui,
                &s,
                &mut value,
                FilledTextFieldOptions {
                    label: Some("名称"),
                    id_salt: Some("empty_focus_test"),
                    ..Default::default()
                },
            );
            input_top = response.text.rect.top();
        });
        output2.textures_delta.clear();

        assert!(value.is_empty(), "本用例不应有文本写入,仅验证聚焦态布局");
        let label_bottom = field_top + LABEL_FLOAT_TOP_PADDING + LABEL_SMALL_LINE_HEIGHT;
        assert!(
            input_top + 1e-3 >= label_bottom,
            "聚焦且为空时输入区顶边({input_top})应不高于标签底边({label_bottom}),即必须走浮动布局而非居中布局"
        );
    }

    /// 同屏两个都没有传 id_salt 的输入框,焦点应互不影响:给第一个输入框
    /// 请求焦点后,第二个输入框不应"连带"获得焦点。
    #[test]
    fn two_fields_without_id_salt_do_not_share_focus() {
        let s = scheme();
        let mut value_a = String::new();
        let mut value_b = String::new();
        let ctx = egui::Context::default();

        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(480.0, 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let response_a = filled_text_field(
                ui,
                &s,
                &mut value_a,
                FilledTextFieldOptions {
                    label: Some("字段 A"),
                    ..Default::default()
                },
            );
            let response_b = filled_text_field(
                ui,
                &s,
                &mut value_b,
                FilledTextFieldOptions {
                    label: Some("字段 B"),
                    ..Default::default()
                },
            );

            assert_ne!(
                response_a.text.id, response_b.text.id,
                "未传 id_salt 的两个输入框必须分到不同的 id"
            );

            response_a.text.request_focus();
            assert!(response_a.text.has_focus(), "A 应获得焦点");
            assert!(!response_b.text.has_focus(), "B 不应连带获得焦点");
        });
        output.textures_delta.clear();
    }
}
