//! C05a 续批: 选校未通过准入时的 catalogNotice 提示弹窗 (对位
//! `JwImportActivity.kt:1325-1349` 的 `AlertDialog`: 标题 = 学校名,
//! 正文按 `mayTry` 分流文案, 本批只有单个「关闭」按钮——「仍要尝试」
//! 二次确认通道留给下一批, 所以这里天然比安卓同名弹窗少一个按钮,
//! 不产生比安卓多的行为。
//!
//! 视觉骨架与 `render::import::show_jw_error_dialog` 同款 Area+Frame
//! 经典弹窗(宽高/圆角常量同源), 不复用该函数本身——那个函数自带
//! 「导出排查全量包」第三按钮, catalogNotice 场景不该出现这个按钮。

use egui::{Align2, Area, Color32, Frame, Margin};

use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
const DIALOG_TEXT_BOTTOM_DP: f32 = 24.0;

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 返回 true = 用户点了「关闭」, 调用方应清空通知态。
pub fn show_jw_catalog_notice(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    school_name: &str,
    message_key: &str,
    locale: &str,
) -> bool {
    let mut dismissed = false;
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
                    ui.add_space(20.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(content_width, 0.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let close = resolve_string_locale("jw_pending_close", locale);
                            if ui.button(close).clicked() {
                                dismissed = true;
                            }
                        },
                    );
                    ui.add_space(DIALOG_TEXT_BOTTOM_DP);
                });
        });
    dismissed
}
