//! 冲突课叠层绘制(第 1 步: 只画, 不接点击/折角/徽标)。
//! 聚簇/层序/矩形几何单一真值在 sleepy_core::conflict 与
//! screens::schedule::conflict(layout_for_with_session); 本文件只做列内
//! 簇定位换算与画笔落地, 文字复用 pages::paint_course_card_contents。

use std::collections::HashMap;

use egui::{Color32, Rect, Stroke};

use sleepy_core::conflict::{conflict_card_rect_frac, conflict_mark_rect_frac};
use sleepy_core::model::Course;

use crate::screens::schedule::conflict::{
    assign_lanes, cluster_y_offset_dp, layout_for_with_session, overlay_mark_order, CourseDrawItem,
    LaidOutCourse,
};
use crate::screens::schedule::grid::GridGeometry;
use crate::screens::schedule::ScheduleOverrideSession;
use crate::theme::course_color::luminance_color;

use super::pages::{paint_course_card, ScheduleCardStyle, SchedulePageEnv};

/// 叠层绘制配置(偏好决议 + 会话态), route_seam 每帧装配一次
/// (session 取 app.schedule_override_session, 其余取 AppPrefs get_conflict_*)。
#[derive(Debug, Clone)]
pub struct ConflictPaintConfig {
    pub style: String,
    pub stack_inset: f32,
    pub rail_inset: f32,
    pub fold_size: f32,
    pub session: ScheduleOverrideSession,
    pub default_top: HashMap<String, i64>,
}

/// 命中矩形种类(义务 13 接缝预留, 本步只落数据不接手势)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictHitKind {
    /// 顶层(露出)卡。
    FrontCard,
    /// 非顶层(被压)卡。
    BackCard,
    /// 隐藏层边条标记。
    Mark,
}

/// 冲突命中矩形(ScheduleGridSnapshot::conflict_hits 元素)。
#[derive(Debug, Clone)]
pub struct ConflictHit {
    pub cluster_key: String,
    pub course_id: i64,
    pub kind: ConflictHitKind,
    pub rect: Rect,
    pub layer_count: i32,
    pub layer_index: i32,
}

/// 单列绘制上下文(字段数超过函数形参上限, 用结构体打包避免 clippy
/// too_many_arguments; 字段均为调用方已持有的只读引用/值)。
pub struct ConflictColumnCtx<'a> {
    pub painter: &'a egui::Painter,
    pub scheme: &'a crate::theme::palette::WakeUpColorScheme,
    pub env: &'a SchedulePageEnv,
    pub card_style: &'a ScheduleCardStyle,
    pub geometry: &'a GridGeometry,
    pub body_y0: f32,
    pub row_h: f32,
    pub gap_h: f32,
    pub meal_gap_extra: f32,
    pub col_x: f32,
    pub col_w: f32,
    pub palette_dark: bool,
    pub is_grey: bool,
}

/// 冲突描边色(ConflictCard.kt:142-145 conflictBorderColor 直译):
/// 亮色课压暗 35%, 暗色课提亮 45%。
fn conflict_border_color(base: Color32) -> Color32 {
    if luminance_color(base) > 0.5 {
        lerp_color32(base, Color32::BLACK, 0.35)
    } else {
        lerp_color32(base, Color32::WHITE, 0.45)
    }
}

fn lerp_color32(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn argb_to_color32(argb: u32) -> Color32 {
    Color32::from_rgb(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// 一列(单日)内绘制全部课卡: 不在冲突簇里的课走普通单卡(占满列宽);
/// 簇内课交给 paint_cluster 叠层画。返回本列产出的冲突命中矩形
/// (普通单卡不产出, 与旧 grid_day_lanes 路径一致不接手势)。
pub fn paint_day_conflicts(
    ctx: &ConflictColumnCtx,
    day_courses: &[Course],
    time_json: &str,
    cfg: &ConflictPaintConfig,
    color_of: &dyn Fn(&Course) -> u32,
) -> Vec<ConflictHit> {
    let clusters = layout_for_with_session(
        day_courses,
        &cfg.style,
        &cfg.session,
        &cfg.default_top,
        Some(time_json),
    );
    let clustered_ids: std::collections::HashSet<i64> = clusters
        .iter()
        .flat_map(|(_, laid)| laid.iter().map(|l| l.course.id))
        .collect();

    let mut hits = Vec::new();
    for course in day_courses {
        if clustered_ids.contains(&course.id) {
            continue;
        }
        paint_single_card(ctx, course, color_of);
    }
    for (key, laid) in &clusters {
        hits.extend(paint_cluster(ctx, key, laid, cfg, color_of));
    }
    hits
}

/// 不冲突课的普通单卡(占满列宽, 几何与旧 grid_day_lanes 全宽道同口径)。
fn paint_single_card(ctx: &ConflictColumnCtx, course: &Course, color_of: &dyn Fn(&Course) -> u32) {
    let start_idx = (course.start_node - 1).max(0) as f32;
    let end_idx = start_idx + course.step.max(1) as f32;
    let y0 = ctx.body_y0
        + ctx
            .geometry
            .y_of_rows(start_idx, ctx.row_h, ctx.meal_gap_extra);
    let y1 = y0
        + ctx.row_h * (ctx.geometry.natural_span(end_idx) - ctx.geometry.natural_span(start_idx))
        - ctx.gap_h;
    let outer = 2.0 * ctx.env.scale;
    let card_rect = Rect::from_min_max(
        egui::pos2(ctx.col_x + outer, y0 + outer),
        egui::pos2(ctx.col_x + ctx.col_w - outer, y1 - outer),
    );
    if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
        return;
    }
    paint_course_card(
        ctx.painter,
        ctx.scheme,
        card_rect,
        course,
        color_of(course),
        ctx.env,
        ctx.card_style,
        ctx.is_grey,
        ctx.palette_dark,
    );
}

/// 一簇叠层绘制: 层序/顶层已由 layout_for_with_session 解出(会话态遮蔽持久化
/// 默认置顶); 本函数只换算矩形并落画笔, 绘制顺序用 overlay_mark_order。
fn paint_cluster(
    ctx: &ConflictColumnCtx,
    key: &str,
    laid: &[LaidOutCourse],
    cfg: &ConflictPaintConfig,
    color_of: &dyn Fn(&Course) -> u32,
) -> Vec<ConflictHit> {
    if laid.is_empty() {
        return Vec::new();
    }
    let min_start_row = laid
        .iter()
        .map(|l| (l.course.start_node - 1).max(0) as f32)
        .fold(f32::MAX, f32::min);
    let max_end_row = laid
        .iter()
        .map(|l| ((l.course.start_node - 1).max(0) + l.course.step.max(1)) as f32)
        .fold(f32::MIN, f32::max);
    let cluster_h = (max_end_row - min_start_row).max(1.0);

    let meal = ctx.meal_gap_extra;
    let geometry = ctx.geometry;
    let row_h = ctx.row_h;
    let pos_span = move |a: f32, b: f32| {
        geometry.y_of_rows(b, row_h, meal) - geometry.y_of_rows(a, row_h, meal)
    };
    let content_span =
        move |a: f32, b: f32| row_h * (geometry.natural_span(b) - geometry.natural_span(a));

    // clusterYOffset(issue#146): 锚课行即簇最早行, 本实现恒 0(与安卓同条件同值),
    // 单点走 core 公式避免两套算法分叉。
    let y_offset = cluster_y_offset_dp(ctx.row_h, min_start_row, min_start_row, None);
    let cluster_top_y =
        ctx.body_y0 + ctx.geometry.y_of_rows(min_start_row, ctx.row_h, meal) - y_offset;

    let top_inset = if cfg.style == "rail" {
        cfg.rail_inset
    } else {
        cfg.stack_inset
    };

    // 簇内任一课有小数行坐标(自定时间)时走分道模式(卡 560-615 行): 道宽 = 列宽/道数。
    let lane_mode = laid
        .iter()
        .any(|l| l.course.own_time || l.course.is_irregular_time());
    let lanes: HashMap<i64, i32> = if lane_mode {
        let intervals: Vec<(i64, (f32, f32))> = laid
            .iter()
            .map(|l| {
                let s = (l.course.start_node - 1).max(0) as f32;
                let span = l.course.step.max(1) as f32;
                (l.course.id, (s, span))
            })
            .collect();
        assign_lanes(&intervals)
    } else {
        HashMap::new()
    };
    let lane_count = if lane_mode {
        lanes.values().copied().max().map(|m| m + 1).unwrap_or(1)
    } else {
        1
    };

    let draw_items = overlay_mark_order(laid);
    let layer_count = laid.len() as i32;
    let outer = 2.0 * ctx.env.scale;
    let mut hits = Vec::new();

    for item in &draw_items {
        match item {
            CourseDrawItem::Card(l) => {
                let start_row = (l.course.start_node - 1).max(0) as f32;
                let own_rows = l.course.step.max(1) as f32;
                let is_top = l.z_rank == 0;
                let frac = conflict_card_rect_frac(
                    start_row,
                    own_rows,
                    is_top,
                    l.variant,
                    ctx.col_w,
                    ctx.row_h,
                    ctx.gap_h,
                    min_start_row,
                    top_inset,
                    Some(&pos_span),
                    Some(&content_span),
                );
                let (lane_x, lane_w) = if lane_mode {
                    let lane = *lanes.get(&l.course.id).unwrap_or(&0);
                    let w = ctx.col_w / lane_count as f32;
                    (w * lane as f32, w)
                } else {
                    (0.0, ctx.col_w)
                };
                let width = frac.width.min(lane_w).max(1.0);
                let x0 = ctx.col_x + lane_x + frac.x.min((lane_w - width).max(0.0));
                let y0 = cluster_top_y + frac.y;
                if frac.height <= 0.0 || width <= 0.0 {
                    continue;
                }
                let card_rect = Rect::from_min_max(
                    egui::pos2(x0 + outer, y0 + outer),
                    egui::pos2(x0 + width - outer, y0 + frac.height - outer),
                );
                paint_conflict_card(ctx, card_rect, &l.course, color_of);
                hits.push(ConflictHit {
                    cluster_key: key.to_string(),
                    course_id: l.course.id,
                    kind: if is_top {
                        ConflictHitKind::FrontCard
                    } else {
                        ConflictHitKind::BackCard
                    },
                    rect: card_rect,
                    layer_count,
                    layer_index: l.z_rank,
                });
            }
            CourseDrawItem::Mark {
                hidden_course_id,
                variant,
            } => {
                let Some(l) = laid.iter().find(|l| l.course.id == *hidden_course_id) else {
                    continue;
                };
                let start_row = (l.course.start_node - 1).max(0) as f32;
                let own_rows = l.course.step.max(1) as f32;
                let mark_frac = conflict_mark_rect_frac(
                    start_row,
                    own_rows,
                    *variant,
                    ctx.col_w,
                    ctx.row_h,
                    ctx.gap_h,
                    min_start_row,
                    cluster_h,
                    top_inset,
                    Some(&pos_span),
                    Some(&content_span),
                );
                if mark_frac.width <= 0.0 || mark_frac.height <= 0.0 {
                    continue;
                }
                let x0 = ctx.col_x + mark_frac.x;
                let y0 = cluster_top_y + mark_frac.y;
                let mark_rect = Rect::from_min_max(
                    egui::pos2(x0, y0),
                    egui::pos2(x0 + mark_frac.width, y0 + mark_frac.height),
                );
                paint_hidden_mark(ctx, mark_rect, color_of(&l.course));
                hits.push(ConflictHit {
                    cluster_key: key.to_string(),
                    course_id: *hidden_course_id,
                    kind: ConflictHitKind::Mark,
                    rect: mark_rect,
                    layer_count,
                    layer_index: l.z_rank,
                });
            }
        }
    }
    hits
}

/// 簇内课卡外观(ConflictCourseCard 对位): 外缘 2, 1 宽描边用 conflictBorderColor,
/// 内边距/文字沿用 paint_course_card_contents(由 paint_course_card 内部调用)。
fn paint_conflict_card(
    ctx: &ConflictColumnCtx,
    card_rect: Rect,
    course: &Course,
    color_of: &dyn Fn(&Course) -> u32,
) {
    if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
        return;
    }
    let base_argb = color_of(course);
    paint_course_card(
        ctx.painter,
        ctx.scheme,
        card_rect,
        course,
        base_argb,
        ctx.env,
        ctx.card_style,
        ctx.is_grey,
        ctx.palette_dark,
    );
    let border = conflict_border_color(argb_to_color32(base_argb));
    let corner =
        crate::screens::schedule::grid::course_card_corner_dp(ctx.env.scale, ctx.env.corner_ratio);
    ctx.painter.rect_stroke(
        card_rect,
        corner,
        Stroke::new(1.0 * ctx.env.scale, border),
        egui::StrokeKind::Inside,
    );
}

/// 隐藏层边条标记(STACK/RAIL 露出的边条, ConflictCard.kt:957 同色口径:
/// 课色填充 + conflictBorderColor 描边)。FOLD/NONE 在本步上游已被
/// conflict_mark_rect_frac 过滤为零矩形, 不会到这里(第 1 步不画折角)。
fn paint_hidden_mark(ctx: &ConflictColumnCtx, rect: Rect, base_argb: u32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let base = argb_to_color32(base_argb);
    let corner =
        crate::screens::schedule::grid::course_card_corner_dp(ctx.env.scale, ctx.env.corner_ratio)
            * 0.5;
    ctx.painter.rect_filled(rect, corner, base);
    let border = conflict_border_color(base);
    ctx.painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0 * ctx.env.scale, border),
        egui::StrokeKind::Inside,
    );
}
