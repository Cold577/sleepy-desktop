//! 冲突徽标选课弹窗(卡 ConflictCoursePickerDialog, :1197-1256 直译)。
//! 外壳未找到名为 `route_seam/dialog_shell.rs` 的复用壳(仓库内不存在
//! 该文件, 已用 `git grep` 核实), 改照搬同类弹窗
//! `render::jw_shsmu_start_date`(Area+Frame+`clicked_elsewhere` 骨架,
//! 该文件头注亦明写"遮罩/圆角样式照搬 jw_catalog_notice") 并补 Esc 键,
//! 本弹窗无按钮, 与之前两个弹窗(有按钮)的差异仅此一点。

use egui::{Align2, Area, Color32, Frame, Margin};

use crate::render::conflict_paint::PICKER_CHECK_DP;
use crate::render::icons::{paint_icon, CHECK_OUTLINED};
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::model::Course;

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
/// 列表最高(卡 :1217 heightIn(max = 360.dp))。
const LIST_MAX_HEIGHT_DP: f32 = 360.0;
/// 行距(卡 :1219 spacedBy(8.dp))。
const ROW_GAP_DP: f32 = 8.0;
/// 行内边距(卡 :1230 padding(vertical = 10.dp, horizontal = 8.dp))。
const ROW_PAD_V_DP: f32 = 10.0;
const ROW_PAD_H_DP: f32 = 8.0;

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 弹窗帧动作。`None` = 本帧无点击/无取消。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPickerAction {
    None,
    /// 选中某课(:1231 onPick(course.id)), 携带课程 id。
    Picked(i64),
    /// 点遮罩外或 Esc(卡本弹窗无按钮, 无显式取消键)。
    Dismissed,
}

/// 绘制 + 动作消费。`courses` 为该簇全部课(按卡 :1222 courses.forEach 逐
/// 行), `layer_rep_of`/`top_rep_id` 决定当前顶层行高亮与勾选。
pub fn show_conflict_course_picker(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    use_alias: bool,
    locale: &str,
) -> ConflictPickerAction {
    let mut action = ConflictPickerAction::None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    let area_response = Area::new(egui::Id::unique("conflict_course_picker"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = resolve_string_locale("import_conflicts", locale);
                    styled_label(ui, &title, TypeToken::HeadlineSmall, scheme.on_surface);
                    ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                    egui::ScrollArea::vertical()
                        .max_height(LIST_MAX_HEIGHT_DP)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = ROW_GAP_DP;
                            for course in courses {
                                let rep_id =
                                    layer_rep_of.get(&course.id).copied().unwrap_or(course.id);
                                let is_top_layer = rep_id == top_rep_id;
                                let row_w = ui.available_width();
                                let name = crate::widgets::text::display_name(course, use_alias);
                                let mut format = text_format(TypeToken::BodyMedium);
                                format.font_id.family = crate::theme::fonts::medium_family();
                                format.color = if is_top_layer {
                                    scheme.on_primary_container
                                } else {
                                    scheme.on_surface
                                };
                                let color = format.color;
                                // 卡 maxLines=2(:1234): check 座随是否画勾收缩文本宽。
                                let show_check = rep_id == course.id && is_top_layer;
                                let check_seat = if show_check {
                                    PICKER_CHECK_DP + ROW_PAD_H_DP
                                } else {
                                    0.0
                                };
                                let text_w = (row_w - 2.0 * ROW_PAD_H_DP - check_seat).max(40.0);
                                let mut job = egui::text::LayoutJob::single_section(name, format);
                                job.wrap.max_width = text_w;
                                job.wrap.max_rows = 2;
                                job.wrap.break_anywhere = true;
                                job.wrap.overflow_character = Some('…');
                                let galley = ui.painter().layout_job(job);
                                let row_h =
                                    galley.size().y.max(PICKER_CHECK_DP) + 2.0 * ROW_PAD_V_DP;
                                let (rect, response) = ui.allocate_exact_size(
                                    egui::vec2(row_w, row_h),
                                    egui::Sense::click(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    corner_radius(ShapeToken::Small),
                                    if is_top_layer {
                                        scheme.primary_container
                                    } else {
                                        scheme.surface_container
                                    },
                                );
                                let text_pos = egui::pos2(
                                    rect.min.x + ROW_PAD_H_DP,
                                    rect.center().y - galley.size().y / 2.0,
                                );
                                ui.painter().galley(text_pos, galley, color);
                                if show_check {
                                    let check_rect = egui::Rect::from_center_size(
                                        egui::pos2(
                                            rect.max.x - ROW_PAD_H_DP - PICKER_CHECK_DP / 2.0,
                                            rect.center().y,
                                        ),
                                        egui::vec2(PICKER_CHECK_DP, PICKER_CHECK_DP),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        &CHECK_OUTLINED,
                                        check_rect,
                                        scheme.primary,
                                    );
                                }
                                if response.clicked() {
                                    action = ConflictPickerAction::Picked(course.id);
                                }
                            }
                        });
                });
        });
    // 卡本弹窗无按钮(confirmButton={}/dismissButton={}, :1255-1256), 点遮罩
    // 外部即安卓 onDismissRequest 同落点(与 jw_shsmu_start_date 同写法)。
    if action == ConflictPickerAction::None && area_response.response.clicked_elsewhere() {
        action = ConflictPickerAction::Dismissed;
    }
    if action == ConflictPickerAction::None && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        action = ConflictPickerAction::Dismissed;
    }
    action
}
