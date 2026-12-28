//! 步骤5契约: 关于页源码/隐私/许可三张外链卡的点击区收紧(只有链接文字与尾部图标可
//! 点, 卡片空白不可点), 作者卡尾部图标单独可点(整卡不再可点)。依据
//! AboutScreen.kt:737-770(source/privacy 两卡同构)、:678-712(许可卡 glass/经典两
//! 态)、:551-594(作者卡只有 IconButton 可点)。纯 CPU 无头 egui Context, 断言输出
//! 形状的几何与点击回传。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::settings::{show_about_page, AboutPageAction, AboutUpdateUi};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    }
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn run(ctx: &Context, input: RawInput) -> (Vec<ClippedShape>, Option<AboutPageAction>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 2000.0));
    let scheme = light_scheme();
    let mut action = None;
    let mut ui_state = AboutUpdateUi {
        update_check_enabled: true,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            action = show_about_page(
                ui,
                &scheme,
                CLASSIC,
                "版本 1.1.0（构建 10100）",
                &mut ui_state,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, action)
}

fn click(ctx: &Context, pos: Pos2) -> Option<AboutPageAction> {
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
    run(ctx, press);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    run(ctx, release).1
}

fn cards<'a>(
    shapes: &'a [ClippedShape],
    scheme: &WakeUpColorScheme,
) -> Vec<&'a egui::epaint::RectShape> {
    let mut v: Vec<_> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container && r.rect.width() > 200.0 => {
                Some(r)
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.rect.min.y.total_cmp(&b.rect.min.y));
    v
}

fn text_rect(shapes: &[ClippedShape], needle: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text().contains(needle) => {
            Some(Rect::from_min_size(t.pos, t.galley.size()))
        }
        _ => None,
    })
}

fn card_for<'a>(
    shapes: &'a [ClippedShape],
    scheme: &WakeUpColorScheme,
    needle: &str,
) -> (Rect, &'a egui::epaint::RectShape) {
    let title = text_rect(shapes, needle).unwrap_or_else(|| panic!("title '{needle}' not found"));
    let card = cards(shapes, scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .unwrap_or_else(|| panic!("card for '{needle}' not found"));
    (title, card)
}

// ── 源码/隐私外链卡: 只有链接文字与尾部图标可点 ───────────────────────

#[test]
fn source_card_blank_area_not_clickable_but_link_and_icon_are() {
    let ctx = new_ctx();
    let scheme = light_scheme();
    let (shapes, _) = run(&ctx, base_input());
    let (title, card) = card_for(&shapes, &scheme, "开源地址");
    // 卡片内边距左上角(前导图标区域, 只画图标不带 Sense::click): 不触发任何动作。
    let blank_action = click(&ctx, pos2(card.rect.min.x + 2.0, card.rect.min.y + 2.0));
    assert_eq!(
        blank_action, None,
        "clicking source card blank area must no-op"
    );

    let detail = text_rect(&shapes, "github.com/lingion/sleepy").expect("source url text");
    let link_action = click(&ctx, detail.center());
    assert_eq!(link_action, Some(AboutPageAction::Card("about_source")));

    let icon_pos = pos2(card.rect.max.x - 10.0, title.center().y);
    let icon_action = click(&ctx, icon_pos);
    assert_eq!(icon_action, Some(AboutPageAction::Card("about_source")));
}

#[test]
fn privacy_card_link_text_and_trailing_icon_report_privacy_key() {
    let ctx = new_ctx();
    let scheme = light_scheme();
    let (shapes, _) = run(&ctx, base_input());
    let detail = text_rect(&shapes, "sleepy.qdp.qzz.io/privacy").expect("privacy url text");
    let link_action = click(&ctx, detail.center());
    assert_eq!(link_action, Some(AboutPageAction::Card("about_privacy")));

    let (title, card) = card_for(&shapes, &scheme, "隐私政策");
    let icon_pos = pos2(card.rect.max.x - 10.0, title.center().y);
    let icon_action = click(&ctx, icon_pos);
    assert_eq!(icon_action, Some(AboutPageAction::Card("about_privacy")));
}

// ── 许可卡(经典主题): 内部整行可点 ────────────────────────────────────

#[test]
fn license_card_classic_whole_row_is_clickable() {
    let ctx = new_ctx();
    let scheme = light_scheme();
    let (shapes, _) = run(&ctx, base_input());
    let (title, _card) = card_for(&shapes, &scheme, "开源声明");
    let action = click(&ctx, title.center());
    assert_eq!(action, Some(AboutPageAction::Card("about_license_title")));
}

// ── 作者卡: 只有尾部图标可点, 整卡不再可点 ────────────────────────────

#[test]
fn author_card_blank_area_not_clickable_but_trailing_icon_is() {
    let ctx = new_ctx();
    let scheme = light_scheme();
    let (shapes, _) = run(&ctx, base_input());
    let (title, card) = card_for(&shapes, &scheme, "Lingion");
    let blank_action = click(&ctx, pos2(title.center().x, title.center().y));
    assert_eq!(
        blank_action, None,
        "clicking author card blank area must no-op"
    );

    let icon_pos = pos2(card.rect.max.x - 10.0, title.center().y);
    let icon_action = click(&ctx, icon_pos);
    assert_eq!(
        icon_action,
        Some(AboutPageAction::Card("about_author_link"))
    );
}

// 作者卡尾部图标按钮触达区扩到 48dp(IconButton 默认最小触达区), 图标视觉仍 20dp。
// 图标右边缘贴卡片内容区右边缘(内边距 20dp), 图标中心 = card.rect.max.x - 20 - 10。
#[test]
fn author_card_trailing_icon_hit_area_is_48dp_centered_on_icon() {
    let ctx = new_ctx();
    let scheme = light_scheme();
    // 点击命中测试前先空画两帧, 让字体度量/布局稳定, 与其余步骤5契约测试一致。
    run(&ctx, base_input());
    run(&ctx, base_input());
    let (shapes, _) = run(&ctx, base_input());
    let (title, card) = card_for(&shapes, &scheme, "Lingion");
    let icon_center = pos2(card.rect.max.x - 30.0, title.center().y);

    let inside_action = click(&ctx, pos2(icon_center.x - 20.0, icon_center.y));
    assert_eq!(
        inside_action,
        Some(AboutPageAction::Card("about_author_link")),
        "20px left of icon center must still be inside the 48dp hit area"
    );

    let outside_action = click(&ctx, pos2(icon_center.x - 30.0, icon_center.y));
    assert_eq!(
        outside_action, None,
        "30px left of icon center must fall outside the 48dp hit area"
    );
}
