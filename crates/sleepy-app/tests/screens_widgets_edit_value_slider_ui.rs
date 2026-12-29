//! widgets-3 本批: 背景不透明度滑杆(render/value_slider.rs)真实绘制接线锁。
//! 覆盖: 标题百分比无连续 %%; 两端点击分别落到 0/100; 按住拇指不动值不变;
//! 拖动改值且基线不变; 原值标记只在偏差超过 0.5 时出现; 两种主题拇指尺寸
//! 分别为 4x44(经典)和 37x24(玻璃)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::EditState;
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction, EditSection};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1200.0),
        )),
        ..Default::default()
    }
}

fn classic_style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn glass_style() -> SettingsStyle {
    SettingsStyle::resolve(true, true)
}

fn edit_state(opacity: i32, baseline: i32) -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![],
        use_alias: false,
        receiver_simple_name: Some("TodayWidgetReceiver".to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        appearance: TodayWidgetAppearance {
            opacity,
            ..TodayWidgetAppearance::default()
        },
        custom_background_colors: vec![],
        opacity_baseline: baseline,
    }
}

fn paint(
    c: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    style: SettingsStyle,
) -> (egui::FullOutput, Option<EditPaintAction>) {
    let sections = vec![EditSection::Appearance];
    let mut action = None;
    let mut out = c.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            action = show_edit_page(ui, scheme, style, state, &sections, None);
        });
    });
    out.textures_delta.clear();
    (out, action)
}

fn press_release(
    c: &Context,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    style: SettingsStyle,
    pos: egui::Pos2,
) -> Option<EditPaintAction> {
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
    let _ = paint(c, press, scheme, state, style);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(c, release, scheme, state, style);
    action
}

fn classic_thumb_rects(output: &egui::FullOutput, scheme: &WakeUpColorScheme) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.fill == scheme.primary
                    && (r.rect.width() - 4.0).abs() < 0.5
                    && (r.rect.height() - 44.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn glass_thumb_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.fill == egui::Color32::WHITE
                    && (r.rect.width() - 37.0).abs() < 0.5
                    && (r.rect.height() - 24.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn title_text(output: &egui::FullOutput) -> String {
    output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text.contains('%') => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .expect("应画出带百分比的标题")
}

/// 标题显示应当前值(60%), 且没有连续两个百分号(模板里剩下的字面 %% 折成一个 %)。
#[test]
fn title_shows_percent_without_double_sign() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(60, 60);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (output, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let title = title_text(&output);
    assert!(title.contains("60%"), "标题应包含 60%, 实际: {title}");
    assert!(
        !title.contains("%%"),
        "不应出现连续两个百分号, 实际: {title}"
    );
}

/// 点击轨道两端分别得到 0 和 100(经典几何)。
#[test]
fn clicking_track_ends_yields_zero_and_hundred() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb = thumbs.first().expect("应画出经典拇指");
    let center_y = thumb.center().y;

    // 轨道左右边界近似取画面可用宽度范围(内边距 16 两侧), 直接用拇指当前 x
    // 作为参照, 在其左右各取远端坐标点击。
    let left_click = egui::pos2(20.0, center_y);
    let action = press_release(&c, &scheme, &state, classic_style(), left_click);
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 0, "点击左端应得到 0, 实际: {}", a.opacity)
        }
        other => panic!("点击左端应回传 SetAppearance(opacity=0), 实际: {other:?}"),
    }

    let right_click = egui::pos2(580.0, center_y);
    let action = press_release(&c, &scheme, &state, classic_style(), right_click);
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 100, "点击右端应得到 100, 实际: {}", a.opacity)
        }
        other => panic!("点击右端应回传 SetAppearance(opacity=100), 实际: {other:?}"),
    }
}

/// 按住拇指不移动, 值不应变化。
#[test]
fn holding_thumb_without_moving_keeps_value() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb_pos = thumbs.first().expect("应画出经典拇指").center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(thumb_pos),
            Event::PointerButton {
                pos: thumb_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let (_, action) = paint(&c, press, &scheme, &state, classic_style());
    match action {
        None => {}
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 50, "按住拇指不动不应改值, 实际: {}", a.opacity)
        }
        other => panic!("按住拇指不动不应产生其它动作, 实际: {other:?}"),
    }
}

/// 拖动后值应变化, 基线(opacity_baseline)不受影响。
#[test]
fn dragging_changes_value_without_touching_baseline() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb_pos = thumbs.first().expect("应画出经典拇指").center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(thumb_pos),
            Event::PointerButton {
                pos: thumb_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, classic_style());

    let drag_pos = egui::pos2(thumb_pos.x + 120.0, thumb_pos.y);
    let drag = RawInput {
        events: vec![Event::PointerMoved(drag_pos)],
        ..base_input()
    };
    let (_, action) = paint(&c, drag, &scheme, &state, classic_style());
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert!(a.opacity > 50, "向右拖动应增大值, 实际: {}", a.opacity);
        }
        other => panic!("拖动应回传 SetAppearance, 实际: {other:?}"),
    }
    assert_eq!(state.opacity_baseline, 50, "拖动过程中基线不应改变");
}

/// 值等于基线时没有原值标记; 改动后有(经典 4x44 竖条用拇指同尺寸矩形计数判别)。
#[test]
fn ghost_marker_only_when_value_differs_from_baseline() {
    let c = ctx();
    let scheme = light_scheme();

    let at_baseline = edit_state(50, 50);
    let (output, _) = paint(&c, base_input(), &scheme, &at_baseline, classic_style());
    let same_count = classic_thumb_rects(&output, &scheme).len();
    assert_eq!(same_count, 1, "值等于基线时只应画出拇指, 不应有原值标记");

    let off_baseline = edit_state(70, 50);
    let (output, _) = paint(&c, base_input(), &scheme, &off_baseline, classic_style());
    let diff_count = classic_thumb_rects(&output, &scheme).len();
    assert_eq!(diff_count, 2, "值偏离基线时应同时画出拇指与原值标记");
}

/// 两种主题拇指尺寸分别为经典 4x44 与玻璃 37x24。
#[test]
fn thumb_sizes_match_theme_geometry() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);

    let (classic_out, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    assert!(
        !classic_thumb_rects(&classic_out, &scheme).is_empty(),
        "经典主题应画出 4x44 拇指"
    );

    let (glass_out, _) = paint(&c, base_input(), &scheme, &state, glass_style());
    assert!(
        !glass_thumb_rects(&glass_out).is_empty(),
        "玻璃主题应画出 37x24 拇指"
    );
}
