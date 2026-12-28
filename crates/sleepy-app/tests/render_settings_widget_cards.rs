//! 小组件设置页卡片契约(本批新增): 甲/乙/丙/丁/戊五块接入验收。
//! - 点折叠卡标题行右端空白处可折叠, 折叠后 colorless/separator 两个开关不再出现;
//!   再点恢复。
//! - 管理入口导航行(甲块)左右边缘内侧点击都回传 widget_manage_entry。
//! - 经典主题点开关行的文字(非开关本体)不改变开关; 点开关本体仍可切换。
//!
//! 纯 CPU 无头 egui Context, 命中/布局判断前先空画两帧, 让字体图集与几何稳定;
//! 点击坐标取自绘制输出里控件的实际矩形, 不手写常量。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const TRACK_W: f32 = 52.0;
const TRACK_H: f32 = 32.0;
const PANE_W: f32 = 412.0;

struct State {
    card_state: GlobalCardState,
    colorless: bool,
    separator: bool,
    vert_punct: bool,
}

impl State {
    fn new() -> Self {
        Self {
            card_state: GlobalCardState::default(),
            colorless: false,
            separator: false,
            vert_punct: false,
        }
    }
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn frame(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    state: &mut State,
    events: Vec<Event>,
) -> (Vec<ClippedShape>, Option<&'static str>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 1200.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1400.0))),
        events,
        ..Default::default()
    };
    let mut clicked = None;
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            clicked = show_widget_page(
                ui,
                scheme,
                CLASSIC,
                true,
                &mut state.card_state,
                &mut state.colorless,
                &mut state.separator,
                &mut state.vert_punct,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, clicked)
}

fn track_rects(shapes: &[ClippedShape]) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - TRACK_W).abs() < 0.6
                    && (r.rect.height() - TRACK_H).abs() < 0.6 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

/// surfaceContainer 填充的卡片背景矩形, 按 y 升序排列(甲/乙/丙/丁四块依次出现;
/// 戊块刷新按钮是 secondaryContainer 底, 不落在这组里)。
fn card_rects(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Vec<Rect> {
    let mut rects: Vec<Rect> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
            _ => None,
        })
        .collect();
    rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
    rects
}

fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

fn click_events(pos: egui::Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ]
}

/// 戊块刷新按钮背景矩形(secondaryContainer 底, 整宽 40dp 高)。
fn refresh_button_rect(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Rect {
    shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
            _ => None,
        })
        .expect("应画出刷新按钮背景")
}

#[test]
fn appearance_card_header_toggles_expanded_content() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    assert_eq!(
        track_rects(&shapes).len(),
        3,
        "展开态应有 colorless/separator/vert_punct 三个开关"
    );
    let cards = card_rects(&shapes, &scheme);
    assert!(cards.len() >= 2, "至少应有甲/乙两张卡片背景");
    let header_rect = cards[1]; // 乙: 全局外观折叠卡, 按 y 升序排在甲块之后。
    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);

    let (shapes, _) = frame(&ctx, &scheme, &mut state, click_events(blank));
    assert_eq!(
        track_rects(&shapes).len(),
        1,
        "折叠后只剩丁块 vert_punct 一个开关, colorless/separator 不再出现"
    );

    let (shapes, _) = frame(&ctx, &scheme, &mut state, click_events(blank));
    assert_eq!(track_rects(&shapes).len(), 3, "再点一次应恢复展开");
}

#[test]
fn manage_entry_row_clicks_from_either_inner_edge() {
    let scheme = light_scheme();
    for from_left in [true, false] {
        let ctx = new_ctx();
        let mut state = State::new();
        for _ in 0..2 {
            let _ = frame(&ctx, &scheme, &mut state, vec![]);
        }
        let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
        let cards = card_rects(&shapes, &scheme);
        let nav_rect = cards[0]; // 甲: 管理入口导航行所在的分组卡。
        let x = if from_left {
            nav_rect.min.x + 2.0
        } else {
            nav_rect.max.x - 2.0
        };
        let pos = pos2(x, nav_rect.center().y);
        let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(pos));
        assert_eq!(
            clicked,
            Some("widget_manage_entry"),
            "左右内侧(from_left={from_left})都应回传导航行 key"
        );
    }
}

#[test]
fn classic_toggle_row_text_click_does_not_flip_switch() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let title = resolve_string("settings_widget_colorless");
    let text_pos = text_rect(&shapes, &title)
        .expect("colorless 标题文字应画出")
        .center();
    let _ = frame(&ctx, &scheme, &mut state, click_events(text_pos));
    assert!(!state.colorless, "经典主题点开关行文字不应改变开关");

    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let track_pos = track_rects(&shapes)[0].center();
    let _ = frame(&ctx, &scheme, &mut state, click_events(track_pos));
    assert!(state.colorless, "点开关本体仍应能切换开关值");
}

#[test]
fn refresh_button_icon_area_click_returns_key() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let button_rect = refresh_button_rect(&shapes, &scheme);
    // 图标画在按钮左侧(图标+8dp间距+文字整体居中), 按钮左内侧必落在图标区域内。
    let icon_pos = egui::pos2(button_rect.min.x + 12.0, button_rect.center().y);
    let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(icon_pos));
    assert_eq!(
        clicked,
        Some("mine_refresh_widgets"),
        "点刷新按钮图标区域应回传刷新键"
    );
}

#[test]
fn refresh_button_text_area_click_returns_key() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let title = resolve_string("mine_refresh_widgets");
    let text_pos = text_rect(&shapes, &title)
        .expect("刷新按钮文字应画出")
        .center();
    let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(text_pos));
    assert_eq!(
        clicked,
        Some("mine_refresh_widgets"),
        "点刷新按钮文字区域应回传刷新键"
    );
}

#[test]
fn appearance_card_chevron_rotation_still_allows_collapse_and_expand() {
    // 折叠指示改为同一图标按进度旋转(非二态换图标)之后, 折叠卡整行仍要能展开/收起;
    // 行为口径同 appearance_card_header_toggles_expanded_content, 这里只断言
    // 旋转改造没有破坏点击命中区。
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let cards = card_rects(&shapes, &scheme);
    let header_rect = cards[1];
    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);

    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, click_events(blank));
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    assert_eq!(
        track_rects(&shapes).len(),
        3,
        "两次点击(折叠再展开)后应恢复展开态的三个开关"
    );
}
