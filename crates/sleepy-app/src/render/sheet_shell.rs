//! render-1 义务: 底部弹层通用外壳(安卓 ModalBottomSheet 折算,
//! GlassOverlays.kt:346-404)。只管遮罩/点外关闭/把手/玻璃外形四角,
//! 内容仍由各调用方闭包绘制, 零第二份决策。

use egui::{Color32, Context, Id, Ui};
use sleepy_core::prefs::store::UiStyle;

use crate::render::sheets::{sheet_bottom_corner, sheet_top_corner};
use crate::theme::palette::WakeUpColorScheme;

/// 玻璃主题底边距(GlassOverlays.kt 弹层离视口底 8dp 悬空);经典贴底 0。
const BOTTOM_MARGIN_GLASS: f32 = 8.0;
const BOTTOM_MARGIN_CLASSIC: f32 = 0.0;

/// 遮罩不透明度: 玻璃亮色 0.2 / 玻璃暗色 0.48, 经典 0.32(均黑色)。
const BACKDROP_ALPHA_GLASS_LIGHT: f32 = 0.2;
const BACKDROP_ALPHA_GLASS_DARK: f32 = 0.48;
const BACKDROP_ALPHA_CLASSIC: f32 = 0.32;

/// 玻璃外形左右各让 8dp, 经典贴满宽; 两者再与 640 取最小。
const GLASS_SIDE_INSET: f32 = 8.0;
const MAX_SHEET_WIDTH: f32 = 640.0;

/// 把手行高(占满整行)。
const GRABBER_ROW_HEIGHT: f32 = 48.0;
/// 把手横条尺寸与圆角。
const GRABBER_SIZE: egui::Vec2 = egui::Vec2::new(32.0, 4.0);
const GRABBER_CORNER: f32 = 2.0;

/// `show_bottom_sheet` 的返回值: 内容闭包结果 + 是否应收弹。
pub struct SheetShellResponse<T> {
    pub inner: T,
    pub dismissed: bool,
}

fn backdrop_color(style: UiStyle, dark: bool) -> Color32 {
    let alpha = match style {
        UiStyle::LiquidGlass if dark => BACKDROP_ALPHA_GLASS_DARK,
        UiStyle::LiquidGlass => BACKDROP_ALPHA_GLASS_LIGHT,
        UiStyle::Classic => BACKDROP_ALPHA_CLASSIC,
    };
    Color32::from_black_alpha((alpha * 255.0).round() as u8)
}

fn bottom_margin(style: UiStyle) -> f32 {
    match style {
        UiStyle::LiquidGlass => BOTTOM_MARGIN_GLASS,
        UiStyle::Classic => BOTTOM_MARGIN_CLASSIC,
    }
}

fn sheet_width(ctx: &Context, style: UiStyle) -> f32 {
    let mut available = ctx.content_rect().width();
    if style == UiStyle::LiquidGlass {
        available -= GLASS_SIDE_INSET * 2.0;
    }
    available.min(MAX_SHEET_WIDTH)
}

/// 把手(整宽, 高 48, 正中 32x4 圆角 2 横条, 色 onSurfaceVariant)。
fn paint_grabber(ui: &mut Ui, scheme: &WakeUpColorScheme) {
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, GRABBER_ROW_HEIGHT), egui::Sense::hover());
    let bar = egui::Rect::from_center_size(rect.center(), GRABBER_SIZE);
    ui.painter()
        .rect_filled(bar, GRABBER_CORNER, scheme.on_surface_variant);
}

/// 底部弹层通用外壳: egui::Modal 承遮罩与点外/Esc 关闭, 本函数只补
/// 玻璃/经典外形四角、把手与宽度折算; 玻璃材质另接, 此步用实色底。
pub fn show_bottom_sheet<T>(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    dark: bool,
    id: Id,
    content: impl FnOnce(&mut Ui) -> T,
) -> SheetShellResponse<T> {
    let area = egui::Modal::default_area(id).anchor(
        egui::Align2::CENTER_BOTTOM,
        egui::vec2(0.0, -bottom_margin(style)),
    );
    let corner = egui::CornerRadius {
        nw: sheet_top_corner(style) as u8,
        ne: sheet_top_corner(style) as u8,
        sw: sheet_bottom_corner(style) as u8,
        se: sheet_bottom_corner(style) as u8,
    };
    let frame = egui::Frame::new()
        .fill(scheme.surface_container_low)
        .corner_radius(corner)
        .inner_margin(egui::Margin::ZERO);
    let modal = egui::Modal::new(id)
        .area(area)
        .backdrop_color(backdrop_color(style, dark))
        .frame(frame);
    let width = sheet_width(ctx, style);
    let response = modal.show(ctx, |ui| {
        ui.set_width(width);
        let saved_spacing = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = 0.0;
        paint_grabber(ui, scheme);
        ui.spacing_mut().item_spacing = saved_spacing;
        content(ui)
    });
    let dismissed = response.should_close();
    SheetShellResponse {
        inner: response.inner,
        dismissed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // 关动画: 第二帧起颜色/尺寸即终值, 不改生产代码(sg_interaction_dialog
        // 测试同例)。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn base_input(width: f32, height: f32) -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, height),
            )),
            ..Default::default()
        }
    }

    fn click_at(pos: egui::Pos2, base: RawInput) -> RawInput {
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
            ..base
        }
    }

    fn esc_input(base: RawInput) -> RawInput {
        RawInput {
            events: vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
            ..base
        }
    }

    /// 跑两帧(首帧 sizing pass 不可见), 返回第二帧的 dismissed 与外框矩形。
    fn run_two_frames(
        ctx: &Context,
        style: UiStyle,
        input: RawInput,
    ) -> (bool, Option<egui::Rect>) {
        let scheme_v = scheme();
        let mut warm = ctx.run_ui(input.clone(), |ui| {
            show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                style,
                false,
                Id::new("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
        });
        warm.1.textures_delta.clear();
        let settled = RawInput {
            time: Some(10.0),
            ..input
        };
        let mut output = ctx.run_ui(settled, |ui| {
            show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                style,
                false,
                Id::new("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
        });
        output.1.textures_delta.clear();
        let rect = output
            .1
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme_v.surface_container_low => {
                    Some((r.rect.area(), r.rect))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, rect)| rect);
        (output.0.dismissed, rect)
    }

    #[test]
    fn click_outside_sheet_dismisses() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        // 遮罩点(左上角远离弹层外框): 一帧先空画以装上一帧外框, 第二帧发点击。
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let outer = rect.expect("弹层外框矩形");
        let outside = egui::pos2(outer.min.x - 20.0, outer.min.y - 20.0).max(egui::pos2(1.0, 1.0));
        let input = click_at(outside, base);
        let scheme_v = scheme();
        let mut output = ctx.run_ui(input, |ui| {
            show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                UiStyle::Classic,
                false,
                Id::new("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
        });
        output.1.textures_delta.clear();
        assert!(output.0.dismissed, "点遮罩应收弹");
    }

    #[test]
    fn click_inside_sheet_does_not_dismiss() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let outer = rect.expect("弹层外框矩形");
        let input = click_at(outer.center(), base);
        let scheme_v = scheme();
        let mut output = ctx.run_ui(input, |ui| {
            show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                UiStyle::Classic,
                false,
                Id::new("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
        });
        output.1.textures_delta.clear();
        assert!(!output.0.dismissed, "点面板内部不应收弹");
    }

    #[test]
    fn escape_key_dismisses() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let _ = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let input = esc_input(base);
        let scheme_v = scheme();
        let mut output = ctx.run_ui(input, |ui| {
            show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                UiStyle::Classic,
                false,
                Id::new("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
        });
        output.1.textures_delta.clear();
        assert!(output.0.dismissed, "按 Esc 应收弹");
    }

    #[test]
    fn glass_sheet_outer_frame_insets_at_600x900() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::LiquidGlass, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.min.x - 8.0).abs() < 1.0,
            "左边应为 8, 实际 {}",
            outer.min.x
        );
        assert!(
            (outer.max.x - 592.0).abs() < 1.0,
            "右边应为 592, 实际 {}",
            outer.max.x
        );
        assert!(
            (outer.max.y - 892.0).abs() < 1.0,
            "底边应为 892, 实际 {}",
            outer.max.y
        );
    }

    #[test]
    fn classic_sheet_outer_frame_at_600x900() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.min.x - 0.0).abs() < 1.0,
            "左边应为 0, 实际 {}",
            outer.min.x
        );
        assert!(
            (outer.max.x - 600.0).abs() < 1.0,
            "右边应为 600, 实际 {}",
            outer.max.x
        );
        assert!(
            (outer.max.y - 900.0).abs() < 1.0,
            "底边应为 900, 实际 {}",
            outer.max.y
        );
    }

    #[test]
    fn sheet_width_is_640_when_viewport_1200() {
        let ctx = app_ctx();
        let base = base_input(1200.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::LiquidGlass, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.width() - 640.0).abs() < 1.0,
            "视口 1200 时面板宽应为 640, 实际 {}",
            outer.width()
        );
    }
}
