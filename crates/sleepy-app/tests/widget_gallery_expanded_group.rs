//! 展开组这一步新增契约: 组头点击收起回传, 变体点击回传 receiver,
//! 奇数变体最后一行左列宽度与前一行一致。
//! 命中判断用上一帧位置, 第一次点击前先空画两帧(与
//! tests/render_pages.rs 既有 warm→press→release 三段式同口径, 本层多加
//! 一次 warm 以满足「先空画两帧」要求)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::{build_gallery_rows, GalleryInteraction};
use sleepy_app::screens::widgets::ui::show_gallery;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::gallery::build_groups;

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

fn find_group(
    predicate: impl Fn(&sleepy_app::widgets::gallery::WidgetGalleryGroup) -> bool,
) -> sleepy_app::widgets::gallery::WidgetGalleryGroup {
    build_groups()
        .into_iter()
        .find(predicate)
        .expect("应能找到满足条件的组")
}

/// 点组标题能收起: 已展开时点标题行应回传该组 key(外层据此收起)。
#[test]
fn expanded_group_header_click_returns_group_key_to_collapse() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = build_groups();
    let target = find_group(|g| g.is_multi_size);
    let key = target.key.clone();

    let paint = |ui: &mut egui::Ui, interaction: &GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(&groups, Some(key.as_str()));
        show_gallery(ui, &scheme, &groups, &rows, interaction, style())
    };

    let interaction = GalleryInteraction::default();

    // 先空画两帧, 让命中判断依赖的「上一帧位置」稳定下来。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &interaction);
    });
    probe.textures_delta.clear();

    let full_title =
        sleepy_app::render::strings::resolve_string(target.primary_variant.display_name_res);
    let header_title =
        sleepy_app::screens::widgets::gallery::expanded_display_name(&target, &full_title);
    let pos = probe
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == header_title => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("应能画出展开组头标题文字");

    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = ctx.run_ui(press, |ui| {
        paint(ui, &interaction);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut clicked = None;
    let mut out = ctx.run_ui(release, |ui| {
        clicked = paint(ui, &interaction);
    });
    out.textures_delta.clear();

    assert_eq!(clicked, Some(key), "点展开组标题应回传该组 key, 供外层收起");
}

/// 点变体卡能传回 receiver 名。
#[test]
fn expanded_group_variant_click_returns_receiver_name() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = build_groups();
    let target = find_group(|g| g.is_multi_size);
    let key = target.key.clone();
    let variant = target.all_variants[0];

    let paint = |ui: &mut egui::Ui, interaction: &GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(&groups, Some(key.as_str()));
        show_gallery(ui, &scheme, &groups, &rows, interaction, style())
    };

    let interaction = GalleryInteraction::default();

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &interaction);
    });
    probe.textures_delta.clear();

    // 变体卡无纹理落地(测试环境未注册纹理), 画面落到底色块兜底矩形;
    // 取第一个兜底矩形的中心作为点击位置(行排布保证它就是 all_variants[0] 的卡)。
    // 兜底矩形圆角固定 20.0(gallery_card 的 rect_filled(image_rect, 20.0, ...)),
    // 与展开组底板圆角(group_corner_dp, classic=16.0)不同, 借此把组底板背景矩形
    // 过滤掉, 只留变体卡本身。
    let rect = probe
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(20) => Some(r.rect),
            _ => None,
        })
        .expect("变体卡预览图缺纹理时应兜底画矩形");
    let pos = rect.center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = ctx.run_ui(press, |ui| {
        paint(ui, &interaction);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut clicked = None;
    let mut out = ctx.run_ui(release, |ui| {
        clicked = paint(ui, &interaction);
    });
    out.textures_delta.clear();

    assert_eq!(
        clicked,
        Some(variant.receiver_name.to_string()),
        "点变体卡应回传该变体 receiver 名"
    );
}

/// 奇数个变体时, 最后一行左列宽度应与上一行相同(维持两列表格对齐)。
#[test]
fn expanded_group_odd_variant_last_row_width_matches_previous_row() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = build_groups();
    let target = find_group(|g| g.all_variants.len() % 2 == 1 && g.all_variants.len() > 1);
    assert!(
        target.all_variants.len() >= 3,
        "需要至少 3 个变体的奇数组才能验证最后一行 vs 上一行"
    );
    let key = target.key.clone();

    let paint = |ui: &mut egui::Ui, interaction: &GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(&groups, Some(key.as_str()));
        show_gallery(ui, &scheme, &groups, &rows, interaction, style())
    };
    let interaction = GalleryInteraction::default();

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &interaction);
    });
    probe.textures_delta.clear();

    // 变体卡无纹理落地, 兜底矩形按绘制顺序一一对应 all_variants 的行主序排布:
    // 两列一行, 奇数组最后一行只画 1 个矩形(左列), 右列补空位不画矩形。
    // 同上, 用圆角 20.0 把变体卡兜底矩形与组底板背景矩形区分开。
    let mut rects: Vec<egui::Rect> = probe
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(20) => Some(r.rect),
            _ => None,
        })
        .collect();
    // 按绘制顺序本就是行主序, 不需要重排; 仅断言数量与奇数变体数一致。
    assert_eq!(
        rects.len(),
        target.all_variants.len(),
        "兜底矩形数应等于该组变体数(每个变体恰一张底色块)"
    );
    rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
    let first_row_left = rects[0];
    let last_row_left = rects[rects.len() - 1];
    assert!(
        (first_row_left.width() - last_row_left.width()).abs() < 0.5,
        "最后一行左列宽度应与上一行左列宽度一致: {} vs {}",
        first_row_left.width(),
        last_row_left.width()
    );
    assert!(
        (first_row_left.min.x - last_row_left.min.x).abs() < 0.5,
        "最后一行左列起点 x 应与上一行左列起点 x 一致: {} vs {}",
        first_row_left.min.x,
        last_row_left.min.x
    );
}
