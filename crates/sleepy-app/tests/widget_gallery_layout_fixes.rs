//! 修复这一步新增契约: 画廊卡片标题(含箭头时连箭头一起)的可见范围中心
//! 对齐卡片中心; 展开组标题到第一行 10dp、行与行之间 12dp, 不被外层
//! item_spacing 叠加。
//!
//! 命中/布局判断前先空画两帧, 让字体图集与几何稳定下来; 每帧用完先清
//! textures_delta; 关动画走 ctx.all_styles_mut(animation_time = 0.0)。

use egui::{Context, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::build_gallery_rows;
use sleepy_app::screens::widgets::ui::show_gallery;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::gallery::{build_groups, WidgetGalleryGroup};

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    }
}

fn new_context() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    // 关动画: chevron/展开态等若带 animate_bool 插值, 几何测量要用稳定终值。
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    ctx
}

fn find_group(predicate: impl Fn(&WidgetGalleryGroup) -> bool) -> WidgetGalleryGroup {
    build_groups()
        .into_iter()
        .find(predicate)
        .expect("应能找到满足条件的组")
}

/// 单色块组(折叠行只渲染一个 group, 第二槽留空), 避免同一行两张卡的形状
/// 互相干扰, 便于从画出来的形状里精确定位这一张卡。
fn paint_single_collapsed_group(ctx: &Context, group: &WidgetGalleryGroup) -> egui::FullOutput {
    let scheme = light_scheme();
    let groups = vec![group.clone()];
    let rows = build_gallery_rows(&groups, None);
    let interaction = sleepy_app::screens::widgets::gallery::GalleryInteraction::default();
    // 先空画两帧, 让字体布局与图集稳定。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            show_gallery(ui, &scheme, &groups, &rows, &interaction, style());
        });
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(base_input(), |ui| {
        show_gallery(ui, &scheme, &groups, &rows, &interaction, style());
    });
    out.textures_delta.clear();
    out
}

/// 按 y 轴是否重叠把形状聚成若干「带」, 带内形状按绘制顺序本就同属一行
/// 竖向区段(图/文字/箭头); 用于区分同一张卡的「图区」与「标题行」, 或
/// 展开组里标题头与各行变体网格, 不依赖形状是 Rect 还是 Mesh。
fn y_bands(rects: &[egui::Rect]) -> Vec<egui::Rect> {
    let mut sorted = rects.to_vec();
    sorted.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
    let mut bands: Vec<egui::Rect> = Vec::new();
    for r in sorted {
        if let Some(last) = bands.last_mut() {
            if r.min.y <= last.max.y {
                *last = last.union(r);
                continue;
            }
        }
        bands.push(r);
    }
    bands
}

fn y_overlaps(a: &egui::Rect, b: &egui::Rect) -> bool {
    a.min.y < b.max.y && b.min.y < a.max.y
}

/// 不带箭头的单尺寸组折叠卡: 标题文字的可见范围中心应与卡片中心对齐,
/// 相差不超过 1 像素(job.halign=Center 的绘制锚点是行中心, 不是行左)。
#[test]
fn gallery_card_title_without_chevron_centers_on_card() {
    let ctx = new_context();
    let group = find_group(|g| !g.is_multi_size);
    let out = paint_single_collapsed_group(&ctx, &group);

    let text_rect = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(_) => Some(c.shape.visual_bounding_rect()),
            _ => None,
        })
        .expect("应能画出标题文字");

    // 卡片图区: 本组无箭头, 标题行只有文字, 文字之外的其余形状(图纹理网格
    // 或兜底矩形)都属于图区, 它们的并集横向范围 = 整张卡的横向范围
    // (图占满卡宽)。
    let image_rect = out
        .shapes
        .iter()
        .filter(|c| !matches!(c.shape, Shape::Text(_)))
        .map(|c| c.shape.visual_bounding_rect())
        .reduce(|a, b| a.union(b))
        .expect("应能画出预览图区域");

    assert!(
        (text_rect.center().x - image_rect.center().x).abs() <= 1.0,
        "标题中心应与卡片中心对齐: {} vs {}",
        text_rect.center().x,
        image_rect.center().x
    );
}

/// 带箭头的多尺寸组折叠卡: 「文字+箭头」整块的可见范围中心应与卡片中心
/// 对齐, 相差不超过 1 像素。
#[test]
fn gallery_card_title_with_chevron_centers_whole_block_on_card() {
    let ctx = new_context();
    let group = find_group(|g| g.is_multi_size);
    let out = paint_single_collapsed_group(&ctx, &group);

    let text_rect = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(_) => Some(c.shape.visual_bounding_rect()),
            _ => None,
        })
        .expect("应能画出标题文字");

    let non_text: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter(|c| !matches!(c.shape, Shape::Text(_)))
        .map(|c| c.shape.visual_bounding_rect())
        .collect();
    assert!(
        non_text.len() >= 2,
        "多尺寸组折叠卡应同时画出图区与箭头, 实得 {} 个非文字形状",
        non_text.len()
    );

    // 箭头与标题文字同属标题行, y 范围与文字重叠; 图区在标题行上方, y 范围
    // 不与文字重叠。按此区分, 不依赖箭头是 Mesh 还是别的形状类型。
    let chevron_rect = non_text
        .iter()
        .filter(|r| y_overlaps(r, &text_rect))
        .copied()
        .reduce(|a, b| a.union(b))
        .expect("应能画出箭头(与标题文字同一标题行)");
    let image_rect = non_text
        .iter()
        .filter(|r| !y_overlaps(r, &text_rect))
        .copied()
        .reduce(|a, b| a.union(b))
        .expect("应能画出预览图区域");

    let block = text_rect.union(chevron_rect);
    assert!(
        (block.center().x - image_rect.center().x).abs() <= 1.0,
        "文字+箭头整块中心应与卡片中心对齐: {} vs {}",
        block.center().x,
        image_rect.center().x
    );
}

/// 展开组标题到第一行 10dp、行与行之间 12dp, 不受外层 item_spacing(12) 叠加。
#[test]
fn expanded_group_header_and_row_gaps_match_android_baseline() {
    let ctx = new_context();
    let scheme = light_scheme();
    let groups = build_groups();
    let target = groups
        .iter()
        .find(|g| g.all_variants.len() >= 3)
        .expect("需要至少一个变体数>=3的组才能验证两段行间距")
        .clone();
    let key = target.key.clone();
    let interaction = sleepy_app::screens::widgets::gallery::GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui| {
        let rows = build_gallery_rows(&groups, Some(key.as_str()));
        show_gallery(ui, &scheme, &groups, &rows, &interaction, style());
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| paint(ui));
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(base_input(), |ui| paint(ui));
    out.textures_delta.clear();

    // 外层分组底板的背景矩形圆角固定 = group_corner_dp(classic) = 16, 和任何
    // 卡片/分隔线形状的圆角都不一样, 先剔除, 不然它从页头跨到页尾, 会把下面
    // 的 y 聚带全并成一条。
    let rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter(|c| !matches!(&c.shape, Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(16)))
        .map(|c| c.shape.visual_bounding_rect())
        .collect();
    let bands = y_bands(&rects);
    assert!(
        bands.len() >= 3,
        "应至少聚出标题头+两行变体网格三条带, 实得 {} 条: {:?}",
        bands.len(),
        bands
    );
    let header = bands[0];
    let row1 = bands[1];
    let row2 = bands[2];

    let header_to_row1 = row1.min.y - header.max.y;
    let row1_to_row2 = row2.min.y - row1.max.y;
    assert!(
        (header_to_row1 - 10.0).abs() <= 0.5,
        "标题到第一行应为 10dp, 实得 {header_to_row1}"
    );
    assert!(
        (row1_to_row2 - 12.0).abs() <= 0.5,
        "行与行之间应为 12dp, 实得 {row1_to_row2}"
    );
}
